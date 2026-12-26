package com.danila.nimbo.network

import org.junit.Assert.assertEquals
import org.junit.Test

class LinkParserNameTest {
    private fun name(fragment: String) = requireNotNull(
        LinkParser.parse("vless://00000000-0000-4000-8000-000000000001@192.0.2.1:443?security=tls#$fragment")
    ).name

    @Test
    fun keepsPlainNamesThatResembleBase64() {
        assertEquals("Helsinki", name("Helsinki"))
        assertEquals("Frankfurt", name("Frankfurt"))
    }

    @Test
    fun acceptsValidEncodedNames() {
        assertEquals("Helsinki", name("SGVsc2lua2k="))
        val unicode = "Сервер №1"
        assertEquals(unicode, name(java.util.Base64.getUrlEncoder().encodeToString(unicode.toByteArray())))
    }
}
