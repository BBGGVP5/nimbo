package com.danila.nimbo.network

import com.danila.nimbo.mergePreservedServerPings
import com.danila.nimbo.model.Server
import com.danila.nimbo.ui.screens.AndroidServerCategory
import com.danila.nimbo.ui.screens.classifyAndroidServerCategory
import com.danila.nimbo.ui.screens.groupAndroidServerSections
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ServerGroupingAndPingCacheTest {

    @Test
    fun mergePreservedServerPingsKeepsLatencyOnRenameAndDropsOnPortChange() {
        val oldRenamed = LinkParser.parse("vless://00000000-0000-4000-8000-000000000001@de.example.com:443?security=tls&sni=de.example.com#Germany%201")
            .copy(ping = 44, pingTimestamp = 12345L)
        val oldChangedPort = LinkParser.parse("vless://00000000-0000-4000-8000-000000000002@nl.example.com:443?security=tls&sni=nl.example.com#NL")
            .copy(ping = 78, pingTimestamp = 12346L)

        val newRenamed = LinkParser.parse("vless://00000000-0000-4000-8000-000000000001@de.example.com:443?security=tls&sni=de.example.com#Germany%20Renamed")
        val newChangedPort = LinkParser.parse("vless://00000000-0000-4000-8000-000000000002@nl.example.com:8443?security=tls&sni=nl.example.com#NL")

        val merged = mergePreservedServerPings(
            existingServers = listOf(oldRenamed, oldChangedPort),
            parsedServers = listOf(newRenamed, newChangedPort)
        )
        assertEquals(44, merged[0].ping)
        assertEquals(12345L, merged[0].pingTimestamp)
        assertNull(merged[1].ping)
    }

    @Test
    fun androidServerSectionsPreservePriorityAndFixedOrder() {
        data class Item(val id: String, val title: String, val fav: Boolean, val mihomo: Boolean)
        val items = listOf(
            Item("reg", "Нидерланды #1", fav = false, mihomo = false),
            Item("byp", "Обход LTE #1", fav = false, mihomo = false),
            Item("ad", "Россия · Без рекламы · gRPC", fav = false, mihomo = false),
            Item("mh", "Mihomo Auto", fav = false, mihomo = true),
            Item("fav", "Россия · Без рекламы · Hyst2", fav = true, mihomo = false)
        )
        assertEquals(AndroidServerCategory.FAVORITES, classifyAndroidServerCategory("Без рекламы", isFavorite = true, isMihomoProfile = false))
        assertEquals(AndroidServerCategory.MIHOMO, classifyAndroidServerCategory("Auto", isFavorite = false, isMihomoProfile = true))

        val sections = groupAndroidServerSections(
            items = items,
            isMihomoProfile = false,
            isFavorite = { it.fav },
            titleOf = { it.title }
        )
        assertEquals(
            listOf(AndroidServerCategory.FAVORITES, AndroidServerCategory.ADBLOCK, AndroidServerCategory.BYPASS, AndroidServerCategory.REGIONS),
            sections.map { it.category }
        )
        assertEquals(listOf("fav"), sections[0].items.map { it.id })
        assertEquals(listOf("ad"), sections[1].items.map { it.id })
        assertEquals(listOf("byp"), sections[2].items.map { it.id })
    }
}
