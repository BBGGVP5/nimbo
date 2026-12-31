package com.danila.nimbo.shared.ui

import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Speed
import androidx.compose.material.icons.filled.SportsEsports
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.sin

private val gamingShape = RoundedCornerShape(22.dp)

internal fun gamingSpread(samples: List<Int>): Int? {
    val valid = samples.filter { it > 0 }
    return if (valid.size < 2) null else valid.max() - valid.min()
}

internal fun gamingMedian(samples: List<Int>): Int? {
    val valid = samples.filter { it > 0 }.sorted()
    if (valid.isEmpty()) return null
    return ((valid[(valid.size - 1) / 2].toLong() + valid[valid.size / 2]) / 2).toInt()
}

internal fun gamingJitter(samples: List<Int>): Int? {
    val changes = samples.zipWithNext().mapNotNull { (a,b) ->
        if (a > 0 && b > 0) kotlin.math.abs(a - b) else null
    }
    return changes.takeIf { it.isNotEmpty() }?.average()?.toInt()
}

fun gamingFlag(name: String): String? = dashboardCountry(name)?.let { code ->
    buildString { code.forEach { append('\uD83C'); append('\uDDE6' + (it - 'A')) } }
}

@Composable
internal fun CountryTile(name: String, tint: Color) {
    val flag = remember(name) { gamingFlag(name) }
    Box(Modifier.size(38.dp).background(tint.copy(alpha = .08f), RoundedCornerShape(12.dp)),
        contentAlignment = Alignment.Center) {
        Text(flag ?: "◎", color = tint, fontSize = 21.sp)
    }
}

@Composable
private fun GamingPulse(connected: Boolean, busy: Boolean, tint: Color) {
    val pulse = remember { Animatable(0f) }
    LaunchedEffect(connected, busy) {
        pulse.snapTo(0f)
        if (connected || busy) pulse.animateTo(1f, tween(1250, easing = LinearOutSlowInEasing))
    }
    val wave = rememberInfiniteTransition(label = "wave")
    val phase by wave.animateFloat(0f, 6.283185f, infiniteRepeatable(
        tween(if (busy) 1150 else 5200, easing = LinearEasing)), label = "phase")
    Box(Modifier.size(96.dp), contentAlignment = Alignment.Center) {
        Canvas(Modifier.matchParentSize()) {
            repeat(12) { row ->
                val path = Path()
                for (j in 0..50) {
                    val x = size.width * j / 50f
                    val y = center.y + (row - 5.5f) * size.height * .042f +
                        sin(phase + j / 8f + row / 7f) * size.height * .11f
                    if (j == 0) path.moveTo(x, y) else path.lineTo(x, y)
                }
                drawPath(path, tint.copy(alpha = .24f), style = Stroke(1.dp.toPx()))
            }
            if (pulse.value > 0f) drawCircle(tint.copy(alpha = 1f - pulse.value),
                radius = center.x * pulse.value, style = Stroke(2.dp.toPx()))
        }
        Icon(Icons.Filled.SportsEsports, null, Modifier.size(60.dp), tint = tint)
    }
}

@Composable
fun NimboGamingPanel(
    servers: List<NimboServerUi>, connected: Boolean, busy: Boolean, testing: Boolean,
    samples: List<Int>, down: Long, up: Long, onToggle: () -> Unit,
    onSelect: (String) -> Unit, onTest: () -> Unit, onBest: () -> Unit, onOpenServers: () -> Unit,
    modifier: Modifier = Modifier, padding: PaddingValues = PaddingValues(16.dp),
    baseline: Int? = null, onBaseline: (() -> Unit)? = null,
    directRussiaAvailable: Boolean = true,
    extra: (@Composable () -> Unit)? = null
) {
    val c = MaterialTheme.colorScheme
    val current = servers.firstOrNull { it.selected }
    var query by remember { mutableStateOf("") }
    val countries = remember(servers) { servers.mapNotNull { dashboardCountry(it.name) }.distinct().sorted() }
    var region by remember { mutableStateOf<String?>(null) }
    val filter = region?.takeIf { it in countries }
    val recent = samples.takeLast(15)
    var snapshot by remember(connected, current?.id) { mutableStateOf<List<Int>?>(null) }
    val history = snapshot ?: recent
    val rows = remember(servers, query, filter) {
        servers.distinctBy { it.id }.filter {
            it.name.contains(query.trim(), true) || it.connectionLabel.contains(query.trim(), true)
        }.filter { filter == null || dashboardCountry(it.name) == filter }.sortedBy { it.ping?.takeIf { p -> p > 0 } ?: Int.MAX_VALUE }
    }
    val accent = if (connected) Color(0xff53c994) else c.primary
    fun tile(interactive: Boolean = false) = Modifier.fillMaxWidth()
        .nimboLens(gamingShape, interactive = interactive).clip(gamingShape).background(c.surface)
        .border(1.dp, c.onSurface.copy(alpha = .10f), gamingShape)
    LazyColumn(modifier.fillMaxSize(), contentPadding = padding, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        item {
            Text("Gaming 2.0", fontSize = 30.sp, fontWeight = FontWeight.Black, color = c.onBackground)
        }
        item {
            Column(tile().padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Text(when { busy -> "ПЕРЕКЛЮЧЕНИЕ"; connected -> "VPN ПОДКЛЮЧЁН"; else -> "VPN ОТКЛЮЧЁН" },
                            fontSize = 11.sp, color = accent, fontWeight = FontWeight.Bold)
                        Text(current?.name ?: if (servers.isEmpty()) "Нет серверов" else "Выберите сервер", color = c.onSurface, fontSize = 21.sp,
                            fontWeight = FontWeight.Bold, maxLines = 3, overflow = TextOverflow.Ellipsis)
                        current?.let { Text(it.connectionLabel, color = c.onSurface.copy(.68f), fontSize = 12.sp) }
                    }
                    GamingPulse(connected, busy, accent)
                }
                if (!connected && current != null) {
                    Text(if (directRussiaAvailable) "Сервисы РФ напрямую" else "Маршруты задаёт профиль WireGuard",
                        color = c.onSurface.copy(.72f), fontSize = 12.sp)
                }
                val needsServer = !connected && current == null
                Button(onClick = if (needsServer) onOpenServers else onToggle, enabled = !busy,
                    modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)
                        .nimboLens(androidx.compose.foundation.shape.CircleShape, primary = true, enabled = !busy)) {
                    Text(when { needsServer -> "Открыть серверы"; connected -> "Отключить"; else -> "Подключить" })
                }
                if (!connected && servers.size > 1 && filter == null && query.isBlank()) OutlinedButton(onClick = onBest, enabled = !testing && !busy,
                    modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)
                        .nimboLens(androidx.compose.foundation.shape.CircleShape, enabled = !testing && !busy)) {
                    Text("Подключить самый быстрый")
                }
            }
        }
        item {
            Column(tile().padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Row {
                    val rtt = history.lastOrNull()
                    for ((label, value) in listOf(
                        "Пинг HTTPS" to when { rtt == null -> "—"; rtt <= 0 -> "Тайм-аут"; else -> "$rtt мс" },
                        "Джиттер" to (gamingJitter(history)?.let { "$it мс" } ?: "—"),
                        "Сбои HTTPS" to (if (history.isEmpty()) "—" else "${100 * history.count { it <= 0 } / history.size}%")
                    )) {
                        Column(Modifier.weight(1f)) {
                            Text(label, color = c.onSurface.copy(.65f), fontSize = 12.sp)
                            Text(value, color = c.onSurface, fontWeight = FontWeight.Bold, fontSize = 19.sp)
                        }
                    }
                }
                if (connected) Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(if (snapshot != null) "Снимок" else "За минуту · ${recent.size}/15", Modifier.weight(1f),
                        color = c.onSurface, fontSize = 13.sp)
                    TextButton({ snapshot = if (snapshot == null) recent else null },
                        enabled = history.isNotEmpty(), modifier = Modifier.nimboLens()) {
                        Text(if (snapshot == null) "Зафиксировать" else "В эфир")
                    }
                }
                if (connected) Canvas(Modifier.fillMaxWidth().height(46.dp)) {
                    val peak = (history.maxOrNull() ?: 1).coerceAtLeast(1)
                    drawLine(c.onSurface.copy(.12f), Offset(0f, size.height), Offset(size.width, size.height))
                    var previous: Offset? = null
                    history.forEachIndexed { index, ms ->
                        if (ms > 0) {
                            val point = Offset(size.width * (index + .5f) / history.size,
                                size.height * (.94f - .86f * ms / peak))
                            previous?.let { drawLine(accent, it, point, 2.dp.toPx()) }
                            drawCircle(accent, 3.dp.toPx(), point)
                            previous = point
                        } else {
                            drawCircle(c.error, 3.dp.toPx(), Offset(size.width * (index + .5f) / history.size, size.height))
                            previous = null
                        }
                    }
                }
                if (baseline != null) {
                    val delta = if (connected && baseline > 0) gamingMedian(history)?.minus(baseline) else null
                    Text(when {
                        baseline == 0 -> "Замеряем без Nimbo…"
                        baseline < 0 -> "Нет ответа без Nimbo"
                        else -> "Без Nimbo · $baseline мс" + (delta?.let {
                            "   /   Разница · " + (if (it > 0) "+" else "") + "$it мс"
                        } ?: "")
                    }, fontWeight = FontWeight.SemiBold, color = c.onSurface, fontSize = 13.sp)
                }
                if (!connected && onBaseline != null) OutlinedButton(onBaseline, enabled = !busy && baseline != 0,
                    modifier = Modifier.fillMaxWidth().nimboLens(androidx.compose.foundation.shape.CircleShape)) {
                    Text("Замерить без Nimbo")
                }
                Text(if (connected) "↓ ${down / 1024} КБ/с     ↑ ${up / 1024} КБ/с" else "Подключите VPN для мониторинга",
                    fontSize = 14.sp, color = c.onSurface)
                Text("Замер до Google каждые 4 с при включённом VPN. Пинг в игре может отличаться.",
                    color = c.onSurface.copy(.67f), fontSize = 12.sp, lineHeight = 16.sp)
            }
        }
        if (extra != null) item { extra() }
        if (servers.isNotEmpty()) item {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Серверы · ${rows.size}", Modifier.weight(1f), fontWeight = FontWeight.Bold, color = c.onBackground)
                NimboSectionButton(
                    if (testing) "Проверка…" else "Проверить", onTest,
                    icon = Icons.Filled.Speed, enabled = !testing && !busy,
                    accent = c.primary, surface = c.surface,
                    textStyle = MaterialTheme.typography.labelMedium.copy(color = c.onSurface)
                )
            }
            OutlinedTextField(query, { query = it }, Modifier.fillMaxWidth().nimboLens(RoundedCornerShape(16.dp)),
                placeholder = { Text("Страна или протокол") }, singleLine = true, shape = RoundedCornerShape(16.dp))
        }
        if (countries.size > 1) item {
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                NimboPill("Все страны", selected = filter == null, onClick = { region = null })
                countries.forEach { code ->
                    NimboPill("${gamingFlag(code).orEmpty()} $code", selected = filter == code, onClick = { region = code })
                }
            }
        }
        if (rows.isEmpty()) item {
            Text(if (servers.isEmpty()) "Добавьте подписку в разделе «Серверы»" else "Серверы не найдены",
                color = c.onBackground)
        }
        items(rows, key = { "gaming-" + it.id }) { server ->
            Row(tile(interactive = !busy && !server.selected).then(if (server.selected) Modifier.border(1.dp, c.primary, gamingShape) else Modifier)
                .clickable(enabled = !busy && !server.selected) { onSelect(server.id) }.padding(12.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                CountryTile(server.name, c.onSurface)
                Column(Modifier.weight(1f)) {
                    Text(withoutFlagEmoji(server.name), color = c.onSurface, fontWeight = FontWeight.SemiBold,
                        maxLines = 2, overflow = TextOverflow.Ellipsis)
                    Text((if (server.selected) "✓ " else "") + server.connectionLabel,
                        color = c.onSurface.copy(.67f), fontSize = 12.sp)
                }
                Text(server.pingLabel, color = c.onSurface, fontSize = 13.sp)
            }
        }
    }
}
