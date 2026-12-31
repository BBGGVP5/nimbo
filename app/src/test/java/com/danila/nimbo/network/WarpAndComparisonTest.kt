package com.danila.nimbo.network

import com.google.gson.JsonParser
import org.junit.Assert.*
import org.junit.Test
import java.security.KeyPairGenerator
import java.security.spec.ECGenParameterSpec
import java.util.Base64

class WarpAndComparisonTest {
    @Test fun wrappingPreservesEscapes() {
        val link = "https://example.org/a+b?q=2%2B1#ok"
        assertEquals(link, ImportLink.unwrap("happ://add/$link"))
        assertEquals(link, ImportLink.unwrap("incy://add/https%3A%2F%2Fexample.org%2Fa+b%3Fq%3D2%252B1%23ok"))
        assertEquals("vless://u@x:443#N", ImportLink.unwrap("v2raytun://import/vless://u@x:443#N"))
        assertEquals("a\nb", ImportLink.unwrap("a\nb"))
        for (invalid in listOf("incy://crypt1/private", "happ://crypt5/private", "happ://add/file:///private",
            "happ://add/https%3A%2F%2Fx%0Aprivate", "incy://add/happ://add/private")) {
            val error = runCatching { ImportLink.unwrap(invalid) }.exceptionOrNull()
            assertTrue(error is ImportLink.Invalid)
            assertFalse(error.toString().contains("private"))
        }
    }

    @Test fun noRegistrationBeforeConsent() {
        for (t in WarpProfile.Transport.entries) {
            assertTrue(runCatching { WarpProfile.create(t, false) }.exceptionOrNull() is IllegalArgumentException)
        }
    }

    @Test fun groupMatchesNodesAndCredentialsStayOutOfLogsAndLabels() {
        val response = JsonParser.parseString("""{"token":"never-save","config":{"client_id":"/wAB",
            "interface":{"addresses":{"v4":"172.16.0.2"}},
            "peers":[{"endpoint":{"v4":"162.159.192.2:0"}}]}}""").asJsonObject
        val peer = response.getAsJsonObject("config").getAsJsonArray("peers")[0].asJsonObject
        val ec = KeyPairGenerator.getInstance("EC").apply { initialize(ECGenParameterSpec("secp256r1")) }.generateKeyPair()
        for (t in WarpProfile.Transport.entries) {
            val bytes = if (t == WarpProfile.Transport.AWG) ByteArray(32) { 4 } else ec.public.encoded
            peer.addProperty("public_key", Base64.getEncoder().encodeToString(bytes))
            val text = WarpProfile.build(t, response, "local-only")
            assertFalse(text.contains("never-save") || text.contains("skip-cert-verify"))
            val result = JsonParser.parseString(text).asJsonObject
            assertTrue(result.getAsJsonObject("dns").get("enable").asBoolean)
            val group = result.getAsJsonArray("proxy-groups")[0].asJsonObject
            val nodes = result.getAsJsonArray("proxies")
            assertEquals(t.ports.size, nodes.size())
            nodes.forEachIndexed { index, node ->
                assertEquals(group.getAsJsonArray("proxies")[index], node.asJsonObject.get("name"))
                assertEquals(t.ports[index], node.asJsonObject.get("port").asInt)
                assertFalse(node.asJsonObject.get("name").asString.contains("local-only"))
            }
            if (t == WarpProfile.Transport.AWG) assertEquals("[255,0,1]", nodes[0].asJsonObject.get("reserved").toString())
        }
    }

    @Test fun truncatedOrCancelledDownloadsAreNeverReportedAsFast() {
        val now = System.nanoTime()
        assertNull(ActiveProxyPing.downloadMbps(ByteArray(100).inputStream(), now) { true })
        assertNull(ActiveProxyPing.downloadMbps(ByteArray(2_000_000).inputStream(), now) { false })
        assertTrue(ActiveProxyPing.downloadMbps(ByteArray(2_000_000).inputStream(), now) { true }!! > 0)
    }
}
