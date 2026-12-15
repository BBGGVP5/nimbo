package com.danila.nimbo.network

import com.danila.nimbo.vpn.HealthProxySession
import com.danila.nimbo.vpn.LocalProxyConfig
import org.json.JSONArray
import org.json.JSONObject

/** Build a private probe runtime from the exact node configuration, never the active VPN. */
internal object NodePingConfig {
    const val MAX_CONFIG_BYTES = 2 * 1024 * 1024
    private const val DENY = "nimbo-probe-deny"
    const val READINESS_TAG = "nimbo-internal-readiness"

    fun leastPingCandidates(source: String): Set<String> = runCatching {
        val root = JSONObject(source)
        XrayProbeRouting.project(root, root.getJSONObject("routing").getJSONArray("rules").getJSONObject(0))
            ?.leastPingTags.orEmpty()
    }.getOrDefault(emptySet())

    private fun selectedTags(outbounds: JSONArray, selector: JSONArray): Set<String> {
        val prefixes = (0 until selector.length()).map { selector.getString(it) }
        return (0 until outbounds.length()).map { outbounds.getJSONObject(it).optString("tag") }
            .filter { tag -> prefixes.any(tag::startsWith) }.toSet()
    }

    fun prepare(source: String, port: Int, session: HealthProxySession, readinessPort: Int? = null): String? = runCatching {
        require(port in 1..65535 && source.toByteArray().size <= MAX_CONFIG_BYTES)
        val original = JSONObject(source)
        val route = original.getJSONObject("routing").getJSONArray("rules").getJSONObject(0)
        val inboundTags = route.getJSONArray("inboundTag")
        require(inboundTags.length() == 1 && inboundTags.getString(0) == LocalProxyConfig.INBOUND_TAG)
        require(route.keys().asSequence().all { it in setOf("type", "inboundTag", "outboundTag", "balancerTag") })
        val outboundTag = route.optString("outboundTag").takeIf { it.isNotBlank() }
        val balancerTag = route.optString("balancerTag").takeIf { it.isNotBlank() }
        require((outboundTag != null) != (balancerTag != null))
        val outbounds = original.getJSONArray("outbounds")
        require((0 until outbounds.length()).none { outbounds.getJSONObject(it).optString("tag") == DENY })
        val projection = requireNotNull(XrayProbeRouting.project(original, route))
        val routing = JSONObject().put("rules", projection.rules)
        original.getJSONObject("routing").opt("domainStrategy")?.let { routing.put("domainStrategy", it) }
        if (projection.balancers.length() > 0) {
            for (i in 0 until projection.balancers.length()) {
                val copy = projection.balancers.getJSONObject(i)
                if (copy.optString("fallbackTag").isBlank()) copy.put("fallbackTag", DENY)
            }
            routing.put("balancers", projection.balancers)
        }
        val config = JSONObject().put("log", JSONObject().put("loglevel", "none"))
            .put("outbounds", JSONArray().put(JSONObject().put("tag", DENY).put("protocol", "blackhole")).apply {
                for (i in 0 until outbounds.length()) put(outbounds.getJSONObject(i))
            })
            .put("routing", routing)
            .put("inbounds", JSONArray().put(JSONObject()
                .put("tag", LocalProxyConfig.INBOUND_TAG).put("protocol", "http")
                .put("listen", LocalProxyConfig.HOST).put("port", port)))
        listOf("dns", "policy", "transport").forEach { key ->
            original.opt(key)?.let { config.put(key, it) }
        }
        // Explicit outbounds have no observer dependency: don't launch every subscription probe.
        if (projection.balancers.length() > 0) {
            val selected = (0 until projection.balancers.length()).flatMap {
                selectedTags(outbounds, projection.balancers.getJSONObject(it).getJSONArray("selector"))
            }.toSet()
            listOf("observatory", "burstObservatory").forEach { key ->
                original.optJSONObject(key)?.let { observer ->
                    val copy = JSONObject(observer.toString())
                    observer.optJSONArray("subjectSelector")?.let { selector ->
                        val needed = selectedTags(outbounds, selector).intersect(selected)
                        // Selectors are prefixes, not exact tags; narrow only if expansion is identical.
                        val narrowed = JSONArray(needed.sorted())
                        if (selectedTags(outbounds, narrowed) == needed) copy.put("subjectSelector", narrowed)
                    }
                    config.put(key, copy)
                }
            }
        }
        if (readinessPort != null) {
            require(readinessPort in 1..65535 && readinessPort != port && leastPingCandidates(source).isNotEmpty())
            require((0 until outbounds.length()).none { outbounds.getJSONObject(it).optString("tag") == READINESS_TAG })
            for (i in 0 until projection.balancers.length()) {
                val selector = projection.balancers.getJSONObject(i).getJSONArray("selector")
                require((0 until selector.length()).none { READINESS_TAG.startsWith(selector.getString(it)) })
            }
            listOf("observatory", "burstObservatory").forEach { key ->
                config.optJSONObject(key)?.optJSONArray("subjectSelector")?.let { subjects ->
                    require((0 until subjects.length()).none { READINESS_TAG.startsWith(subjects.getString(it)) })
                }
            }
            config.put("metrics", JSONObject().put("tag", READINESS_TAG)) // No unauthenticated metrics.listen.
            config.getJSONArray("inbounds").put(JSONObject().put("tag", READINESS_TAG).put("protocol", "http")
                .put("listen", LocalProxyConfig.HOST).put("port", readinessPort)
                .put("settings", JSONObject().put("allowTransparent", false).put("accounts", JSONArray().put(JSONObject()
                    .put("user", session.username).put("pass", session.password)))))
            routing.getJSONArray("rules").put(JSONObject().put("type", "field")
                .put("inboundTag", JSONArray().put(READINESS_TAG)).put("outboundTag", READINESS_TAG))
        }
        require(LocalProxyConfig.authenticateVerifiedRoute(config, session, outboundTag, balancerTag, port))
        config.toString()
    }.getOrNull()

    data class BatchEntry(val key: String, val configJson: String)
    data class BatchPlan(val configJson: String, val portByKey: Map<String, Int>)

    /** Build one multi-inbound Xray runtime config for direct single-node probes. */
    fun prepareBatch(entries: List<BatchEntry>, ports: List<Int>, session: HealthProxySession): BatchPlan? {
        if (entries.size < 2 || entries.size != ports.size) return null
        val inbounds = JSONArray()
        val outbounds = JSONArray().put(JSONObject().put("tag", DENY).put("protocol", "blackhole"))
        val rules = JSONArray()
        val portByKey = LinkedHashMap<String, Int>()
        var sharedDns: Any? = null
        var sharedPolicy: Any? = null
        var sharedTransport: Any? = null

        entries.forEachIndexed { idx, entry ->
            val port = ports[idx]
            if (port !in 1..65535 || portByKey.containsKey(entry.key)) return@forEachIndexed
            // Only pack direct single-outbound probes into a shared batch; balancer configs run isolated.
            if (leastPingCandidates(entry.configJson).isNotEmpty()) return@forEachIndexed
            val preparedStr = prepare(entry.configJson, port, session, readinessPort = null) ?: return@forEachIndexed
            val prepared = runCatching { JSONObject(preparedStr) }.getOrNull() ?: return@forEachIndexed
            val routingObj = prepared.optJSONObject("routing") ?: return@forEachIndexed
            if (routingObj.optJSONArray("balancers")?.let { it.length() > 0 } == true) return@forEachIndexed
            val itemInbounds = prepared.optJSONArray("inbounds") ?: return@forEachIndexed
            val inbound = itemInbounds.optJSONObject(0) ?: return@forEachIndexed
            val itemOutbounds = prepared.optJSONArray("outbounds") ?: return@forEachIndexed
            val itemRules = routingObj.optJSONArray("rules") ?: return@forEachIndexed

            val suffix = "__b$idx"
            val renamedTags = HashMap<String, String>()
            val stagedOutbounds = ArrayList<JSONObject>()
            for (i in 0 until itemOutbounds.length()) {
                val out = JSONObject(itemOutbounds.getJSONObject(i).toString())
                val tag = out.optString("tag")
                if (tag == DENY || tag.isBlank()) continue
                val nextTag = "$tag$suffix"
                renamedTags[tag] = nextTag
                out.put("tag", nextTag)
                stagedOutbounds += out
            }
            if (stagedOutbounds.isEmpty()) return@forEachIndexed
            for (out in stagedOutbounds) {
                val sockopt = out.optJSONObject("streamSettings")?.optJSONObject("sockopt")
                val dialer = sockopt?.optString("dialerProxy").orEmpty()
                if (dialer.isNotBlank() && renamedTags.containsKey(dialer)) {
                    sockopt?.put("dialerProxy", renamedTags[dialer])
                }
                outbounds.put(out)
            }

            val inTag = "probe-in-$idx"
            val inCopy = JSONObject(inbound.toString()).put("tag", inTag)
            inbounds.put(inCopy)

            for (r in 0 until itemRules.length()) {
                val rule = JSONObject(itemRules.getJSONObject(r).toString())
                rule.put("inboundTag", JSONArray().put(inTag))
                val outTag = rule.optString("outboundTag")
                if (outTag.isNotBlank() && outTag != DENY) {
                    val mapped = renamedTags[outTag] ?: return@forEachIndexed
                    rule.put("outboundTag", mapped)
                }
                rules.put(rule)
            }

            if (sharedDns == null) sharedDns = prepared.opt("dns")
            if (sharedPolicy == null) sharedPolicy = prepared.opt("policy")
            if (sharedTransport == null) sharedTransport = prepared.opt("transport")
            portByKey[entry.key] = port
        }

        if (portByKey.size < 2) return null
        val root = JSONObject()
            .put("log", JSONObject().put("loglevel", "none"))
            .put("inbounds", inbounds)
            .put("outbounds", outbounds)
            .put("routing", JSONObject().put("rules", rules))
        sharedDns?.let { root.put("dns", it) }
        sharedPolicy?.let { root.put("policy", it) }
        sharedTransport?.let { root.put("transport", it) }
        return BatchPlan(root.toString(), portByKey)
    }
}
