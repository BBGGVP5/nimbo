package com.danila.nimbo.shared.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PointMode
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.*
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

private val earth by lazy { Json.parseToJsonElement(globeData).jsonObject }
private const val DEG = PI / 180.0

/** Resolve a leading emoji flag even on platforms without a flag font. */
internal fun dashboardCountry(name: String): String? {
    val text = name.trimStart()
    if (text.length >= 4 && text[0] == '\uD83C' && text[2] == '\uD83C' &&
        text[1] in '\uDDE6'..'\uDDFF' && text[3] in '\uDDE6'..'\uDDFF') {
        return "" + ('A' + (text[1] - '\uDDE6')) + ('A' + (text[3] - '\uDDE6'))
    }
    val code = Regex("""\b[A-Z]{2}\b""").findAll(text).firstOrNull {
        it.value in earth.getValue("countries").jsonObject
    }?.value
    if (code != null) return code
    return when (text.substringBefore(' ').lowercase()) {
        "амстердам", "amsterdam" -> "NL"
        "франкфурт", "frankfurt", "берлин", "berlin" -> "DE"
        "хельсинки", "helsinki" -> "FI"
        "лондон", "london" -> "GB"
        "париж", "paris" -> "FR"
        "стокгольм", "stockholm" -> "SE"
        "варшава", "warsaw" -> "PL"
        "токио", "tokyo" -> "JP"
        else -> null
    }
}

/** Orthographic preview of the selected country, independent of the interactive map.
 * Drawing is cached across timer ticks. No IP or location lookups. */
@Composable
fun NimboDashboardGlobe(country: String?, ink: Color, modifier: Modifier = Modifier, zone: String? = null) {
    val target = remember(country) { country?.let { earth.getValue("countries").jsonObject[it.uppercase()]?.jsonArray } }
    val home = remember(zone) { zone?.let { earth.getValue("timezones").jsonObject[it]?.jsonArray } }
    Box(modifier.clipToBounds().graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }.drawWithCache {
        val lat = target?.get(0)?.jsonPrimitive?.double ?: 48.0
        val lon = target?.get(1)?.jsonPrimitive?.double ?: 14.0
        val camera = (lat - 25.0).coerceIn(-62.0, 40.0) * DEG
        val sc = sin(camera)
        val cc = cos(camera)
        val radius = minOf(size.width * .62f, size.height * 1.53f)
        val origin = Offset(size.width / 2, radius + 9.dp.toPx())
        fun project(a: Double, b: Double): Offset? {
            val sl = sin(a * DEG)
            val cl = cos(a * DEG)
            val delta = (b - lon - 8) * DEG
            val z = cl * cos(delta)
            if (sc * sl + cc * z < 0) return null
            return origin + Offset((cl * sin(delta)).toFloat(), (sc * z - cc * sl).toFloat()) * radius
        }
        val points = mutableListOf<Offset>()
        val grid = earth.getValue("grid").jsonObject
        val step = grid.getValue("step").jsonPrimitive.double
        val north = grid.getValue("latNorth").jsonPrimitive.double
        val west = grid.getValue("lonWest").jsonPrimitive.double
        earth.getValue("land").jsonArray.forEachIndexed { y, row ->
            val a = north - (y + .5) * step
            row.jsonPrimitive.content.forEachIndexed { x, ch ->
                val mask = ch.digitToInt(16)
                for (i in 0..3) {
                    if ((mask and (8 shr i)) == 0) continue
                    val point = project(a, west + (4 * x + i + .5) * step) ?: continue
                    if (point.y <= size.height && point.x in 0f..size.width) points.add(point)
                }
            }
        }
        val lines = Path()
        fun line(samples: IntRange, point: (Int) -> Offset?) {
            var drawing = false
            for (j in samples) {
                val pos = point(j)
                if (pos != null) {
                    if (drawing) lines.lineTo(pos.x, pos.y) else lines.moveTo(pos.x, pos.y)
                }
                drawing = pos != null
            }
        }
        for (i in -5..5) line(-90..90) { project(i * 15.0, lon + 8 + it * 2.0) }
        for (i in 0..23) line(-45..45) { project(it * 2.0, i * 15.0) }
        val marker = target?.let { project(lat, lon) }
        val start = home?.let { project(it[0].jsonPrimitive.double, it[1].jsonPrimitive.double) }
        val route = if (marker != null && start != null && (marker - start).getDistance() > 12.dp.toPx()) {
            Path().apply {
                moveTo(start.x, start.y)
                quadraticTo((start.x + marker.x) / 2, minOf(start.y, marker.y) - radius * .4f, marker.x, marker.y)
            }
        } else null
        val edge = Brush.horizontalGradient(0f to Color.Transparent, .12f to Color.Black,
            .88f to Color.Black, 1f to Color.Transparent)
        val wash = Brush.radialGradient(
            0f to ink.copy(.025f), .82f to ink.copy(.065f),
            .957f to ink.copy(.14f), 1f to Color.Transparent,
            center = origin, radius = radius * 1.045f
        )
        onDrawBehind {
            drawRect(wash)
            drawCircle(ink.copy(.36f), radius, origin, style = Stroke(1.dp.toPx()))
            drawPath(lines, ink.copy(.13f), style = Stroke(.6.dp.toPx()))
            drawPoints(points, PointMode.Points, ink.copy(.55f), 1.65.dp.toPx(), StrokeCap.Round)
            if (route != null && start != null) {
                drawPath(route, ink.copy(.12f), style = Stroke(7.dp.toPx()))
                drawPath(route, ink, style = Stroke(1.7.dp.toPx()))
                drawCircle(ink, 3.dp.toPx(), start)
            }
            if (marker != null) {
                drawCircle(ink.copy(.22f), 14.dp.toPx(), marker)
                drawCircle(ink, 5.dp.toPx(), marker)
                drawCircle(ink, 9.dp.toPx(), marker, style = Stroke(1.dp.toPx()))
            }
            drawRect(edge, blendMode = BlendMode.DstIn)
        }
    })
}
