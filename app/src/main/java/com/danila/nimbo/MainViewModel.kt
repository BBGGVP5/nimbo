package com.danila.nimbo

import android.app.Application
import android.util.Log
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.danila.nimbo.model.Server
import com.danila.nimbo.mihomo.MihomoProfiles
import com.danila.nimbo.network.LocalServerImport
import com.danila.nimbo.network.LinkParser
import com.danila.nimbo.network.PingManager
import com.danila.nimbo.network.PingConfig
import com.danila.nimbo.network.PingProtocol
import com.danila.nimbo.network.PingWorkCandidate
import com.danila.nimbo.network.PingWorkPlanner
import com.danila.nimbo.network.RemnawaveApiClient
import com.danila.nimbo.network.RemnawaveSubscriptionTemplate
import com.danila.nimbo.network.SubscriptionExpiry
import com.danila.nimbo.network.SubscriptionManager
import com.danila.nimbo.network.SubscriptionRefreshPolicy
import com.danila.nimbo.service.SubscriptionRefreshSchedulePolicy
import com.danila.nimbo.service.SubscriptionUpdateEvents
import com.danila.nimbo.subscription.SubscriptionParserMigration
import com.danila.nimbo.ui.screens.SubscriptionProfile
import com.danila.nimbo.ui.screens.SubscriptionTemplateCache
import com.danila.nimbo.ui.screens.SubscriptionProfileMetadata
import com.danila.nimbo.ui.screens.toMetadata
import com.danila.nimbo.ui.i18n.serverCountEn
import com.danila.nimbo.ui.i18n.serverCountRu
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.SharingStarted
import com.danila.nimbo.utils.ActiveNetworkType
import com.danila.nimbo.utils.Logger
import com.danila.nimbo.utils.PreferencesManager
import com.danila.nimbo.utils.SubscriptionLogoCache
import com.danila.nimbo.utils.detectActiveNetworkType
import com.danila.nimbo.utils.isInternetAvailable
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.joinAll
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.withTimeoutOrNull
import java.net.URL
import com.danila.nimbo.vpn.VpnManager
import com.danila.nimbo.vpn.VpnState
import com.danila.nimbo.vpn.XrayManager
import com.danila.nimbo.vpn.LocalProxyConfig
import com.danila.nimbo.vpn.HealthProxySessions
import com.danila.nimbo.network.ActiveProxyPing
import com.danila.nimbo.network.ActiveRoutePingPolicy
import com.danila.nimbo.network.PingMeasurementSettings
import com.danila.nimbo.network.PingRunGuard
import com.danila.nimbo.network.NimboNodePing
import com.danila.nimbo.network.NimboPingSweep
import com.danila.nimbo.network.NimboPingTarget
import com.danila.nimbo.utils.isNoticePlaceholderServer
import androidx.compose.runtime.snapshotFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.update
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.ConcurrentHashMap

class MainViewModel(application: Application) : AndroidViewModel(application) {

    private companion object {
        const val SUBSCRIPTION_MIGRATION_RETRY_MS = 5 * 60 * 1000L
    }

    val preferencesManager = PreferencesManager(application)

    /** Select a persistent mode. An idle VPN stays idle until the main connect action. */
    fun selectAuto(profile: SubscriptionProfile) {
        if (MihomoProfiles.isMihomo(profile)) {
            showTopNotification(userText("Для Mihomo выберите группу в разделе ядра", "Choose a Mihomo group in VPN core settings"))
            return
        }
        if (preferencesManager.autoServerSelectionDesired &&
            preferencesManager.autoServerSelectionProfileUrl == profile.url) return
        val wasActive = VpnManager.state.value != VpnState.DISCONNECTED
        VpnManager.connectionOperations.invalidate()
        preferencesManager.saveConnectionMode(profile.url)
        preferencesManager.saveLastSelectedProfileUrl(profile.url)
        VpnManager.autoProfileUrl.value = profile.url
        VpnManager.autoSelection.value = com.danila.nimbo.vpn.AutoSelectionProgress(selected = true)
        val candidates = profile.servers.filterNot { com.danila.nimbo.utils.isAutoBalancerServer(it) }
        val selected = VpnManager.selectedServer
        val target = candidates.firstOrNull { it.pingMeasurementKey() == selected?.pingMeasurementKey() }
            ?: candidates.firstOrNull()
        target?.let { VpnManager.selectedServer = it }
        if (target != null && com.danila.nimbo.vpn.ConnectionModePolicy.shouldApplyImmediately(
                wasActive, preferencesManager.allowServerSwitchWhileConnected)) {
            com.danila.nimbo.vpn.MyVpnService.startConnectService(getApplication(), target)
        } else {
            com.danila.nimbo.vpn.MyVpnService.notifySelectionChanged(getApplication())
        }
    }

    /** Call for an explicit server tap, before the UI's existing optional switch callback. */
    fun selectManualServer(server: Server) {
        VpnManager.selectManualServer(getApplication(), server)
    }

    private fun userText(ru: String, en: String): String =
        com.danila.nimbo.ui.i18n.loc(ru, en)

    private val _profilesState = MutableStateFlow<List<SubscriptionProfile>>(emptyList())
    val profilesState: StateFlow<List<SubscriptionProfile>> = _profilesState.asStateFlow()

    val profilesMetadataState: StateFlow<List<SubscriptionProfileMetadata>> = _profilesState
        .map { list -> list.map { it.toMetadata() } }
        .stateIn(
            scope = viewModelScope,
            started = SharingStarted.Lazily,
            initialValue = emptyList()
        )

    private val _serversState = MutableStateFlow<List<Server>>(emptyList())
    val serversState: StateFlow<List<Server>> = _serversState.asStateFlow()

    private val _isPinging = MutableStateFlow(false)
    val isPinging: StateFlow<Boolean> = _isPinging.asStateFlow()

    private val _activePingKeys = MutableStateFlow<Set<String>>(emptySet())
    val activePingKeys: StateFlow<Set<String>> = _activePingKeys.asStateFlow()

    private val _pingProgress = MutableStateFlow<Pair<Int, Int>?>(null)
    val pingProgress: StateFlow<Pair<Int, Int>?> = _pingProgress.asStateFlow()

    private val _topNotification = MutableStateFlow<com.danila.nimbo.ui.components.NotificationData?>(null)
    val topNotification: StateFlow<com.danila.nimbo.ui.components.NotificationData?> = _topNotification.asStateFlow()

    private val _isRefreshingSubscriptions = MutableStateFlow(false)
    val isRefreshingSubscriptions = _isRefreshingSubscriptions.asStateFlow()

    // --- State for IP and Country ---
    private val _currentIpAddress = MutableStateFlow<String?>(null)
    val currentIpAddress: StateFlow<String?> = _currentIpAddress.asStateFlow()

    private val _ipCountry = MutableStateFlow<String?>(null)
    val ipCountry: StateFlow<String?> = _ipCountry.asStateFlow()

    private val _ipCountryFlag = MutableStateFlow<String?>(null)
    val ipCountryFlag: StateFlow<String?> = _ipCountryFlag.asStateFlow()

    private val _serverIpAddress = MutableStateFlow<String?>(null)
    val serverIpAddress: StateFlow<String?> = _serverIpAddress.asStateFlow()

    private val _devicesState = MutableStateFlow<List<com.danila.nimbo.network.RemnawaveDevice>>(emptyList())
    val devicesState: StateFlow<List<com.danila.nimbo.network.RemnawaveDevice>> = _devicesState.asStateFlow()

    private val _isRefreshingDevices = MutableStateFlow(false)
    val isRefreshingDevices: StateFlow<Boolean> = _isRefreshingDevices.asStateFlow()

    private var pingJob: Job? = null
    private val pingRunGuard = PingRunGuard()
    // Результаты пинга копятся здесь и применяются к UI пачками (~5 раз/сек),
    // иначе каждый отдельный результат пересобирает весь список → лаги при скролле.
    private val pendingPings = HashMap<String, Int>()
    private val pendingPingsLock = Any()
    private val subscriptionJobs = ConcurrentHashMap<String, Job>()
    private var subscriptionMigrationJob: Job? = null
    @Volatile
    private var lastSubscriptionMigrationAttemptMs: Long = 0L
    private var connectionInfoJob: Job? = null
    @Volatile
    private var lastPingCachePersistMs: Long = 0L

    private fun isUuidLike(value: String?): Boolean {
        if (value.isNullOrBlank()) return false
        return Regex("^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$")
            .matches(value.trim())
    }

    private fun canonicalProtocol(protocolRaw: String?): String {
        val p = protocolRaw?.trim()?.lowercase().orEmpty()
        return when {
            p.contains("vless") -> "vless"
            p.contains("vmess") -> "vmess"
            p.contains("trojan") -> "trojan"
            p.contains("shadow") || p == "ss" -> "shadowsocks"
            p.contains("hysteria") || p == "hy2" -> "hysteria"
            p.contains("tuic") -> "tuic"
            else -> p
        }
    }

    private fun hostDescriptionKey(protocol: String?, host: String?, port: Int): String {
        return "${canonicalProtocol(protocol)}|${host?.trim()?.lowercase().orEmpty()}|$port"
    }

    private fun hostPortKey(host: String?, port: Int): String {
        return "${host?.trim()?.lowercase().orEmpty()}|$port"
    }

    private fun hostNameKey(name: String?): String {
        return name
            ?.trim()
            ?.replace(Regex("\\s+"), " ")
            ?.lowercase()
            .orEmpty()
    }

    private fun isXrayJsonTemplateType(templateType: String): Boolean {
        val type = templateType.trim().lowercase()
        return type == "xray_json" || type.contains("xray") || type.contains("json")
    }

    private data class PingTarget(val host: String, val port: Int)

    private fun extractPingTargetFromXrayJson(config: String?): PingTarget? {
        val text = config
            ?.trim()
            ?.takeIf { it.startsWith("{") && it.endsWith("}") }
            ?: return null

        return runCatching {
            val json = JSONObject(text)
            json.optJSONArray("outbounds")?.let { outbounds ->
                for (i in 0 until outbounds.length()) {
                    val outbound = outbounds.optJSONObject(i) ?: continue
                    val protocol = outbound.optString("protocol").trim().lowercase()
                    if (protocol in setOf("freedom", "blackhole", "dns", "wireguard")) continue
                    extractPingTargetFromOutbound(outbound)?.let { return@runCatching it }
                }
            }
            json.optJSONArray("inbounds")?.let { inbounds ->
                for (i in 0 until inbounds.length()) {
                    val inbound = inbounds.optJSONObject(i) ?: continue
                    val protocol = inbound.optString("protocol").trim().lowercase()
                    if (protocol in setOf("socks", "http", "tun", "dokodemo-door")) continue
                    inbound.toPingTarget()?.let { return@runCatching it }
                }
            }
            null
        }.getOrNull()
    }

    private fun extractPingTargetFromOutbound(outbound: JSONObject): PingTarget? {
        val settings = outbound.optJSONObject("settings")
        return pingTargetFromArray(settings?.optJSONArray("vnext"))
            ?: pingTargetFromArray(settings?.optJSONArray("servers"))
            ?: settings?.toPingTarget()
            ?: outbound.toPingTarget()
    }

    private fun pingTargetFromArray(array: JSONArray?): PingTarget? {
        if (array == null) return null
        for (i in 0 until array.length()) {
            val target = array.optJSONObject(i)?.toPingTarget()
            if (target != null) return target
        }
        return null
    }

    private fun JSONObject.toPingTarget(): PingTarget? {
        val host = listOf("address", "server", "host", "domain", "listen")
            .firstNotNullOfOrNull { key ->
                optString(key)
                    .trim()
                    .takeIf { isValidPingHost(it) }
            }
            ?: return null
        val port = listOf("port", "serverPort", "server_port")
            .firstNotNullOfOrNull { key ->
                optString(key)
                    .trim()
                    .toIntOrNull()
                    ?.takeIf { it > 0 }
            }
            ?: return null
        return PingTarget(host, port)
    }

    private fun isValidPingHost(host: String): Boolean {
        val value = host.trim().lowercase()
        return value.isNotBlank() &&
            value != "api" &&
            value != "localhost" &&
            value != "0.0.0.0" &&
            value != "::" &&
            value != "::1"
    }

    private fun remoteConfigForPing(profile: SubscriptionProfile, server: Server): String? {
        val templateConfig = profile.templates.firstOrNull { template ->
            (!server.templateUuid.isNullOrBlank() && template.uuid.equals(server.templateUuid, ignoreCase = true)) ||
                (!server.templateName.isNullOrBlank() && template.name.equals(server.templateName, ignoreCase = true))
        }?.config?.takeIf { it.isNotBlank() }
        return templateConfig ?: profile.rawConfig?.takeIf { it.isNotBlank() }
    }

    private fun xrayConfigDisplayName(config: String?): String? {
        val text = config?.trim()?.takeIf { it.startsWith("{") && it.endsWith("}") } ?: return null
        return runCatching { JSONObject(text) }.getOrNull()
            ?.let { json ->
                listOf("remarks", "remark", "name")
                    .firstNotNullOfOrNull { key -> json.optString(key).trim().takeIf { it.isNotBlank() } }
            }
    }

    /**
     * Converts Remnawave's balancing and virtual routes from one Xray JSON response
     * into selectable rows. The normal link parser intentionally ignores loopback
     * outbounds, so without this step lastPing/leastLoad and routed virtual nodes are
     * reduced to one anonymous "Remote Config" row.
     */
    private fun remoteRouteServersFromConfig(config: String?, profileUrl: String): List<Server> {
        return com.danila.nimbo.network.ProviderXrayConfigs.routeServers(config, profileUrl)
    }

    private fun resolveTemplateUuidValue(
        rawValue: String?,
        defaultTemplate: RemnawaveSubscriptionTemplate?
    ): String? {
        val value = rawValue
            ?.trim()
            ?.takeIf { it.isNotBlank() && !it.equals("null", ignoreCase = true) }
            ?: return null

        return if (value.equals(RemnawaveApiClient.DEFAULT_XRAY_TEMPLATE_MARKER, ignoreCase = true)) {
            defaultTemplate?.uuid
        } else {
            value
        }
    }

    private fun uniqueTemplateMapByLookupKey(
        entries: Set<Map.Entry<String, String>>,
        prefix: String,
        defaultTemplate: RemnawaveSubscriptionTemplate?
    ): Map<String, String> {
        return entries
            .mapNotNull { entry ->
                if (!entry.key.startsWith(prefix, ignoreCase = true)) return@mapNotNull null
                val lookupKey = entry.key
                    .removePrefix(prefix)
                    .substringBeforeLast("|")
                    .trim()
                if (lookupKey.isBlank()) return@mapNotNull null
                lookupKey to entry.value
            }
            .groupBy({ it.first }, { it.second.trim() })
            .mapNotNull { (key, values) ->
                val uniqueValues = values
                    .filter { it.isNotBlank() }
                    .distinctBy { it.lowercase() }
                if (uniqueValues.size != 1) return@mapNotNull null
                resolveTemplateUuidValue(uniqueValues.first(), defaultTemplate)?.let { key to it }
            }
            .toMap()
    }

    private fun uniqueIntMapByLookupKey(
        entries: Set<Map.Entry<String, String>>,
        prefix: String
    ): Map<String, Int> {
        return entries
            .mapNotNull { entry ->
                if (!entry.key.startsWith(prefix, ignoreCase = true)) return@mapNotNull null
                val lookupKey = entry.key
                    .removePrefix(prefix)
                    .substringBeforeLast("|")
                    .trim()
                val value = entry.value.trim().toIntOrNull() ?: return@mapNotNull null
                if (lookupKey.isBlank()) null else lookupKey to value
            }
            .groupBy({ it.first }, { it.second })
            .mapNotNull { (key, values) ->
                val uniqueValues = values.distinct()
                if (uniqueValues.size == 1) key to uniqueValues.first() else null
            }
            .toMap()
    }

    private suspend fun fetchRenderedTemplateConfigs(
        subscriptionUrl: String,
        templates: List<RemnawaveSubscriptionTemplate>,
        existingTemplates: List<SubscriptionTemplateCache>,
        refreshRenderedConfigs: Boolean
    ): List<RemnawaveSubscriptionTemplate> {
        if (templates.isEmpty()) return templates

        val existingByUuid = existingTemplates
            .associateBy { it.uuid.trim().lowercase() }

        return templates.map { template ->
            val previous = existingByUuid[template.uuid.trim().lowercase()]

            template.copy(
                config = previous?.config ?: template.config,
                fetchedAtMs = previous?.fetchedAtMs ?: template.fetchedAtMs
            )
        }
    }

    private fun sanitizeServerDescriptionForServer(server: Server, description: String?): String? {
        val desc = normalizeMaybeBase64Description(description)
            ?.trim()
            ?.takeIf { it.isNotBlank() && !it.equals("null", ignoreCase = true) }
            ?: return null
        // We used to drop the description when it matched server.name to avoid
        // showing duplicate info. But that meant Remnawave subscriptions where the
        // template name and node description are the same (very common) lost their
        // description entirely. Keep it — the UI can dedupe per-row if it wants.

        val lower = desc.lowercase()
        val network = server.network?.trim()?.lowercase().orEmpty()
        val protocol = server.protocol.trim().lowercase()

        if (lower.contains("xhttp") && network != "xhttp" && network != "splithttp") return null
        if (lower.contains("grpc") && network != "grpc") return null
        if (lower.contains("shadowsocks") && protocol != "ss" && protocol != "shadowsocks") return null
        if (lower.contains("vless") && protocol.isNotBlank() && protocol != "vless") return null
        if ((lower.contains("hysteria") || lower.contains("hy2")) &&
            protocol != "hy2" &&
            !protocol.contains("hysteria")
        ) return null

        return desc
    }

    private fun isHysteriaServer(server: Server): Boolean {
        val protocol = server.protocol.trim().lowercase()
        return protocol == "hy" ||
            protocol == "hy2" ||
            protocol.contains("hysteria") ||
            server.network?.contains("hysteria", ignoreCase = true) == true
    }

    private fun protocolMarkerForServer(server: Server): String {
        return when {
            isHysteriaServer(server) -> "HYSTERIA"
            server.protocol.isBlank() -> ""
            else -> server.protocol.trim().uppercase()
        }
    }

    private fun genericServerNameCandidate(server: Server, description: String?): String? {
        val descriptionName = normalizeMaybeBase64Description(description)
            ?.lineSequence()
            ?.firstOrNull()
            ?.trim()
            ?.takeIf { it.isNotBlank() && !it.equals("null", ignoreCase = true) }
            ?.takeIf { !SubscriptionManager.isGenericServerName(it) }

        val baseName = descriptionName ?: countryDisplayNameFromHost(server.host)
        if (baseName.isNullOrBlank()) return null

        val marker = protocolMarkerForServer(server)
        if (marker.isBlank()) return baseName
        if (
            baseName.contains(marker, ignoreCase = true) ||
            (marker == "HYSTERIA" && (baseName.contains("hysteria", ignoreCase = true) || baseName.contains("hy2", ignoreCase = true)))
        ) {
            return baseName
        }
        return "$baseName | $marker"
    }

    /**
     * Ведущий «локационный» сегмент имени до первого разделителя (· или |):
     * "🇫🇮 Финляндия · Shadowsocks ✈️" -> "🇫🇮 Финляндия". Нужен, чтобы у соседних
     * инбаундов на одном хосте (ss/trojan со страной vs VLESS «Server») извлечь общее
     * название страны: полные имена различаются хвостом транспорта, а сегмент — общий.
     */
    private fun locationSegment(name: String): String {
        return name.split('·', '|').firstOrNull()?.trim().orEmpty()
    }

    private fun countryDisplayNameFromHost(host: String?): String? {
        val normalized = host
            ?.trim()
            ?.lowercase()
            ?.takeIf { it.isNotBlank() }
            ?: return null

        val countries = mapOf(
            "ru" to "🇷🇺 Россия",
            "pl" to "🇵🇱 Польша",
            "se" to "🇸🇪 Швеция",
            "fi" to "🇫🇮 Финляндия",
            "de" to "🇩🇪 Германия",
            "nl" to "🇳🇱 Нидерланды",
            "fr" to "🇫🇷 Франция",
            "gb" to "🇬🇧 Великобритания",
            "uk" to "🇬🇧 Великобритания",
            "us" to "🇺🇸 США",
            "ca" to "🇨🇦 Канада",
            "tr" to "🇹🇷 Турция",
            "jp" to "🇯🇵 Япония",
            "kr" to "🇰🇷 Корея",
            "sg" to "🇸🇬 Сингапур",
            "hk" to "🇭🇰 Гонконг",
            "ch" to "🇨🇭 Швейцария",
            "it" to "🇮🇹 Италия",
            "es" to "🇪🇸 Испания",
            "cz" to "🇨🇿 Чехия",
            "at" to "🇦🇹 Австрия"
        )

        val tokens = normalized
            .split(Regex("[^a-z]+"))
            .filter { it.length in 2..3 }
        val tld = normalized.substringAfterLast('.', "").takeIf { it.length == 2 }
        return (listOfNotNull(tld) + tokens).firstNotNullOfOrNull { token ->
            countries[token]
        }
    }

    private fun normalizeMaybeBase64Description(raw: String?): String? {
        val normalized = raw?.trim().orEmpty()
        if (normalized.isBlank() || normalized.equals("null", ignoreCase = true)) return null
        if (!Regex("^[A-Za-z0-9+/=_-]{8,}$").matches(normalized)) return normalized

        val candidate = normalized.replace('-', '+').replace('_', '/')
        if (candidate.length % 4 != 0) return normalized

        val decoded = runCatching {
            val bytes = java.util.Base64.getDecoder().decode(candidate)
            String(bytes, Charsets.UTF_8).trim()
        }.getOrNull()

        val looksReadable = decoded?.let {
            it.isNotBlank() &&
                it.any { ch -> ch.isLetterOrDigit() } &&
                it.none { ch -> ch.code in 0..8 || ch.code in 14..31 || ch.code == 127 }
        } == true

        return if (looksReadable) decoded else normalized
    }

    /**
     * Прерывает все фоновые сетевые задачи (пинг, обновление подписок).
     * Вызывается перед подключением к VPN, чтобы избежать конфликтов ресурсов.
     */
    fun cancelAllSystemJobs() {
        Log.d("MainViewModel", "=== cancelAllSystemJobs called ===")
        // Отменяем пинг
        cancelActivePing()
        
        // Отменяем все активные загрузки подписок
        subscriptionJobs.values.forEach { it.cancel() }
        subscriptionJobs.clear()
        _isRefreshingSubscriptions.value = false
        
        // Сбрасываем статус загрузки у всех профилей
        _profilesState.value = _profilesState.value.map { it.copy(isLoading = false) }
    }

    fun dismissNotification() {
        _topNotification.value = null
    }

    fun showTopNotification(message: String, type: com.danila.nimbo.ui.components.NotificationType = com.danila.nimbo.ui.components.NotificationType.NORMAL) {

        val notification = com.danila.nimbo.ui.components.NotificationData(message, type)
        _topNotification.value = notification

        val item = com.danila.nimbo.model.NotificationItem(
            id = java.util.UUID.randomUUID().toString(),
            title = when(type) {
                com.danila.nimbo.ui.components.NotificationType.SUCCESS -> "Успешно"
                com.danila.nimbo.ui.components.NotificationType.ERROR -> "Ошибка"
                com.danila.nimbo.ui.components.NotificationType.UPDATE -> "Обновление"
                com.danila.nimbo.ui.components.NotificationType.PING -> "Пинг"
                else -> "Уведомление"
            },
            message = message,
            timestamp = System.currentTimeMillis(),
            type = type
        )
        preferencesManager.addNotificationToHistory(item)

    }

    fun sendManualNotification(title: String, message: String) {
        val item = com.danila.nimbo.model.NotificationItem(
            id = java.util.UUID.randomUUID().toString(),
            title = title,
            message = message,
            timestamp = System.currentTimeMillis(),
            type = com.danila.nimbo.ui.components.NotificationType.NORMAL
        )
        preferencesManager.addNotificationToHistory(item)
        showTopNotification(message)
    }

    fun pingAllServers(
        customStartMessage: String? = null,
        type: com.danila.nimbo.ui.components.NotificationType = com.danila.nimbo.ui.components.NotificationType.PING,
        silent: Boolean = false
    ) {
        if (!silent && pingJob?.isActive == true) { cancelActivePing(); return }
        launchPing(targetServers = null, customStartMessage = customStartMessage, type = type, silent = silent)
    }

    /**
     * Пингует конкретный список серверов (например, все сервера одной подписки —
     * по кнопке "пинг всех" на карточке подписки).
     */
    fun pingServers(
        servers: List<Server>,
        silent: Boolean = false
    ) {
        if (!silent && pingJob?.isActive == true) { cancelActivePing(); return }
        if (servers.isEmpty()) return
        launchPing(
            targetServers = servers,
            customStartMessage = null,
            type = com.danila.nimbo.ui.components.NotificationType.PING,
            silent = silent
        )
    }

    /**
     * Замерить узлы и вернуть самый быстрый.
     *
     * Замер делается заново, а не берётся из кеша: сохранённые числа могли быть
     * сняты вчера, а узел с тех пор успел деградировать — именно от такого
     * выбора человек и уходит, нажимая «авто». Балансировщик из выбора
     * исключён: это не узел, а запись подписки.
     */
    fun findFastestServer(servers: List<Server>, onResult: (Server?) -> Unit) {
        if (requiresActivePingRoute()) {
            // An active-route sample cannot rank other nodes or their cached values.
            onResult(null)
            return
        }
        val candidates = servers.filterNot { com.danila.nimbo.utils.isAutoBalancerServer(it) || MihomoProfiles.isMihomo(it) }
        if (candidates.isEmpty()) {
            onResult(null)
            return
        }
        viewModelScope.launch {
            val requestedAt = System.currentTimeMillis()
            pingServers(candidates, silent = true)
            pingJob?.join()
            val measured = _serversState.value.associateBy { it.pingMeasurementKey() }
            val best = candidates
                .mapNotNull { candidate ->
                    val fresh = measured[candidate.pingMeasurementKey()] ?: candidate
                    // Молчащий узел — не «ноль миллисекунд»: такие в выбор не идут.
                    fresh.ping?.takeIf { it >= 0 && (fresh.pingTimestamp ?: 0L) >= requestedAt }?.let { fresh to it }
                }
                .minByOrNull { it.second }
                ?.first
            onResult(best)
        }
    }

    /**
     * Единая реализация пинга. [targetServers] == null означает "пинговать все
     * сервера всех подписок". Каждая нода измеряется отдельно: одинаковый
     * host:port не означает одинаковый CDN, outbound или маршрут. Несколько нод
     * пингуются пачками параллельно, результат каждой сразу летит в UI и в кеш.
     */
    private fun launchPing(
        targetServers: List<Server>?,
        customStartMessage: String?,
        type: com.danila.nimbo.ui.components.NotificationType,
        silent: Boolean
    ) {
        if (VpnManager.connectedServer.value?.let(MihomoProfiles::isMihomo) == true ||
            targetServers?.all(MihomoProfiles::isMihomo) == true) {
            if (!silent) showTopNotification(userText("Пинг Mihomo — в разделе ядра", "Use Mihomo delay in VPN core settings"))
            return
        }
        if (preferencesManager.pingProtocol == PingProtocol.NIMBO.id) {
            launchPerNodePing(targetServers, silent)
            return
        }
        if (requiresActivePingRoute()) {
            launchActiveRoutePing(targetServers, silent)
            return
        }
        if (proxyPingUnavailable()) {
            if (!silent) notifyProxyPingUnavailable()
            return
        }
        pingJob?.cancel()
        synchronized(pendingPingsLock) { pendingPings.clear() }
        val runId = nextPingRunId()
        pingJob = viewModelScope.launch {
            _isPinging.value = true
            // Применяем накопленные результаты пачками, чтобы не пересобирать список на каждый пинг.
            val flusher = launch {
                while (true) {
                    delay(220)
                    flushPendingPings(runId)
                }
            }
            try {
                if (!silent) showTopNotification(customStartMessage ?: userText("Пинг серверов...", "Checking servers..."), type)

                val profiles = _profilesState.value.filterNot(MihomoProfiles::isMihomo)
                // (профиль, сервер) — для запрошенных серверов или для всех сразу.
                val ownedServers: List<Pair<SubscriptionProfile, Server>> = if (targetServers == null) {
                    profiles.flatMap { p -> p.servers.map { p to it } }
                } else {
                    targetServers.mapNotNull { s ->
                        val owner = profiles.firstOrNull { p ->
                            p.servers.any { it.pingMeasurementKey() == s.pingMeasurementKey() }
                        }
                            ?: profiles.firstOrNull { it.url == s.profileUrl }
                        owner?.let { it to s }
                    }
                }

                if (ownedServers.isEmpty()) return@launch

                val pingConfig = buildPingConfig()
                val batchSize = 5
                // Сразу помечаем ВСЕ сервера как "пингуются" — анимация идёт у всех,
                // а реально пингуем волной по 5 сверху вниз: значение появляется, как
                // только волна дошла до сервера, и анимация на нём гаснет.
                if (isCurrentPingRun(runId)) {
                    _activePingKeys.update { keys ->
                        keys + ownedServers.map { (_, server) -> server.pingMeasurementKey() }
                    }
                }

                for (chunk in ownedServers.chunked(batchSize)) {
                    if (!isCurrentPingRun(runId)) break

                    // Резолвим адреса лениво, по ходу пачки (не готовим весь список сразу).
                    val plan = PingWorkPlanner.build(
                        chunk.map { (profile, server) ->
                            PingWorkCandidate(
                                resultKey = server.pingMeasurementKey(),
                                target = resolvePingTarget(profile, server),
                                serverProtocol = server.protocol,
                                network = server.network
                            )
                        }
                    )
                    // С серверов без цели снимаем анимацию — их не пингуем.
                    if (plan.unresolvedKeys.isNotEmpty()) {
                        _activePingKeys.update { it - plan.unresolvedKeys }
                    }
                    if (plan.items.isEmpty()) continue

                    coroutineScope {
                        plan.items.map { item ->
                            launch {
                                val pingValue = withContext(Dispatchers.IO) {
                                    runCatching {
                                        withTimeoutOrNull(
                                            PingManager.timeoutBudgetMs(
                                                pingConfig,
                                                item.serverProtocol,
                                                item.network
                                            )
                                        ) {
                                            PingManager.pingNode(
                                                host = item.host,
                                                port = item.port,
                                                serverProtocol = item.serverProtocol,
                                                network = item.network,
                                                config = pingConfig
                                            )
                                        } ?: -1
                                    }.getOrDefault(-1)
                                }
                                if (isCurrentPingRun(runId)) {
                                    // Кладём результат в очередь — флашер применит его пачкой.
                                    enqueuePingResults(listOf(item.resultKey), pingValue)
                                }
                            }
                        }.joinAll()
                    }
                }

                // Останавливаем периодический флашер и применяем остатки один раз.
                flusher.cancel()
                flushPendingPings(runId)
                preferencesManager.saveProfiles(_profilesState.value)
                Log.d("MainViewModel", "All pings completed and saved to persistent storage")
                if (!silent) {
                    showTopNotification(userText("Пинг завершен", "Ping completed"), com.danila.nimbo.ui.components.NotificationType.SUCCESS)
                }
            } finally {
                flusher.cancel()
                flushPendingPings(runId, force = true)
                maybePersistPingCache(force = true)
                if (isCurrentPingRun(runId)) {
                    _activePingKeys.value = emptySet()
                    _isPinging.value = false
                }
            }
        }
    }

    /** Кладёт результат пинга в очередь (потокобезопасно). */
    private fun enqueuePingResults(keys: List<String>, pingValue: Int) {
        synchronized(pendingPingsLock) {
            keys.forEach { pendingPings[it] = pingValue }
        }
    }

    /**
     * Применяет накопленные результаты пинга к UI разом: одно обновление состояния
     * вместо десятков (иначе список дёргается и лагает при скролле во время пинга).
     * Заодно снимает анимацию с этих серверов и сбрасывает кеш.
     */
    private fun flushPendingPings(runId: Long, force: Boolean = false) {
        if (!isCurrentPingRun(runId)) return
        val snapshot: Map<String, Int>? = synchronized(pendingPingsLock) {
            if (pendingPings.isEmpty()) null
            else HashMap(pendingPings).also { pendingPings.clear() }
        }
        // [force] — для завершающего сброса: узлы, которые уже успели измериться,
        // остаются валидными, даже если прогон перебили одиночным пингом. Иначе
        // тап по бейджу посреди массового замера молча стирал всю пачку.
        if (snapshot == null || (!force && !isCurrentPingRun(runId))) return
        updateServersPings(snapshot)
        // Анимацию снимает только актуальный прогон: у перебитого свои ключи
        // могли уже перейти новому замеру, и гасить их — значит остановить
        // индикатор на сервере, который прямо сейчас меряется.
        if (isCurrentPingRun(runId)) {
            _activePingKeys.update { it - snapshot.keys }
        }
        maybePersistPingCache()
    }

    fun pingSingleServer(server: Server, silent: Boolean = true) {
        // A repeat action cancels the current check; completed cache values stay intact.
        if (pingJob?.isActive == true && server.pingMeasurementKey() in _activePingKeys.value) {
            cancelActivePing()
            return
        }
        if (MihomoProfiles.isMihomo(server)) {
            if (!silent) showTopNotification(userText("Пинг узлов Mihomo доступен в разделе ядра после подключения", "Mihomo node delay is available in VPN core settings after connection"))
            return
        }
        if (preferencesManager.pingProtocol == PingProtocol.NIMBO.id) {
            launchPerNodePing(listOf(server), silent)
            return
        }
        if (requiresActivePingRoute()) {
            launchActiveRoutePing(listOf(server), silent)
            return
        }
        if (proxyPingUnavailable()) {
            if (!silent) notifyProxyPingUnavailable()
            return
        }
        val ownerProfile = _profilesState.value.firstOrNull { p ->
            p.servers.any { it.pingMeasurementKey() == server.pingMeasurementKey() }
        } ?: _profilesState.value.firstOrNull { it.url == server.profileUrl }
        val pingTarget = (ownerProfile?.let { resolvePingTarget(it, server) })
            ?: server.pingTargetOrNull()
            ?: return

        pingJob?.cancel()
        val runId = nextPingRunId()
        pingJob = viewModelScope.launch {
            _isPinging.value = true
            if (isCurrentPingRun(runId)) {
                _activePingKeys.value = setOf(server.pingMeasurementKey())
            }
            try {
                if (!silent) {
                    showTopNotification(userText("Пинг ${server.name}...", "Checking ${server.name}..."), com.danila.nimbo.ui.components.NotificationType.PING)
                }
                val pingValue = withContext(Dispatchers.IO) {
                    runCatching {
                        val pingConfig = buildPingConfig()
                        withTimeoutOrNull(
                            PingManager.timeoutBudgetMs(pingConfig, server.protocol, server.network)
                        ) {
                            PingManager.pingNode(
                                host = pingTarget.first,
                                port = pingTarget.second,
                                serverProtocol = server.protocol,
                                network = server.network,
                                config = pingConfig
                            )
                        } ?: -1
                    }.getOrDefault(-1)
                }
                kotlinx.coroutines.currentCoroutineContext().ensureActive()
                if (isCurrentPingRun(runId)) {
                    updateServersPings(mapOf(server.pingMeasurementKey() to pingValue))
                    maybePersistPingCache()
                }
                preferencesManager.saveProfiles(_profilesState.value)
                if (!silent) {
                    val message = if (pingValue >= 0) {
                        userText("Пинг ${server.name}: ${pingValue} мс", "${server.name}: ${pingValue} ms")
                    } else {
                        userText("Пинг ${server.name}: ошибка", "${server.name}: check failed")
                    }
                    showTopNotification(message, com.danila.nimbo.ui.components.NotificationType.SUCCESS)
                }
            } finally {
                maybePersistPingCache(force = true)
                if (isCurrentPingRun(runId)) {
                    _activePingKeys.value = emptySet()
                    _isPinging.value = false
                }
            }
        }
    }

    private fun Server.pingTargetOrNull(): Pair<String, Int>? {
        val explicitHost = pingHost
            ?.trim()
            ?.takeIf { it.isNotBlank() && !it.equals("API", ignoreCase = true) }
        val explicitPort = pingPort?.takeIf { it > 0 }
        if (explicitHost != null && explicitPort != null) return explicitHost to explicitPort

        val directHost = host
            .trim()
            .takeIf { it.isNotBlank() && !it.equals("API", ignoreCase = true) }
        val directPort = port.takeIf { it > 0 }
        return if (directHost != null && directPort != null && uuid != "remote") {
            directHost to directPort
        } else {
            null
        }
    }

    /**
     * Резолвит цель для пинга для ЛЮБОГО сервера. Сначала пробуем прямой
     * host:port / явный pingHost, а если их нет (типичный remote-template
     * сервер, у которого реальный адрес лежит в xray-конфиге) — достаём
     * адрес из конфига на лету. Это гарантирует, что пинг считается для всех
     * серверов, а не только для тех, у кого pingHost был сохранён при загрузке.
     */
    private fun resolvePingTarget(profile: SubscriptionProfile, server: Server): Pair<String, Int>? {
        server.pingTargetOrNull()?.let { return it }
        val target = extractPingTargetFromXrayJson(remoteConfigForPing(profile, server)) ?: return null
        return target.host to target.port
    }

    /**
     * Режим «через VPN» гоняет проверку сквозь health-прокси Xray на
     * 127.0.0.1:[LocalProxyConfig.PORT]. Без активного подключения слушать там
     * некому: каждый замер вернул бы -1, а это не «нет данных», а затирание уже
     * измеренных значений у всех серверов разом. Такой запуск отклоняем.
     */
    private fun requiresActivePingRoute(): Boolean =
        preferencesManager.pingProtocol != PingProtocol.NIMBO.id && preferencesManager.pingThroughProxy

    /** Also used by the standalone diagnostic screen; never calls the active proxy. */
    fun nimboConfigForServer(server: Server): String? {
        val profile = _profilesState.value.firstOrNull { profile ->
            profile.servers.any { it.pingMeasurementKey() == server.pingMeasurementKey() }
        }
        return XrayManager.diagnosticConfig(server, profile?.let { remoteConfigForPing(it, server) }, profile?.servers.orEmpty())
    }

    private fun launchPerNodePing(requested: List<Server>?, silent: Boolean) {
        cancelActivePing()
        val settings = buildPingConfig() // Immutable URL/timeout for the whole requested sweep.
        val servers = (requested ?: _profilesState.value.flatMap { it.servers }).filterNot(MihomoProfiles::isMihomo)
        val runId = nextPingRunId()
        pingJob = viewModelScope.launch {
            _isPinging.value = true
            _activePingKeys.value = servers.map { it.pingMeasurementKey() }.toSet()
            var completedCount = 0
            val totalCount = servers.size
            _pingProgress.value = if (totalCount > 0) 0 to totalCount else null
            try {
                if (!silent) showTopNotification(userText("Nimbo Ping: проверка…", "Nimbo Ping: checking…"), com.danila.nimbo.ui.components.NotificationType.PING)
                val targets = servers.map { server ->
                    if (server.isTrustTunnel()) {
                        NimboPingTarget(server.pingMeasurementKey(), null) {
                            com.danila.nimbo.vpn.TrustTunnelManager.probe(server, settings.timeoutMs, null)
                        }
                    } else {
                        NimboPingTarget(server.pingMeasurementKey(), nimboConfigForServer(server))
                    }
                }
                NimboPingSweep.run(targets,
                    measure = { config -> NimboNodePing.measure(getApplication(), config, settings.testUrl, settings.timeoutMs) },
                    publish = { key, value ->
                        if (isCurrentPingRun(runId)) {
                            updateServersPings(mapOf(key to value))
                            _activePingKeys.update { it - key }
                            completedCount = (completedCount + 1).coerceAtMost(totalCount)
                            _pingProgress.value = completedCount to totalCount
                        }
                    },
                    measureBatch = { batch, onResult ->
                        NimboNodePing.measureBatch(getApplication(), batch, settings.testUrl, settings.timeoutMs) { key, value ->
                            if (isCurrentPingRun(runId)) {
                                onResult(key, value)
                            }
                        }
                    }
                )
                if (isCurrentPingRun(runId) && !silent) showTopNotification(
                    userText("Nimbo Ping: готово", "Nimbo Ping: done"),
                    com.danila.nimbo.ui.components.NotificationType.SUCCESS
                )
            } finally {
                if (isCurrentPingRun(runId)) {
                    _activePingKeys.value = emptySet()
                    _pingProgress.value = null
                    _isPinging.value = false
                    maybePersistPingCache(force = true)
                }
            }
        }
    }

    private fun proxyPingUnavailable(): Boolean =
        requiresActivePingRoute() && HealthProxySessions.connected() == null

    private fun launchActiveRoutePing(requested: List<Server>?, silent: Boolean) {
        val session = HealthProxySessions.connected()
        val key = ActiveRoutePingPolicy.resultKey(session?.ownerKey, requested?.map { it.pingMeasurementKey() })
        if (session == null || key == null) {
            if (!silent) notifyProxyPingUnavailable()
            return
        }
        cancelActivePing()
        synchronized(pendingPingsLock) { pendingPings.clear() }
        val config = buildPingConfig()
        val runId = nextPingRunId()
        pingJob = viewModelScope.launch {
            _isPinging.value = true
            _activePingKeys.value = setOf(key)
            try {
                if (!silent) showTopNotification(
                    userText("Проверяем только активный маршрут…", "Checking the active route only…"),
                    com.danila.nimbo.ui.components.NotificationType.PING
                )
                val value = ActiveProxyPing.measure(
                    config.testUrl, config.timeoutMs, session,
                    { isCurrentPingRun(runId) && HealthProxySessions.isConnected(session) },
                    method = if (PingManager.effectiveProtocol(config) in listOf(PingProtocol.NIMBO, PingProtocol.HTTP_GET)) "GET" else "HEAD"
                )
                if (isCurrentPingRun(runId) && HealthProxySessions.isConnected(session)) {
                    updateServersPings(mapOf(key to value))
                    maybePersistPingCache(force = true)
                    if (!silent) showTopNotification(
                        if (value >= 0) userText("Активный маршрут: $value мс", "Active route: $value ms")
                        else userText("Активный маршрут: нет ответа", "Active route: no response"),
                        if (value >= 0) com.danila.nimbo.ui.components.NotificationType.SUCCESS
                        else com.danila.nimbo.ui.components.NotificationType.ERROR
                    )
                }
            } finally {
                if (isCurrentPingRun(runId)) {
                    _activePingKeys.value = emptySet()
                    _isPinging.value = false
                }
            }
        }
    }

    private fun notifyProxyPingUnavailable() {
        showTopNotification(
            userText(
                "Недоступно: нужен проверенный активный прокси-маршрут; измеряется только подключённая нода",
                "Unavailable: requires a verified active proxy route; only its connected node can be measured"
            ),
            com.danila.nimbo.ui.components.NotificationType.ERROR
        )
    }

    private fun buildPingConfig(): PingConfig {
        val pingThroughProxy = preferencesManager.pingThroughProxy
        return PingConfig(
            protocol = PingProtocol.fromId(preferencesManager.pingProtocol),
            testUrl = preferencesManager.pingUrl,
            timeoutMs = preferencesManager.pingTimeout.coerceIn(1, 10) * 1000,
            useProxy = pingThroughProxy,
            proxyPort = LocalProxyConfig.PORT
        )
    }

    /**
     * Чистый расчёт нового списка профилей/серверов с применёнными пингами.
     * Не трогает состояние — можно гонять на фоновом потоке.
     */
    private fun computeUpdatedProfiles(
        current: List<SubscriptionProfile>,
        newPings: Map<String, Int>,
        now: Long
    ): Pair<List<SubscriptionProfile>, List<Server>> {
        val updated = current.map { profile ->
            val hasAnyTarget = profile.servers.any { server ->
                newPings.containsKey(server.pingMeasurementKey())
            }
            if (!hasAnyTarget) {
                profile
            } else {
                val updatedServers = profile.servers.map { s ->
                    val key = s.pingMeasurementKey()
                    if (newPings.containsKey(key)) {
                        val newPing = newPings[key] ?: -1
                        if (newPing >= 0) {
                            s.copy(ping = newPing, pingTimestamp = now)
                        } else {
                            // Do not keep a stale TCP/ICMP value after the active
                            // ping method failed (for example, HTTP health check).
                            s.copy(ping = -1, pingTimestamp = now)
                        }
                    } else s
                }
                profile.copy(servers = updatedServers)
            }
        }
        return updated to updated.flatMap { it.servers }
    }

    /**
     * Переносит исходы сквозной проверки в обычное поле пинга: дальше их сами
     * собой подхватывают и бейдж, и сортировка, и порядок автоподбора.
     */
    private fun applyVerifiedLatencies(verified: Map<String, com.danila.nimbo.vpn.VerifiedLatency>) {
        // Startup health checks have independent URLs/timeouts, not the user's ping settings.
        if (preferencesManager.pingProtocol != 0 || preferencesManager.pingThroughProxy || pingSettingsChanged) return
        val now = System.currentTimeMillis()
        val fresh = verified.filterValues {
            now - it.checkedAtMs <= com.danila.nimbo.vpn.VerifiedLatencyStore.FRESH_WINDOW_MS
        }
        if (fresh.isEmpty()) return

        val known = _profilesState.value.asSequence()
            .flatMap { it.servers.asSequence() }
            .map { it.pingMeasurementKey() }
            .toSet()
        val applicable = fresh.filterKeys { it in known }
        if (applicable.isEmpty()) return

        val changed = applicable.filter { (key, entry) ->
            val current = _profilesState.value.asSequence()
                .flatMap { it.servers.asSequence() }
                .firstOrNull { it.pingMeasurementKey() == key }
            current?.ping != entry.latencyMs
        }
        if (changed.isEmpty()) return

        updateServersPings(changed.mapValues { it.value.latencyMs })
    }

    private fun updateServersPings(newPings: Map<String, Int>) {
        val now = System.currentTimeMillis()
        _profilesState.update { current ->
            val (updated, flat) = computeUpdatedProfiles(current, newPings, now)
            _serversState.value = flat
            updated
        }
        refreshSelectedServerPing(newPings.keys)
    }

    private fun updateServerPing(targetServer: Server, pingValue: Int) {
        updateServersPings(mapOf(targetServer.pingMeasurementKey() to pingValue))
        maybePersistPingCache()
    }

    private fun refreshSelectedServerPing(changedKeys: Set<String>) {
        val selected = VpnManager.selectedServer ?: return
        if (selected.pingMeasurementKey() !in changedKeys) return
        val refreshed = _profilesState.value.asSequence()
            .flatMap { it.servers.asSequence() }
            .firstOrNull { it.pingMeasurementKey() == selected.pingMeasurementKey() }
            ?: return
        VpnManager.selectedServer = refreshed
    }

    private fun maybePersistPingCache(force: Boolean = false) {
        val now = System.currentTimeMillis()
        if (!force && now - lastPingCachePersistMs < 1500L) return
        lastPingCachePersistMs = now

        viewModelScope.launch(Dispatchers.IO) {
            preferencesManager.saveProfiles(_profilesState.value)
        }
    }

    fun cancelActivePing() {
        pingRunGuard.cancel()
        pingJob?.cancel()
        pingJob = null
        NimboNodePing.cancelActive()
        synchronized(pendingPingsLock) { pendingPings.clear() }
        _activePingKeys.value = emptySet()
        _pingProgress.value = null
        _isPinging.value = false
        Log.d("MainViewModel", "Active ping cancelled")
    }

    private fun nextPingRunId(): Long {
        return pingRunGuard.begin(currentMeasurementSettings())
    }

    private fun isCurrentPingRun(runId: Long): Boolean =
        pingRunGuard.accepts(runId, currentMeasurementSettings())

    /**
     * Обновляет информацию о текущем IP адресе и стране
     */
    fun refreshIPInfo() {
        viewModelScope.launch(Dispatchers.IO) {
            val ip = com.danila.nimbo.utils.getExternalIpAddress()
            _currentIpAddress.value = ip
            
            val (country, flag) = com.danila.nimbo.utils.getCountryFromIp(ip)
            _ipCountry.value = country
            _ipCountryFlag.value = flag
            
            Log.d("MainViewModel", "IP Info refreshed: $ip ($country $flag)")
        }
    }

    fun pingServersOnColdStart() {
        if (VpnManager.state.value != VpnState.DISCONNECTED) {
            Log.d("MainViewModel", "Skip cold-start ping: VPN state is ${VpnManager.state.value}")
            return
        }
        if (_profilesState.value.isEmpty()) {
            Log.d("MainViewModel", "Skip cold-start ping: no profiles")
            return
        }
        pingAllServers("Пингуем сервера...", com.danila.nimbo.ui.components.NotificationType.PING)
    }

    private val _isBypassOnlyMode = MutableStateFlow(false)
    val isBypassOnlyMode: StateFlow<Boolean> = _isBypassOnlyMode.asStateFlow()

    private val _isAutoBypassControlReachable = MutableStateFlow(false)
    val isAutoBypassControlReachable: StateFlow<Boolean> = _isAutoBypassControlReachable.asStateFlow()

    private val _activeNetworkType = MutableStateFlow(ActiveNetworkType.NONE)
    val activeNetworkType: StateFlow<ActiveNetworkType> = _activeNetworkType.asStateFlow()

    private var reachabilityJob: Job? = null

    private fun startAutoBypassReachabilityMonitoring() {
        reachabilityJob?.cancel()
        reachabilityJob = viewModelScope.launch {
            while (true) {
                val networkType = detectActiveNetworkType(getApplication())
                _activeNetworkType.value = networkType

                var hasInternet = isInternetAvailable(getApplication())

                if (!hasInternet && networkType != ActiveNetworkType.NONE) {
                    delay(1500)
                    hasInternet = isInternetAvailable(getApplication())
                }

                _isBypassOnlyMode.value = false
                _isAutoBypassControlReachable.value = false
                if (!hasInternet) {
                    Log.d("MainViewModel", "No internet detected, auto-bypass monitor is idle")
                } else {
                    // Если первый запуск после обновления был без сети, тихо
                    // повторяем миграцию позже, но не чаще заданного интервала.
                    scheduleSubscriptionParserMigration()
                }

                delay(15_000L)
            }
        }
    }

    private var pingSettingsChanged = false

    private fun currentMeasurementSettings() = PingMeasurementSettings(
        preferencesManager.pingProtocolState.value, preferencesManager.pingUrlState.value,
        preferencesManager.pingTimeoutState.value, preferencesManager.pingThroughProxyState.value
    )

    private fun clearPingSamples() {
        cancelActivePing()
        _profilesState.update { profiles ->
            profiles.map { profile -> profile.copy(servers = profile.servers.map { it.copy(ping = null, pingTimestamp = null) }) }
        }
        _serversState.value = _profilesState.value.flatMap { it.servers }
        VpnManager.selectedServer = VpnManager.selectedServer?.copy(ping = null, pingTimestamp = null)
        VpnManager.connectedServer.value = VpnManager.connectedServer.value?.copy(ping = null, pingTimestamp = null)
        preferencesManager.saveProfiles(_profilesState.value)
    }

    init {
        VpnManager.restoreConnectionMode(application)
        Log.d("MainViewModel", "=== ViewModel created ===")
        Log.d("MainViewModel", "Application: ${application.packageName}")
        loadProfiles()
        val initialPingSettings = currentMeasurementSettings()
        viewModelScope.launch {
            var previous = initialPingSettings
            snapshotFlow { currentMeasurementSettings() }.collect { settings ->
                if (settings != previous) {
                    previous = settings
                    pingSettingsChanged = true
                    clearPingSamples()
                }
            }
        }
        val migrationPending = scheduleSubscriptionParserMigration(force = true)
        refreshIPInfo()

        // Результаты сквозной проверки узлов приходят из VPN-сервиса и
        // замещают TCP-цифру: она у подменных адресов («обходы» на google.com)
        // красивая, но к работоспособности узла отношения не имеет.
        com.danila.nimbo.vpn.VerifiedLatencyStore.init(application)
        viewModelScope.launch {
            com.danila.nimbo.vpn.VerifiedLatencyStore.entries.collect { verified ->
                if (verified.isEmpty()) return@collect
                applyVerifiedLatencies(verified)
            }
        }

        viewModelScope.launch {
            SubscriptionUpdateEvents.updates.collect {
                Log.d("MainViewModel", "Applying profiles refreshed by background worker")
                loadProfiles()
                scheduleSubscriptionParserMigration(force = true)
            }
        }

        // Отложенная во время работы VPN миграция стартует после отключения.
        viewModelScope.launch {
            snapshotFlow { VpnManager.state.value }.collectLatest { state ->
                if (requiresActivePingRoute()) clearPingSamples()
                if (state == VpnState.DISCONNECTED) {
                    scheduleSubscriptionParserMigration(force = true)
                }
            }
        }
        
        // Слушаем сигнал об отмене всех системных задач (из VPN сервиса)
        viewModelScope.launch {
            VpnManager.cancelSystemJobsSignal.collect {
                cancelAllSystemJobs()
            }
        }
        
        // Оптимизация обновлений и пингов
        val currentTime = System.currentTimeMillis()
        if (!migrationPending) {
            checkAndAutoUpdateSubscriptions()
        }
        
        Log.d("MainViewModel", "Launch ping is controlled by MainActivity cold-start flow")
        
        preferencesManager.lastAppStartTime = currentTime
        
        // Запуск мониторинга доступности для автообхода
        startAutoBypassReachabilityMonitoring()
    }

    override fun onCleared() {
        super.onCleared()
        Log.d("MainViewModel", "=== ViewModel cleared ===")
        Log.d("MainViewModel", "Saving ${_profilesState.value.size} profiles...")
        // Сохраняем профили при очистке ViewModel
        preferencesManager.saveProfiles(_profilesState.value)
        reachabilityJob?.cancel()
        Log.d("MainViewModel", "=== ViewModel cleared (done) ===")
    }

    private fun loadProfiles() {
        val loadedProfiles = preferencesManager.loadProfiles()
        loadedProfiles
            .firstNotNullOfOrNull { it.themeSpec?.takeIf { spec -> spec.isNotBlank() } }
            ?.let { preferencesManager.subscriptionThemeSpec = it }

        _profilesState.value = loadedProfiles

        _serversState.value = loadedProfiles.flatMap { it.servers }
        val totalServers = loadedProfiles.sumOf { it.servers.size }
        Logger.d("MainViewModel", "Загружено ${loadedProfiles.size} профилей с $totalServers серверами")
        Log.d("MainViewModel", "Loaded ${loadedProfiles.size} profiles with $totalServers servers")

        // Восстанавливаем только явно поврежденные/неполные профили, чтобы не требовалось ручное обновление подписки.
        loadedProfiles.filterNot(MihomoProfiles::isMihomo).forEach { profile ->
            val hasRemotePlaceholder = profile.servers.any { it.uuid == "remote" || it.host == "API" }
            val hasCachedTemplateConfig = profile.templates.any {
                isXrayJsonTemplateType(it.templateType) && !it.config.isNullOrBlank()
            }
            val needsReload =
                (profile.isLoading && profile.servers.isEmpty()) ||
                profile.servers.isEmpty() ||
                (hasRemotePlaceholder && profile.rawConfig.isNullOrBlank() && !hasCachedTemplateConfig)

            if (needsReload) {
                Logger.d("MainViewModel", "Подписка ${profile.url} требует обновления при запуске")
                loadSubscription(profile.url)
            }
        }
    }

    /**
     * Пересобирает сохранённые подписки текущим парсером без повторного добавления.
     * Пользовательские поля остаются в existingProfile.copy(), а порядок не
     * меняется, потому что профиль заменяется строго на прежнем индексе.
     */
    private fun scheduleSubscriptionParserMigration(force: Boolean = false): Boolean {
        val pendingUrls = SubscriptionParserMigration.pendingUrls(
            _profilesState.value.filterNot { MihomoProfiles.isMihomo(it) || LocalServerImport.isLocal(it.url) }.map { it.url to it.parserRevision }
        )
        if (pendingUrls.isEmpty()) return false
        if (isVpnActiveForSubscriptionRefresh()) {
            Log.d("MainViewModel", "Defer subscription parser migration while VPN is active")
            return true
        }
        if (subscriptionMigrationJob?.isActive == true) return true

        val now = System.currentTimeMillis()
        if (!force && now - lastSubscriptionMigrationAttemptMs < SUBSCRIPTION_MIGRATION_RETRY_MS) {
            return true
        }
        lastSubscriptionMigrationAttemptMs = now

        subscriptionMigrationJob = viewModelScope.launch {
            var migrated = 0
            for (url in pendingUrls) {
                if (isVpnActiveForSubscriptionRefresh()) break

                // Восстановительная загрузка могла стартовать в loadProfiles().
                // Сначала ждём её и заново проверяем, осталась ли миграция нужна.
                subscriptionJobs[url]?.join()
                val current = _profilesState.value.firstOrNull { it.url == url } ?: continue
                if (!SubscriptionParserMigration.needsMigration(current.parserRevision)) continue

                loadSubscription(
                    url = url,
                    isRefresh = true,
                    showRefreshResultNotification = false,
                    allowPostRefreshPing = false,
                    forceNetwork = true
                ).join()

                val updated = _profilesState.value.firstOrNull { it.url == url }
                if (updated != null && !SubscriptionParserMigration.needsMigration(updated.parserRevision)) {
                    migrated++
                }
            }
            Log.d(
                "MainViewModel",
                "Subscription parser migration finished: $migrated/${pendingUrls.size}"
            )
        }
        return true
    }

    fun reorderProfiles(urls: List<String>) {
        val order = urls.mapIndexed { index, url ->
            com.danila.nimbo.sync.CrossSyncProtocol.canonicalSubscriptionUrl(url) to index
        }.toMap()
        val current = _profilesState.value
        val sorted = current.sortedWith(
            compareBy { profile ->
                order[com.danila.nimbo.sync.CrossSyncProtocol.canonicalSubscriptionUrl(profile.url)]
                    ?: Int.MAX_VALUE
            }
        )
        if (sorted != current) {
            _profilesState.value = sorted
            preferencesManager.saveProfiles(sorted)
        }
    }

    fun moveProfile(index: Int, delta: Int) {
        val current = _profilesState.value.toMutableList()
        val target = index + delta
        if (index < 0 || index >= current.size || target < 0 || target >= current.size) return
        val moved = current.removeAt(index)
        current.add(target, moved)
        _profilesState.value = current
        preferencesManager.saveProfiles(current)
    }

    fun moveProfileByUrl(url: String, delta: Int) {
        val index = _profilesState.value.indexOfFirst { it.url == url }
        if (index < 0) return
        moveProfile(index, delta)
    }

    private fun checkAndAutoUpdateSubscriptions() {
        if (!preferencesManager.subscriptionAutoUpdate || !preferencesManager.updateSubOnStartup) return
        if (isVpnActiveForSubscriptionRefresh()) {
            Log.d("MainViewModel", "Skip startup subscription refresh while VPN is active")
            return
        }

        val profiles = _profilesState.value
        val currentTime = System.currentTimeMillis()

        val mihomoSources = profiles.asSequence()
            .filter(MihomoProfiles::isMihomo)
            .mapNotNull { it.mihomoSourceUrl?.trim()?.takeIf(String::isNotBlank) }
            .distinct()
            .toList()
        mihomoSources.forEach { sourceUrl ->
            val lastUpdate = preferencesManager.getLastSubscriptionUpdateTime(sourceUrl)
            if (SubscriptionRefreshSchedulePolicy.isDue(
                    nowMs = currentTime,
                    lastSuccessMs = lastUpdate,
                    configuredSeconds = preferencesManager.subscriptionUpdateInterval
                )
            ) {
                Log.d("MainViewModel", "Silently refreshing due Mihomo source on launch")
                refreshMihomoSource(sourceUrl, notifyUser = false)
            }
        }
        profiles.filterNot(MihomoProfiles::isMihomo).forEach { profile ->
            val lastUpdate = preferencesManager.getLastSubscriptionUpdateTime(profile.url)
            if (SubscriptionRefreshSchedulePolicy.isDue(
                    nowMs = currentTime,
                    lastSuccessMs = lastUpdate,
                    configuredSeconds = preferencesManager.subscriptionUpdateInterval
                )
            ) {
                Log.d("MainViewModel", "Silently refreshing due subscription on launch")
                refreshSubscription(profile.url, notifyUser = false)
            }
        }
    }

    /** Refresh the exact remote Mihomo source; never request a synthetic mihomo:// profile URL. */
    private fun refreshMihomoSource(sourceUrl: String, notifyUser: Boolean): Job? {
        if (isVpnActiveForSubscriptionRefresh()) return null
        subscriptionJobs[sourceUrl]?.let { existing ->
            if (existing.isActive) {
                if (notifyUser) showTopNotification(
                    userText("Подписка уже обновляется…", "Subscription is already refreshing…"),
                    com.danila.nimbo.ui.components.NotificationType.UPDATE
                )
                return existing
            }
            subscriptionJobs.remove(sourceUrl, existing)
        }
        val original = _profilesState.value.filter {
            MihomoProfiles.isMihomo(it) && it.mihomoSourceUrl?.trim() == sourceUrl
        }
        if (original.isEmpty()) return null
        val expectedHashes = original.associate {
            (it.mihomoDocumentId ?: "default") to com.danila.nimbo.mihomo.MihomoProtocol.sourceHash(
                it.rawConfig ?: return null
            )
        }
        if (notifyUser) showTopNotification(
            userText("Обновление подписки Mihomo…", "Refreshing Mihomo subscription…"),
            com.danila.nimbo.ui.components.NotificationType.UPDATE
        )
        _isRefreshingSubscriptions.value = true
        _profilesState.value = _profilesState.value.map { profile ->
            if (MihomoProfiles.isMihomo(profile) && profile.mihomoSourceUrl?.trim() == sourceUrl)
                profile.copy(isLoading = true, error = null)
            else profile
        }
        val job = viewModelScope.launch {
            try {
                val documents = withContext(Dispatchers.IO) {
                    val response = com.danila.nimbo.mihomo.MihomoSubscriptionFetcher.fetch(sourceUrl)
                    SubscriptionManager.detectNativeMihomoDocuments(response)
                        .ifEmpty { throw com.danila.nimbo.mihomo.MihomoException("INVALID_YAML") }
                }
                withContext(Dispatchers.IO) {
                    documents.forEach { document ->
                        com.danila.nimbo.mihomo.MihomoBridge.inspect(document.source)
                        com.danila.nimbo.mihomo.MihomoBridge.preflight(document.source)
                    }
                }
                if (isVpnActiveForSubscriptionRefresh()) return@launch
                val current = _profilesState.value.filter {
                    MihomoProfiles.isMihomo(it) && it.mihomoSourceUrl?.trim() == sourceUrl
                }
                val currentHashes = current.associate {
                    (it.mihomoDocumentId ?: "default") to com.danila.nimbo.mihomo.MihomoProtocol.sourceHash(
                        it.rawConfig.orEmpty()
                    )
                }
                if (currentHashes != expectedHashes) return@launch
                val fallback = original.first()
                val committed = withContext(Dispatchers.IO) {
                    MihomoProfiles.importDocuments(
                        getApplication(), sourceUrl, documents, expectedSourceHashes = expectedHashes
                    ) { base, previous ->
                        val metadata = previous ?: fallback
                        base.copy(
                            uploadTotal = metadata.uploadTotal,
                            downloadTotal = metadata.downloadTotal,
                            totalTraffic = metadata.totalTraffic,
                            expireTime = metadata.expireTime,
                            deviceCount = metadata.deviceCount,
                            deviceLimit = metadata.deviceLimit,
                            onlineDevices = metadata.onlineDevices,
                            announce = metadata.announce,
                            username = metadata.username,
                            daysUntilExpiry = metadata.daysUntilExpiry,
                            websiteUrl = metadata.websiteUrl,
                            supportUrl = metadata.supportUrl,
                            autoUpdateInterval = metadata.autoUpdateInterval,
                            brandLogo = metadata.brandLogo,
                            brandLogoCache = metadata.brandLogoCache,
                            themeSpec = metadata.themeSpec,
                            error = null,
                            isLoading = false
                        )
                    }
                }
                val latest = preferencesManager.loadProfiles()
                val replaced = latest.filter {
                    (MihomoProfiles.isMihomo(it) && it.mihomoSourceUrl?.trim() == sourceUrl) ||
                        (!MihomoProfiles.isMihomo(it) && it.url == sourceUrl)
                }
                val firstPosition = replaced.minOfOrNull(latest::indexOf) ?: latest.size
                val next = latest.filterNot(replaced::contains).toMutableList()
                next.addAll(firstPosition.coerceAtMost(next.size), committed)
                _profilesState.value = next
                _serversState.value = next.flatMap { it.servers }
                fallback.autoUpdateInterval?.let { preferencesManager.setSubscriptionUpdateInterval(sourceUrl, it) }
                preferencesManager.setLastSubscriptionUpdateTime(sourceUrl, System.currentTimeMillis())
                if (notifyUser) showTopNotification(
                    userText("Подписка обновлена · ${committed.size} профилей", "Subscription updated · ${committed.size} profiles"),
                    com.danila.nimbo.ui.components.NotificationType.SUCCESS
                )
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (e: Exception) {
                val code = (e as? com.danila.nimbo.mihomo.MihomoException)?.code
                    ?.takeIf { it.matches(Regex("[A-Z][A-Z0-9_]{0,79}")) }
                    ?: "MIHOMO_REFRESH_FAILED"
                if (code in setOf("STALE_PROFILE", "PROFILE_ACTIVE")) {
                    val latest = preferencesManager.loadProfiles()
                    _profilesState.value = latest
                    _serversState.value = latest.flatMap { it.servers }
                    return@launch
                }
                Log.w("MainViewModel", "Mihomo subscription refresh failed ($code)")
                preferencesManager.updateProfiles { stored ->
                    stored.map { profile ->
                        if (MihomoProfiles.isMihomo(profile) && profile.mihomoSourceUrl?.trim() == sourceUrl)
                            profile.copy(error = code, isLoading = false)
                        else profile
                    }
                }
                val saved = preferencesManager.loadProfiles()
                _profilesState.value = saved
                _serversState.value = saved.flatMap { it.servers }
                if (notifyUser) showTopNotification(
                    if (code == "UNSUPPORTED_ANDROID_CONFIG")
                        userText("Шаблон подписки не поддерживается этим ядром", "This core does not support the subscription template")
                    else userText("Не удалось обновить подписку Mihomo. Попробуйте позже", "Could not refresh Mihomo subscription. Try again later"),
                    com.danila.nimbo.ui.components.NotificationType.ERROR
                )
            } finally {
                // Cancellation or a newly active tunnel must not leave a permanent spinner.
                _profilesState.value = _profilesState.value.map { profile ->
                    if (MihomoProfiles.isMihomo(profile) && profile.mihomoSourceUrl?.trim() == sourceUrl && profile.isLoading)
                        profile.copy(isLoading = false)
                    else profile
                }
                val stillLoading = _profilesState.value.any { it.isLoading }
                _isRefreshingSubscriptions.value = stillLoading
                coroutineContext[Job]?.let { currentJob -> subscriptionJobs.remove(sourceUrl, currentJob) }
            }
        }
        subscriptionJobs[sourceUrl] = job
        return job
    }

    fun activeSubscriptionThemeSpec(): String? =
        _profilesState.value.firstNotNullOfOrNull { profile ->
            profile.themeSpec?.takeIf { it.isNotBlank() }
        }

    private fun addLocalServers(input: String) {
        viewModelScope.launch {
            val profile = withContext(Dispatchers.Default) {
                try {
                    LocalServerImport.parse(input, userText("Локальные серверы", "Local servers"))
                } catch (cancelled: kotlinx.coroutines.CancellationException) {
                    throw cancelled
                } catch (_: Exception) {
                    // Parsers may include the supplied credentials in exception messages.
                    null
                }
            }
            if (profile == null) {
                showTopNotification(userText("Проверьте ссылку или список серверов", "Check the server link or list"),
                    com.danila.nimbo.ui.components.NotificationType.ERROR)
                return@launch
            }
            val existing = _profilesState.value
            if (existing.any { old ->
                LocalServerImport.isLocal(old.url) && old.servers.size == profile.servers.size &&
                    old.servers.zip(profile.servers).all { (a, b) ->
                        a.copy(profileUrl = b.profileUrl, ping = b.ping) == b
                    }
            }) {
                showTopNotification(userText("Этот список уже добавлен", "Already imported"))
                return@launch
            }
            val updated = existing + profile
            _profilesState.value = updated
            _serversState.value = updated.flatMap { it.servers }
            preferencesManager.saveProfiles(updated)
            if (preferencesManager.getPinnedProfileUrls().size < 3) preferencesManager.pinProfile(profile.url)
            showTopNotification(userText("Добавлено серверов: ${profile.servers.size}", "Servers added: ${profile.servers.size}"),
                com.danila.nimbo.ui.components.NotificationType.SUCCESS)
        }
    }

    fun addSubscription(rawInput: String) {
        Log.d("MainViewModel", "=== addSubscription ===")
        // A TrustTunnel v2 deep link may carry the endpoint's own HTTPS
        // subscription; that URL becomes the refreshable profile source.
        val input = try {
            com.danila.nimbo.network.ImportLink.unwrap(rawInput).trim()
        } catch (e: com.danila.nimbo.network.ImportLink.Invalid) {
            showTopNotification(if (e.encrypted) userText(
                "Ссылка зашифрована. Запросите у провайдера обычную HTTPS-ссылку на подписку.",
                "Encrypted link. Ask your provider for a standard HTTPS subscription URL."
            ) else userText("Некорректная ссылка импорта", "Invalid import link"),
                com.danila.nimbo.ui.components.NotificationType.ERROR)
            return
        }
        val rawUrl = com.danila.nimbo.shared.subscription.TrustTunnelLink.subscriptionUrl(input) ?: input
        if (!rawUrl.startsWith("https://", true) && !rawUrl.startsWith("http://", true)) {
            addLocalServers(rawUrl)
            return
        }
        Log.d("MainViewModel", "Loading subscription")
        Log.d("MainViewModel", "Current profiles count: ${_profilesState.value.size}")

        // Ссылка может нести домены-зеркала: ?mirrors=sub2.example.com,sub3.example.net
        // Их запоминаем отдельно, а из URL подписки вырезаем.
        val link = com.danila.nimbo.network.SubscriptionMirrors.extractFromUrl(rawUrl)
        val url = link.url
        if (link.mirrors.isNotEmpty()) {
            SubscriptionManager.seedMirrors(url, link.mirrors)
        }

        if (_profilesState.value.any { it.url.equals(url, ignoreCase = true) }) {
            // Повторный импорт той же ссылки с новыми зеркалами — не ошибка,
            // а штатный способ выдать пользователю запасной домен.
            if (link.mirrors.isNotEmpty()) {
                showTopNotification(
                    userText(
                        "Запасные домены подписки обновлены",
                        "Subscription backup domains updated"
                    ),
                    com.danila.nimbo.ui.components.NotificationType.SUCCESS
                )
            } else {
                showTopNotification(
                    userText("Такая подписка уже существует", "This subscription already exists"),
                    com.danila.nimbo.ui.components.NotificationType.ERROR
                )
            }
            return
        }
        
        val newProfile = SubscriptionProfile(
            url = url,
            name = "Загрузка...",
            servers = emptyList(),
            isLoading = true
        )

        _profilesState.value = _profilesState.value + newProfile
        Log.d("MainViewModel", "Added profile to state, new count: ${_profilesState.value.size}")

        // «Показывать на главной» включено по умолчанию: закрепляем новую подписку,
        // пока есть свободные слоты (максимум 3 закреплённых профиля).
        if (preferencesManager.getPinnedProfileUrls().size < 3) {
            preferencesManager.pinProfile(url)
        }

        // Сохраняем сразу после добавления
        preferencesManager.saveProfiles(_profilesState.value)
        Log.d("MainViewModel", "Saved profiles after adding")
        Log.d("MainViewModel", "=== addSubscription (done) ===")

        loadSubscription(url, showAddResultNotification = true)
    }

    fun removeSubscription(url: String) {
        if (_profilesState.value.any { it.url == url && MihomoProfiles.isMihomo(it) }) {
            runCatching { MihomoProfiles.remove(getApplication(), url) }
                .onSuccess { loadProfiles() }
                .onFailure { showTopNotification(userText("Сначала отключите активный профиль Mihomo", "Disconnect the active Mihomo profile first")) }
            return
        }
        // Создаём новый список без удаляемого профиля
        val updatedProfiles = _profilesState.value.filter { it.url != url }
        
        // Обновляем состояние явно через MutableStateFlow
        _profilesState.value = updatedProfiles
        _serversState.value = updatedProfiles.flatMap { it.servers }
        
        // Сохраняем обновлённый список
        preferencesManager.saveProfiles(_profilesState.value)

        Log.d("MainViewModel", "Removed subscription, remaining: ${_profilesState.value.size}")
    }

    fun refreshSubscription(url: String, notifyUser: Boolean = true) {
        if (LocalServerImport.isLocal(url)) {
            if (notifyUser) showTopNotification(userText("У локального списка нет ссылки для обновления", "Local lists have no refresh URL"))
            return
        }
        if (_profilesState.value.any { it.url == url && MihomoProfiles.isMihomo(it) }) {
            val sourceUrl = _profilesState.value.first { it.url == url && MihomoProfiles.isMihomo(it) }
                .mihomoSourceUrl?.trim()?.takeIf(String::isNotBlank)
            if (sourceUrl == null) {
                if (notifyUser) showTopNotification(userText(
                    "Это локальный YAML без ссылки для обновления",
                    "This is a local YAML file with no refresh URL"
                ))
                return
            }
            refreshMihomoSource(sourceUrl, notifyUser)
            return
        }
        if (isVpnActiveForSubscriptionRefresh()) {
            Log.d("MainViewModel", "Skip subscription refresh while VPN is active")
            return
        }
        if (subscriptionJobs[url]?.isActive == true) {
            if (notifyUser) {
                showTopNotification(userText("Подписка уже обновляется...", "Subscription is already refreshing..."), com.danila.nimbo.ui.components.NotificationType.UPDATE)
            }
            return
        }

        if (notifyUser) {
            showTopNotification(userText("Обновление подписки...", "Refreshing subscription..."), com.danila.nimbo.ui.components.NotificationType.UPDATE)
        }
        _isRefreshingSubscriptions.value = true
        val index = _profilesState.value.indexOfFirst { it.url == url }
        if (index != -1) {
            val profile = _profilesState.value[index]
            _profilesState.value = _profilesState.value.toMutableList().apply {
                set(index, profile.copy(isLoading = true, error = null))
            }
        }
        loadSubscription(
            url = url,
            isRefresh = true,
            showRefreshResultNotification = notifyUser,
            allowPostRefreshPing = notifyUser,
            forceNetwork = true
        )
    }

    fun refreshAllSubscriptions() {
        if (isVpnActiveForSubscriptionRefresh()) {
            Log.d("MainViewModel", "Skip all-subscriptions refresh while VPN is active")
            return
        }
        val snapshot = _profilesState.value
        val standardUrls = snapshot.filterNot { MihomoProfiles.isMihomo(it) || LocalServerImport.isLocal(it.url) }
            .map { it.url }.distinct()
        val mihomoUrls = snapshot.asSequence()
            .filter(MihomoProfiles::isMihomo)
            .mapNotNull { it.mihomoSourceUrl?.trim()?.takeIf(String::isNotBlank) }
            .distinct()
            .toList()
        val urls = (standardUrls + mihomoUrls).distinct()
        if (urls.isEmpty()) return
        
        showTopNotification(userText("Обновление всех подписок...", "Refreshing all subscriptions..."), com.danila.nimbo.ui.components.NotificationType.UPDATE)
        _isRefreshingSubscriptions.value = true
        val jobs = standardUrls.map { url ->
            val index = _profilesState.value.indexOfFirst { it.url == url }
            if (index != -1) {
                val profile = _profilesState.value[index]
                _profilesState.value = _profilesState.value.toMutableList().apply {
                    set(index, profile.copy(isLoading = true, error = null))
                }
            }
            loadSubscription(url, isRefresh = false, forceNetwork = true)
        }.toMutableList()
        mihomoUrls.forEach { url -> refreshMihomoSource(url, notifyUser = false)?.let(jobs::add) }
        
        viewModelScope.launch {
            jobs.joinAll()
            if (isVpnActiveForSubscriptionRefresh()) {
                Log.d("MainViewModel", "Discard all-subscriptions summary because VPN became active")
                return@launch
            }

            val refreshedProfiles = _profilesState.value
            val results = urls.map { url ->
                val related = if (url in mihomoUrls) refreshedProfiles.filter {
                    MihomoProfiles.isMihomo(it) && it.mihomoSourceUrl?.trim() == url
                } else refreshedProfiles.filter { !MihomoProfiles.isMihomo(it) && it.url == url }
                related.isNotEmpty() && related.all { it.error.isNullOrBlank() }
            }
            val failedCount = results.count { !it }
            val successfulCount = results.count { it }
            when {
                failedCount == 0 -> showTopNotification(
                    userText(
                        "Обновлено подписок: $successfulCount",
                        "Subscriptions updated: $successfulCount"
                    ),
                    com.danila.nimbo.ui.components.NotificationType.SUCCESS
                )
                successfulCount > 0 -> showTopNotification(
                    userText(
                        "Обновлено: $successfulCount · ошибок: $failedCount",
                        "Updated: $successfulCount · failed: $failedCount"
                    ),
                    com.danila.nimbo.ui.components.NotificationType.ERROR
                )
                else -> showTopNotification(
                    userText("Не удалось обновить подписки", "Could not refresh subscriptions"),
                    com.danila.nimbo.ui.components.NotificationType.ERROR
                )
            }

            if (standardUrls.any { url ->
                    refreshedProfiles.firstOrNull { it.url == url }?.let { it.error.isNullOrBlank() } == true
                } &&
                VpnManager.state.value == VpnState.DISCONNECTED && preferencesManager.pingOnUpdate) {
                pingAllServers(silent = true)
            } else if (preferencesManager.pingOnUpdate) {
                Log.d("MainViewModel", "Skip auto ping after refresh: VPN is not disconnected or refresh failed")
            }
        }
    }

    private fun isVpnActiveForSubscriptionRefresh(): Boolean =
        preferencesManager.vpnConnectionDesired || VpnManager.state.value != VpnState.DISCONNECTED

    private fun loadSubscription(
        url: String,
        isRefresh: Boolean = false,
        showAddResultNotification: Boolean = false,
        showRefreshResultNotification: Boolean = isRefresh,
        allowPostRefreshPing: Boolean = isRefresh,
        forceNetwork: Boolean = false
    ): Job {
        if (LocalServerImport.isLocal(url)) return Job().apply { complete() }
        subscriptionJobs[url]?.let { existing ->
            if (existing.isActive) return existing
            subscriptionJobs.remove(url, existing)
        }
        
        val job = viewModelScope.launch {
            try {
                val index = _profilesState.value.indexOfFirst { it.url == url }
                val oldProfile = if (index != -1) _profilesState.value[index] else null
                if (oldProfile?.let(MihomoProfiles::isMihomo) == true || url.startsWith("mihomo://")) return@launch

                val result = withContext(Dispatchers.IO) {
                    SubscriptionManager.load(url, forceRefresh = forceNetwork || isRefresh)
                }
                if (result.nativeMihomoDocuments.isNotEmpty()) {
                    val imported = withContext(Dispatchers.IO) {
                        val preparedLogoCache = SubscriptionLogoCache.prepareCachedLogo(
                            result.brandLogo ?: oldProfile?.brandLogo,
                            oldProfile?.brandLogo,
                            oldProfile?.brandLogoCache
                        )
                        MihomoProfiles.importDocuments(
                            getApplication(), url, result.nativeMihomoDocuments
                        ) { base, previous ->
                            val metadataSource = previous ?: oldProfile
                            val logo = result.brandLogo ?: metadataSource?.brandLogo
                            base.copy(
                                uploadTotal = result.uploadTotal,
                                downloadTotal = result.downloadTotal,
                                totalTraffic = result.totalTraffic,
                                expireTime = result.expireTime,
                                deviceCount = result.deviceCount,
                                deviceLimit = result.deviceLimit,
                                onlineDevices = result.onlineDevices,
                                username = result.username,
                                announce = result.announce,
                                websiteUrl = result.websiteUrl,
                                supportUrl = result.supportUrl,
                                brandLogo = logo,
                                brandLogoCache = if (logo == metadataSource?.brandLogo)
                                    metadataSource?.brandLogoCache ?: preparedLogoCache else preparedLogoCache,
                                themeSpec = result.themeSpec ?: metadataSource?.themeSpec,
                                autoUpdateInterval = result.autoUpdateInterval ?: metadataSource?.autoUpdateInterval,
                                error = null,
                                isLoading = false
                            )
                        }
                    }
                    val current = _profilesState.value
                    val replaced = current.filter { profile ->
                        (MihomoProfiles.isMihomo(profile) && profile.mihomoSourceUrl == url) ||
                            (!MihomoProfiles.isMihomo(profile) && profile.url == url)
                    }
                    val firstPosition = replaced.minOfOrNull(current::indexOf) ?: current.size
                    val nextProfiles = current.filterNot(replaced::contains).toMutableList()
                    nextProfiles.addAll(firstPosition.coerceAtMost(nextProfiles.size), imported)
                    _profilesState.value = nextProfiles
                    _serversState.value = nextProfiles.flatMap { it.servers }
                    result.autoUpdateInterval?.let { preferencesManager.setSubscriptionUpdateInterval(url, it) }
                    preferencesManager.setLastSubscriptionUpdateTime(url, System.currentTimeMillis())
                    return@launch
                }
                val remoteTemplates = result.clientConfigTemplates

                val hostDescriptionsByKey = emptyMap<String, String>()
                val hostDescriptionsByHostPort = hostDescriptionsByKey.entries
                    .mapNotNull { entry ->
                        val parts = entry.key.split("|")
                        if (parts.size == 3 && !entry.key.startsWith("template", ignoreCase = true)) {
                            val host = parts[1]
                            val port = parts[2].toIntOrNull() ?: return@mapNotNull null
                            hostPortKey(host, port) to entry.value
                        } else {
                            null
                        }
                    }
                    .groupBy({ it.first }, { it.second })
                    .mapNotNull { (key, descriptions) ->
                        // Несколько host'ов Remnawave могут иметь один и тот же host:port
                        // (например plain VLESS и XHTTP на 443). В таком случае host:port
                        // не является безопасным ключом и не должен перетирать описание.
                        val uniqueDescriptions = descriptions.distinct()
                        if (uniqueDescriptions.size == 1) key to uniqueDescriptions.first() else null
                    }
                    .toMap()
                val hostDescriptionsByUuid = hostDescriptionsByKey.entries
                    .mapNotNull { entry ->
                        val parts = entry.key.split("|")
                        if (parts.size == 2 && parts[0].equals("uuid", ignoreCase = true)) {
                            val uuid = parts[1].trim().lowercase()
                            if (uuid.isNotBlank()) uuid to entry.value else null
                        } else {
                            null
                        }
                    }
                    .toMap()
                val hostDescriptionsByName = hostDescriptionsByKey.entries
                    .mapNotNull { entry ->
                        if (entry.key.startsWith("name|", ignoreCase = true)) {
                            val nameKey = entry.key.substringAfter("|").trim()
                            if (nameKey.isNotBlank()) nameKey to entry.value else null
                        } else {
                            null
                        }
                    }
                    .toMap()
                val oldDescriptionByPingKey = oldProfile?.servers
                    ?.associate { it.pingKey() to it.serverDescription }
                    ?: emptyMap()
                val oldDescriptionByHostPort = oldProfile?.servers
                    ?.mapNotNull { server ->
                        val desc = server.serverDescription
                            ?.trim()
                            ?.takeIf { it.isNotBlank() && !it.equals("null", ignoreCase = true) }
                        if (desc != null) {
                            hostPortKey(server.host, server.port) to desc
                        } else {
                            null
                        }
                    }
                    ?.groupBy({ it.first }, { it.second })
                    ?.mapNotNull { (key, descriptions) ->
                        val uniqueDescriptions = descriptions.distinctBy { it.lowercase() }
                        if (uniqueDescriptions.size == 1) key to uniqueDescriptions.first() else null
                    }
                    ?.toMap()
                    ?: emptyMap()

                // Сохраняем URL подписки для XrayManager
                try {
                    getApplication<Application>().getSharedPreferences("nebulaguard_prefs", android.content.Context.MODE_PRIVATE)
                        .edit()
                        .putString("last_subscription_url", url)
                        .apply()
                    Log.d("MainViewModel", "Saved last subscription reference")
                } catch (e: Exception) {
                    Log.w("MainViewModel", "Failed to save subscription URL", e)
                }

                // Сохраняем время обновления и интервал
                preferencesManager.setLastSubscriptionUpdateTime(url, System.currentTimeMillis())
                preferencesManager.setSubscriptionUpdateInterval(url, result.autoUpdateInterval)

                val fallbackTemplates = oldProfile?.templates.orEmpty()
                    .filterNot { it.uuid.startsWith(com.danila.nimbo.network.ProviderXrayConfigs.TEMPLATE_PREFIX) }
                    .map {
                    RemnawaveSubscriptionTemplate(
                        uuid = it.uuid,
                        name = it.name,
                        templateType = it.templateType,
                        viewPosition = it.viewPosition,
                        isDefault = it.isDefault,
                        config = it.config,
                        fetchedAtMs = it.fetchedAtMs
                    )
                }
                val knownTemplates = if (remoteTemplates.isNotEmpty()) remoteTemplates else fallbackTemplates
                val hasPanelXrayTemplates = knownTemplates.any {
                    isXrayJsonTemplateType(it.templateType)
                }
                val defaultPanelXrayTemplate = knownTemplates
                    .filterNot { it.uuid.startsWith(com.danila.nimbo.network.ProviderXrayConfigs.TEMPLATE_PREFIX) }
                    .filter { isXrayJsonTemplateType(it.templateType) }
                    .sortedBy { it.viewPosition }
                    .firstOrNull { it.isDefault || it.name.equals("Default", ignoreCase = true) }
                    ?: knownTemplates
                        .filterNot { it.uuid.startsWith(com.danila.nimbo.network.ProviderXrayConfigs.TEMPLATE_PREFIX) }
                        .filter { isXrayJsonTemplateType(it.templateType) }
                        .sortedBy { it.viewPosition }
                        .firstOrNull()
                val templateNameByUuid = knownTemplates
                    .filter { it.uuid.isNotBlank() && it.name.isNotBlank() }
                    .associateBy({ it.uuid.trim().lowercase() }, { it.name.trim() })
                val hostTemplateUuidByHostUuid = hostDescriptionsByKey.entries
                    .mapNotNull { entry ->
                        if (entry.key.startsWith("templateuuid|", ignoreCase = true)) {
                            val hostUuid = entry.key.substringAfter("|").trim().lowercase()
                            val uuid = resolveTemplateUuidValue(entry.value, defaultPanelXrayTemplate)
                            if (hostUuid.isNotBlank() && !uuid.isNullOrBlank()) hostUuid to uuid else null
                        } else {
                            null
                        }
                    }
                    .toMap()
                val hostTemplateNameByHostUuid = hostDescriptionsByKey.entries
                    .mapNotNull { entry ->
                        if (entry.key.startsWith("templatename|", ignoreCase = true)) {
                            val hostUuid = entry.key.substringAfter("|").trim().lowercase()
                            if (hostUuid.isNotBlank() && entry.value.isNotBlank()) hostUuid to entry.value else null
                        } else {
                            null
                        }
                    }
                    .toMap()
                val hostTemplateUuidByName = uniqueTemplateMapByLookupKey(
                    hostDescriptionsByKey.entries,
                    "templateuuidname|",
                    defaultPanelXrayTemplate
                )
                val hostTemplateUuidByHostPort = uniqueTemplateMapByLookupKey(
                    hostDescriptionsByKey.entries,
                    "templateuuidhostport|",
                    defaultPanelXrayTemplate
                )
                val hostOrderByHostUuid = hostDescriptionsByKey.entries
                    .mapNotNull { entry ->
                        if (entry.key.startsWith("viewposition|", ignoreCase = true)) {
                            val uuid = entry.key.substringAfter("|").trim().lowercase()
                            val position = entry.value.trim().toIntOrNull()
                            if (uuid.isNotBlank() && position != null) uuid to position else null
                        } else {
                            null
                        }
                    }
                    .toMap()
                val hostOrderByName = uniqueIntMapByLookupKey(
                    hostDescriptionsByKey.entries,
                    "viewpositionname|"
                )
                val hostOrderByHostPort = uniqueIntMapByLookupKey(
                    hostDescriptionsByKey.entries,
                    "viewpositionhostport|"
                )

                val hasDirectSubscriptionServers = result.servers.any { it.isNotBlank() }

                // Парсим ссылки и/или используем готовые серверные XRAY_JSON шаблоны (включая автобалансеры).
                // Мы хотим показывать шаблоны ВСЕГДА, когда они есть в панели, даже если есть и direct servers,
                // чтобы пользователь мог выбрать нужный шаблон (например, автобалансер или обход).
                val parsedFromResponse = mutableListOf<Server>()


                // 1. Сначала парсим direct servers, если они присутствуют
                if (hasDirectSubscriptionServers) {
                    data class ParsedDirectServer(
                        val server: Server,
                        val sourceIndex: Int,
                        val viewPosition: Int?
                    )

                    val parsedDirectItems = result.servers
                        .asSequence()
                        .map { it.trim() }
                        .filter { it.isNotBlank() }
                        .distinct()
                        .withIndex()
                        .mapNotNull { indexedLine ->
                            val line = indexedLine.value
                            try {
                                val parsed = LinkParser.parse(line)
                                    .copy(profileUrl = url, isFallback = false)
                                val hostUuidFromLink = runCatching {
                                    android.net.Uri.parse(line).getQueryParameter("hostUuid")
                                }.getOrNull()?.trim()?.lowercase()
                                // Panel metadata is only a fallback; if the subscription
                                // line carries a custom description, keep it as source of truth.
                                val hostDescription = (hostUuidFromLink?.let { hostDescriptionsByUuid[it] })
                                    ?: hostDescriptionsByName[hostNameKey(parsed.name)]
                                    ?: hostDescriptionsByHostPort[hostPortKey(parsed.host, parsed.port)]
                                val hostTemplateUuid = hostUuidFromLink?.let { hostTemplateUuidByHostUuid[it] }
                                    ?: hostTemplateUuidByName[hostNameKey(parsed.name)]
                                    ?: hostTemplateUuidByHostPort[hostPortKey(parsed.host, parsed.port)]
                                val hostTemplateName = hostUuidFromLink?.let { hostTemplateNameByHostUuid[it] }
                                val effectiveTemplateUuid = hostTemplateUuid
                                    ?: parsed.templateUuid
                                    ?: defaultPanelXrayTemplate?.uuid
                                val effectiveTemplateName = hostTemplateName
                                    ?: effectiveTemplateUuid
                                        ?.trim()
                                        ?.lowercase()
                                        ?.let { templateNameByUuid[it] }
                                    ?: parsed.templateName
                                    ?: defaultPanelXrayTemplate?.name?.takeIf { it.isNotBlank() }
                                val oldDescription = oldDescriptionByPingKey[parsed.pingKey()]
                                    ?: oldDescriptionByHostPort[hostPortKey(parsed.host, parsed.port)]
                                val preferredDescription = parsed.serverDescription
                                    ?: oldDescription
                                    ?: hostDescription
                                val enrichedDescription = sanitizeServerDescriptionForServer(
                                    parsed,
                                    preferredDescription
                                )
                                val server = parsed.copy(
                                    serverDescription = enrichedDescription ?: parsed.serverDescription ?: oldDescription,
                                    templateUuid = effectiveTemplateUuid,
                                    templateName = effectiveTemplateName
                                )
                                val namedServer = if (SubscriptionManager.isGenericServerName(server.name)) {
                                    val inferredName = genericServerNameCandidate(
                                        server,
                                        enrichedDescription ?: preferredDescription
                                    )
                                    if (inferredName.isNullOrBlank()) {
                                        server
                                    } else {
                                        Log.d(
                                            "MainViewModel",
                                            "Named generic server (${server.protocol} @ ${server.host}) as '$inferredName'"
                                        )
                                        server.copy(name = inferredName)
                                    }
                                } else {
                                    server
                                }
                                val viewPosition = hostUuidFromLink?.let { hostOrderByHostUuid[it] }
                                    ?: hostOrderByName[hostNameKey(parsed.name)]
                                    ?: hostOrderByHostPort[hostPortKey(parsed.host, parsed.port)]
                                Log.d("MainViewModel", "Parsed server: ${namedServer.name}, protocol=${namedServer.protocol}, security=${namedServer.security}, hasPbk=${!namedServer.publicKey.isNullOrBlank()}")
                                ParsedDirectServer(namedServer, indexedLine.index, viewPosition)
                            } catch (e: Exception) {
                                Log.w("MainViewModel", "Parse error for line: $line", e)
                                null
                            }
                        }.toList()

                    val parsedDirect = if (parsedDirectItems.any { it.viewPosition != null }) {
                        parsedDirectItems
                            .sortedWith(
                                compareBy<ParsedDirectServer> { it.viewPosition ?: Int.MAX_VALUE }
                                    .thenBy { it.sourceIndex }
                            )
                            .map { it.server }
                    } else {
                        parsedDirectItems.map { it.server }
                    }

                    // Hysteria-серверы часто приходят без имени (прямая ссылка без
                    // #fragment, напр. hysteria2://key@pl.host:443/?sni=...) или с
                    // техническим тегом ("proxy"/"proxy-1") из JSON-конфига. Реального
                    // названия страны в самой ссылке нет, а API панели в этой сборке не
                    // настроен. Берём имя у соседнего сервера на ТОМ ЖЕ хосте (например,
                    // VLESS «Польша» на pl.whyk1lled.fun) — это та же нода, другой инбаунд.
                    val realNameByHost = parsedDirect
                        .asSequence()
                        .filter { it.host.isNotBlank() && !SubscriptionManager.isGenericServerName(it.name) }
                        .groupBy { it.host.trim().lowercase() }
                        .mapNotNull { (host, group) ->
                            // Берём общий локационный сегмент (страну) соседних серверов на
                            // хосте. Полные имена различаются хвостом транспорта
                            // ("· Shadowsocks" vs "· Trojan"), но страна у них одна.
                            group.map { locationSegment(it.name) }
                                .filter { it.isNotBlank() && !SubscriptionManager.isGenericServerName(it) }
                                .distinct()
                                .singleOrNull()
                                ?.let { host to it }
                        }
                        .toMap()

                    val namedDirect = if (realNameByHost.isEmpty()) {
                        parsedDirect
                    } else {
                        parsedDirect.map { server ->
                            if (!SubscriptionManager.isGenericServerName(server.name)) return@map server
                            val borrowed = realNameByHost[server.host.trim().lowercase()]
                            if (borrowed.isNullOrBlank()) {
                                server
                            } else {
                                // Помечаем протоколом, чтобы заимствованное имя не сливалось
                                // с соседним VLESS на том же хосте: «🇩🇪 Германия | HYSTERIA».
                                val marker = when {
                                    server.protocol.contains("hysteria", ignoreCase = true) ||
                                        server.protocol.equals("hy2", ignoreCase = true) -> "HYSTERIA"
                                    else -> server.protocol.trim().uppercase()
                                }
                                val newName = if (marker.isBlank()) borrowed else "$borrowed | $marker"
                                if (newName == server.name) {
                                    server
                                } else {
                                    Log.d(
                                        "MainViewModel",
                                        "Named generic server (${server.protocol} @ ${server.host}) as '$newName' from co-located server"
                                    )
                                    server.copy(name = newName)
                                }
                            }
                        }
                    }
                    parsedFromResponse.addAll(namedDirect)
                }

                // 2. Добавляем серверные XRAY_JSON шаблоны как selectable "серверы"
                val xrayTemplates = knownTemplates.filter { isXrayJsonTemplateType(it.templateType) }
                if (xrayTemplates.isNotEmpty()) {
                    val templateServers = xrayTemplates.flatMap { template ->
                        val templateConfig = template.config ?: result.rawConfig
                        val routes = remoteRouteServersFromConfig(templateConfig, url)
                        if (routes.isNotEmpty()) {
                            return@flatMap routes.map { route ->
                                route.copy(
                                    templateUuid = template.uuid,
                                    // Embedded configs may share names. Resolve their raw JSON
                                    // exclusively by UUID, never by the service's name fallback.
                                    templateName = template.name.takeUnless {
                                        template.uuid.startsWith(com.danila.nimbo.network.ProviderXrayConfigs.TEMPLATE_PREFIX)
                                    }
                                )
                            }
                        }
                        if (templateConfig.isNullOrBlank()) return@flatMap emptyList()
                        val detectedProtocol = SubscriptionManager.detectPrimaryProxyProtocolFromJsonConfig(templateConfig)
                            ?: "xray"
                        val pingTarget = extractPingTargetFromXrayJson(templateConfig)
                        val templateDisplayName = template.name
                            .takeIf { it.isNotBlank() && !SubscriptionManager.isGenericServerName(it) }
                            ?: result.username
                            ?: "Remote Config"
                        listOf(Server(
                            name = "🌐 $templateDisplayName",
                            host = "API",
                            port = 0,
                            uuid = "remote",
                            protocol = detectedProtocol,
                            serverDescription = runCatching { JSONObject(templateConfig) }.getOrNull()
                                ?.let(com.danila.nimbo.network.ProviderXrayConfigs::description),
                            profileUrl = url,
                            templateUuid = template.uuid,
                            templateName = template.name.takeIf {
                                it.isNotBlank() && !template.uuid.startsWith(com.danila.nimbo.network.ProviderXrayConfigs.TEMPLATE_PREFIX)
                            },
                            pingHost = pingTarget?.host,
                            pingPort = pingTarget?.port
                        ))
                    }
                    parsedFromResponse.addAll(templateServers)
                }

                // Один Xray JSON ответ может содержать несколько балансировщиков
                // (lastPing / leastLoad и т. п.) или виртуальную ноду, направленную
                // на другой хост. Они не превращаются в share-ссылки, поэтому
                // добавляем их как отдельные remote-пункты.
                val remoteRouteServers = remoteRouteServersFromConfig(result.rawConfig, url)
                if (remoteRouteServers.isNotEmpty()) {
                    parsedFromResponse.addAll(remoteRouteServers)
                } else if (xrayTemplates.isEmpty() && !hasDirectSubscriptionServers && !result.rawConfig.isNullOrBlank()) {
                    // Фолбэк: если шаблонов нет и direct серверов тоже нет, используем дефолтный /json.
                    val detectedProtocol = SubscriptionManager.detectPrimaryProxyProtocolFromJsonConfig(result.rawConfig)
                        ?: result.configType
                        ?: "xray"
                    val pingTarget = extractPingTargetFromXrayJson(result.rawConfig)
                    val configDisplayName = xrayConfigDisplayName(result.rawConfig)
                    parsedFromResponse.add(
                        Server(
                            name = "🌐 ${configDisplayName ?: result.username ?: "Remote Config"}",
                            host = "API",
                            port = 0,
                            uuid = "remote",
                            protocol = detectedProtocol,
                            serverDescription = runCatching { JSONObject(result.rawConfig) }.getOrNull()
                                ?.let(com.danila.nimbo.network.ProviderXrayConfigs::description),
                            profileUrl = url,
                            pingHost = pingTarget?.host,
                            pingPort = pingTarget?.port
                        )
                    )
                }
                // Панель может ответить не серверами, а уведомлением: несколько
                // записей на 127.0.0.1:1 с нулевым uuid, где текст для человека
                // лежит в имени («Включите HWID в настройках»). Формально ответ
                // непустой, поэтому прежняя проверка на пустоту его пропускала —
                // и рабочий список серверов затирался четырьмя заглушками, после
                // чего не подключалось уже ничего.
                val noticeServers = parsedFromResponse.filter { isNoticePlaceholderServer(it) }
                val realServers = parsedFromResponse.filterNot { isNoticePlaceholderServer(it) }
                if (noticeServers.isNotEmpty()) {
                    val notice = noticeServers
                        .map { it.name.trim() }
                        .filter { it.isNotBlank() }
                        .joinToString(" · ")
                        .take(220)
                    Log.w(
                        "MainViewModel",
                        "Subscription returned a notice payload (${noticeServers.size} placeholders); keeping cached servers"
                    )
                    if (realServers.isEmpty() && notice.isNotBlank()) {
                        showTopNotification(notice, com.danila.nimbo.ui.components.NotificationType.ERROR)
                    }
                }

                val parsed = if (realServers.isNotEmpty()) {
                    realServers
                } else {
                    // Не затираем рабочий список серверов, если пришел пустой/битый ответ от API
                    oldProfile?.servers ?: emptyList()
                }
                Log.d("MainViewModel", "Total parsed servers: ${parsed.size} (response=${parsedFromResponse.size}, fallback=${oldProfile?.servers?.size ?: 0})")

                // Имя профиля - username из подписки (Remnawave передаёт в profile_title)
                val profileName = result.username ?: "Подписка"
                Log.d("MainViewModel", "Profile name: $profileName")
                Log.d("MainViewModel", "result.username from SubscriptionManager: ${result.username}")
                Log.d("MainViewModel", "result.announce from SubscriptionManager: ${result.announce}")

                val currentIndex = _profilesState.value.indexOfFirst { it.url == url }
                if (currentIndex != -1) {
                    val existingProfile = _profilesState.value[currentIndex]

                    // Сохраняем кэшированный пинг для неизменённых серверов (даже при переименовании).
                    val updatedServers = mergePreservedServerPings(existingProfile.servers, parsed)

                    val effectiveExpireTime = result.expireTime

                    // Вычисляем дни до истечения. Истёкшая подписка получает
                    // отдельное значение, иначе экраны показывали её как «∞».
                    val adjustedDaysUntilExpiry = SubscriptionExpiry.daysUntilExpiry(effectiveExpireTime)

                    // Имя профиля - username из подписки (Remnawave передаёт в profile_title)
                    val profileName = result.username ?: "Подписка"
                    
                    // Сохраняем оригинальное имя, если оно пришло новым
                    val originalName = if (profileName != "Подписка") profileName else existingProfile.originalName
                    val existingTemplatesByUuid = existingProfile.templates
                        .associateBy { it.uuid.trim().lowercase() }
                    val mergedTemplates = if (remoteTemplates.isNotEmpty()) {
                        remoteTemplates.map {
                            val previous = existingTemplatesByUuid[it.uuid.trim().lowercase()]
                            SubscriptionTemplateCache(
                                uuid = it.uuid,
                                name = it.name,
                                templateType = it.templateType,
                                viewPosition = it.viewPosition,
                                isDefault = it.isDefault,
                                config = it.config ?: previous?.config,
                                fetchedAtMs = it.fetchedAtMs ?: previous?.fetchedAtMs
                            )
                        }
                    } else {
                        existingProfile.templates
                    }
                    val renderedTemplateConfig = mergedTemplates
                        .firstOrNull { isXrayJsonTemplateType(it.templateType) && !it.config.isNullOrBlank() }
                        ?.config
                    val supportsRemoteJson = result.supportsJsonResponse == true || hasPanelXrayTemplates || renderedTemplateConfig != null
                    val updatedBrandLogo = result.brandLogo ?: existingProfile.brandLogo
                    val updatedBrandLogoCache = SubscriptionLogoCache.prepareCachedLogo(
                        logo = updatedBrandLogo,
                        previousLogo = existingProfile.brandLogo,
                        previousCache = existingProfile.brandLogoCache
                    )
                    val updatedThemeSpec = result.themeSpec ?: existingProfile.themeSpec

                    val updated = existingProfile.copy(
                        servers = updatedServers,
                        isLoading = false,
                        name = profileName,
                        username = result.username,
                        uploadTotal = result.uploadTotal,
                        downloadTotal = result.downloadTotal,
                        totalTraffic = result.totalTraffic,
                        expireTime = effectiveExpireTime,
                        deviceCount = result.deviceLimit, // Используем deviceLimit как основной счетчик
                        deviceLimit = result.deviceLimit,
                        onlineDevices = result.onlineDevices,
                        announce = result.announce,
                        daysUntilExpiry = adjustedDaysUntilExpiry,
                        websiteUrl = result.websiteUrl,
                        supportUrl = result.supportUrl,
                        brandLogo = updatedBrandLogo,
                        brandLogoCache = updatedBrandLogoCache,
                        themeSpec = updatedThemeSpec,
                        tlsFragment = result.tlsFragment,
                        bonusDaysApplied = false,
                        autoUpdateInterval = result.autoUpdateInterval,
                        originalName = originalName,
                        accountId = result.accountId,
                        numericId = result.numericId,
                        telegramId = result.telegramId,
                        supportsJsonResponse = result.supportsJsonResponse ?: if (supportsRemoteJson) true else existingProfile.supportsJsonResponse,
                        // Никогда не теряем рабочий сырой конфиг из-за временного "пустого" ответа.
                        rawConfig = result.rawConfig ?: existingProfile.rawConfig,
                        configType = result.configType ?: if (supportsRemoteJson) "xray" else existingProfile.configType,
                        templates = mergedTemplates,
                        parserRevision = SubscriptionParserMigration.CURRENT_REVISION
                    )
                    val refreshedProfiles = _profilesState.value.toMutableList().apply {
                        set(currentIndex, updated)
                    }
                    val protectedProfiles = if (VpnManager.state.value != VpnState.DISCONNECTED)
                        listOfNotNull(VpnManager.connectedServer.value?.profileUrl, VpnManager.selectedServer?.profileUrl).toSet()
                        else emptySet()
                    _profilesState.value = result.mihomoTemplates?.mergeInto(refreshedProfiles, updated, protectedProfiles)
                        ?: refreshedProfiles
                    result.mihomoTemplates?.takeIf { _profilesState.value !== refreshedProfiles }?.let {
                        preferencesManager.setLastSubscriptionUpdateTime(it.sourceUrl, System.currentTimeMillis())
                        preferencesManager.setSubscriptionUpdateInterval(it.sourceUrl, updated.autoUpdateInterval)
                    }

                    // Provider theme is an overlay; preserve the personal palette.
                    updated.themeSpec?.takeIf { it.isNotBlank() }?.let {
                        preferencesManager.subscriptionThemeSpec = it
                    }

                    // Обновляем общий список серверов
                    _serversState.value = _profilesState.value.flatMap { it.servers }

                    val totalServersCount = _profilesState.value.sumOf { it.servers.size }
                    Log.d("MainViewModel", "Loaded subscription $profileName: ${parsed.size} servers (total: $totalServersCount)")

                    // Сохраняем URL из подписки в PreferencesManager (для кнопок в настройках)
                    result.websiteUrl?.let { preferencesManager.websiteUrl = it }
                    result.supportUrl?.let { preferencesManager.supportUrl = it }

                    // Сохраняем интервал авто-обновления из подписки (Remnawave)
                    result.autoUpdateInterval?.let { preferencesManager.setSubscriptionUpdateInterval(url, it) }

                    // Сохраняем обновленный список профилей
                    preferencesManager.saveProfiles(_profilesState.value)

                    if (showAddResultNotification) {
                        showTopNotification(
                            userText("Подписка успешно добавлена", "Subscription added"),
                            com.danila.nimbo.ui.components.NotificationType.SUCCESS
                        )
                    }

                    if (showRefreshResultNotification) {
                        showTopNotification(
                            userText(
                                "${updated.name} обновлена · ${serverCountRu(updated.servers.size)}",
                                "${updated.name} updated · ${serverCountEn(updated.servers.size)}"
                            ),
                            com.danila.nimbo.ui.components.NotificationType.SUCCESS
                        )
                    }

                    if (
                        allowPostRefreshPing &&
                        preferencesManager.pingOnUpdate &&
                        VpnManager.state.value == VpnState.DISCONNECTED
                    ) {
                        pingAllServers(silent = true)
                    }
                }

            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                Log.e("MainViewModel", "Subscription error", e)
                val safeError = sanitizeSubscriptionError(e.message)
                updateProfileError(url, safeError)
                if (showAddResultNotification) {
                    val reason = safeError.take(120).ifBlank { userText("неизвестная ошибка", "unknown error") }
                    showTopNotification(
                        userText("Не удалось добавить подписку: $reason", "Could not add subscription: $reason"),
                        com.danila.nimbo.ui.components.NotificationType.ERROR
                    )
                }
                if (showRefreshResultNotification) {
                    showTopNotification(
                        userText(
                            "Не удалось обновить подписку: ${safeError.take(120)}",
                            "Could not refresh subscription: ${safeError.take(120)}"
                        ),
                        com.danila.nimbo.ui.components.NotificationType.ERROR
                    )
                }
            } finally {
                coroutineContext[Job]?.let { currentJob ->
                    subscriptionJobs.remove(url, currentJob)
                }
                // Проверяем, остались ли еще загружающиеся профили
                val stillLoading = _profilesState.value.any { it.isLoading }
                if (!stillLoading) {
                    _isRefreshingSubscriptions.value = false
                }
            }
        }
        subscriptionJobs[url] = job
        return job
    }

    private fun sanitizeSubscriptionError(rawMessage: String?): String {
        if (rawMessage.isNullOrBlank()) return "Не удалось подключиться к серверу подписки"
        val message = rawMessage.trim()
        val lower = message.lowercase()

        return when {
            lower.contains("timed out") || lower.contains("timeout") ->
                "Таймаут подключения к серверу подписки"

            lower.contains("unable to resolve host") || lower.contains("unknownhost") || lower.contains("nodename") ->
                "Не удалось определить адрес сервера подписки"

            lower.contains("ssl") || lower.contains("handshake") || lower.contains("certificate") ->
                "Ошибка защищенного соединения с сервером подписки"

            lower.contains("failed to connect") || lower.contains("connect to") || lower.contains("connection refused") ->
                "Не удалось подключиться к серверу подписки"

            else -> {
                val redacted = message
                    .replace(Regex("""https?://\S+"""), "[url]")
                    .replace(Regex("""\b\d{1,3}(?:\.\d{1,3}){3}\b"""), "[ip]")
                    .replace(Regex("""(?i)\b(?:[a-z0-9-]+\.)+[a-z]{2,}\b"""), "[host]")
                    .replace(Regex("""(?i)\bport\s*\d+\b"""), "порт")
                    .take(120)
                "Ошибка подключения: $redacted"
            }
        }
    }

    private fun updateProfileError(url: String, error: String) {
        val index = _profilesState.value.indexOfFirst { it.url == url }
        if (index != -1) {
            val updated = _profilesState.value[index].copy(
                isLoading = false,
                error = error
            )
            _profilesState.value = _profilesState.value.toMutableList().apply {
                set(index, updated)
            }
            _serversState.value = _profilesState.value.flatMap { it.servers }
            preferencesManager.saveProfiles(_profilesState.value)
        }
    }

    private fun extractProfileNameFromUrl(url: String): String {
        return try {
            val host = URL(url).host ?: "Подписка"
            host.replace("www.", "").split(".").firstOrNull()?.replaceFirstChar { it.uppercase() } ?: "Подписка"
        } catch (e: Exception) {
            "Подписка"
        }
    }

    private fun extractNameFromServers(servers: List<Server>): String? {
        if (servers.isEmpty()) return null
        return servers.first().name.takeIf { it.isNotBlank() && it != "Server" }
    }

    fun renameProfile(url: String, newName: String) {
        val index = _profilesState.value.indexOfFirst { it.url == url }
        if (index != -1) {
            val profile = _profilesState.value[index]
            val updated = profile.copy(
                customName = if (newName.isBlank()) null else newName,
                originalName = profile.originalName ?: profile.name
            )
            _profilesState.value = _profilesState.value.toMutableList().apply {
                set(index, updated)
            }
            preferencesManager.saveProfiles(_profilesState.value)
        }
    }

    /**
     * Получение информации о профиле для отправки в Telegram
     */
    fun getProfileInfo(url: String): com.danila.nimbo.network.SubscriptionInfo? {
        val profile = _profilesState.value.find { it.url == url } ?: return null
        
        return com.danila.nimbo.network.SubscriptionInfo(
            username = profile.username,
            uploadTotal = profile.uploadTotal,
            downloadTotal = profile.downloadTotal,
            totalTraffic = profile.totalTraffic,
            expireTime = profile.expireTime,
            deviceCount = profile.deviceLimit,
            deviceLimit = profile.deviceLimit,
            onlineDevices = profile.onlineDevices,
            announce = profile.announce,
            daysUntilExpiry = profile.daysUntilExpiry
        )
    }

    /**
     * Загрузка списка устройств для конкретной подписки
     */
    fun loadDevices(subscriptionUrl: String) {
        _isRefreshingDevices.value = false
        _devicesState.value = emptyList()
    }

    /**
     * Переименование устройства
     */
    fun renameDevice(subscriptionUrl: String, deviceId: String, hwid: String?, newName: String) {
        // 1. Сохраняем локально сразу
        preferencesManager.saveCustomDeviceName(deviceId, newName)
        
        // Если это текущее устройство, также обновляем глобальное имя для заголовков
        val currentHwid = com.danila.nimbo.utils.AppVersionManager.getHWID(getApplication())
        if (hwid == currentHwid) {
            preferencesManager.customDeviceName = newName
            // Сразу перезагружаем информацию о подписке чтобы обновить имя в UI
            loadSubscription(
                subscriptionUrl,
                isRefresh = true,
                showRefreshResultNotification = false,
                allowPostRefreshPing = false
            )
        }

        // Обновляем состояние UI немедленно
        _devicesState.value = _devicesState.value.map { 
            if (it.id == deviceId) it.copy(name = newName) else it
        }
        
        // 2. Уведомляем об успехе
        showTopNotification(userText("Устройство переименовано", "Device renamed"), com.danila.nimbo.ui.components.NotificationType.SUCCESS)

    }

    /**
     * Удаление устройства
     */
    fun deleteDevice(subscriptionUrl: String, device: com.danila.nimbo.network.RemnawaveDevice) {
        showTopNotification(userText("Управление устройствами через панель отключено", "Device management through the panel is unavailable"), com.danila.nimbo.ui.components.NotificationType.ERROR)
    }

    /**
     * Пакетное удаление нескольких устройств
     */
    fun deleteDevices(subscriptionUrl: String, devices: List<com.danila.nimbo.network.RemnawaveDevice>) {
        _isRefreshingDevices.value = false
        showTopNotification(userText("Управление устройствами через панель отключено", "Device management through the panel is unavailable"), com.danila.nimbo.ui.components.NotificationType.ERROR)
    }

    /**
     * Изменение порядка устройств (локально)
     */
    fun reorderDevices(from: Int, to: Int) {
        val current = _devicesState.value.toMutableList()
        if (from !in current.indices || to !in current.indices) return
        
        val item = current.removeAt(from)
        current.add(to, item)
        
        _devicesState.value = current
        
        // Сохраняем новый порядок ID
        preferencesManager.saveDeviceOrder(current.map { it.id })
    }
}

/**
 * Сохраняет измеренный пинг при обновлении подписки для серверов, чьи
 * параметры подключения не изменились (даже если панель переименовала сервер).
 */
internal fun mergePreservedServerPings(
    existingServers: List<Server>,
    parsedServers: List<Server>
): List<Server> {
    if (existingServers.isEmpty()) return parsedServers
    val oldByMeasurement = existingServers.associateBy { it.pingMeasurementKey() }
    val oldByConnection = existingServers
        .filterNot { it.isRemoteTemplateServer() }
        .groupBy { it.pingKey() }
        .filterValues { it.size == 1 }
        .mapValues { it.value.single() }
    return parsedServers.map { server ->
        val matched = oldByMeasurement[server.pingMeasurementKey()]
            ?: if (!server.isRemoteTemplateServer()) oldByConnection[server.pingKey()] else null
        val ping = matched?.ping
        if (ping != null && ping >= 0) {
            server.copy(ping = ping, pingTimestamp = matched.pingTimestamp)
        } else {
            server
        }
    }
}
