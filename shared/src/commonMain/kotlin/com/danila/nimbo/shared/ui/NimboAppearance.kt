package com.danila.nimbo.shared.ui

import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color

/** Same ranges/defaults as Android's appearance controls. */
data class NimboAppearance(
    val themeMode: String = "system",
    val accentHex: String = "E8E8E8",
    /** "default" or "new_year" — a seasonal role pack layered over light/dark. */
    val seasonalTheme: String = NimboSeasonalTheme.DEFAULT,
    val brightness: Float = 1f,
    val transparency: Float = 0f,
    val corners: Float = 1f,
    val textScale: Float = 1f,
    val refraction: Boolean = true,
    val haptics: Boolean = true,
    val interfaceStyle: String = "classic",
    val navigation: String = "",
    val glassMotion: String = "smooth",
    /** System accessibility override. Never replaces the saved interface style. */
    val reduceTransparency: Boolean = false
) {
    fun normalized(): NimboAppearance = copy(
        glassMotion = glassMotion.takeIf { it in setOf("smooth", "bounce", "cascade", "off") } ?: "smooth",
        interfaceStyle = interfaceStyle.takeIf { it == "glass" || it == "material" } ?: "classic",
        themeMode = themeMode.takeIf { it in listOf("system", "light", "dark", "oled") } ?: "system",
        accentHex = accentHex.removePrefix("#").uppercase().takeIf {
            it.length == 6 && it.toLongOrNull(16) != null
        } ?: "E8E8E8",
        seasonalTheme = NimboSeasonalTheme.normalize(seasonalTheme),
        brightness = brightness.bounded(0.5f, 2f, 1f),
        transparency = transparency.bounded(0f, 1f, 0f),
        corners = corners.bounded(0.25f, 2f, 1f),
        textScale = textScale.bounded(0.85f, 1.25f, 1f)
    )

    fun isDark(systemDark: Boolean): Boolean = when (themeMode) {
        "light" -> false
        "dark", "oled" -> true
        else -> systemDark
    }
}

private fun Float.bounded(min: Float, max: Float, default: Float) =
    if (isFinite()) coerceIn(min, max) else default

internal val LocalNimboAppearance = staticCompositionLocalOf { NimboAppearance() }
internal val LocalNimboDark = staticCompositionLocalOf { true }

internal data class NimboColors(
    val background: Color, val backgroundDeep: Color,
    val surface: Color, val surfaceStrong: Color,
    val control: Color, val soft: Color, val border: Color,
    val accent: Color, val text: Color, val green: Color, val amber: Color, val red: Color,
    val paper: Color, val paperDeep: Color, val ink: Color
)

internal fun nimboColors(appearance: NimboAppearance, systemDark: Boolean): NimboColors {
    val settings = appearance.normalized()
    val base = baseNimboColors(settings, systemDark)
    if (settings.interfaceStyle == "glass" && settings.reduceTransparency) return base
    fun tinted(color: Color) = androidx.compose.ui.graphics.lerp(color, base.accent, .085f)
    return when (settings.interfaceStyle) {
        "glass" -> base.copy(surface = base.surface.copy(.68f), surfaceStrong = base.surfaceStrong.copy(.82f),
            control = base.control.copy(.76f), soft = base.text.copy(.09f), border = base.text.copy(.22f))
        "material" -> base.copy(surface = tinted(base.surface), control = tinted(base.control),
            soft = tinted(base.surfaceStrong), surfaceStrong = tinted(base.surfaceStrong), border = base.accent.copy(.08f))
        else -> base
    }
}

private fun baseNimboColors(settings: NimboAppearance, systemDark: Boolean): NimboColors {
    val dark = settings.isDark(systemDark)
    fun panel(color: Color): Color = Color(
        (color.red * settings.brightness).coerceIn(0f, 1f),
        (color.green * settings.brightness).coerceIn(0f, 1f),
        (color.blue * settings.brightness).coerceIn(0f, 1f), color.alpha
    )
    val untouchedAccent = settings.accentHex == "E8E8E8"
    val seasonal = NimboSeasonalTheme.normalize(settings.seasonalTheme) == NimboSeasonalTheme.NEW_YEAR
    if (seasonal) {
        val tokens = NimboSeasonalThemes.palette(dark)
        return NimboColors(
            background = if (settings.themeMode == "oled") Color.Black else tokens.background,
            backgroundDeep = if (settings.themeMode == "oled") Color.Black else tokens.backgroundDeep,
            surface = panel(tokens.surface),
            surfaceStrong = panel(tokens.surfaceStrong),
            control = tokens.control,
            soft = tokens.soft,
            border = tokens.border,
            accent = if (untouchedAccent) tokens.accent else Color(0xFF000000 or settings.accentHex.toLong(16)),
            text = tokens.text,
            green = tokens.green,
            amber = tokens.amber,
            red = tokens.red,
            paper = panel(tokens.surfaceStrong),
            paperDeep = panel(tokens.backgroundDeep),
            ink = tokens.text
        )
    }
    val accent = if (untouchedAccent && !dark) Color(0xFF202020)
        else Color(0xFF000000 or settings.accentHex.toLong(16))
    return NimboColors(
        background = if (settings.themeMode == "oled") Color.Black else if (dark) Color(0xFF121212) else Color(0xFFF5F4F1),
        backgroundDeep = if (settings.themeMode == "oled") Color.Black else if (dark) Color(0xFF101010) else Color(0xFFECEBE8),
        surface = panel(if (dark) Color(0xFF1C1C1C) else Color(0xFFFFFFFF)),
        surfaceStrong = panel(if (dark) Color(0xFF262626) else Color(0xFFECEBE8)),
        control = if (dark) Color(0xFF262626) else Color(0xFFEEEDE9),
        soft = if (dark) Color(0xFF303030) else Color(0xFFEAE9E5),
        border = if (dark) Color(0xFF303030) else Color(0xFFDEDEDB),
        accent = accent,
        text = if (dark) Color(0xFFF1F1F1) else Color(0xFF202020),
        green = if (dark) Color(0xFF5DD9A1) else Color(0xFF12714F),
        amber = if (dark) Color(0xFFE2A75F) else Color(0xFF925406),
        red = if (dark) Color(0xFFFF7B7B) else Color(0xFFB92E40),
        paper = panel(if (dark) Color(0xFF1B1814) else Color(0xFFFBF7EC)),
        paperDeep = if (dark) Color(0xFF15130F) else Color(0xFFF3EDDD),
        ink = if (dark) Color(0xFFF4EEDF) else Color(0xFF14120E)
    )
}

internal val LocalNimboColors = staticCompositionLocalOf { nimboColors(NimboAppearance(), true) }
