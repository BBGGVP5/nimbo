package com.danila.nimbo.shared.ui

import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

data class NimboTabSizing(val fontSize: TextUnit, val weights: List<Float>)

/** Allocate the same breathing room to each label, even when the titles differ in length.
 * Measure the bold face so changing selection never shifts the other icons. */
@Composable
fun nimboTabSizing(labels: List<String>, width: Dp, style: TextStyle): NimboTabSizing {
    val measurer = rememberTextMeasurer()
    val density = LocalDensity.current
    val bold = style.copy(fontWeight = FontWeight.Bold, fontSize = 11.sp, letterSpacing = 0.sp)
    val natural = labels.map { measurer.measure(it, style = bold, softWrap = false, maxLines = 1).size.width }
    val space = with(density) { (width - 2.dp * (labels.size - 1)).toPx().coerceAtLeast(1f) }
    val gap = with(density) { 10.dp.toPx() }
    val scale = ((space - labels.size * gap) / natural.sum().coerceAtLeast(1)).coerceIn(.1f, 1f)
    val extra = (space - scale * natural.sum()) / labels.size
    return NimboTabSizing((11 * scale).sp, natural.map { (it * scale + extra).coerceAtLeast(1f) })
}
