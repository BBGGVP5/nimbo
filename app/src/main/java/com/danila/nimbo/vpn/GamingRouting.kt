package com.danila.nimbo.vpn

import com.danila.nimbo.shared.routing.NimboGamingRouting
import org.json.JSONArray
import org.json.JSONObject

/** Only the in-memory TUN config is changed. Health probes use their own inbound. */
internal object GamingRouting {
    private val fallbackFields = setOf("type", "ruleTag", "network", "port", "inboundTag", "outboundTag", "balancerTag")

    private fun isFallback(rule: JSONObject): Boolean {
        if (rule.keys().asSequence().any { it !in fallbackFields }) return false
        if (rule.optString("outboundTag") == "block") return false
        if (rule.optString("port") !in setOf("", "0-65535", "1-65535")) return false
        val tags = rule.optJSONArray("inboundTag") ?: return !rule.has("inboundTag")
        return (0 until tags.length()).any { tags.optString(it) == "tun-in" }
    }

    fun applyTo(config: JSONObject) {
        val routing = config.getJSONObject("routing")
        val rules = routing.getJSONArray("rules")
        val position = (0 until rules.length()).firstOrNull { isFallback(rules.getJSONObject(it)) } ?: rules.length()
        val updated = JSONArray()
        for (i in 0 until position) updated.put(rules.getJSONObject(i))
        fun direct(key: String, values: List<String>) {
            updated.put(JSONObject().put("type", "field").put("inboundTag", JSONArray().put("tun-in"))
                .put(key, JSONArray(values)).put("outboundTag", "direct"))
        }
        direct("domain", NimboGamingRouting.domains)
        direct("ip", NimboGamingRouting.ips)
        for (i in position until rules.length()) updated.put(rules.getJSONObject(i))
        routing.put("rules", updated)

        val inbounds = config.optJSONArray("inbounds") ?: return
        for (i in 0 until inbounds.length()) {
            val inbound = inbounds.optJSONObject(i) ?: continue
            if (inbound.optString("tag") != "tun-in" || inbound.optJSONObject("sniffing")?.optBoolean("enabled") == true) continue
            inbound.put("sniffing", JSONObject().put("enabled", true).put("routeOnly", true)
                .put("destOverride", JSONArray(listOf("http", "tls", "quic"))))
        }
    }
}
