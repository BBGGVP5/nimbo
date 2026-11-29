package com.danila.nimbo.utils

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import com.danila.nimbo.shared.ui.NimboSeasonalTheme
import com.danila.nimbo.shared.ui.NimboSeasonalThemes
import com.danila.nimbo.shared.ui.isNewYearSeason
import com.danila.nimbo.ui.theme.universalColorScheme
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class NewYearSeasonTest {
    private fun contrast(a: Color, b: Color): Float =
        (maxOf(a.luminance(), b.luminance()) + 0.05f) / (minOf(a.luminance(), b.luminance()) + 0.05f)

    @Test fun windowCoversDecemberAndFirstHalfOfJanuary() {
        assertTrue(isNewYearSeason(12, 1))
        assertTrue(isNewYearSeason(12, 31))
        assertTrue(isNewYearSeason(1, 1))
        assertTrue(isNewYearSeason(1, 15))
        assertFalse(isNewYearSeason(1, 16))
        assertFalse(isNewYearSeason(11, 30))
        assertFalse(isNewYearSeason(2, 1))
    }

    @Test fun onlyKnownSeasonalValuesSurviveNormalization() {
        assertEquals(NimboSeasonalTheme.NEW_YEAR, NimboSeasonalTheme.normalize("new_year"))
        assertEquals(NimboSeasonalTheme.DEFAULT, NimboSeasonalTheme.normalize("default"))
        assertEquals(NimboSeasonalTheme.DEFAULT, NimboSeasonalTheme.normalize("NEW_YEAR"))
        assertEquals(NimboSeasonalTheme.DEFAULT, NimboSeasonalTheme.normalize(null))
    }

    @Test fun schemeUsesSeasonalRolesAndKeepsBodyContrast() {
        listOf(true, false).forEach { dark ->
            val scheme = universalColorScheme(dark, null, NimboSeasonalTheme.NEW_YEAR)
            val tokens = NimboSeasonalThemes.palette(dark)
            assertEquals(tokens.background, scheme.background)
            assertEquals(tokens.surface, scheme.surface)
            assertEquals(tokens.accent, scheme.primary)
            assertTrue("onBackground ${dark}", contrast(scheme.onBackground, scheme.background) >= 4.5f)
            assertTrue("onSurface ${dark}", contrast(scheme.onSurface, scheme.surface) >= 4.5f)
            assertTrue("onSurfaceVariant ${dark}", contrast(scheme.onSurfaceVariant, scheme.surface) >= 4.5f)
            assertTrue("onPrimary ${dark}", contrast(scheme.onPrimary, scheme.primary) >= 4.5f)
        }
    }

    @Test fun defaultSchemeDoesNotChangeWhenSeasonIsOff() {
        val standard = universalColorScheme(true, null)
        assertEquals(Color(0xFF121212), standard.background)
        assertEquals(Color(0xFF1C1C1C), standard.surface)
        assertEquals(Color(0xFFE8E8E8), standard.primary)
    }
}
