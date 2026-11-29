package com.danila.nimbo.shared.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class NimboAppearanceTest {
    @Test fun boundsAndNonFiniteValuesAreSafe() {
        val value = NimboAppearance(brightness = Float.NaN, transparency = 9f, corners = -1f, textScale = Float.POSITIVE_INFINITY).normalized()
        assertEquals(1f, value.brightness)
        assertEquals(1f, value.transparency)
        assertEquals(0.25f, value.corners)
        assertEquals(1f, value.textScale)
    }

    @Test fun invalidPreferencesRecoverDefaults() {
        val value = NimboAppearance(themeMode = "invalid", accentHex = "garbage").normalized()
        assertEquals("system", value.themeMode)
        assertEquals("E8E8E8", value.accentHex)
        assertEquals("FF0011", NimboAppearance(accentHex = "#ff0011").normalized().accentHex)
    }

    @Test fun themeFollowsSystemOnlyInSystemMode() {
        assertTrue(NimboAppearance().isDark(true))
        assertFalse(NimboAppearance().isDark(false))
        assertTrue(NimboAppearance(themeMode = "dark").isDark(false))
        assertFalse(NimboAppearance(themeMode = "light").isDark(true))
    }

    @Test fun oledBackgroundIsBlackAndPaperIsOpaque() {
        val colors = nimboColors(NimboAppearance(themeMode = "oled"), false)
        assertEquals(Color.Black, colors.background)
        assertEquals(Color.Black, colors.backgroundDeep)
        assertEquals(1f, colors.paper.alpha)
    }

    @Test fun lightThemeHasDarkInkAndCustomAccent() {
        val colors = nimboColors(NimboAppearance(themeMode = "light", accentHex = "#E63329"), true)
        assertEquals(Color(0xFFE63329), colors.accent)
        assertTrue(colors.text.red < colors.background.red)
        assertTrue(colors.ink.red < colors.paper.red)
    }

    @Test fun panelBrightnessDoesNotChangeAccentOrBackground() {
        val normal = nimboColors(NimboAppearance(), true)
        val bright = nimboColors(NimboAppearance(brightness = 2f), true)
        assertEquals(normal.background, bright.background)
        assertEquals(normal.accent, bright.accent)
        assertTrue(bright.surface.red > normal.surface.red)
    }

    @Test fun seasonalThemeNormalizesToKnownPackOnly() {
        assertEquals(NimboSeasonalTheme.NEW_YEAR, NimboAppearance(seasonalTheme = "new_year").normalized().seasonalTheme)
        assertEquals(NimboSeasonalTheme.DEFAULT, NimboAppearance(seasonalTheme = "marble").normalized().seasonalTheme)
        assertEquals(NimboSeasonalTheme.DEFAULT, NimboAppearance().normalized().seasonalTheme)
    }

    @Test fun newYearRolesReplaceSurfacesButKeepDefaultTokensUntouched() {
        val standardDark = nimboColors(NimboAppearance(), true)
        assertEquals(Color(0xFF121212), standardDark.background)
        assertEquals(Color(0xFF1C1C1C), standardDark.surface)
        assertEquals(Color(0xFFF1F1F1), standardDark.text)
        assertEquals(Color(0xFFE8E8E8), standardDark.accent)

        listOf(true, false).forEach { dark ->
            val colors = nimboColors(NimboAppearance(seasonalTheme = "new_year"), dark)
            val tokens = NimboSeasonalThemes.palette(dark)
            assertEquals(tokens.background, colors.background)
            assertEquals(tokens.surface, colors.surface)
            assertEquals(tokens.text, colors.text)
            assertEquals(tokens.accent, colors.accent)
        }
    }

    @Test fun newYearKeepsBodyContrastInBothModes() {
        fun ratio(a: Color, b: Color): Float =
            (maxOf(a.luminance(), b.luminance()) + 0.05f) / (minOf(a.luminance(), b.luminance()) + 0.05f)

        listOf(true, false).forEach { dark ->
            val colors = nimboColors(NimboAppearance(seasonalTheme = "new_year"), dark)
            assertTrue(ratio(colors.text, colors.background) >= 4.5f)
            assertTrue(ratio(colors.text, colors.surface) >= 4.5f)
            assertTrue(ratio(colors.text, colors.soft) >= 4.5f)
            assertTrue(ratio(colors.accent, colors.surface) >= 4.5f)
        }
    }
}
