package com.danila.nimbo.network

import com.danila.nimbo.sync.crossSyncProfileLinks
import org.junit.Assert.*
import org.junit.Test

class LocalServerImportTest {
    private val first = "vless://00000000-0000-4000-8000-000000000001@192.0.2.10:443?security=tls#Helsinki"
    private val second = first.replace("192.0.2.10", "192.0.2.11").replace("Helsinki", "Amsterdam")

    @Test fun listKeepsOrderAndDoesNotBecomeASubscriptionUrl() {
        val profile = LocalServerImport.parse("$first\r\n$second\n$first\n", "Local")
        assertEquals(listOf("Helsinki", "Amsterdam"), profile.servers.map { it.name })
        assertTrue(profile.servers.all { it.profileUrl == profile.url })
        assertTrue(LocalServerImport.isLocal(profile.url))
        assertFalse(profile.url.contains("192.0.2."))
        assertTrue(crossSyncProfileLinks(listOf(profile)).isEmpty())
    }

    @Test fun badEntryRejectsWholeList() {
        assertTrue(runCatching { LocalServerImport.parse("$first\nbroken", "Local") }.isFailure)
    }
}
