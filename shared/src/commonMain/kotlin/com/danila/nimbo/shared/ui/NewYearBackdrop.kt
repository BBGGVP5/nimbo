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
import androidx.compose.ui.graphics.StrokeCap
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.sin

/**
 * Cheap New Year layer: one vertical gradient, two garland strands and a
 * deterministic snow field. Every position comes from [newYearNoise], so the
 * frame allocates no lists and the static (reduced-motion) frame is identical
 * in layout to the animated one.
 */
@Composable
fun NewYearBackdrop(
    dark: Boolean,
    motionEnabled: Boolean,
    modifier: Modifier = Modifier
) {
    val tokens = remember(dark) { NimboSeasonalThemes.palette(dark) }
    val phase = rememberNimboBackgroundPhase(enabled = motionEnabled, periodSeconds = 42f)
    val snow = if (dark) tokens.snow else tokens.accentIce

    Box(modifier = modifier.fillMaxSize().background(Brush.verticalGradient(tokens.gradient))) {
        Canvas(Modifier.fillMaxSize()) {
            val w = size.width
            val h = size.height
            if (w <= 0f || h <= 0f) return@Canvas
            val minDim = size.minDimension
            val time = phase.value

            // Subtle warm festive top glow matching Desktop.
            drawRect(
                brush = Brush.radialGradient(
                    colors = listOf(
                        tokens.accent.copy(alpha = if (dark) 0.14f else 0.10f),
                        Color.Transparent
                    ),
                    center = Offset(w * 0.5f, h * 0.05f),
                    radius = maxOf(w, h) * 0.55f
                )
            )

            // Classic draped gold arch garland pinned cleanly across the top edge.
            val archCount = 5
            val stepW = w / archCount.toFloat()
            val topY = h * 0.042f
            val sag = (minDim * 0.025f).coerceIn(10f, 22f)
            val wireColor = tokens.garland.copy(alpha = if (dark) 0.36f else 0.28f)
            for (arch in 0 until archCount) {
                val x0 = arch * stepW
                val samples = 12
                var prev = Offset(x0, topY)
                for (s in 1..samples) {
                    val f = s / samples.toFloat()
                    val x = x0 + f * stepW
                    val y = topY + kotlin.math.sin(f * PI.toFloat()) * sag
                    val curr = Offset(x, y)
                    drawLine(
                        color = wireColor,
                        start = prev,
                        end = curr,
                        strokeWidth = (minDim * 0.0028f).coerceIn(1.5f, 3f),
                        cap = StrokeCap.Round
                    )
                    prev = curr
                }
                val bx = x0 + 0.5f * stepW
                val by = topY + sag + 2f
                val twinkle = 0.68f + 0.32f * sin(
                    (time * (0.9f + newYearNoise(arch, 3)) + newYearNoise(arch, 7)) * (PI * 2.0).toFloat()
                )
                val bulbColor = if (arch % 2 == 0) tokens.garland else tokens.accentIce
                val bulbRadius = (minDim * 0.007f).coerceIn(3f, 5.5f)
                drawCircle(
                    color = bulbColor.copy(alpha = (if (dark) 0.20f else 0.16f) * twinkle),
                    radius = bulbRadius * 2.8f,
                    center = Offset(bx, by)
                )
                drawCircle(
                    color = bulbColor.copy(alpha = (if (dark) 0.88f else 0.72f) * twinkle),
                    radius = bulbRadius,
                    center = Offset(bx, by)
                )
            }

            // Fine slow-drifting snow field; deterministic per-flake positions.
            repeat(48) { index ->
                val speed = 0.045f + newYearNoise(index, 41) * 0.075f
                val drift = sin(
                    (time * 0.8f + newYearNoise(index, 43)) * (PI * 2.0).toFloat()
                ) * w * 0.014f
                val x = newYearNoise(index, 42) * w + drift
                val y = ((newYearNoise(index, 44) + time * speed) % 1f) * h
                val radius = minDim * (0.0018f + 0.0028f * newYearNoise(index, 45))
                drawCircle(
                    color = snow.copy(alpha = (if (dark) 0.38f else 0.22f) + 0.25f * newYearNoise(index, 46)),
                    radius = radius,
                    center = Offset(x, y)
                )
            }

            // Bottom vignette keeps the navigation bar readable over the snow.
            if (dark) {
                drawRect(
                    brush = Brush.verticalGradient(
                        listOf(Color.Transparent, tokens.backgroundDeep.copy(alpha = 0.72f)),
                        startY = h * 0.62f,
                        endY = h
                    )
                )
            }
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
                color = if (index % 3 == 0) tokens.accentIce else tokens.garland,
                radius = size.minDimension * 0.055f,
                center = Offset(x, y)
            )
        }
    }
}
