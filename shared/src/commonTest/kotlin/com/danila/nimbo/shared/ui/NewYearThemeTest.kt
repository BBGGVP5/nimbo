package com.danila.nimbo.shared.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class NewYearThemeTest {
    private fun ratio(a: Color, b: Color): Float =
        (maxOf(a.luminance(), b.luminance()) + 0.05f) / (minOf(a.luminance(), b.luminance()) + 0.05f)

    @Test fun seasonWindowMatchesEveryPlatformRule() {
        assertTrue(isNewYearSeason(12, 1))
        assertTrue(isNewYearSeason(12, 31))
        assertTrue(isNewYearSeason(1, 15))
        assertFalse(isNewYearSeason(1, 16))
        assertFalse(isNewYearSeason(11, 30))
    }

    @Test fun bothPalettesAreReadableOnEverySurface() {
        listOf(NimboSeasonalThemes.dark, NimboSeasonalThemes.light).forEach { palette ->
            listOf(palette.background, palette.surface, palette.surfaceStrong, palette.control, palette.soft).forEach { surface ->
                assertTrue(ratio(palette.text, surface) >= 4.5f)
                assertTrue(ratio(palette.textSecondary, surface) >= 4.5f)
                assertTrue(ratio(palette.accent, surface) >= 4.5f)
                assertTrue(ratio(palette.accentIce, surface) >= 4.5f)
            }
        }
    }

    @Test fun gradientStartsAtCanvasRolesAndStaysThreeStops() {
        assertEquals(NimboSeasonalThemes.dark.background, NimboSeasonalThemes.dark.gradient.first())
        assertEquals(NimboSeasonalThemes.light.background, NimboSeasonalThemes.light.gradient.first())
        assertEquals(3, NimboSeasonalThemes.dark.gradient.size)
        assertEquals(3, NimboSeasonalThemes.light.gradient.size)
    }
}
