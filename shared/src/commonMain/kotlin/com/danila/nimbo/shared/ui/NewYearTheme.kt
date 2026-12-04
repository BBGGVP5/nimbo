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
        background = Color(0xFF0B0E0D),
        backgroundDeep = Color(0xFF060807),
        surface = Color(0xFF131816),
        surfaceStrong = Color(0xFF1B221F),
        control = Color(0xFF171D1B),
        soft = Color(0xFF202925),
        border = Color(0xFF2F3C36),
        text = Color(0xFFF8F5EE),
        textSecondary = Color(0xFFBCC4BE),
        accent = Color(0xFFF2C96B),
        accentIce = Color(0xFFFF7A80),
        green = Color(0xFF5EE09B),
        amber = Color(0xFFF2C96B),
        red = Color(0xFFFF7A80),
        gradient = listOf(Color(0xFF0B0E0D), Color(0xFF121A16), Color(0xFF060807)),
        garland = Color(0xFFF2C96B),
        snow = Color(0xFFF8F5EE)
    )

    val light: NimboSeasonalPalette = NimboSeasonalPalette(
        background = Color(0xFFF9F6F0),
        backgroundDeep = Color(0xFFEFEAE0),
        surface = Color(0xFFFFFFFF),
        surfaceStrong = Color(0xFFF5F0E6),
        control = Color(0xFFF2ECE0),
        soft = Color(0xFFE9E2D4),
        border = Color(0xFFD6CCBC),
        text = Color(0xFF1A1714),
        textSecondary = Color(0xFF574F46),
        accent = Color(0xFFB0252C),
        accentIce = Color(0xFF146642),
        green = Color(0xFF146642),
        amber = Color(0xFF855800),
        red = Color(0xFFB0252C),
        gradient = listOf(Color(0xFFF9F6F0), Color(0xFFF4EFE5), Color(0xFFEAE2D3)),
        garland = Color(0xFFB0252C),
        snow = Color(0xFFF8F5EE)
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
