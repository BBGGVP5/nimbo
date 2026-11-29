package com.danila.nimbo.ui.theme

import androidx.compose.material3.ColorScheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.ui.graphics.Color

/** Universal-v2 neutral roles, including the container roles used by native dialogs. */
internal fun universalColorScheme(dark: Boolean): ColorScheme {
    val canvas = Color(if (dark) 0xFF121212 else 0xFFF5F4F1)
    val panel = Color(if (dark) 0xFF1C1C1C else 0xFFFFFFFF)
    val raised = Color(if (dark) 0xFF262626 else 0xFFEEEDE9)
    val ink = Color(if (dark) 0xFFF1F1F1 else 0xFF202020)
    val secondary = Color(if (dark) 0xFFA0A0A0 else 0xFF676767)
    val border = Color(if (dark) 0xFF303030 else 0xFFDEDEDB)
    val accent = Color(if (dark) 0xFFE8E8E8 else 0xFF202020)
    return (if (dark) darkColorScheme() else lightColorScheme()).copy(
        primary = accent, onPrimary = canvas, primaryContainer = raised, onPrimaryContainer = ink,
        secondary = ink, onSecondary = canvas, secondaryContainer = raised, onSecondaryContainer = ink,
        tertiary = secondary, onTertiary = canvas, tertiaryContainer = raised, onTertiaryContainer = ink,
        background = canvas, onBackground = ink, surface = panel, onSurface = ink,
        surfaceVariant = raised, onSurfaceVariant = secondary, outline = secondary, outlineVariant = border,
        surfaceTint = Color.Transparent, surfaceDim = canvas, surfaceBright = raised,
        surfaceContainerLowest = canvas, surfaceContainerLow = panel, surfaceContainer = panel,
        surfaceContainerHigh = raised, surfaceContainerHighest = raised,
        error = Color(if (dark) 0xFFFF9292 else 0xFFAF2424),
        onError = Color(if (dark) 0xFF350606 else 0xFFFFFFFF),
        errorContainer = Color(if (dark) 0xFF402323 else 0xFFFFE8E8),
        onErrorContainer = Color(if (dark) 0xFFFFCACA else 0xFF711616)
    )
}
