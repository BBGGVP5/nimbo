package com.danila.nimbo.shared.ui

import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color

/**
 * Seasonal theme identifiers. They are stored as plain strings so Android
 * SharedPreferences, iOS NSUserDefaults and the desktop JSON preferences keep
 * the same wire format.
 */
object NimboSeasonalTheme {
    const val DEFAULT = "default"
    const val NEW_YEAR = "new_year"

    fun normalize(value: String?): String =
        if (value == NEW_YEAR) NEW_YEAR else DEFAULT
}

/**
 * Full role set for a seasonal palette. Mirrors `themes/new-year.json`; the
 * contrast/parity gate (`tools/perf/check-theme-contrast.py`) fails when this
 * file and the canonical JSON disagree.
 */
@Immutable
data class NimboSeasonalPalette(
    val background: Color,
    val backgroundDeep: Color,
    val surface: Color,
    val surfaceStrong: Color,
    val control: Color,
    val soft: Color,
    val border: Color,
    val text: Color,
    val textSecondary: Color,
    val accent: Color,
    val accentIce: Color,
    val green: Color,
    val amber: Color,
    val red: Color,
    val gradient: List<Color>,
    val garland: Color,
    val snow: Color
)

/** Single Kotlin source of the New Year tokens used by Android and iOS. */
object NimboSeasonalThemes {
    val dark: NimboSeasonalPalette = NimboSeasonalPalette(
        background = Color(0xFF0A1029),
        backgroundDeep = Color(0xFF060A1C),
        surface = Color(0xFF121A3A),
        surfaceStrong = Color(0xFF1A2450),
        control = Color(0xFF172048),
        soft = Color(0xFF202C5C),
        border = Color(0xFF31406E),
        text = Color(0xFFF3F7FF),
        textSecondary = Color(0xFFB9C6E6),
        accent = Color(0xFFF4CE7A),
        accentIce = Color(0xFF9FE9FF),
        green = Color(0xFF6CE0A6),
        amber = Color(0xFFF4CE7A),
        red = Color(0xFFFF9DA3),
        gradient = listOf(Color(0xFF0A1029), Color(0xFF141C42), Color(0xFF060A1C)),
        garland = Color(0xFFF4CE7A),
        snow = Color(0xFFE8F2FF)
    )

    val light: NimboSeasonalPalette = NimboSeasonalPalette(
        background = Color(0xFFEEF3FC),
        backgroundDeep = Color(0xFFE2EAF8),
        surface = Color(0xFFFFFFFF),
        surfaceStrong = Color(0xFFF3F7FF),
        control = Color(0xFFE9F0FB),
        soft = Color(0xFFDFE8F6),
        border = Color(0xFFC6D4EA),
        text = Color(0xFF111A30),
        textSecondary = Color(0xFF4A5878),
        accent = Color(0xFF7A5200),
        accentIce = Color(0xFF0B6C84),
        green = Color(0xFF176B47),
        amber = Color(0xFF7A5200),
        red = Color(0xFFB3261E),
        gradient = listOf(Color(0xFFEEF3FC), Color(0xFFE6EEFB), Color(0xFFDCE6F6)),
        garland = Color(0xFF7A5200),
        snow = Color(0xFFE8F2FF)
    )

    fun palette(isDark: Boolean): NimboSeasonalPalette = if (isDark) dark else light
}

/**
 * Seasonal hint window: Dec 1 through Jan 15 inclusive. Pure integer math so
 * every platform (and its tests) can reuse the same rule without a date
 * library in commonMain.
 */
fun isNewYearSeason(month: Int, day: Int): Boolean =
    month == 12 || (month == 1 && day in 1..15)
