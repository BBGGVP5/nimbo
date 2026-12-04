package com.danila.nimbo.shared.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.sin

/**
 * Festive New Year layer: pine-charcoal winter backdrop, classic multi-color
 * draped garland across the top, layered spruce trees with tiny twinkling
 * lights along the bottom horizon, and 3-layer snow with rotating 6-point
 * crystal snowflakes.
 */
@Composable
fun NewYearBackdrop(
    dark: Boolean,
    motionEnabled: Boolean,
    modifier: Modifier = Modifier
) {
    val tokens = remember(dark) { NimboSeasonalThemes.palette(dark) }
    val phase = rememberNimboBackgroundPhase(enabled = motionEnabled, periodSeconds = 42f)
    val snow = if (dark) tokens.snow else tokens.textSecondary.copy(alpha = 0.55f)
    val garlandColors = remember(dark) {
        if (dark) {
            listOf(
                Color(0xFFF2C96B), // warm champagne gold
                Color(0xFFE5484D), // festive crimson
                Color(0xFF4ADE80), // pine emerald
                Color(0xFFFFF3D6)  // warm white bulb
            )
        } else {
            listOf(
                Color(0xFFB0252C),
                Color(0xFF146642),
                Color(0xFF9E6B0B),
                Color(0xFFD94A4A)
            )
        }
    }

    Box(modifier = modifier.fillMaxSize().background(Brush.verticalGradient(tokens.gradient))) {
        Canvas(Modifier.fillMaxSize()) {
            val w = size.width
            val h = size.height
            if (w <= 0f || h <= 0f) return@Canvas
            val minDim = size.minDimension
            val time = phase.value

            // Subtle warm festive candle glow near the top header.
            drawRect(
                brush = Brush.radialGradient(
                    colors = listOf(
                        tokens.accent.copy(alpha = if (dark) 0.11f else 0.08f),
                        Color.Transparent
                    ),
                    center = Offset(w * 0.5f, h * 0.04f),
                    radius = maxOf(w, h) * 0.48f
                )
            )

            // Layered winter pine trees along the bottom horizon.
            drawFestiveTreeline(w, h, dark, time, garlandColors)

            // Classic draped garland arches along the top edge.
            val archCount = 5
            val stepW = w / archCount.toFloat()
            val topY = h * 0.040f
            val sag = (minDim * 0.026f).coerceIn(10f, 22f)
            val wireColor = if (dark) Color(0xFF3E594A).copy(alpha = 0.72f) else Color(0xFF284636).copy(alpha = 0.45f)
            for (arch in 0 until archCount) {
                val x0 = arch * stepW
                val samples = 12
                var prev = Offset(x0, topY)
                for (s in 1..samples) {
                    val f = s / samples.toFloat()
                    val x = x0 + f * stepW
                    val y = topY + sin(f * PI.toFloat()) * sag
                    val curr = Offset(x, y)
                    drawLine(
                        color = wireColor,
                        start = prev,
                        end = curr,
                        strokeWidth = (minDim * 0.0032f).coerceIn(1.5f, 3.2f),
                        cap = StrokeCap.Round
                    )
                    // Bulbs at quarter, center, and three-quarter points along each arch.
                    if (s == 3 || s == 6 || s == 9) {
                        val idx = arch * 3 + (s / 3)
                        val twinkle = 0.65f + 0.35f * sin(
                            (time * (0.9f + newYearNoise(idx, 3)) + newYearNoise(idx, 7)) * (PI * 2.0).toFloat()
                        )
                        val bulbColor = garlandColors[idx % garlandColors.size]
                        val bulbRadius = if (s == 6) (minDim * 0.0072f).coerceIn(3.2f, 5.2f) else (minDim * 0.0054f).coerceIn(2.4f, 4.0f)
                        val center = Offset(curr.x, curr.y + bulbRadius * 0.5f)
                        drawCircle(
                            color = bulbColor.copy(alpha = (if (dark) 0.22f else 0.14f) * twinkle),
                            radius = bulbRadius * 2.9f,
                            center = center
                        )
                        drawCircle(
                            color = bulbColor.copy(alpha = (if (dark) 0.92f else 0.78f) * twinkle),
                            radius = bulbRadius,
                            center = center
                        )
                    }
                    prev = curr
                }
            }

            // Layer 1 & 2: soft drifting snow particles (far + mid depth).
            repeat(38) { index ->
                val depth = newYearNoise(index, 39)
                val speed = 0.04f + depth * 0.08f
                val drift = sin(
                    (time * (0.7f + depth * 0.4f) + newYearNoise(index, 43)) * (PI * 2.0).toFloat()
                ) * w * (0.012f + depth * 0.012f)
                val x = newYearNoise(index, 42) * w + drift
                val y = ((newYearNoise(index, 44) + time * speed) % 1f) * h
                val radius = minDim * (0.0016f + 0.0028f * depth)
                val alpha = (if (dark) 0.22f else 0.16f) + 0.32f * depth
                if (depth > 0.55f) {
                    drawCircle(color = snow.copy(alpha = alpha * 0.28f), radius = radius * 2.2f, center = Offset(x, y))
                }
                drawCircle(color = snow.copy(alpha = alpha), radius = radius, center = Offset(x, y))
            }

            // Layer 3: foreground rotating 6-point crystal snowflakes.
            repeat(12) { index ->
                val speed = 0.065f + newYearNoise(index, 61) * 0.055f
                val drift = sin((time * 0.85f + newYearNoise(index, 63)) * (PI * 2.0).toFloat()) * w * 0.024f
                val x = newYearNoise(index, 62) * w + drift
                val y = ((newYearNoise(index, 64) + time * speed) % 1f) * h
                val r = minDim * (0.0075f + 0.0055f * newYearNoise(index, 65))
                val spin = (time * (0.4f + newYearNoise(index, 66) * 0.6f) + newYearNoise(index, 67)) * (PI * 2.0).toFloat()
                val alpha = if (dark) 0.36f + 0.26f * newYearNoise(index, 68) else 0.24f + 0.18f * newYearNoise(index, 68)
                drawCrystalSnowflake(
                    center = Offset(x, y),
                    radius = r,
                    rotationRad = spin,
                    color = snow.copy(alpha = alpha)
                )
            }

            // Subtle bottom vignette keeps the navigation bar crisp.
            if (dark) {
                drawRect(
                    brush = Brush.verticalGradient(
                        listOf(Color.Transparent, tokens.backgroundDeep.copy(alpha = 0.68f)),
                        startY = h * 0.72f,
                        endY = h
                    )
                )
            }
        }
    }
}

private fun DrawScope.drawCrystalSnowflake(
    center: Offset,
    radius: Float,
    rotationRad: Float,
    color: Color
) {
    val stroke = (radius * 0.19f).coerceIn(0.9f, 1.8f)
    for (arm in 0 until 6) {
        val angle = rotationRad + arm * (PI.toFloat() / 3f)
        val dx = cos(angle)
        val dy = sin(angle)
        val tip = Offset(center.x + dx * radius, center.y + dy * radius)
        drawLine(color = color, start = center, end = tip, strokeWidth = stroke, cap = StrokeCap.Round)
        // Small crystalline side barbs at 62% of arm length.
        val mid = Offset(center.x + dx * radius * 0.60f, center.y + dy * radius * 0.60f)
        val barbLen = radius * 0.34f
        val leftAngle = angle - 0.58f
        val rightAngle = angle + 0.58f
        drawLine(
            color = color,
            start = mid,
            end = Offset(mid.x + cos(leftAngle) * barbLen, mid.y + sin(leftAngle) * barbLen),
            strokeWidth = stroke * 0.8f,
            cap = StrokeCap.Round
        )
        drawLine(
            color = color,
            start = mid,
            end = Offset(mid.x + cos(rightAngle) * barbLen, mid.y + sin(rightAngle) * barbLen),
            strokeWidth = stroke * 0.8f,
            cap = StrokeCap.Round
        )
    }
}

private fun DrawScope.drawFestiveTreeline(
    w: Float,
    h: Float,
    dark: Boolean,
    time: Float,
    ornaments: List<Color>
) {
    val treeColorBack = if (dark) Color(0xFF15251D).copy(alpha = 0.65f) else Color(0xFF1F4E37).copy(alpha = 0.14f)
    val treeColorFront = if (dark) Color(0xFF1C3227).copy(alpha = 0.72f) else Color(0xFF18452F).copy(alpha = 0.19f)
    val snowCapColor = if (dark) Color(0xFFF8F5EE).copy(alpha = 0.16f) else Color(0xFFFFFFFF).copy(alpha = 0.45f)
    val trees = listOf(
        Triple(0.06f, 0.14f, 0.12f),
        Triple(0.18f, 0.10f, 0.09f),
        Triple(0.84f, 0.11f, 0.095f),
        Triple(0.94f, 0.155f, 0.13f)
    )
    trees.forEachIndexed { idx, (xNorm, heightNorm, halfWNorm) ->
        val baseX = w * xNorm
        val baseY = h
        val treeH = h * heightNorm
        val halfW = w * halfWNorm
        val fill = if (idx == 0 || idx == 3) treeColorFront else treeColorBack
        // 3 layered spruce tiers
        for (tier in 0..2) {
            val tierTop = baseY - treeH * (1f - tier * 0.25f)
            val tierBottom = baseY - treeH * (0.48f - tier * 0.24f)
            val tierHalfW = halfW * (0.48f + tier * 0.28f)
            val path = Path().apply {
                moveTo(baseX, tierTop)
                lineTo(baseX + tierHalfW, tierBottom)
                lineTo(baseX - tierHalfW, tierBottom)
                close()
            }
            drawPath(path, fill)
            // Subtle snow-frosted tip on top tier
            if (tier == 0) {
                val cap = Path().apply {
                    moveTo(baseX, tierTop)
                    lineTo(baseX + tierHalfW * 0.42f, tierTop + (tierBottom - tierTop) * 0.36f)
                    lineTo(baseX - tierHalfW * 0.42f, tierTop + (tierBottom - tierTop) * 0.36f)
                    close()
                }
                drawPath(cap, snowCapColor)
            }
        }
        // Star on top of tall trees + 2 subtle ornament lights
        if (idx == 0 || idx == 3) {
            val starY = baseY - treeH - 3f
            drawCircle(Color(0xFFF2C96B).copy(alpha = if (dark) 0.32f else 0.22f), radius = 6f, center = Offset(baseX, starY))
            drawCircle(Color(0xFFF2C96B).copy(alpha = if (dark) 0.85f else 0.65f), radius = 2.4f, center = Offset(baseX, starY))
            val twinkle = 0.55f + 0.45f * sin((time * 1.1f + idx * 1.7f) * (PI * 2.0).toFloat())
            val o1 = Offset(baseX - halfW * 0.28f, baseY - treeH * 0.42f)
            val o2 = Offset(baseX + halfW * 0.32f, baseY - treeH * 0.22f)
            drawCircle(ornaments[idx % ornaments.size].copy(alpha = 0.62f * twinkle), radius = 2.2f, center = o1)
            drawCircle(ornaments[(idx + 1) % ornaments.size].copy(alpha = 0.58f * (1.2f - twinkle * 0.4f)), radius = 2.2f, center = o2)
        }
    }
}

/** Deterministic 0..1 noise; same flake lands on the same spot every frame. */
private fun newYearNoise(index: Int, salt: Int): Float {
    val x = sin(index * 12.9898f + salt * 78.233f) * 43758.547f
    return x - floor(x)
}

/** A small garland header used by the appearance settings preview. */
@Composable
internal fun NewYearPreviewStrip(modifier: Modifier = Modifier) {
    val tokens = NimboSeasonalThemes.dark
    Canvas(modifier) {
        repeat(12) { index ->
            val k = index / 11f
            val x = size.width * k
            val y = size.height * (0.58f + 0.18f * cos(k * 2.2f * PI.toFloat()))
            drawCircle(
                color = when (index % 3) {
                    0 -> tokens.red
                    1 -> tokens.green
                    else -> tokens.garland
                },
                radius = size.minDimension * 0.055f,
                center = Offset(x, y)
            )
        }
    }
}
