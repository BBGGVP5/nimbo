package com.danila.nimbo.shared.ui

import kotlin.test.*

class NimboGamingTest {
    @Test fun liveTrendIgnoresTimeoutsAndNeverBridgesGaps() {
        assertEquals(19, gamingMedian(listOf(22, -1, 16)))
        assertNull(gamingJitter(listOf(4, -1, 17)))
        assertEquals(3, gamingJitter(listOf(12, 16, -1, 24, 22)))
        assertNull(gamingMedian(listOf(-1)))
    }
    @Test fun swipeCyclesBothWaysAndIgnoresShortDrags() {
        assertEquals(0, swipeIndex(3, 2, -90f, 60f))
        assertEquals(2, swipeIndex(3, 0, 90f, 60f))
        assertNull(swipeIndex(3, 1, 38f, 60f))
        assertNull(swipeIndex(1, 0, 99f, 60f))
    }
    @Test fun countriesPreserveOrderWithinRegion() {
        val sections = countrySections(listOf("Auto", "Helsinki", "🇵🇱 Польша", "🇫🇮 FI").mapIndexed { i, text ->
            NimboServerUi(i.toString(), text, "vless")
        })
        assertEquals(listOf("FI", "PL", ""), sections.keys.toList())
        assertEquals(listOf("1", "3"), sections["FI"]?.map { it.id })
    }
    @Test fun timeoutDoesNotBecomeAZeroLatencySample() {
        assertNull(gamingSpread(listOf(-1, 24)))
        assertEquals(7, gamingSpread(listOf(17, -1, 24, 21)))
        assertEquals(0, gamingSpread(listOf(17, 17)))
    }
    @Test fun pinAndHideAreMutuallyExclusive() {
        val pinned = toggleMenuToken("-stats", "gaming", true)
        assertEquals("-stats,+gaming", pinned)
        assertEquals("-stats,-gaming", toggleMenuToken(pinned, "gaming", false))
        assertEquals("-stats", toggleMenuToken(pinned, "gaming", true))
    }
    @Test fun flagsAndStyleFallback() {
        assertEquals("🇪🇪", gamingFlag("🇪🇪 Эстония"))
        assertEquals("🇵🇱", gamingFlag("Варшава"))
        assertEquals("classic", NimboAppearance(interfaceStyle = "bad").normalized().interfaceStyle)
        val glass = nimboColors(NimboAppearance(interfaceStyle = "glass"), true)
        val material = nimboColors(NimboAppearance(interfaceStyle = "material"), true)
        assertTrue(glass.surface.alpha < material.surface.alpha)
    }
}
