@file:Suppress("FunctionName", "unused")
@file:OptIn(kotlinx.cinterop.ExperimentalForeignApi::class)

package com.danila.nimbo.shared.ui

import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.window.ComposeUIViewController
import com.danila.nimbo.shared.subscription.NormalizedSubscription
import com.danila.nimbo.shared.updates.ReleaseDefaults
import com.danila.nimbo.shared.routing.NimboModule
import com.danila.nimbo.shared.routing.NimboModuleParser
import com.danila.nimbo.shared.routing.NimboBuiltinRoutingProfiles
import com.danila.nimbo.shared.routing.NimboRoutingProfile
import com.danila.nimbo.shared.routing.NimboRoutingProfileRules
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.encodeToString
import platform.Foundation.NSCalendar
import platform.Foundation.NSCalendarUnitDay
import platform.Foundation.NSCalendarUnitMonth
import platform.Foundation.NSDate
import platform.Foundation.NSNotificationCenter
import platform.Foundation.NSUserDefaults
import platform.Foundation.NSUUID
import platform.UIKit.UIAccessibilityIsReduceMotionEnabled
import platform.UIKit.UIAccessibilityIsReduceTransparencyEnabled
import platform.UIKit.UIViewController

private const val ToggleVpnAction = "com.nimbo.action.toggle-vpn"
private const val AddProfileAction = "com.nimbo.action.add-profile"
private const val RefreshProfileAction = "com.nimbo.action.refresh-profile"
private const val ProfileSettingsAction = "com.nimbo.action.profile-settings"
private const val SaveAppRuleAction = "com.nimbo.action.save-app-rule"
private const val DiagnosticsAction = "com.nimbo.action.diagnostics"
private const val NetworkCheckAction = "com.nimbo.action.network-check"
private const val AboutAction = "com.nimbo.action.about"
private const val SystemSettingsAction = "com.nimbo.action.system-settings"
private const val OpenCoreSettingsAction = "com.nimbo.action.open-core-settings"
private const val SelectServerAction = "com.nimbo.action.select-server"
private const val OpenUrlAction = "com.nimbo.action.open-url"
private const val RoutingAction = "com.nimbo.action.routing"
private const val OpenScreenAction = "com.nimbo.action.open-screen"
private const val OpenUpdateAction = "com.nimbo.action.open-update"
private const val CheckUpdateAction = "com.nimbo.action.check-update"
private const val DownloadUpdateAction = "com.nimbo.action.download-update"
private const val ExportBackupAction = "com.nimbo.action.export-backup"
private const val ImportBackupAction = "com.nimbo.action.import-backup"
private const val OpenSyncAction = "com.nimbo.action.open-sync"
private const val PingServerAction = "com.nimbo.action.ping-server"
private const val PingAllAction = "com.nimbo.action.ping-all"
private const val ConnectFastestAction = "com.nimbo.action.connect-fastest"
private const val CopyTextAction = "com.nimbo.action.copy-text"
private const val ExportModuleAction = "com.nimbo.action.export-module"
private const val ImportSubscriptionAction = "com.nimbo.action.import-subscription"
private const val ImportClipboardAction = "com.nimbo.action.import-clipboard"
private const val ImportFileAction = "com.nimbo.action.import-file"
private const val ScanQrAction = "com.nimbo.action.scan-qr"

/** Оформление хранится там же, где настройки маршрутизации. */
private const val AppearanceDefaultsPrefix = "com.nimbo.appearance."

private fun appearanceFlag(key: String, default: Boolean): Boolean {
    val defaults = NSUserDefaults.standardUserDefaults
    if (defaults.objectForKey(AppearanceDefaultsPrefix + key) == null) return default
    return defaults.boolForKey(AppearanceDefaultsPrefix + key)
}

private fun appearanceText(key: String, default: String): String =
    NSUserDefaults.standardUserDefaults.stringForKey(AppearanceDefaultsPrefix + key) ?: default

private fun appearanceFloat(key: String, default: Float): Float {
    val defaults = NSUserDefaults.standardUserDefaults
    if (defaults.objectForKey(AppearanceDefaultsPrefix + key) == null) return default
    return defaults.doubleForKey(AppearanceDefaultsPrefix + key).toFloat()
}

private fun loadAppearance(): NimboAppearance = NimboAppearance(
    interfaceStyle = appearanceText("interfaceStyle", "classic"),
    glassMotion = appearanceText("glassMotion", "smooth"),
    reduceTransparency = UIAccessibilityIsReduceTransparencyEnabled(),
    navigation = appearanceText("navigation", ""),
    themeMode = appearanceText("themeMode", "system"),
    accentHex = appearanceText("accentHex", "E8E8E8"),
    seasonalTheme = appearanceText("seasonalTheme", NimboSeasonalTheme.DEFAULT),
    textScale = appearanceFloat("textScale", 1f),
    refraction = appearanceFlag("refraction", true),
    haptics = appearanceFlag("haptics", true)
).normalized()

/** Dec 1–Jan 15 offer; a dismissed or already-enabled theme hides it. */
private fun seasonalHintVisible(): Boolean {
    val defaults = NSUserDefaults.standardUserDefaults
    if (defaults.boolForKey(AppearanceDefaultsPrefix + "seasonalHintDismissed")) return false
    if (appearanceText("seasonalTheme", NimboSeasonalTheme.DEFAULT) == NimboSeasonalTheme.NEW_YEAR) return false
    val calendar = NSCalendar.currentCalendar
    val now = NSDate()
    val month = calendar.component(NSCalendarUnitMonth, fromDate = now).toInt()
    val day = calendar.component(NSCalendarUnitDay, fromDate = now).toInt()
    return isNewYearSeason(month, day)
}

private fun dismissSeasonalHint() {
    NSUserDefaults.standardUserDefaults.setBool(
        true,
        AppearanceDefaultsPrefix + "seasonalHintDismissed"
    )
    iosUiState.value = iosUiState.value.copy(seasonalHintVisible = false)
}

/** Snow is decorative; Reduce Motion freezes it without changing layout. */
private fun motionAllowed(): Boolean = !UIAccessibilityIsReduceMotionEnabled()

private fun loadHomeLayout(): String =
    appearanceText("homeLayout", "button").takeIf { it in setOf("button", "map") } ?: "button"

private fun loadHomeWidgets(): List<String> {
    val raw = NSUserDefaults.standardUserDefaults.stringForKey(AppearanceDefaultsPrefix + "homeWidgets")
    return if (raw.isNullOrBlank()) DEFAULT_SHARED_HOME_WIDGETS else decodeSharedHomeWidgets(raw)
}

private fun loadHomeWidgetSizes(): Map<String, String> {
    val raw = NSUserDefaults.standardUserDefaults.stringForKey(AppearanceDefaultsPrefix + "homeWidgetSizes")
    return decodeSharedHomeWidgetSizes(raw)
}

private fun loadHomeWidgetLayoutMode(): String =
    appearanceText("homeWidgetLayoutMode", "grid").takeIf { it in setOf("grid", "stack") } ?: "grid"

private fun loadHomeWidgetDensity(): String =
    appearanceText("homeWidgetDensity", "comfortable").takeIf { it in setOf("comfortable", "compact") } ?: "comfortable"

private fun loadHomeMapGlobe(): Boolean = appearanceFlag("homeMapGlobe", false)

/** Имя уведомления: снимок для нативной карты на главной устарел. */
private const val HomeMapChangedNotification = "com.nimbo.home-map.changed"

/**
 * Нативная карта (SwiftUI) не видит Compose-состояние, поэтому после каждой
 * правки серверов, пингов или состояния VPN ей посылается уведомление, а сам
 * снимок она забирает через [NimboIosHomeMapJson]. Объекта у уведомления нет.
 */
private fun notifyIosHomeMap() {
    NSNotificationCenter.defaultCenter.postNotificationName(HomeMapChangedNotification, null)
}

/** Серверы текущего профиля, их пинги и выбранный сервер — для карты на главной. */
fun NimboIosHomeMapJson(): String {
    val state = iosUiState.value
    val servers = state.servers.map { server ->
        kotlinx.serialization.json.JsonObject(mapOf(
            "id" to JsonPrimitive(server.id),
            "name" to JsonPrimitive(server.name),
            "description" to JsonPrimitive(server.description),
            "ping" to (server.ping?.let { JsonPrimitive(it) } ?: kotlinx.serialization.json.JsonNull)
        ))
    }
    return kotlinx.serialization.json.JsonObject(mapOf(
        "vpnState" to JsonPrimitive(state.vpnState),
        "activeServerId" to (state.activeServerId?.let { JsonPrimitive(it) } ?: kotlinx.serialization.json.JsonNull),
        "activeServerName" to JsonPrimitive(state.activeServerName),
        "pingInProgress" to JsonPrimitive(state.pingInProgress),
        "connectionDuration" to JsonPrimitive(state.connectionDuration),
        "downloadSpeed" to JsonPrimitive(state.downloadSpeed),
        "uploadSpeed" to JsonPrimitive(state.uploadSpeed),
        "downloadTotal" to JsonPrimitive(state.downloadTotal),
        "uploadTotal" to JsonPrimitive(state.uploadTotal),
        "memoryMb" to JsonPrimitive(state.memoryMb),
        "adBlockingEnabled" to JsonPrimitive(state.adBlockingEnabled),
        "routingDns" to JsonPrimitive(state.routingDns),
        "servers" to JsonArray(servers)
    )).toString()
}

/** Сведения о доступном обновлении приносит Swift: в сеть ходит он. */
fun NimboUpdateIosRelease(version: String, notes: String) {
    iosUiState.value = iosUiState.value.copy(updateVersion = version, updateNotes = notes)
}

/**
 * Ход проверки и загрузки сборки.
 *
 * Подписи готовит Swift: он же ходит в сеть и знает, чем всё кончилось.
 */
fun NimboUpdateIosProgress(status: String, downloadStatus: String) {
    iosUiState.value = iosUiState.value.copy(
        updateStatus = status,
        updateDownloadStatus = downloadStatus
    )
}

private const val UpdateDefaultsPrefix = "com.nimbo.update."

/** Канал обновлений и уведомления о них. */
fun NimboIosUpdateChannel(): String =
    ReleaseDefaults.updateChannel(
        NSUserDefaults.standardUserDefaults.stringForKey(UpdateDefaultsPrefix + "channel")
    )

fun NimboIosUpdateNotify(): Boolean {
    val defaults = NSUserDefaults.standardUserDefaults
    if (defaults.objectForKey(UpdateDefaultsPrefix + "notify") == null) return true
    return defaults.boolForKey(UpdateDefaultsPrefix + "notify")
}

/** Показывать ли блок «Что нового» на экране обновлений. */
fun NimboIosUpdateShowNotes(): Boolean {
    val defaults = NSUserDefaults.standardUserDefaults
    if (defaults.objectForKey(UpdateDefaultsPrefix + "notes") == null) return true
    return defaults.boolForKey(UpdateDefaultsPrefix + "notes")
}

private fun applyUpdateChange(key: String, value: String) {
    val defaults = NSUserDefaults.standardUserDefaults
    when (key) {
        "notify" -> defaults.setBool(value == "true", UpdateDefaultsPrefix + key)
        else -> defaults.setObject(value, UpdateDefaultsPrefix + key)
    }
    iosUiState.value = iosUiState.value.copy(
        updateChannel = NimboIosUpdateChannel(),
        updateNotify = NimboIosUpdateNotify(),
        updateShowNotes = NimboIosUpdateShowNotes()
    )
    // Смена канала меняет и ответ на вопрос «есть ли обновление»: проверяем
    // заново, иначе на экране осталась бы находка из прежнего канала.
    if (key == "channel") postIosAction(CheckUpdateAction)
}

private fun applyAppearanceChange(key: String, value: String) {
    if (key !in setOf("navigation", "interfaceStyle", "glassMotion", "themeMode", "accentHex", "seasonalTheme", "textScale", "haptics", "navIconMotion",
            "showSpeedWidget", "showMemoryWidget", "settingsAdvanced", "serverSort", "favoritesFirst",
            "groupServersByCategory", "pingOnLaunch", "pingAfterRefresh", "refreshOnLaunch", "connectStyle", "homeLayout",
            "homeWidgets", "homeWidgetSizes", "homeWidgetLayoutMode", "homeWidgetDensity",
            "homeMapGlobe", "resetHomeWidgets")) return
    val defaults = NSUserDefaults.standardUserDefaults
    when (key) {
        "textScale" -> {
            val number = value.toDoubleOrNull()?.takeIf { it.isFinite() } ?: return
            val range = 0.85..1.25
            defaults.setDouble(number.coerceIn(range), AppearanceDefaultsPrefix + key)
        }
        "navigation", "interfaceStyle", "glassMotion", "serverSort", "themeMode", "accentHex" ->
            defaults.setObject(value, AppearanceDefaultsPrefix + key)
        "seasonalTheme" -> {
            if (value !in setOf(NimboSeasonalTheme.DEFAULT, NimboSeasonalTheme.NEW_YEAR)) return
            defaults.setObject(value, AppearanceDefaultsPrefix + key)
            defaults.setBool(true, AppearanceDefaultsPrefix + "seasonalHintDismissed")
        }
        "connectStyle" -> {
            if (value !in setOf("classic", "compact")) return
            defaults.setObject(value, AppearanceDefaultsPrefix + key)
        }
        // Читает и SwiftUI (@AppStorage): при «map» вкладку «Главная» рисует нативная карта.
        "homeLayout" -> {
            if (value !in setOf("button", "map")) return
            defaults.setObject(value, AppearanceDefaultsPrefix + key)
        }
        "homeWidgets" -> {
            val normalized = encodeSharedHomeWidgets(decodeSharedHomeWidgets(value))
            defaults.setObject(normalized, AppearanceDefaultsPrefix + key)
        }
        "homeWidgetSizes" -> {
            val normalized = encodeSharedHomeWidgetSizes(decodeSharedHomeWidgetSizes(value))
            defaults.setObject(normalized, AppearanceDefaultsPrefix + key)
        }
        "homeWidgetLayoutMode" -> {
            if (value !in setOf("grid", "stack")) return
            defaults.setObject(value, AppearanceDefaultsPrefix + key)
        }
        "homeWidgetDensity" -> {
            if (value !in setOf("comfortable", "compact")) return
            defaults.setObject(value, AppearanceDefaultsPrefix + key)
        }
        "homeMapGlobe" -> {
            defaults.setBool(value == "true", AppearanceDefaultsPrefix + key)
        }
        "resetHomeWidgets" -> {
            defaults.removeObjectForKey(AppearanceDefaultsPrefix + "homeWidgets")
            defaults.removeObjectForKey(AppearanceDefaultsPrefix + "homeWidgetSizes")
            defaults.setObject("grid", AppearanceDefaultsPrefix + "homeWidgetLayoutMode")
            defaults.setObject("comfortable", AppearanceDefaultsPrefix + "homeWidgetDensity")
            defaults.setBool(true, AppearanceDefaultsPrefix + "showSpeedWidget")
            defaults.setBool(true, AppearanceDefaultsPrefix + "showMemoryWidget")
        }
        else -> defaults.setBool(value == "true", AppearanceDefaultsPrefix + key)
    }
    iosUiState.value = iosUiState.value.copy(
        appearance = loadAppearance(),
        seasonalHintVisible = seasonalHintVisible(),
        pingOnLaunch = appearanceFlag("pingOnLaunch", true),
        pingAfterRefresh = appearanceFlag("pingAfterRefresh", true),
        refreshOnLaunch = appearanceFlag("refreshOnLaunch", false),
        backgroundStyle = 0,
        backgroundPalette = 0,
        backgroundMotion = motionAllowed(),
        navIconMotion = motionAllowed() && appearanceFlag("navIconMotion", true),
        showSpeedWidget = appearanceFlag("showSpeedWidget", true),
        showMemoryWidget = appearanceFlag("showMemoryWidget", true),
        settingsAdvanced = appearanceFlag("settingsAdvanced", false),
        elementStyle = "glass",
        serverSort = appearanceText("serverSort", "subscription"),
        favoritesFirst = appearanceFlag("favoritesFirst", true),
        groupServersByCategory = appearanceFlag("groupServersByCategory", false),
        connectStyle = appearanceText("connectStyle", "compact").takeIf { it in setOf("classic", "compact") } ?: "classic",
        homeLayout = loadHomeLayout(),
        homeWidgets = loadHomeWidgets(),
        homeWidgetSizes = loadHomeWidgetSizes(),
        homeWidgetLayoutMode = loadHomeWidgetLayoutMode(),
        homeWidgetDensity = loadHomeWidgetDensity(),
        homeMapGlobe = loadHomeMapGlobe(),
        statusParticles = false
    )

}

/**
 * Настройки замера задержки.
 *
 * Тот же приём, что и с оформлением: значения лежат в NSUserDefaults, поэтому
 * их читает и служба замера на стороне Swift — отдельный мост не нужен.
 */
private const val PingDefaultsPrefix = "com.nimbo.ping."
private const val DefaultPingUrl = "https://www.gstatic.com/generate_204"

private fun pingText(key: String, default: String): String =
    NSUserDefaults.standardUserDefaults.stringForKey(PingDefaultsPrefix + key) ?: default

private fun pingInt(key: String, default: Int): Int {
    val defaults = NSUserDefaults.standardUserDefaults
    if (defaults.objectForKey(PingDefaultsPrefix + key) == null) return default
    return defaults.integerForKey(PingDefaultsPrefix + key).toInt()
}

private fun applyPingChange(key: String, value: String) {
    val defaults = NSUserDefaults.standardUserDefaults
    when (key) {
        "timeoutMs" -> defaults.setInteger((value.toLongOrNull() ?: 3000L).coerceIn(1000L, 10000L), PingDefaultsPrefix + key)
        "protocol" -> defaults.setObject(normalizePingProtocol(value), PingDefaultsPrefix + key)
        "display" -> defaults.setObject(normalizePingDisplay(value), PingDefaultsPrefix + key)
        else -> defaults.setObject(value, PingDefaultsPrefix + key)
    }
    if (key in listOf("protocol", "url", "timeoutMs")) {
        iosPings.value = emptyMap()
        iosPendingPingIds.value = emptySet()
        iosPingInProgress.value = false
        defaults.removeObjectForKey(PingResultsKey)
    }
    iosUiState.value = iosUiState.value.copy(
        pings = iosPings.value,
        servers = iosUiState.value.servers.map { it.copy(ping = iosPings.value[it.id], pingInProgress = it.id in iosPendingPingIds.value) },
        pingInProgress = iosPingInProgress.value,
        pingProtocol = normalizePingProtocol(pingText("protocol", "nimbo")),
        pingDisplay = normalizePingDisplay(pingText("display", "numeric")),
        pingTimeoutMs = pingInt("timeoutMs", 3000).coerceIn(1000, 10000),
        pingUrl = pingText("url", DefaultPingUrl)
    )
}

/**
 * Модули маршрутизации.
 *
 * Хранятся текстом в NSUserDefaults: оттуда же их читает сборка конфигурации,
 * поэтому туннелю не нужен отдельный мост, а набор переживает перезапуск.
 */
private const val ModulesDefaultsKey = "com.nimbo.routing.modules"
/// Последние замеры задержки: идентификатор узла к миллисекундам.
private const val PingResultsKey = "com.nimbo.ping.results"

@kotlinx.serialization.Serializable
private data class StoredModule(
    val id: String,
    val name: String,
    val enabled: Boolean,
    val text: String
)

private fun loadModules(): List<NimboModule> {
    val raw = NSUserDefaults.standardUserDefaults.stringForKey(ModulesDefaultsKey) ?: return emptyList()
    return runCatching { iosJson.decodeFromString<List<StoredModule>>(raw) }
        .getOrDefault(emptyList())
        .map { NimboModule(id = it.id, name = it.name, enabled = it.enabled, text = it.text) }
}

private fun storeModules(modules: List<NimboModule>) {
    val payload = modules.map { StoredModule(it.id, it.name, it.enabled, it.text) }
    NSUserDefaults.standardUserDefaults.setObject(iosJson.encodeToString(payload), ModulesDefaultsKey)
    iosUiState.value = iosUiState.value.copy(modules = modules)
}

private fun saveModule(id: String, name: String, text: String) {
    val current = loadModules()
    val next = if (current.any { it.id == id }) {
        current.map { if (it.id == id) it.copy(name = name, text = text) else it }
    } else {
        current + NimboModule(id = id, name = name, enabled = true, text = text)
    }
    storeModules(next)
}

private fun toggleModule(id: String) {
    storeModules(loadModules().map { if (it.id == id) it.copy(enabled = !it.enabled) else it })
}

private fun deleteModule(id: String) {
    storeModules(loadModules().filterNot { it.id == id })
}

/**
 * Правила включённых модулей в виде JSON для Xray.
 *
 * Swift берёт готовый массив и вставляет его в конфигурацию: разбор текста
 * обязан быть один на обе платформы, поэтому он остаётся здесь.
 */
fun NimboIosModuleRulesJson(): String {
    val rules = NimboModuleParser.rulesOf(loadModules()).mapNotNull { rule ->
        // Те же замены, что и у профилей: набор из модуля упирается в тот же
        // предел памяти расширения.
        val domains = lightenedForExtension(rule.domains)
        val ips = lightenedForExtension(rule.ips)
        if (domains.isEmpty() && ips.isEmpty()) return@mapNotNull null
        buildJsonObject {
            put("type", JsonPrimitive("field"))
            if (domains.isNotEmpty()) {
                put("domain", JsonArray(domains.map { JsonPrimitive(it) }))
            }
            if (ips.isNotEmpty()) {
                put("ip", JsonArray(ips.map { JsonPrimitive(it) }))
            }
            put("outboundTag", JsonPrimitive(rule.policy.outboundTag))
        }
    }
    return iosJson.encodeToString(JsonArray(rules))
}

/**
 * Профили маршрутизации.
 *
 * Правки хранятся отдельно от встроенных наборов: обновление приложения
 * приносит новые списки доменов, и перезаписывать ими то, что человек написал
 * сам, нельзя. «Вернуть» просто убирает правки.
 */
private const val RoutingProfilesKey = "com.nimbo.routing.profiles"
private const val RoutingProfileIdKey = "com.nimbo.routing.profile-id"

@kotlinx.serialization.Serializable
private data class StoredRoutingProfile(
    val id: String,
    val name: String,
    val description: String,
    val ruleOrder: String,
    val globalProxy: Boolean,
    val bypassLocalIp: Boolean,
    val domainStrategy: String,
    val directSites: List<String>,
    val directIp: List<String>,
    val proxySites: List<String>,
    val proxyIp: List<String>,
    val blockSites: List<String>,
    val blockIp: List<String>
)

private fun StoredRoutingProfile.toProfile(builtin: Boolean) = NimboRoutingProfile(
    id = id,
    name = name,
    description = description,
    builtin = builtin,
    ruleOrder = ruleOrder,
    globalProxy = globalProxy,
    bypassLocalIp = bypassLocalIp,
    domainStrategy = domainStrategy,
    directSites = directSites,
    directIp = directIp,
    proxySites = proxySites,
    proxyIp = proxyIp,
    blockSites = blockSites,
    blockIp = blockIp
)

private fun NimboRoutingProfile.toStored() = StoredRoutingProfile(
    id = id,
    name = name,
    description = description,
    ruleOrder = ruleOrder,
    globalProxy = globalProxy,
    bypassLocalIp = bypassLocalIp,
    domainStrategy = domainStrategy,
    directSites = directSites,
    directIp = directIp,
    proxySites = proxySites,
    proxyIp = proxyIp,
    blockSites = blockSites,
    blockIp = blockIp
)

private fun loadRoutingOverrides(): Map<String, StoredRoutingProfile> {
    val raw = NSUserDefaults.standardUserDefaults.stringForKey(RoutingProfilesKey) ?: return emptyMap()
    return runCatching { iosJson.decodeFromString<List<StoredRoutingProfile>>(raw) }
        .getOrDefault(emptyList())
        .associateBy { it.id }
}

private fun loadRoutingProfiles(): List<NimboRoutingProfile> {
    val overrides = loadRoutingOverrides()
    return NimboBuiltinRoutingProfiles.defaults().map { default ->
        overrides[default.id]?.toProfile(builtin = true) ?: default
    }
}

private fun activeRoutingProfileId(): String =
    NSUserDefaults.standardUserDefaults.stringForKey(RoutingProfileIdKey)
        ?: NimboBuiltinRoutingProfiles.GLOBAL

private fun publishRoutingProfiles() {
    iosUiState.value = iosUiState.value.copy(
        routingProfiles = loadRoutingProfiles(),
        routingProfileId = activeRoutingProfileId()
    )
    // Правила уходят в туннель при сборке конфигурации — её пересобирает Swift.
    postIosAction(RoutingAction, "profile")
}

private fun selectRoutingProfile(id: String) {
    NSUserDefaults.standardUserDefaults.setObject(id, RoutingProfileIdKey)
    publishRoutingProfiles()
}

private fun saveRoutingProfile(profile: NimboRoutingProfile) {
    val next = loadRoutingOverrides().toMutableMap()
    next[profile.id] = profile.toStored()
    NSUserDefaults.standardUserDefaults.setObject(
        iosJson.encodeToString(next.values.toList()),
        RoutingProfilesKey
    )
    publishRoutingProfiles()
}

private fun resetRoutingProfiles() {
    NSUserDefaults.standardUserDefaults.removeObjectForKey(RoutingProfilesKey)
    publishRoutingProfiles()
}

/**
 * Замена тяжёлых наборов geosite на посильные расширению.
 *
 * Расширению туннеля система даёт около 50 МБ. Набор `category-ads-all`
 * занимает в geosite.dat 4,4 МБ — распакованный сопоставитель на сотни тысяч
 * доменов съедает больше, чем расширению вообще отведено, и оно погибает при
 * запуске ядра. Снаружи это выглядит так: с «Глобальным» профилем всё
 * работает, а с «Россией» или «Китаем» подключение не поднимается — только
 * они и тянут крупные наборы.
 *
 * Замены подобраны по смыслу: `category-ads` — тот же список рекламы, но без
 * зеркал и вариаций (24 КБ вместо 4,4 МБ), а китайские сайты вместо набора на
 * два мегабайта опознаются по зоне и адресам `geoip:cn`.
 */
private val IosHeavyGeositeReplacements = mapOf(
    "geosite:category-ads-all" to listOf("geosite:category-ads"),
    "geosite:cn" to listOf("domain:cn"),
    "geosite:china-list" to listOf("domain:cn")
)

private fun lightenedForExtension(values: List<String>): List<String> =
    values.flatMap { value ->
        IosHeavyGeositeReplacements[value.trim().lowercase()] ?: listOf(value)
    }.distinct()

/**
 * Правила выбранного профиля для Xray.
 *
 * Возвращается объект со стратегией доменов и правилами: стратегия относится ко
 * всей маршрутизации, а не к отдельному правилу, поэтому её нельзя положить в
 * массив.
 */
fun NimboIosRoutingProfileJson(): String = iosRoutingProfileJson(gaming = false)

fun NimboIosGamingRoutingProfileJson(): String = iosRoutingProfileJson(gaming = true)

private fun iosRoutingProfileJson(gaming: Boolean): String {
    val profile = loadRoutingProfiles().firstOrNull { it.id == activeRoutingProfileId() }
        ?: NimboBuiltinRoutingProfiles.defaults().first()
    val rules = NimboRoutingProfileRules.rules(profile, gaming = gaming).mapNotNull { rule ->
        val domains = lightenedForExtension(rule.domains)
        val ips = lightenedForExtension(rule.ips)
        // Правило, от которого после замены ничего не осталось, Xray отвергнет:
        // поля совпадения обязаны быть непустыми.
        if (!rule.catchAll && domains.isEmpty() && ips.isEmpty()) return@mapNotNull null
        buildJsonObject {
            put("type", JsonPrimitive("field"))
            if (domains.isNotEmpty()) {
                put("domain", JsonArray(domains.map { JsonPrimitive(it) }))
            }
            if (ips.isNotEmpty()) {
                put("ip", JsonArray(ips.map { JsonPrimitive(it) }))
            }
            if (rule.catchAll) {
                // Правилу нужно хоть одно поле совпадения, иначе Xray его не
                // примет: сеть подходит — под неё попадает весь трафик.
                put("network", JsonPrimitive("tcp,udp"))
            }
            put("outboundTag", JsonPrimitive(rule.outboundTag))
        }
    }
    return iosJson.encodeToString(
        buildJsonObject {
            put("domainStrategy", JsonPrimitive(profile.domainStrategy))
            put("rules", JsonArray(rules))
        }
    )
}

/**
 * Уведомления внутри приложения.
 *
 * История хранится на устройстве: всплывающая полоса живёт секунды, а понять
 * задним числом, почему не обновилась подписка, без записи невозможно.
 */
private const val NotificationsDefaultsKey = "com.nimbo.notifications"
private const val NotificationsLimit = 100

@kotlinx.serialization.Serializable
private data class StoredNotification(
    val id: String,
    val title: String,
    val message: String,
    val kind: String,
    val timestampSeconds: Long,
    val timeLabel: String
)

private fun loadNotifications(): List<NimboNotification> {
    val raw = NSUserDefaults.standardUserDefaults.stringForKey(NotificationsDefaultsKey) ?: return emptyList()
    return normalizeNotificationIds(runCatching { iosJson.decodeFromString<List<StoredNotification>>(raw) }
        .getOrDefault(emptyList())
        .map {
            NimboNotification(
                id = it.id,
                title = it.title,
                message = it.message,
                kind = NimboNotificationKind.fromWireName(it.kind),
                timestampSeconds = it.timestampSeconds,
                timeLabel = it.timeLabel
            )
        })
}

private fun storeNotifications(items: List<NimboNotification>) {
    // Сотни записей никто не читает, а место и время разбора они занимают.
    val trimmed = items.take(NotificationsLimit)
    val payload = trimmed.map {
        StoredNotification(
            id = it.id,
            title = it.title,
            message = it.message,
            kind = it.kind.wireName,
            timestampSeconds = it.timestampSeconds,
            timeLabel = it.timeLabel
        )
    }
    NSUserDefaults.standardUserDefaults.setObject(
        iosJson.encodeToString(payload),
        NotificationsDefaultsKey
    )
    iosUiState.value = iosUiState.value.copy(notifications = trimmed)
}

/**
 * Показать сообщение и записать его в историю.
 *
 * Время форматирует Swift: у него есть локаль устройства, а общий код о ней
 * ничего не знает.
 */
fun NimboPushIosNotification(
    kind: String,
    message: String,
    timeLabel: String,
    timestampSeconds: Long
) {
    val notification = NimboNotification(
        id = "n-" + NSUUID().UUIDString,
        title = NimboNotificationKind.fromWireName(kind).title,
        message = message,
        kind = NimboNotificationKind.fromWireName(kind),
        timestampSeconds = timestampSeconds,
        timeLabel = timeLabel
    )
    storeNotifications(listOf(notification) + loadNotifications())
    iosUiState.value = iosUiState.value.copy(toast = notification)
}

/**
 * Запустить частицы события.
 *
 * Номер события растёт: одинаковые подряд идущие события иначе не отличить, и
 * вторая анимация не запускалась бы.
 */
fun NimboPushIosBurst(trigger: String) {
    val current = iosUiState.value
    iosUiState.value = current.copy(
        burstEventId = current.burstEventId + 1,
        burstTrigger = trigger
    )
}

/** Скрыть всплывающую полосу: историю это не трогает. */
fun NimboDismissIosToast() {
    iosUiState.value = iosUiState.value.copy(toast = null)
}

fun NimboCurrentIosToastId(): String? = iosUiState.value.toast?.id

fun NimboIosNotificationTimeoutMillis(kind: String): Long =
    notificationTimeoutMillis(NimboNotificationKind.fromWireName(kind))

fun NimboDismissIosToastIfCurrent(id: String) {
    if (shouldDismissNotification(iosUiState.value.toast, id)) NimboDismissIosToast()
}

private fun deleteNotification(id: String) {
    storeNotifications(loadNotifications().filterNot { it.id == id })
}

private fun clearNotifications() {
    storeNotifications(emptyList())
}

/** Настройки маршрутизации живут в NSUserDefaults и переживают перезапуск. */
private const val RoutingDefaultsPrefix = "com.nimbo.routing."

private fun loadRoutingFlag(key: String, default: Boolean): Boolean {
    val defaults = NSUserDefaults.standardUserDefaults
    val stored = defaults.objectForKey(RoutingDefaultsPrefix + key) ?: return default
    return (stored as? Boolean) ?: default
}

private fun loadRoutingValue(key: String, default: String): String =
    NSUserDefaults.standardUserDefaults.stringForKey(RoutingDefaultsPrefix + key) ?: default

private fun applyRoutingChange(key: String, value: String) {
    val defaults = NSUserDefaults.standardUserDefaults
    when (key) {
        "bypassLocal", "sniffing", "adBlocking" -> defaults.setBool(value == "true", RoutingDefaultsPrefix + key)
        else -> defaults.setObject(value, RoutingDefaultsPrefix + key)
    }
    iosUiState.value = iosUiState.value.copy(
        routingBypassLocal = loadRoutingFlag("bypassLocal", true),
        routingSniffing = loadRoutingFlag("sniffing", true),
        adBlockingEnabled = loadRoutingFlag("adBlocking", false),
        routingDns = loadRoutingValue("dns", "cloudflare")
    )
    // Пересобрать конфигурацию должен Swift: у него доступ к профилю и туннелю.
    postIosAction(RoutingAction, key)
}

/** Избранные серверы переживают перезапуск: держим их в NSUserDefaults. */
private const val FavoritesDefaultsKey = "com.nimbo.favorite-server-ids"

private fun loadFavoriteServerIds(): Set<String> {
    val stored = NSUserDefaults.standardUserDefaults.stringArrayForKey(FavoritesDefaultsKey)
    return stored.orEmpty().mapNotNull { it as? String }.toSet()
}

private fun storeFavoriteServerIds(value: Set<String>) {
    NSUserDefaults.standardUserDefaults.setObject(value.toList(), FavoritesDefaultsKey)
}

private val iosFavorites = mutableStateOf(loadFavoriteServerIds())

private fun toggleFavoriteServer(serverId: String) {
    if (serverId.isBlank()) return
    val current = iosFavorites.value
    val next = if (serverId in current) current - serverId else current + serverId
    iosFavorites.value = next
    storeFavoriteServerIds(next)
    iosUiState.value = iosUiState.value.copy(favoriteServerIds = next)
}

/**
 * Пока подписка на iOS скачивается без разбора заголовков панели, сайт берём из
 * адреса самой подписки — ровно так же ведёт себя десктоп, когда провайдер не
 * прислал profile-web-page-url.
 */
/**
 * Сведения о подписке (имя владельца, трафик, срок) приходят из заголовков
 * ответа панели — разбор ссылок их не содержит.
 */
fun NimboUpdateIosProfileMeta(
    title: String?,
    trafficLabel: String,
    expiryLabel: String,
    updatedLabel: String,
    announce: String
) {
    iosUiState.value = iosUiState.value.copy(
        activeProfileName = title?.takeIf { it.isNotBlank() } ?: iosUiState.value.activeProfileName,
        profileTrafficLabel = trafficLabel,
        profileExpiryLabel = expiryLabel,
        profileUpdatedLabel = updatedLabel,
        profileAnnounce = announce
    )
}

/** Real provider data, kept separate from the original Swift bridge signature. */
fun NimboUpdateIosSubscriptionDetails(usedTraffic: Long, totalTraffic: Long, supportUrl: String?, websiteUrl: String?) {
    iosUiState.value = iosUiState.value.copy(
        profileTrafficUsed = usedTraffic.coerceAtLeast(0),
        profileTrafficTotal = totalTraffic.coerceAtLeast(0),
        supportUrl = supportUrl?.takeIf { it.isNotBlank() },
        websiteUrl = websiteUrl?.takeIf { it.isNotBlank() }
    )
}

fun NimboUpdateIosConnectionDuration(label: String) {
    iosUiState.value = iosUiState.value.copy(connectionDuration = label)
    notifyIosHomeMap()
}

/**
 * Показания туннеля приходят отдельной функцией: подпись
 * [NimboUpdateIosUiState] трогать нельзя, иначе ломается вызов из Swift.
 */
fun NimboUpdateIosMetrics(
    uploadSpeed: Long,
    downloadSpeed: Long,
    uploadTotal: Long,
    downloadTotal: Long,
    uploadSamples: List<Long>,
    downloadSamples: List<Long>,
    memoryMb: Int,
    memorySamples: List<Int>,
    durationLabel: String?
) {
    val count = minOf(uploadSamples.size, downloadSamples.size)
    val samples = (0 until count).map { index ->
        NimboSpeedSample(upload = uploadSamples[index], download = downloadSamples[index])
    }
    val current = iosUiState.value
    iosUiState.value = current.copy(
        uploadSpeed = uploadSpeed,
        downloadSpeed = downloadSpeed,
        uploadTotal = uploadTotal,
        downloadTotal = downloadTotal,
        speedSamples = samples,
        memoryMb = memoryMb,
        memorySamples = memorySamples,
        connectionDuration = durationLabel ?: current.connectionDuration
    )
    notifyIosHomeMap()
}


private val iosUiState = mutableStateOf(NimboUiState())

fun NimboGamingBaseline(milliseconds: Int) {
    iosUiState.value = iosUiState.value.copy(gamingBaseline = milliseconds.takeUnless { it == -2 })
}

fun NimboGamingSample(milliseconds: Int) {
    val state = iosUiState.value
    iosUiState.value = state.copy(gamingSamples = if (milliseconds == 0) emptyList()
        else (state.gamingSamples + milliseconds).takeLast(20))
}

fun NimboUpdateIosSubscriptionRefreshing(refreshing: Boolean) {
    iosUiState.value = iosUiState.value.copy(profileRefreshing = refreshing)
}


fun NimboUpdateIosTrafficTelemetry(telemetryJson: String?, sessionAvailable: Boolean, activeAdBlockingEnabled: Boolean?) {
    val snapshot = NimboTelemetryDecoder.decode(telemetryJson)
    iosUiState.value = iosUiState.value.copy(
        routeTraffic = snapshot?.routeTraffic,
        tcpConnections = snapshot?.tcpConnections,
        udpConnections = snapshot?.udpConnections,
        sessionAvailable = sessionAvailable,
        activeAdBlockingEnabled = activeAdBlockingEnabled
    )
}

fun NimboClearIosTrafficTelemetry() {
    iosUiState.value = iosUiState.value.copy(routeTraffic = null, tcpConnections = null,
        udpConnections = null, sessionAvailable = null, activeAdBlockingEnabled = null)
}

fun NimboResetIosMetrics() {
    NimboClearIosTrafficTelemetry()
    iosUiState.value = iosUiState.value.copy(uploadSpeed = 0, downloadSpeed = 0,
        uploadTotal = 0, downloadTotal = 0, speedSamples = emptyList(), connectionDuration = "")
}
private val iosJson = Json { ignoreUnknownKeys = true }

/** A VPN transition keeps the already loaded profile, pings and subscription metadata. */
fun NimboUpdateIosConnectionState(vpnState: String, errorCode: String?, errorMessage: String?) {
    iosUiState.value = iosUiState.value.copy(
        vpnState = vpnState,
        errorCode = errorCode,
        errorMessage = errorMessage
    )
    notifyIosHomeMap()
}

fun NimboUpdateIosUiState(
    vpnState: String,
    errorCode: String?,
    errorMessage: String?,
    activeProfileName: String,
    activeServerName: String,
    serverCount: Int,
    profileCount: Int,
    deviceName: String,
    systemName: String,
    appVersion: String,
    profileJson: String?,
    activeServerId: String?
) {
    val normalizedProfile = profileJson
        ?.let { runCatching { iosJson.decodeFromString<NormalizedSubscription>(it) }.getOrNull() }
    val servers = normalizedProfile?.servers.orEmpty().map { server ->
        NimboServerUi(
            id = server.id,
            name = server.name,
            protocol = server.protocol,
            transport = server.transport,
            security = server.security,
            selected = server.id == activeServerId,
            ping = iosPings.value[server.id],
            pingInProgress = server.id in iosPendingPingIds.value,
            description = server.description
        )
    }
    val selectedServer = servers.firstOrNull { it.selected } ?: servers.firstOrNull()
    // Refresh profile/presentation without discarding live metrics or an available update.
    iosUiState.value = iosUiState.value.copy(
        vpnState = vpnState,
        errorCode = errorCode,
        errorMessage = errorMessage,
        activeProfileName = normalizedProfile?.title ?: activeProfileName,
        activeServerName = selectedServer?.name ?: activeServerName,
        serverCount = normalizedProfile?.servers?.size ?: serverCount,
        profileCount = if (normalizedProfile != null) 1 else profileCount,
        deviceName = deviceName,
        systemName = systemName,
        appVersion = appVersion,
        activeServerId = selectedServer?.id ?: activeServerId,
        servers = servers,
        supportUrl = null,
        websiteUrl = null,
        favoriteServerIds = iosFavorites.value,
        dashboardZone = NSCalendar.currentCalendar.timeZone.name,
        pings = iosPings.value,
        pingInProgress = iosPingInProgress.value,
        sessions = iosSessions.value,
        routingBypassLocal = loadRoutingFlag("bypassLocal", true),
        routingSniffing = loadRoutingFlag("sniffing", true),
        adBlockingEnabled = loadRoutingFlag("adBlocking", false),
        routingDns = loadRoutingValue("dns", "cloudflare"),
        pingOnLaunch = appearanceFlag("pingOnLaunch", true),
        pingAfterRefresh = appearanceFlag("pingAfterRefresh", true),
        refreshOnLaunch = appearanceFlag("refreshOnLaunch", false),
        appearance = loadAppearance(),
        seasonalHintVisible = seasonalHintVisible(),
        backgroundStyle = 0,
        backgroundPalette = 0,
        backgroundMotion = motionAllowed(),
        navIconMotion = motionAllowed() && appearanceFlag("navIconMotion", true),
        showSpeedWidget = appearanceFlag("showSpeedWidget", true),
        showMemoryWidget = appearanceFlag("showMemoryWidget", true),
        settingsAdvanced = appearanceFlag("settingsAdvanced", false),
        elementStyle = "glass",
        serverSort = appearanceText("serverSort", "subscription"),
        favoritesFirst = appearanceFlag("favoritesFirst", true),
        groupServersByCategory = appearanceFlag("groupServersByCategory", false),
        connectStyle = appearanceText("connectStyle", "compact").takeIf { it in setOf("classic", "compact") } ?: "classic",
        homeLayout = loadHomeLayout(),
        homeWidgets = loadHomeWidgets(),
        homeWidgetSizes = loadHomeWidgetSizes(),
        homeWidgetLayoutMode = loadHomeWidgetLayoutMode(),
        homeWidgetDensity = loadHomeWidgetDensity(),
        homeMapGlobe = loadHomeMapGlobe(),
        statusParticles = false,
        pingProtocol = normalizePingProtocol(pingText("protocol", "nimbo")),
        pingDisplay = normalizePingDisplay(pingText("display", "numeric")),
        pingTimeoutMs = pingInt("timeoutMs", 3000).coerceIn(1000, 10000),
        pingUrl = pingText("url", DefaultPingUrl),
        modules = loadModules(),
        routingProfiles = loadRoutingProfiles(),
        routingProfileId = activeRoutingProfileId(),
        notifications = loadNotifications(),
        updateChannel = NimboIosUpdateChannel(),
        updateNotify = NimboIosUpdateNotify(),
        updateShowNotes = NimboIosUpdateShowNotes()
    )
    notifyIosHomeMap()
}

/** Замеры задержки: приходят из Swift, там их считает NimboPingService. */
private val iosPings = mutableStateOf<Map<String, Int>>(emptyMap())
private val iosPingInProgress = mutableStateOf(false)
private val iosPendingPingIds = mutableStateOf<Set<String>>(emptySet())

/** Start only the requested rows; a completed row must not spin until the batch ends. */
fun NimboBeginIosPings(serverIds: List<String>) {
    iosPings.value = invalidatingPingIds(iosPings.value, serverIds.toSet())
    persistIosPings()
    iosPendingPingIds.value = serverIds.toSet()
    NimboUpdateIosPings(emptyList(), emptyList(), serverIds.isNotEmpty())
}

/** Measurements belong to one observed network/VPN context, not the subscription forever. */
fun NimboClearIosPings() {
    iosPings.value = emptyMap()
    iosPendingPingIds.value = emptySet()
    persistIosPings()
    NimboUpdateIosPings(emptyList(), emptyList(), false)
}

private fun persistIosPings() {
    if (iosPings.value.isEmpty()) NSUserDefaults.standardUserDefaults.removeObjectForKey(PingResultsKey)
    else NSUserDefaults.standardUserDefaults.setObject(iosJson.encodeToString(iosPings.value), PingResultsKey)
}

fun NimboUpdateIosPings(serverIds: List<String>, values: List<Int>, inProgress: Boolean) {
    val count = minOf(serverIds.size, values.size)
    iosPendingPingIds.value = remainingPingIds(iosPendingPingIds.value, serverIds.take(count), inProgress)
    if (count > 0) {
        val merged = iosPings.value.toMutableMap()
        for (index in 0 until count) {
            merged[serverIds[index]] = values[index]
        }
        iosPings.value = merged
        // Замеры нужны и за пределами экрана: по ним отбираются узлы для
        // балансировщика, а собирается он в Swift при передаче конфигурации.
        persistIosPings()
    }
    iosPingInProgress.value = inProgress
    val current = iosUiState.value
    iosUiState.value = current.copy(
        pings = iosPings.value,
        pingInProgress = inProgress,
        servers = current.servers.map { server ->
            server.copy(
                ping = iosPings.value[server.id],
                pingInProgress = server.id in iosPendingPingIds.value
            )
        }
    )
    notifyIosHomeMap()
}

/** Завершённые сессии: считает их приложение, ядро статистики не отдаёт. */
private val iosSessions = mutableStateOf<List<NimboSessionUi>>(emptyList())

fun NimboUpdateIosSessions(
    startedAt: List<String>,
    durations: List<String>,
    downloads: List<Long>,
    uploads: List<Long>
) {
    val count = minOf(startedAt.size, durations.size, downloads.size, uploads.size)
    iosSessions.value = (0 until count).map { index ->
        NimboSessionUi(
            startedAt = startedAt[index],
            duration = durations[index],
            download = downloads[index],
            upload = uploads[index]
        )
    }
    iosUiState.value = iosUiState.value.copy(sessions = iosSessions.value)
}

/** Текущая вкладка: её задаёт системная панель из SwiftUI. */
private val iosScreen = mutableStateOf(NimboScreen.HOME)

fun NimboSetIosScreen(wireName: String) {
    iosScreen.value = NimboScreen.fromWireName(wireName)
}

fun NimboCurrentIosScreen(): String = iosScreen.value.wireName

fun NimboSetIosTopClearance(points: Double) {
    if (points.isFinite()) iosUiState.value = iosUiState.value.copy(nativeTopClearance = points.coerceIn(0.0, 150.0).toFloat())
}

fun NimboSetIosBottomClearance(points: Double) {
    if (points.isFinite()) iosUiState.value = iosUiState.value.copy(nativeBottomClearance = points.coerceIn(0.0, 300.0).toFloat())
}

fun NimboComposeViewController(screenName: String): UIViewController =
    ComposeUIViewController {
        NimboSharedScreen(
            screen = NimboScreen.fromWireName(screenName),
            showBottomBar = false,
            externalScreen = iosScreen.value,
            state = iosUiState.value,
            actions = NimboUiActions(
                onFlowVisibility = { visible ->
                    postIosAction("com.nimbo.action.flow-visible", if (visible) "1" else "0")
                },
                onToggleVpn = { postIosAction(ToggleVpnAction) },
                onAddProfile = { postIosAction(AddProfileAction) },
                onCreateWarp = { postIosAction("com.nimbo.action.create-warp") },
                onServerBenchmark = ::measureIosServer,
                onRefreshProfile = { postIosAction(RefreshProfileAction) },
                onOpenProfileSettings = { postIosAction(ProfileSettingsAction) },
                onSelectServer = { postIosAction(SelectServerAction, it) },
                onSaveAppRule = { postIosAction(SaveAppRuleAction, it) },
                onOpenDiagnostics = { postIosAction(DiagnosticsAction) },
                onOpenNetworkCheck = { postIosAction(NetworkCheckAction) },
                onOpenAbout = { postIosAction(AboutAction) },
                onOpenSystemSettings = { postIosAction(SystemSettingsAction) },
                onOpenCoreSettings = { postIosAction(OpenCoreSettingsAction) },
                onOpenOnDemandSettings = { postIosAction("com.nimbo.action.on-demand-settings") },
                onOpenUrl = { postIosAction(OpenUrlAction, it) },
                onToggleFavorite = { toggleFavoriteServer(it) },
                onPingServer = { postIosAction(PingServerAction, it) },
                onGamingBaseline = { postIosAction("com.nimbo.action.gaming-baseline") },
                onPingAll = { postIosAction(PingAllAction) },
                onConnectFastest = { postIosAction(ConnectFastestAction) },
                onImportSubscription = { postIosAction(ImportSubscriptionAction, it) },
                onImportClipboard = { postIosAction(ImportClipboardAction) },
                onImportFile = { postIosAction(ImportFileAction) },
                onScanQr = { postIosAction(ScanQrAction) },
                onSetRouting = { key, value -> applyRoutingChange(key, value) },
                onSetAdBlocking = { enabled -> applyRoutingChange("adBlocking", enabled.toString()) },
                onSetAppearance = { key, value -> applyAppearanceChange(key, value) },
                onDismissSeasonalHint = { dismissSeasonalHint() },
                onSetPing = { key, value -> applyPingChange(key, value) },
                onSaveModule = { id, name, text -> saveModule(id, name, text) },
                onToggleModule = { toggleModule(it) },
                onDeleteModule = { deleteModule(it) },
                onCopyText = { postIosAction(CopyTextAction, it) },
                // Имя и текст уходят одной строкой: у уведомления один объект,
                // а разделитель переводом строки в имени встретиться не может.
                onExportModule = { name, text -> postIosAction(ExportModuleAction, name + "\n" + text) },
                onSelectRoutingProfile = { selectRoutingProfile(it) },
                onSaveRoutingProfile = { saveRoutingProfile(it) },
                onResetRoutingProfiles = { resetRoutingProfiles() },
                onDismissToast = { NimboDismissIosToast() },
                onDeleteNotification = { deleteNotification(it) },
                onClearNotifications = { clearNotifications() },
                onOpenUpdate = { postIosAction(OpenUpdateAction) },
                onCheckUpdate = { postIosAction(CheckUpdateAction) },
                onDownloadUpdate = { postIosAction(DownloadUpdateAction) },
                onSetUpdate = { key, value -> applyUpdateChange(key, value) },
                onExportBackup = { postIosAction(ExportBackupAction) },
                onImportBackup = { postIosAction(ImportBackupAction) },
                onOpenSync = { postIosAction(OpenSyncAction) },
                onOpenScreen = { wireName ->
                    iosScreen.value = NimboScreen.fromWireName(wireName)
                    postIosAction(OpenScreenAction, wireName)
                }
            )
        )
    }

// Both ends are main-thread UI callbacks. Only IDs and the result cross the bridge.
private val pendingSpeed = mutableMapOf<String, kotlinx.coroutines.CompletableDeferred<ServerBenchmark>>()

private suspend fun measureIosServer(serverId: String): ServerBenchmark {
    val id = NSUUID().UUIDString
    val answer = kotlinx.coroutines.CompletableDeferred<ServerBenchmark>()
    pendingSpeed[id] = answer
    try {
        postIosAction("com.nimbo.action.benchmark", id + "\n" + serverId)
        return kotlinx.coroutines.withTimeoutOrNull(18_000L) { answer.await() }
            ?: ServerBenchmark(null, null)
    } finally {
        pendingSpeed.remove(id)
        if (!answer.isCompleted) postIosAction("com.nimbo.action.benchmark-cancel", id)
        answer.cancel()
    }
}

fun NimboCompleteIosBenchmark(requestId: String, latencyMs: Int, mbps: Double, unavailable: Boolean) {
    val speed = if (mbps.isFinite() && mbps > 0) (kotlin.math.round(mbps * 10) / 10).coerceAtLeast(.1) else null
    pendingSpeed.remove(requestId)?.complete(ServerBenchmark(latencyMs.takeIf { it >= 0 }, speed, unavailable))
}

private fun postIosAction(name: String, payload: String? = null) {
    NSNotificationCenter.defaultCenter.postNotificationName(name, payload)
}
