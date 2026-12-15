package com.danila.nimbo.network

import android.service.quicksettings.Tile
import com.danila.nimbo.model.Server
import com.danila.nimbo.service.VpnTilePresentation
import com.danila.nimbo.vpn.SmartFailoverPolicy
import com.danila.nimbo.vpn.VpnRecoveryStatus
import com.danila.nimbo.vpn.VpnState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ServersV2AndFailoverTest {

    private fun sampleServer(
        name: String,
        host: String = "example.com",
        port: Int = 443,
        protocol: String = "vless",
        ping: Int? = null,
        network: String? = "tcp",
        security: String? = "reality",
        sni: String? = "yahoo.com"
    ) = Server(
        name = name,
        host = host,
        port = port,
        uuid = "11111111-1111-1111-1111-111111111111",
        protocol = protocol,
        network = network,
        security = security,
        sni = sni,
        ping = ping
    )

    @Test
    fun failover_prefersSameCategoryAndLowestPing_skippingCurrentAndFailed() {
        val current = sampleServer("Россия · Без рекламы 1", host = "ru1.example.com", ping = 45)
        val fasterRegular = sampleServer("Нидерланды 1", host = "nl1.example.com", ping = 18)
        val adblockFailed = sampleServer("Россия · Без рекламы 2", host = "ru2.example.com", ping = 20)
        val adblockBackup = sampleServer("Германия · AdBlock", host = "de1.example.com", ping = 52)
        val adblockSlow = sampleServer("Финляндия · Без рекламы", host = "fi1.example.com", ping = 110)

        val picked = SmartFailoverPolicy.pickFailoverCandidate(
            current = current,
            candidates = listOf(current, fasterRegular, adblockFailed, adblockBackup, adblockSlow),
            favoriteKeys = emptySet(),
            failedKeys = setOf(adblockFailed.pingKey())
        )

        assertNotNull(picked)
        assertEquals("Германия · AdBlock", picked?.name)
    }

    @Test
    fun failover_fallsBackToAnyCandidateWithoutPingWhenAllOtherHaveNoPing() {
        val current = sampleServer("Обход LTE #1", host = "lte1.example.com")
        val backupNoPing = sampleServer("Обход LTE #2", host = "lte2.example.com", ping = null)

        val picked = SmartFailoverPolicy.pickFailoverCandidate(
            current = current,
            candidates = listOf(current, backupNoPing),
            favoriteKeys = emptySet(),
            failedKeys = emptySet()
        )

        assertEquals("Обход LTE #2", picked?.name)
    }

    @Test
    fun tilePresentation_connectedWithNimboPingAndAutoMode() {
        val active = sampleServer("Amsterdam · NL", ping = 165) // / 3.3 -> 50 ms
        val presentation = VpnTilePresentation.resolve(
            vpnState = VpnState.CONNECTED,
            connectedServer = active,
            autoSelected = true,
            autoServerName = active.name,
            pingProtocol = PingProtocol.NIMBO.id,
            isRu = true
        )

        assertEquals(Tile.STATE_ACTIVE, presentation.state)
        assertEquals("Amsterdam · NL", presentation.label)
        assertEquals("Авто · 50 мс", presentation.subtitle)
    }

    @Test
    fun tilePresentation_disconnectedWithLastSelectedServerShowsReadySubtitle() {
        val last = sampleServer("Helsinki · FI")
        val presentation = VpnTilePresentation.resolve(
            vpnState = VpnState.DISCONNECTED,
            connectedServer = null,
            autoSelected = false,
            lastSelectedServer = last,
            recoveryStatus = VpnRecoveryStatus.IDLE,
            hasError = false,
            isRu = true
        )

        assertEquals(Tile.STATE_INACTIVE, presentation.state)
        assertEquals("Nimbo", presentation.label)
        assertEquals("Готов · Helsinki · FI", presentation.subtitle)
    }

    @Test
    fun tilePresentation_connectingShowsTargetServerName() {
        val target = sampleServer("Frankfurt · DE")
        val presentation = VpnTilePresentation.resolve(
            vpnState = VpnState.CONNECTING,
            connectedServer = null,
            autoSelected = false,
            targetServer = target,
            isRu = false
        )

        assertEquals(Tile.STATE_UNAVAILABLE, presentation.state)
        assertEquals("Frankfurt · DE", presentation.label)
        assertEquals("Connecting...", presentation.subtitle)
    }

    @Test
    fun inspectorProbe_parsesCloudflareTraceAndBuildsShareLink() {
        val (ip, loc) = ServerInspectorProbe.parseCloudflareTrace(
            """
            fl=21f123
            h=1.1.1.1
            ip=185.22.14.9
            ts=1734000000
            loc=NL
            """.trimIndent()
        )
        assertEquals("185.22.14.9", ip)
        assertEquals("NL", loc)

        val (_, invalidLoc) = ServerInspectorProbe.parseCloudflareTrace("ip=1.2.3.4\nloc=XX")
        assertNull(invalidLoc)

        val srv = sampleServer("NL Test", host = "nl.nimbo.test", port = 443, network = "grpc", security = "reality")
        val share = ServerInspectorProbe.buildServerShareText(srv)
        assertTrue(share.startsWith("vless://11111111-1111-1111-1111-111111111111@nl.nimbo.test:443?"))
        assertTrue(share.contains("type=grpc"))
        assertTrue(share.contains("security=reality"))
        assertTrue(share.contains("sni=yahoo.com"))
    }
}
