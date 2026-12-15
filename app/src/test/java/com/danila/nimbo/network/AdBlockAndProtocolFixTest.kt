package com.danila.nimbo.network

import com.danila.nimbo.model.Server
import com.danila.nimbo.ui.screens.isAndroidAdBlockServer
import com.danila.nimbo.ui.screens.matchesAndroidServerQuery
import com.danila.nimbo.utils.isRuDomainServer
import com.danila.nimbo.vpn.XrayManager
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AdBlockAndProtocolFixTest {

    @Test
    fun parsesVlessGrpcWithTrailingSlashAfterPort() {
        val link = "vless://00000000-0000-4000-8000-000000000001@ru.nebu.rest:8444/?type=grpc&security=tls&sni=ru.nebu.rest&serviceName=adblock-grpc&mode=multi&authority=ru.nebu.rest#%D0%A0%D0%BE%D1%81%D1%81%D0%B8%D1%8F%20%C2%B7%20%D0%91%D0%B5%D0%B7%20%D1%80%D0%B5%D0%BA%D0%BB%D0%B0%D0%BC%D1%8B%20%C2%B7%20gRPC"
        val parsed = LinkParser.parse(link)
        assertNotNull(parsed)
        assertEquals("ru.nebu.rest", parsed.host)
        assertEquals(8444, parsed.port)
        assertEquals("grpc", parsed.network)
        assertEquals("adblock-grpc", parsed.serviceName)
        assertEquals("ru.nebu.rest", parsed.grpcAuthority)
        assertEquals(true, parsed.grpcMultiMode)
        assertTrue(isRuDomainServer(parsed))
        assertTrue(isAndroidAdBlockServer(parsed.name))
    }

    @Test
    fun parsesHysteria2FinalMaskAndBuildsStreamWithoutMux() {
        val fm = """{"udp":[{"type":"salamander","settings":{"password":"secret"}}]}"""
        val encodedFm = java.net.URLEncoder.encode(fm, "UTF-8")
        val link = "hysteria2://pass@ru.nebu.rest:443?sni=ru.nebu.rest&fm=$encodedFm#%D0%A0%D0%BE%D1%81%D1%81%D0%B8%D1%8F%20%C2%B7%20%D0%91%D0%B5%D0%B7%20%D1%80%D0%B5%D0%BA%D0%BB%D0%B0%D0%BC%D1%8B%20%C2%B7%20Hyst2"
        val parsed = LinkParser.parse(link)
        assertNotNull(parsed)
        assertEquals(443, parsed.port)
        assertEquals("hysteria", parsed.protocol)
        assertEquals(fm, parsed.hysteriaFinalMask)

        val grpcServer = Server(
            name = "AdBlock gRPC",
            host = "ru.nebu.rest",
            port = 8444,
            uuid = "u1",
            protocol = "vless",
            security = "tls",
            network = "grpc",
            serviceName = "adblock-grpc",
            grpcAuthority = "ru.nebu.rest",
            grpcMultiMode = true,
            tls = true
        )
        val grpcStream = XrayManager.buildStreamSettings(grpcServer)!!
        assertEquals("ru.nebu.rest", grpcStream.getJSONObject("grpcSettings").getString("authority"))
        assertTrue(grpcStream.getJSONObject("grpcSettings").getBoolean("multiMode"))
        assertTrue(XrayManager.isMuxIncompatible(grpcServer, "vless"))
        assertTrue(XrayManager.isMuxIncompatible(parsed, "hysteria2"))
        val finalMask = XrayManager.buildHysteriaFinalMask(parsed)
        assertNotNull(finalMask)
        assertEquals("salamander", finalMask!!.getJSONArray("udp").getJSONObject(0).getString("type"))
    }

    @Test
    fun searchAliasesMatchAdBlockAndBypassServers() {
        assertTrue(matchesAndroidServerQuery("Россия · Без рекламы · gRPC", "VLESS · GRPC", "adblock"))
        assertTrue(matchesAndroidServerQuery("Россия · Без рекламы · Hyst2", "Hysteria2", "адблок"))
        assertFalse(matchesAndroidServerQuery("Обход LTE #1", "VLESS · REALITY", "adblock"))
        assertTrue(matchesAndroidServerQuery("Обход LTE #1", "VLESS · REALITY", "bypass"))
    }
}
