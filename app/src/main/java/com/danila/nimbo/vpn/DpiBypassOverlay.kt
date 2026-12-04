package com.danila.nimbo.vpn

import com.danila.nimbo.model.Server
import com.danila.nimbo.utils.PreferencesManager
import org.json.JSONArray
import org.json.JSONObject

data class BypassStrategyPreset(
    val id: String,
    val labelRu: String,
    val labelEn: String,
    val packets: String,
    val length: String,
    val interval: String
)

/**
 * Runtime overlay for Discord & YouTube DPI bypass (direct without spending VPN traffic)
 * and Gemini domain routing through the active VPN outbound.
 * Also builds standalone local Xray TUN config when no remote VPN server is connected.
 */
object DpiBypassOverlay {
    const val LOCAL_BYPASS_PROTOCOL = "dpi_bypass"
    const val LOCAL_BYPASS_UUID = "local-dpi-bypass"
    const val DIRECT_DPI_BYPASS_TAG = "direct-dpi-bypass"

    val YT_DISCORD_DOMAINS = listOf(
        "domain:youtube.com",
        "domain:youtu.be",
        "domain:googlevideo.com",
        "domain:ytimg.com",
        "domain:ggpht.com",
        "domain:yt3.ggpht.com",
        "domain:youtubei.googleapis.com",
        "domain:youtube-nocookie.com",
        "domain:discord.com",
        "domain:discordapp.com",
        "domain:discord.gg",
        "domain:discordapp.net",
        "domain:discord.media",
        "domain:discordstatus.com",
        "domain:discord-attachments-uploads-prd.storage.googleapis.com"
    )

    val GEMINI_DOMAINS = listOf(
        "domain:gemini.google.com",
        "domain:aistudio.google.com",
        "domain:generativelanguage.googleapis.com",
        "domain:alkalimakersuite-pa.clients6.google.com",
        "domain:proactivebackend-pa.googleapis.com",
        "domain:bard.google.com",
        "domain:notebooklm.google.com"
    )

    val STRATEGIES = listOf(
        BypassStrategyPreset(
            id = "xray_fragment_tls",
            labelRu = "Встроенный · TLS Hello (100-200)",
            labelEn = "Built-in · TLS Hello (100-200)",
            packets = "tlshello",
            length = "100-200",
            interval = "10-20"
        ),
        BypassStrategyPreset(
            id = "xray_fragment_short",
            labelRu = "Встроенный · Короткий TLS (20-50)",
            labelEn = "Built-in · Short TLS (20-50)",
            packets = "tlshello",
            length = "20-50",
            interval = "5-15"
        ),
        BypassStrategyPreset(
            id = "xray_fragment_split13",
            labelRu = "Встроенный · TCP 1-3 + TLS Split",
            labelEn = "Built-in · TCP 1-3 + TLS Split",
            packets = "1-3",
            length = "10-30",
            interval = "5-15"
        ),
        BypassStrategyPreset(
            id = "xray_fragment_aggressive",
            labelRu = "Встроенный · Агрессивный (1-5)",
            labelEn = "Built-in · Aggressive (1-5)",
            packets = "1-5",
            length = "8-20",
            interval = "2-8"
        ),
        BypassStrategyPreset(
            id = "xray_fragment_direct",
            labelRu = "Встроенный · Прямой обход (без фрагм.)",
            labelEn = "Built-in · Direct split (no fragment)",
            packets = "",
            length = "",
            interval = ""
        )
    )

    fun strategyById(id: String?): BypassStrategyPreset {
        val normalized = id?.trim()?.lowercase().orEmpty()
        return STRATEGIES.firstOrNull { it.id == normalized } ?: STRATEGIES.first()
    }

    fun isLocalBypassServer(server: Server?): Boolean =
        server?.protocol?.trim()?.equals(LOCAL_BYPASS_PROTOCOL, ignoreCase = true) == true

    fun localBypassServer(): Server = Server(
        name = "Discord · YouTube (DPI)",
        host = "127.0.0.1",
        port = 0,
        uuid = LOCAL_BYPASS_UUID,
        protocol = LOCAL_BYPASS_PROTOCOL
    )

    fun buildStandaloneBypassConfig(strategyId: String?, mtu: Int = 1400): JSONObject {
        val strategy = strategyById(strategyId)
        val inbounds = JSONArray().apply {
            put(
                JSONObject()
                    .put("tag", "tun-in")
                    .put("protocol", "tun")
                    .put("settings", JSONObject().put("name", "tun0").put("mtu", mtu))
                    .put(
                        "sniffing",
                        JSONObject()
                            .put("enabled", true)
                            .put("routeOnly", true)
                            .put("destOverride", JSONArray(listOf("http", "tls", "quic")))
                    )
            )
            LocalProxyConfig.ensureInbound(this)
        }
        val outbounds = JSONArray().apply {
            put(buildBypassOutbound(strategy))
            put(
                JSONObject()
                    .put("tag", "direct")
                    .put("protocol", "freedom")
                    .put("settings", JSONObject().put("domainStrategy", "UseIP"))
            )
            put(JSONObject().put("tag", "block").put("protocol", "blackhole"))
        }
        val rules = JSONArray().apply {
            put(
                JSONObject()
                    .put("type", "field")
                    .put("inboundTag", JSONArray().put("tun-in"))
                    .put("domain", JSONArray(YT_DISCORD_DOMAINS))
                    .put("outboundTag", DIRECT_DPI_BYPASS_TAG)
            )
            put(
                JSONObject()
                    .put("type", "field")
                    .put("inboundTag", JSONArray().put("tun-in"))
                    .put("outboundTag", "direct")
            )
        }
        return JSONObject()
            .put("log", JSONObject().put("loglevel", "warning"))
            .put("dns", JSONObject().put("servers", JSONArray(listOf("1.1.1.1", "8.8.8.8"))))
            .put("inbounds", inbounds)
            .put("outbounds", outbounds)
            .put(
                "routing",
                JSONObject()
                    .put("domainStrategy", "IPIfNonMatch")
                    .put("rules", rules)
            )
    }

    fun applyOverlay(
        config: JSONObject,
        prefs: PreferencesManager,
        standaloneOnly: Boolean = false
    ): JSONObject {
        val bypassEnabled = standaloneOnly || prefs.bypassYtDiscord
        val geminiEnabled = !standaloneOnly && prefs.geminiRoutingEnabled
        if (!bypassEnabled && !geminiEnabled) return config

        val effective = JSONObject(config.toString())
        ensureTunSniffing(effective)

        val prependedRules = mutableListOf<JSONObject>()
        if (bypassEnabled) {
            val strategy = strategyById(prefs.bypassStrategy)
            upsertBypassOutbound(effective, strategy)
            prependedRules += JSONObject()
                .put("type", "field")
                .put("inboundTag", JSONArray().put("tun-in"))
                .put("domain", JSONArray(YT_DISCORD_DOMAINS))
                .put("outboundTag", DIRECT_DPI_BYPASS_TAG)
        }

        if (geminiEnabled) {
            val (proxyTag, balancerTag) = resolvePreferredProxyTarget(effective)
            if (proxyTag != null || balancerTag != null) {
                val rule = JSONObject()
                    .put("type", "field")
                    .put("inboundTag", JSONArray().put("tun-in"))
                    .put("domain", JSONArray(GEMINI_DOMAINS))
                if (proxyTag != null) {
                    rule.put("outboundTag", proxyTag)
                } else if (balancerTag != null) {
                    rule.put("balancerTag", balancerTag)
                }
                prependedRules += rule
            }
        }

        if (prependedRules.isNotEmpty()) {
            val routing = effective.optJSONObject("routing")
                ?: JSONObject().also { effective.put("routing", it) }
            val existingRules = routing.optJSONArray("rules") ?: JSONArray()
            val updated = JSONArray()
            prependedRules.forEach { updated.put(it) }
            for (i in 0 until existingRules.length()) {
                val rule = existingRules.optJSONObject(i)
                val existingTag = rule?.optString("outboundTag").orEmpty()
                if (existingTag == DIRECT_DPI_BYPASS_TAG) continue
                updated.put(existingRules.get(i))
            }
            routing.put("rules", updated)
        }

        return effective
    }

    private fun buildBypassOutbound(strategy: BypassStrategyPreset): JSONObject {
        val settings = JSONObject().put("domainStrategy", "UseIP")
        if (strategy.packets.isNotBlank()) {
            settings.put(
                "fragment",
                JSONObject()
                    .put("packets", strategy.packets)
                    .put("length", strategy.length)
                    .put("interval", strategy.interval)
            )
        }
        return JSONObject()
            .put("tag", DIRECT_DPI_BYPASS_TAG)
            .put("protocol", "freedom")
            .put("settings", settings)
            .put(
                "streamSettings",
                JSONObject().put("sockopt", JSONObject().put("tcpNoDelay", true))
            )
    }

    private fun upsertBypassOutbound(config: JSONObject, strategy: BypassStrategyPreset) {
        val outbounds = config.optJSONArray("outbounds")
            ?: JSONArray().also { config.put("outbounds", it) }
        val built = buildBypassOutbound(strategy)
        for (i in 0 until outbounds.length()) {
            val existing = outbounds.optJSONObject(i) ?: continue
            if (existing.optString("tag") == DIRECT_DPI_BYPASS_TAG) {
                outbounds.put(i, built)
                return
            }
        }
        outbounds.put(built)
    }

    private fun ensureTunSniffing(config: JSONObject) {
        val inbounds = config.optJSONArray("inbounds") ?: return
        for (i in 0 until inbounds.length()) {
            val inbound = inbounds.optJSONObject(i) ?: continue
            if (inbound.optString("protocol") == "tun") {
                inbound.put(
                    "sniffing",
                    JSONObject()
                        .put("enabled", true)
                        .put("routeOnly", true)
                        .put("destOverride", JSONArray(listOf("http", "tls", "quic")))
                )
            }
        }
    }

    private fun resolvePreferredProxyTarget(config: JSONObject): Pair<String?, String?> {
        val outbounds = config.optJSONArray("outbounds")
        val skipProtocols = setOf("freedom", "blackhole", "dns", "loopback")
        var fallbackTag: String? = null
        if (outbounds != null) {
            for (i in 0 until outbounds.length()) {
                val ob = outbounds.optJSONObject(i) ?: continue
                val protocol = ob.optString("protocol").trim().lowercase()
                val tag = ob.optString("tag").trim()
                if (tag.isBlank() || protocol in skipProtocols) continue
                if (tag == "proxy") return "proxy" to null
                if (fallbackTag == null) fallbackTag = tag
            }
        }
        val balancers = config.optJSONObject("routing")?.optJSONArray("balancers")
        val balancerTag = if (balancers != null && balancers.length() > 0) {
            balancers.optJSONObject(0)?.optString("tag")?.takeIf { it.isNotBlank() }
        } else {
            null
        }
        return if (fallbackTag != null) fallbackTag to null else null to balancerTag
    }
}
