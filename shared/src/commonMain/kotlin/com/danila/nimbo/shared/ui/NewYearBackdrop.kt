package com.danila.nimbo.shared.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.math.sin

/** True while New Year seasonal snow effects are enabled on Android or iOS. */
val LocalNimboSeasonalSnow = staticCompositionLocalOf { false }

/** Dark-surface hint for snow cap contrast on both Android and iOS. */
val LocalNimboSeasonalDark = staticCompositionLocalOf { true }

/**
 * Festive New Year layer: pine-charcoal winter backdrop, classic multi-color
 * draped garland across the top, layered spruce trees with tiny twinkling
 * lights along the bottom horizon, and brisk 3-layer snow with rotating 6-point
 * crystal snowflakes.
 */
@Composable
fun NewYearBackdrop(
    dark: Boolean,
    motionEnabled: Boolean,
    modifier: Modifier = Modifier
) {
    val tokens = remember(dark) { NimboSeasonalThemes.palette(dark) }
    val phase = rememberNimboBackgroundPhase(enabled = motionEnabled, periodSeconds = 22f)
    val snow = if (dark) tokens.snow else tokens.textSecondary.copy(alpha = 0.55f)
    val treePath = remember { Path() }
    val capPath = remember { Path() }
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
            drawFestiveTreeline(w, h, dark, time, garlandColors, treePath, capPath)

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

            // Layer 1 & 2: brisk dense snow particles (far + mid depth).
            repeat(76) { index ->
                val depth = newYearNoise(index, 39)
                val speed = 0.055f + depth * 0.095f
                val drift = sin(
                    (time * (0.95f + depth * 0.55f) + newYearNoise(index, 43)) * (PI * 2.0).toFloat()
                ) * w * (0.015f + depth * 0.014f)
                val x = newYearNoise(index, 42) * w + drift
                val y = ((newYearNoise(index, 44) + time * speed) % 1f) * h
                val radius = minDim * (0.0018f + 0.0032f * depth)
                val alpha = (if (dark) 0.25f else 0.18f) + 0.36f * depth
                if (depth > 0.52f) {
                    drawCircle(color = snow.copy(alpha = alpha * 0.28f), radius = radius * 2.2f, center = Offset(x, y))
                }
                drawCircle(color = snow.copy(alpha = alpha), radius = radius, center = Offset(x, y))
            }

            // Layer 3: foreground rotating 6-point crystal snowflakes.
            repeat(24) { index ->
                val speed = 0.085f + newYearNoise(index, 61) * 0.075f
                val drift = sin((time * 1.15f + newYearNoise(index, 63)) * (PI * 2.0).toFloat()) * w * 0.028f
                val x = newYearNoise(index, 62) * w + drift
                val y = ((newYearNoise(index, 64) + time * speed) % 1f) * h
                val r = minDim * (0.0078f + 0.0058f * newYearNoise(index, 65))
                val spin = (time * (0.65f + newYearNoise(index, 66) * 0.75f) + newYearNoise(index, 67)) * (PI * 2.0).toFloat()
                val alpha = if (dark) 0.40f + 0.28f * newYearNoise(index, 68) else 0.26f + 0.20f * newYearNoise(index, 68)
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

private val FESTIVE_TREES = listOf(
    Triple(0.06f, 0.14f, 0.12f),
    Triple(0.18f, 0.10f, 0.09f),
    Triple(0.84f, 0.11f, 0.095f),
    Triple(0.94f, 0.155f, 0.13f)
)

private fun DrawScope.drawFestiveTreeline(
    w: Float,
    h: Float,
    dark: Boolean,
    time: Float,
    ornaments: List<Color>,
    treePath: Path,
    capPath: Path
) {
    val treeColorBack = if (dark) Color(0xFF15251D).copy(alpha = 0.65f) else Color(0xFF1F4E37).copy(alpha = 0.14f)
    val treeColorFront = if (dark) Color(0xFF1C3227).copy(alpha = 0.72f) else Color(0xFF18452F).copy(alpha = 0.19f)
    val snowCapColor = if (dark) Color(0xFFF8F5EE).copy(alpha = 0.16f) else Color(0xFFFFFFFF).copy(alpha = 0.45f)
    FESTIVE_TREES.forEachIndexed { idx, (xNorm, heightNorm, halfWNorm) ->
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
            treePath.reset()
            treePath.moveTo(baseX, tierTop)
            treePath.lineTo(baseX + tierHalfW, tierBottom)
            treePath.lineTo(baseX - tierHalfW, tierBottom)
            treePath.close()
            drawPath(treePath, fill)
            // Subtle snow-frosted tip on top tier
            if (tier == 0) {
                capPath.reset()
                capPath.moveTo(baseX, tierTop)
                capPath.lineTo(baseX + tierHalfW * 0.42f, tierTop + (tierBottom - tierTop) * 0.36f)
                capPath.lineTo(baseX - tierHalfW * 0.42f, tierTop + (tierBottom - tierTop) * 0.36f)
                capPath.close()
                drawPath(capPath, snowCapColor)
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

private const val SNOW_CAP_SEGS = 28
private const val SNOW_CAP_COLS = SNOW_CAP_SEGS + 1
private const val SNOW_CAP_PARTICLES = 20

private class SnowCapParticle(
    var x: Float = 0f,
    var y: Float = 0f,
    var vx: Float = 0f,
    var vy: Float = 0f,
    var age: Float = 0f,
    var life: Float = 0f,
    var radius: Float = 0f
)

private fun brushSnowBuckets(
    buckets: FloatArray,
    x0: Float,
    x1: Float,
    fromX: Float,
    toX: Float,
    radiusPx: Float,
    strength: Float
): Float {
    val span = (x1 - x0).coerceAtLeast(1f)
    val segMin = minOf(fromX, toX)
    val segMax = maxOf(fromX, toX)
    var cleared = 0f
    for (i in 0 until SNOW_CAP_COLS) {
        val vx = x0 + span * (i / SNOW_CAP_SEGS.toFloat())
        val dist = when {
            vx < segMin -> segMin - vx
            vx > segMax -> vx - segMax
            else -> 0f
        }
        val cur = buckets[i]
        if (dist < radiusPx && cur > 0.001f) {
            val falloff = (1f - dist / radiusPx).pow(1.45f)
            val drop = (cur * falloff * strength).coerceAtMost(cur)
            buckets[i] = (cur - drop).coerceAtLeast(0f)
            cleared += drop
        }
    }
    return cleared
}

/**
 * Interactive brushable snow drift resting on top of buttons and cards in New Year theme.
 * Observes pointer input passively on [PointerEventPass.Initial] so clicks, scrolls and drags
 * pass straight through untouched: dragging/sweeping across the top rim gradually brushes away
 * only the snow under the finger/cursor with directional sparks, and cleared spots refill slowly.
 */
fun Modifier.nimboBrushableSnowCap(cornerRadius: Dp = 15.dp): Modifier = composed {
    if (!LocalNimboSeasonalSnow.current) return@composed this
    val dark = LocalNimboSeasonalDark.current
    val buckets = remember { FloatArray(SNOW_CAP_COLS) { 1f } }
    val particles = remember { Array(SNOW_CAP_PARTICLES) { SnowCapParticle() } }
    var nextParticle by remember { mutableIntStateOf(0) }
    var idleDelaySec by remember { mutableFloatStateOf(0f) }
    var active by remember { mutableStateOf(false) }
    var frameTick by remember { mutableIntStateOf(0) }

    LaunchedEffect(active) {
        if (!active) return@LaunchedEffect
        var lastNs = 0L
        while (active) {
            withFrameNanos { ns ->
                val dt = if (lastNs == 0L) 0.016f else ((ns - lastNs) / 1_000_000_000f).coerceIn(0f, 0.08f)
                lastNs = ns
                var hasParticles = false
                for (pt in particles) {
                    if (pt.life > 0f) {
                        pt.age += dt
                        if (pt.age >= pt.life) {
                            pt.life = 0f
                        } else {
                            pt.x += pt.vx * dt
                            pt.y += pt.vy * dt
                            pt.vy += 260f * dt
                            pt.vx *= (1f - 1.4f * dt).coerceAtLeast(0f)
                            hasParticles = true
                        }
                    }
                }
                var anyDepleted = false
                if (idleDelaySec > 0f) {
                    idleDelaySec = (idleDelaySec - dt).coerceAtLeast(0f)
                    anyDepleted = buckets.any { it < 0.999f }
                } else {
                    for (i in 0 until SNOW_CAP_COLS) {
                        if (buckets[i] < 1f) {
                            buckets[i] = (buckets[i] + dt * 0.056f).coerceAtMost(1f)
                            if (buckets[i] < 0.999f) anyDepleted = true
                        }
                    }
                }
                frameTick++
                if (!hasParticles && !anyDepleted) {
                    active = false
                }
            }
        }
    }

    val snowFill = if (dark) Color(0xFFF7FAFF).copy(alpha = 0.88f) else Color(0xFFDFECFC).copy(alpha = 0.90f)
    val snowEdge = if (dark) Color(0xFFC9DFF8).copy(alpha = 0.45f) else Color(0xFF9BBDE4).copy(alpha = 0.58f)

    this
        .pointerInput(cornerRadius) {
            awaitPointerEventScope {
                var prevPos: Offset? = null
                while (true) {
                    val event = awaitPointerEvent(PointerEventPass.Initial)
                    val change = event.changes.firstOrNull()
                    if (change == null) {
                        prevPos = null
                        continue
                    }
                    val pos = change.position
                    val inset = (cornerRadius.toPx() * 0.55f).coerceIn(5.dp.toPx(), 14.dp.toPx())
                    val x0 = inset
                    val x1 = (size.width - inset).coerceAtLeast(x0 + 1f)
                    val inTopRim = pos.y in (-12f)..(26.dp.toPx().coerceAtMost(size.height.toFloat()))
                    val brushRadius = 24.dp.toPx()

                    fun spawnFlakes(originX: Float, dirX: Float, count: Int) {
                        val dpScale = 1.dp.toPx()
                        repeat(count) { k ->
                            val slot = nextParticle % SNOW_CAP_PARTICLES
                            nextParticle++
                            val n1 = newYearNoise(slot + k * 7, 17)
                            val n2 = newYearNoise(slot + k * 11, 23)
                            val n3 = newYearNoise(slot + k * 13, 31)
                            val ang = (n1 - 0.5f) * 2.2f - (PI / 2.0).toFloat()
                            val spd = (24f + n2 * 40f) * dpScale
                            val pt = particles[slot]
                            pt.x = originX + (n3 - 0.5f) * 10f * dpScale
                            pt.y = 2f * dpScale
                            pt.vx = cos(ang) * spd + dirX * 4.2f
                            pt.vy = sin(ang) * spd * 0.65f - 10f * dpScale
                            pt.age = 0f
                            pt.life = 0.45f + n2 * 0.30f
                            pt.radius = (1.4f + n3 * 1.7f) * dpScale
                        }
                    }

                    if (!change.pressed) {
                        // Support mouse hover sweeping on tablets/WSA/Desktop Compose too
                        if (inTopRim && pos.x in (-6f)..(size.width + 6f)) {
                            val prev = prevPos
                            if (prev != null) {
                                val dx = pos.x - prev.x
                                val dy = pos.y - prev.y
                                val dist = hypot(dx, dy)
                                if (dist > 2f) {
                                    val strength = (dist / 16.dp.toPx()).coerceIn(0.30f, 0.92f)
                                    val cleared = brushSnowBuckets(buckets, x0, x1, prev.x, pos.x, brushRadius, strength)
                                    if (cleared > 0.04f) {
                                        spawnFlakes(pos.x.coerceIn(x0, x1), dx.coerceIn(-26f, 26f), (2 + (cleared * 2.4f).toInt()).coerceAtMost(5))
                                        idleDelaySec = 2.4f
                                        active = true
                                        frameTick++
                                    }
                                }
                            }
                            prevPos = pos
                        } else {
                            prevPos = null
                        }
                        continue
                    }

                    if (prevPos == null) {
                        // Localized tap brush right where finger touched
                        val cleared = brushSnowBuckets(buckets, x0, x1, pos.x, pos.x, brushRadius * 0.92f, 0.74f)
                        if (cleared > 0.05f) {
                            spawnFlakes(pos.x.coerceIn(x0, x1), 0f, 5)
                            idleDelaySec = 2.4f
                            active = true
                            frameTick++
                        }
                    } else if (inTopRim) {
                        val dx = pos.x - prevPos.x
                        val dy = pos.y - prevPos.y
                        val dist = hypot(dx, dy)
                        if (dist > 2f) {
                            val strength = (dist / 16.dp.toPx()).coerceIn(0.32f, 0.92f)
                            val cleared = brushSnowBuckets(buckets, x0, x1, prevPos.x, pos.x, brushRadius, strength)
                            if (cleared > 0.04f) {
                                spawnFlakes(pos.x.coerceIn(x0, x1), dx.coerceIn(-26f, 26f), (2 + (cleared * 2.5f).toInt()).coerceAtMost(5))
                                idleDelaySec = 2.4f
                                active = true
                                frameTick++
                            }
                        }
                    }
                    prevPos = pos
                }
            }
        }
        .drawWithContent {
            // Observe frameTick so draw invalidates smoothly while brushing/refilling
            val ignoredTick = frameTick
            drawContent()
            if (ignoredTick < 0 || size.width < 46.dp.toPx() || size.height < 22.dp.toPx()) return@drawWithContent
            val inset = (cornerRadius.toPx() * 0.55f).coerceIn(5.dp.toPx(), 14.dp.toPx())
            val x0 = inset
            val x1 = size.width - inset
            if (x1 <= x0 + 16f) return@drawWithContent

            val span = x1 - x0
            val seed = (size.width.roundToInt() * 31) xor size.height.roundToInt()
            val phase = newYearNoise(seed, 5) * (PI * 2.0).toFloat()
            val smooth = FloatArray(SNOW_CAP_COLS) { i ->
                val l = buckets[(i - 1).coerceAtLeast(0)]
                val m = buckets[i]
                val r = buckets[(i + 1).coerceAtMost(SNOW_CAP_SEGS)]
                (l * 0.2f + m * 0.6f + r * 0.2f).coerceIn(0f, 1f)
            }

            // Render each contiguous remaining snowdrift island separately so wiped gaps are cleanly bare
            var idx = 0
            while (idx < SNOW_CAP_COLS) {
                if (smooth[idx] <= 0.025f) {
                    idx++
                    continue
                }
                val runStart = (idx - 1).coerceAtLeast(0)
                while (idx < SNOW_CAP_COLS && smooth[idx] > 0.025f) {
                    idx++
                }
                val runEnd = idx.coerceAtMost(SNOW_CAP_SEGS)
                if (runEnd > runStart) {
                    var peakAmt = 0f
                    val path = Path()
                    for (i in runStart..runEnd) {
                        val a = if ((i == runStart && smooth[i] <= 0.025f) || (i == runEnd && smooth[i] <= 0.025f)) 0f else smooth[i]
                        if (a > peakAmt) peakAmt = a
                        val t = i / SNOW_CAP_SEGS.toFloat()
                        val x = x0 + span * t
                        val taper = sin(t * PI.toFloat()).coerceAtLeast(0f).pow(0.42f)
                        val mound = 0.56f + 0.44f * kotlin.math.abs(sin(t * PI.toFloat() * 3f + phase))
                        val topY = 0.5f - (5.2.dp.toPx() * a * taper * mound)
                        if (i == runStart) path.moveTo(x, topY) else path.lineTo(x, topY)
                    }
                    for (i in runEnd downTo runStart) {
                        val a = if ((i == runStart && smooth[i] <= 0.025f) || (i == runEnd && smooth[i] <= 0.025f)) 0f else smooth[i]
                        val t = i / SNOW_CAP_SEGS.toFloat()
                        val x = x0 + span * t
                        val taper = sin(t * PI.toFloat()).coerceAtLeast(0f).pow(0.42f)
                        val drip = 0.42f + 0.58f * kotlin.math.abs(cos(t * PI.toFloat() * 5f + phase * 1.3f))
                        val botY = 0.8f + (2.5.dp.toPx() * a * taper * drip)
                        path.lineTo(x, botY)
                    }
                    path.close()
                    val alphaScale = kotlin.math.sqrt(peakAmt).coerceIn(0f, 1f)
                    drawPath(
                        path = path,
                        brush = Brush.verticalGradient(
                            colors = listOf(
                                snowFill.copy(alpha = snowFill.alpha * alphaScale),
                                snowEdge.copy(alpha = snowEdge.alpha * alphaScale)
                            ),
                            startY = -6.dp.toPx(),
                            endY = 4.dp.toPx()
                        )
                    )
                }
            }

            for (pt in particles) {
                if (pt.life > 0f) {
                    val frac = (pt.age / pt.life).coerceIn(0f, 1f)
                    val fadeA = (1f - frac).pow(1.4f)
                    val pr = pt.radius * (1f - frac * 0.45f)
                    drawCircle(snowFill.copy(alpha = snowFill.alpha * fadeA), pr, Offset(pt.x, pt.y))
                }
            }
        }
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
