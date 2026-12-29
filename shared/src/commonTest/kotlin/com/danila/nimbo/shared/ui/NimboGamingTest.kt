package com.danila.nimbo.shared.ui

import kotlin.test.*

class NimboGamingTest {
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
