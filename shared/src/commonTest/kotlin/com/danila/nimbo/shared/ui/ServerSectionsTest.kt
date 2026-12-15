package com.danila.nimbo.shared.ui

import kotlin.test.Test
import kotlin.test.assertEquals

class ServerSectionsTest {
    @Test
    fun serverSectionsGroupFavoritesMihomoAdBlockBypassAndRegionsInOrder() {
        val servers = listOf(
            NimboServerUi("de", "🇩🇪 Германия", "VLESS"),
            NimboServerUi("byp", "🇷🇺 Обход LTE #1", "VLESS"),
            NimboServerUi("ad", "🇷🇺 Россия · Без рекламы · gRPC", "VLESS"),
            NimboServerUi("mh", "Auto", "mihomo"),
            NimboServerUi("fav-ad", "🇷🇺 Без рекламы · Hyst2", "Hysteria2")
        )
        val sections = groupSharedServerSections(servers, setOf("fav-ad"))
        assertEquals(
            listOf(
                NimboServerCategory.FAVORITES,
                NimboServerCategory.MIHOMO,
                NimboServerCategory.ADBLOCK,
                NimboServerCategory.BYPASS,
                NimboServerCategory.REGIONS
            ),
            sections.map { it.category }
        )
        assertEquals(listOf("fav-ad"), sections[0].servers.map { it.id })
        assertEquals(listOf("ad"), sections[2].servers.map { it.id })
    }
}
