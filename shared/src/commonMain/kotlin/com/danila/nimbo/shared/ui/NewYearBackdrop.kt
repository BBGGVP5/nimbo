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

            // Garland: two shallow strands pinned near the top. Segments are
            // drawn one by one, so no Path is allocated per frame.
            repeat(2) { strand ->
                val yBase = h * (0.075f + strand * 0.055f)
                val amp = h * (0.018f + strand * 0.006f)
                val segments = 34
                var previous = Offset(0f, yBase)
                for (step in 1..segments) {
                    val k = step / segments.toFloat()
                    val y = yBase + sin((k * 1.6f + strand * 0.37f) * PI.toFloat()) * amp
                    val current = Offset(w * k, y)
                    drawLine(
                        color = tokens.garland.copy(alpha = if (dark) 0.42f else 0.34f),
                        start = previous,
                        end = current,
                        strokeWidth = minDim * 0.0035f,
                        cap = StrokeCap.Round
                    )
                    if (step % 3 == 0) {
                        val twinkle = 0.55f + 0.45f * sin(
                            (time * (1.0f + newYearNoise(step, strand)) + newYearNoise(step, strand + 9)) *
                                (PI * 2.0).toFloat()
                        )
                        val bulb = minDim * (0.008f + 0.004f * newYearNoise(step, strand + 3))
                        val color = if ((step / 3) % 2 == 0) tokens.garland else tokens.accentIce
                        drawCircle(
                            color = color.copy(alpha = (if (dark) 0.55f else 0.42f) * twinkle),
                            radius = bulb,
                            center = current
                        )
                    }
                    previous = current
                }
            }

            // Snow: deterministic flake field; speed and size vary per index.
            repeat(54) { index ->
                val speed = 0.05f + newYearNoise(index, 41) * 0.10f
                val drift = sin(
                    (time * 0.9f + newYearNoise(index, 43)) * (PI * 2.0).toFloat()
                ) * w * 0.018f
                val x = newYearNoise(index, 42) * w + drift
                val y = ((newYearNoise(index, 44) + time * speed) % 1f) * h
                val radius = minDim * (0.0025f + 0.0045f * newYearNoise(index, 45))
                drawCircle(
                    color = snow.copy(alpha = (if (dark) 0.55f else 0.30f) + 0.30f * newYearNoise(index, 46)),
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
