package com.danila.nimbo.ui.components

import com.danila.nimbo.shared.ui.nimboSwitchLens
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.danila.nimbo.ui.theme.ElementStyleMode
import com.danila.nimbo.ui.theme.LocalElementStyleMode
import com.danila.nimbo.ui.theme.LocalNebulaColors

/**
 * Общий геометрический контракт Manga. Экранные компоненты не должны
 * самостоятельно оставлять стеклянные радиусы 14–26 dp.
 */
@Composable
fun nimboControlShape(
    defaultRadius: Dp,
    mangaRadius: Dp = 3.dp
): RoundedCornerShape = RoundedCornerShape(
    if (LocalElementStyleMode.current == ElementStyleMode.MANGA) mangaRadius else defaultRadius
)

@Composable
fun nimboControlBorderColor(
    default: Color,
    selected: Boolean = false
): Color {
    val colors = LocalNebulaColors.current
    return if (LocalElementStyleMode.current == ElementStyleMode.MANGA) {
        if (selected) colors.accent else colors.panelBorder
    } else default
}

@Composable
fun nimboControlBorderWidth(
    default: Dp = 1.dp,
    selected: Boolean = false
): Dp = if (LocalElementStyleMode.current == ElementStyleMode.MANGA) {
    if (selected) 2.dp else 1.5.dp
} else default

@Composable
fun nimboControlContainer(
    default: Color,
    selected: Boolean = false
): Color {
    val colors = LocalNebulaColors.current
    return if (LocalElementStyleMode.current == ElementStyleMode.MANGA) {
        val paper = colors.controlFill.copy(alpha = 1f)
        if (selected) colors.accent.copy(alpha = 0.14f).compositeOver(paper) else paper
    } else default
}

/**
 * Material Switch не меняет форму трека. Для Manga рисуем компактный
 * прямоугольный переключатель с чернильным контуром; остальные темы получают
 * стандартный Material-компонент и сохраняют прежнее поведение.
 */
@Composable
fun NimboStyleSwitch(
    checked: Boolean,
    onCheckedChange: ((Boolean) -> Unit)?,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    checkedTrackColor: Color = LocalNebulaColors.current.accent,
    checkedThumbColor: Color = LocalNebulaColors.current.textPrimary,
    uncheckedTrackColor: Color = LocalNebulaColors.current.controlFill,
    uncheckedThumbColor: Color = LocalNebulaColors.current.textSecondary,
    uncheckedBorderColor: Color = LocalNebulaColors.current.panelBorder
) {
    val colors = LocalNebulaColors.current
    Switch(checked = checked, onCheckedChange = onCheckedChange, enabled = enabled,
        modifier = modifier.heightIn(min = 48.dp).nimboSwitchLens(enabled = enabled),
        colors = SwitchDefaults.colors(
            checkedTrackColor = colors.accent, checkedThumbColor = contrastingLabel(colors.accent),
            uncheckedTrackColor = colors.controlFill, uncheckedThumbColor = colors.textSecondary,
            uncheckedBorderColor = colors.panelBorder))

}
