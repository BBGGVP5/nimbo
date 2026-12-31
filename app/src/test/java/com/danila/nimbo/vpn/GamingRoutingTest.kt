package com.danila.nimbo.vpn

import com.danila.nimbo.shared.routing.NimboBuiltinRoutingProfiles
import com.danila.nimbo.shared.routing.NimboRoutingProfileRules
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class GamingRoutingTest {
    @Test fun gamingPreservesBlockAndProbeWhileCoveringBalancer() {
        val config = JSONObject("""{
            "inbounds":[{"tag":"tun-in"},{"tag":"probe"}],
            "routing":{"rules":[
                {"type":"field","domain":["domain:blocked.ru"],"outboundTag":"block"},
                {"type":"field","inboundTag":["probe"],"outboundTag":"proxy"},
                {"type":"field","network":"tcp,udp","balancerTag":"auto"}
            ]}
        }""")
        GamingRouting.applyTo(config)
        val rules = config.getJSONObject("routing").getJSONArray("rules")
        assertEquals("block", rules.getJSONObject(0).getString("outboundTag"))
        assertEquals("proxy", rules.getJSONObject(1).getString("outboundTag"))
        assertEquals("direct", rules.getJSONObject(2).getString("outboundTag"))
        assertEquals("tun-in", rules.getJSONObject(2).getJSONArray("inboundTag").getString(0))
        assertEquals("domain:ru", rules.getJSONObject(2).getJSONArray("domain").getString(0))
        assertEquals("geoip:ru", rules.getJSONObject(3).getJSONArray("ip").getString(0))
        assertEquals("auto", rules.getJSONObject(4).getString("balancerTag"))
        val inbounds = config.getJSONArray("inbounds")
        assertTrue(inbounds.getJSONObject(0).getJSONObject("sniffing").getBoolean("routeOnly"))
        assertFalse(inbounds.getJSONObject(1).has("sniffing"))
    }

    @Test fun sharedSessionDoesNotChangeTheSavedProfile() {
        val profile = NimboBuiltinRoutingProfiles.defaults().first().copy(
            blockSites = listOf("domain:blocked.ru"), proxySites = listOf("domain:forced.ru"))
        val ordinary = NimboRoutingProfileRules.rules(profile)
        val gaming = NimboRoutingProfileRules.rules(profile, gaming = true)
        assertEquals(ordinary.dropLast(1), gaming.dropLast(3))
        assertEquals(ordinary.last(), gaming.last())
        assertTrue(gaming.last().catchAll)
        val direct = gaming[gaming.size - 3]
        assertEquals("direct", direct.outboundTag)
        assertTrue(direct.domains.containsAll(listOf("domain:ru", "domain:vk.com", "domain:xn--p1ai")))
        assertEquals(listOf("geoip:ru"), gaming[gaming.size - 2].ips)
        assertEquals(ordinary, NimboRoutingProfileRules.rules(profile))
    }
}
