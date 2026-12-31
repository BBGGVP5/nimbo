package com.danila.nimbo.shared.ui

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

data class ServerBenchmark(val httpMs: Int?, val mbps: Double?, val unavailable: Boolean = false)

class ServerExplorerState internal constructor(initial: Int) {
    internal var canMeasure by mutableStateOf(false)
    internal var bySpeed by mutableStateOf(true)
    internal fun stop() { queue = emptyList() }
    internal fun start(ids: List<String>) {
        if (queue.isNotEmpty()) return
        measurements.clear()
        queue = ids.distinct()
    }
    internal var queue by mutableStateOf(emptyList<String>())
    internal val measurements = mutableStateMapOf<String, ServerBenchmark>()
    var mode by mutableIntStateOf(initial)
    internal var compared by mutableStateOf(emptyList<String>())
    internal var folded by mutableStateOf(emptySet<String>())
    internal var byPing by mutableStateOf(false)
    internal val history = mutableStateMapOf<String, List<Int>>()
    internal var last: Map<String, Pair<Int?, Boolean>> = emptyMap()
}

@Composable
fun rememberServerExplorer(
    servers: List<NimboServerUi>,
    benchmark: (suspend (String) -> ServerBenchmark)? = null
): ServerExplorerState {
    val state = rememberSaveable(saver = androidx.compose.runtime.saveable.Saver<ServerExplorerState, Int>(
        save = { it.mode }, restore = { ServerExplorerState(it) }
    )) { ServerExplorerState(if (servers.size > 12) 1 else 0) }
    val latestTest by rememberUpdatedState(benchmark)
    SideEffect { state.canMeasure = benchmark != null }
    // Own the job above the lazy items so scrolling doesn't restart a download.
    LaunchedEffect(state.queue) {
        val key = state.queue.firstOrNull() ?: return@LaunchedEffect
        val measure = latestTest ?: return@LaunchedEffect
        val report = try {
            measure(key)
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (_: Exception) {
            ServerBenchmark(null, null)
        }
        if (state.queue.firstOrNull() == key) {
            state.measurements[key] = report
            state.queue = state.queue.drop(1)
        }
    }
    LaunchedEffect(servers) {
        val latest = servers.associate { it.id to (it.ping to it.pingInProgress) }
        latest.forEach { (id, value) ->
            val ping = value.first
            if (ping != null && !value.second && state.last[id] != value) {
                state.history[id] = (state.history[id].orEmpty() + ping).takeLast(10)
            }
        }
        state.history.keys.toList().filterNot(latest::containsKey).forEach { state.history.remove(it) }
        state.compared = state.compared.filter(latest::containsKey)
        state.queue = state.queue.filter(latest::containsKey)
        state.measurements.keys.toList().filterNot(latest::containsKey).forEach { state.measurements.remove(it) }
        state.last = latest
    }
    return state
}

@Composable
fun ServerExplorerTabs(state: ServerExplorerState, modifier: Modifier = Modifier) {
    Row(modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(7.dp)) {
        val modes = buildList {
            add(0 to "Подписки")
            add(1 to "Страны")
            if (state.canMeasure) add(4 to "Скорость")
            add(2 to "Сетка")
            add(3 to "Недавние")
        }
        modes.forEach { (index, label) ->
            NimboPill(label, selected = state.mode == index, onClick = {
                if (index != state.mode) state.stop()
                state.mode = index
            })
        }
    }
}

internal fun countrySections(rows: List<NimboServerUi>): Map<String, List<NimboServerUi>> =
    rows.groupBy { dashboardCountry(it.name) ?: "" }.entries
        .sortedWith(compareBy({ it.key.isEmpty() }, { it.key })).associate { it.key to it.value }

private fun regionLabel(code: String): String = when (code) {
    "" -> "Другие"
    "US" -> "США"
    "FI" -> "Финляндия"
    "DE" -> "Германия"
    "PL" -> "Польша"
    "RU" -> "Россия"
    "GB" -> "Великобритания"
    "NL" -> "Нидерланды"
    "CH" -> "Швейцария"
    "FR" -> "Франция"
    "EE" -> "Эстония"
    "TR" -> "Турция"
    "JP" -> "Япония"
    "SE" -> "Швеция"
    else -> code
}

private fun LazyListScope.speedRows(
    state: ServerExplorerState, rows: List<NimboServerUi>, testing: Boolean, onSelect: (String) -> Unit
) {
    val pending = state.queue.toSet()
    val running = pending.isNotEmpty()
    val reports = state.measurements.toMap()
    val peak = rows.mapNotNull { reports[it.id]?.mbps }.maxOrNull() ?: 0.0
    val sorted = when {
        running -> rows
        state.bySpeed -> rows.sortedByDescending { reports[it.id]?.mbps }
        else -> rows.sortedBy { reports[it.id]?.httpMs ?: Int.MAX_VALUE }
    }
    item("speed-controls") {
        val c = MaterialTheme.colorScheme
        Column(verticalArrangement = Arrangement.spacedBy(9.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(if (running) "Замер ${reports.size + 1} из ${reports.size + pending.size}" else "Серверы · ${rows.size}",
                    Modifier.weight(1f), color = c.onBackground, fontWeight = FontWeight.Bold)
                NimboPill(if (running) "Остановить" else "Проверить список", onClick = when {
                    running -> ({ state.stop() })
                    testing || rows.isEmpty() -> null
                    else -> ({ state.start(rows.map { it.id }) })
                })
            }
            if (running) {
                val total = reports.size + pending.size
                LinearProgressIndicator(progress = { reports.size.toFloat() / total }, modifier = Modifier.fillMaxWidth())
            } else {
                Text("Cloudflare · загрузка до ${rows.size * 2} МБ. Чтобы сократить список, используйте поиск.",
                    fontSize = 12.sp, color = c.onBackground.copy(.72f))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    NimboPill("По скорости", selected = state.bySpeed, onClick = { state.bySpeed = true })
                    NimboPill("По задержке", selected = !state.bySpeed, onClick = { state.bySpeed = false })
                }
            }
        }
    }
    items(sorted.size, key = { "benchmark-" + sorted[it].id }) { pos ->
        val server = sorted[pos]
        val report = reports[server.id]
        val speed = report?.mbps
        val c = MaterialTheme.colorScheme
        Surface(Modifier.fillMaxWidth(), shape = RoundedCornerShape(15.dp), color = c.surface) {
            Column(Modifier.clickable(enabled = !running) { onSelect(server.id) }.padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(9.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(9.dp)) {
                    CountryTile(server.name, c.onSurface)
                    Column(Modifier.weight(1f)) {
                        Text(withoutFlagEmoji(server.name), fontSize = 14.sp, maxLines = 2,
                            overflow = TextOverflow.Ellipsis, fontWeight = FontWeight.Bold)
                        Text(server.connectionLabel, fontSize = 12.sp, color = c.onSurface.copy(.7f))
                    }
                    val ms = report?.httpMs
                    Text(if (ms != null) "HTTP $ms мс" else server.pingLabel, fontSize = 12.sp, color = c.onSurface.copy(.8f))
                }
                if (speed != null && peak > 0) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        Box(Modifier.weight(1f).height(5.dp).clip(RoundedCornerShape(4.dp)).background(c.onSurface.copy(.12f))) {
                            Box(Modifier.fillMaxHeight().fillMaxWidth((speed / peak).toFloat()).background(c.primary))
                        }
                        Text("$speed Мбит/с", fontWeight = FontWeight.Bold, color = if (speed == peak) c.primary else c.onSurface)
                    }
                } else if (server.id in pending || report != null) {
                    Text(when {
                        server.id == state.queue.firstOrNull() -> "Измеряем…"
                        server.id in pending -> "В очереди"
                        report?.unavailable == true -> "Нет отдельного теста для этого узла"
                        else -> "Не удалось измерить скорость"
                    }, fontSize = 12.sp, color = c.onSurface.copy(.75f))
                }
            }
        }
    }
}

fun LazyListScope.serverExplorerRows(
    state: ServerExplorerState, servers: List<NimboServerUi>, visible: List<NimboServerUi>,
    favorites: Set<String>, recent: List<String>, testing: Boolean,
    onSelect: (String) -> Unit, onFavorite: (String) -> Unit, onPing: (String) -> Unit, onTest: () -> Unit
) {
    val index = servers.associateBy { it.id }
    val chosen = state.compared.mapNotNull(index::get)
    val rows = when {
        state.mode == 3 -> recent.distinct().mapNotNull(visible.associateBy { it.id }::get)
        state.byPing -> visible.sortedBy { it.ping?.takeIf { p -> p > 0 } ?: Int.MAX_VALUE }
        else -> visible
    }.distinctBy { it.id }
    if (state.mode == 4 && state.canMeasure) {
        speedRows(state, rows, testing, onSelect)
        return
    }
    fun toggle(id: String) {
        if (state.queue.isNotEmpty()) return
        state.measurements.remove(id)
        state.compared = if (id in state.compared) state.compared - id else (state.compared + id).take(3)
    }
    item("explorer-actions") {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Серверы · ${rows.size}", Modifier.weight(1f), fontWeight = FontWeight.Bold,
                    color = MaterialTheme.colorScheme.onBackground, fontSize = 14.sp)
                if (state.mode != 3) NimboPill("По пингу", selected = state.byPing, onClick = { state.byPing = !state.byPing })
                NimboPill(if (testing) "Замер…" else "Пинг", onClick = if (testing) null else onTest)
            }
            Text(if (chosen.isEmpty()) "Нажмите + на карточке для сравнения" else "Сравнение · ${chosen.size}/3 · Нажмите на пинг для замера",
                fontSize = 12.sp, color = MaterialTheme.colorScheme.onBackground.copy(.72f))
            if (state.canMeasure && chosen.isNotEmpty()) {
                val running = state.queue.isNotEmpty()
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    NimboPill(if (running) "Остановить" else "Пинг и скорость", onClick = when {
                        running -> ({ state.stop() })
                        testing -> null
                        else -> ({ state.start(chosen.map { it.id }) })
                    })
                    Text(if (running) "Замер ${state.measurements.size + 1} из ${chosen.size}"
                        else "Cloudflare · ${chosen.size * 2} МБ", fontSize = 12.sp, color = MaterialTheme.colorScheme.onBackground.copy(.72f))
                }
            }
            val best = state.measurements.values.mapNotNull { it.mbps }.maxOrNull() ?: 0.0
            chosen.forEach { srv ->
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Column(Modifier.weight(1f).clickable { onSelect(srv.id) }) {
                        Text(srv.name, fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, color = MaterialTheme.colorScheme.onBackground)
                        Text(srv.connectionLabel, fontSize = 11.sp, color = MaterialTheme.colorScheme.onBackground.copy(.65f))
                    }
                    val history = state.history[srv.id].orEmpty()
                    if (history.size > 1) LatencyTrace(history)
                    NimboPill(srv.pingLabel, onClick = if (testing || state.queue.isNotEmpty()) null else ({ onPing(srv.id) }))
                    IconButton({ toggle(srv.id) }, Modifier.size(44.dp).nimboIconLens(diameter = 35.dp), enabled = state.queue.isEmpty()) {
                        Icon(Icons.Default.Close, "Убрать из сравнения", tint = MaterialTheme.colorScheme.onBackground)
                    }
                }
                val report = state.measurements[srv.id]
                val speed = report?.mbps
                val colors = MaterialTheme.colorScheme
                if (report != null || srv.id in state.queue) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        if (report?.httpMs != null) Text("HTTP ${report.httpMs} мс", fontSize = 12.sp, color = colors.onBackground)
                        if (speed != null && best > 0) {
                            Box(Modifier.weight(1f).height(5.dp).clip(RoundedCornerShape(4.dp)).background(colors.onBackground.copy(.1f))) {
                                Box(Modifier.fillMaxHeight().fillMaxWidth((speed / best).toFloat()).background(colors.primary))
                            }
                            Text("$speed Мбит/с", fontSize = 13.sp, fontWeight = FontWeight.Bold,
                                color = if (speed == best) colors.primary else colors.onBackground)
                        } else {
                            Text(when {
                                report?.unavailable == true -> "Нет отдельного теста для этого узла"
                                report != null -> "Скорость недоступна"
                                state.queue.firstOrNull() == srv.id -> "Измеряем…"
                                else -> "В очереди"
                            }, fontSize = 12.sp, color = colors.onBackground.copy(.72f))
                        }
                    }
                }
            }
        }
    }
    if (rows.isEmpty()) item {
        Text(if (state.mode == 3) "Нет недавних серверов" else "Серверы не найдены", color = MaterialTheme.colorScheme.onBackground)
    }
    val sections = if (state.mode == 1) countrySections(rows) else mapOf("*" to rows)
    sections.forEach { (region, group) ->
        if (state.mode == 1) {
            item("country-$region") {
                Row(Modifier.fillMaxWidth().clickable {
                    state.folded = if (region in state.folded) state.folded - region else state.folded + region
                }.heightIn(min = 44.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text("${gamingFlag(region).orEmpty()} ${regionLabel(region)} · ${group.size}", Modifier.weight(1f),
                        fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onBackground)
                    Icon(if (region in state.folded) Icons.Default.KeyboardArrowDown else Icons.Default.KeyboardArrowUp,
                        "Свернуть или раскрыть", tint = MaterialTheme.colorScheme.onBackground)
                }
            }
            if (region in state.folded) return@forEach
        }
        val grid = state.mode == 2
        val pairs = group.chunked(if (grid) 2 else 1)
        items(pairs.size, key = { "node-" + pairs[it].first().id }) { i ->
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                pairs[i].forEach { srv ->
                    val c = MaterialTheme.colorScheme
                    val shape = RoundedCornerShape(18.dp)
                    Column(Modifier.weight(1f).nimboLens(shape).clip(shape).background(c.surface)
                        .border(1.dp, if (srv.selected) c.primary else c.onSurface.copy(.12f), shape)
                        .clickable { onSelect(srv.id) }.padding(horizontal = 10.dp, vertical = 9.dp)) {
                        @Composable fun Controls() {
                            val favorite = srv.id in favorites
                            val added = srv.id in state.compared
                            IconButton({ onFavorite(srv.id) }, Modifier.size(44.dp).nimboIconLens(diameter = 35.dp)) {
                                Icon(if (favorite) Icons.Default.Star else Icons.Default.StarBorder, "Избранное", tint = if (favorite) c.primary else c.onSurface)
                            }
                            IconButton({ toggle(srv.id) }, Modifier.size(44.dp).nimboIconLens(diameter = 35.dp), enabled = state.queue.isEmpty() && (added || chosen.size < 3)) {
                                Icon(if (added) Icons.Default.Check else Icons.Default.Add, if (added) "Убрать из сравнения" else "Сравнить",
                                    tint = if (added) c.primary else c.onSurface.copy(if (chosen.size < 3) 1f else .38f))
                            }
                        }
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            CountryTile(srv.name, c.onSurface)
                            Spacer(Modifier.width(6.dp))
                            Column(Modifier.weight(1f)) {
                                Text(withoutFlagEmoji(srv.name), color = c.onSurface, fontSize = 14.sp, fontWeight = FontWeight.Bold,
                                    maxLines = 2, minLines = if (grid) 2 else 1, overflow = TextOverflow.Ellipsis)
                                Text((if (srv.selected) "✓ " else "") + srv.connectionLabel, color = c.onSurface.copy(.7f),
                                    maxLines = 1, overflow = TextOverflow.Ellipsis, fontSize = 11.sp)
                                if (!grid) Text(srv.pingLabel, fontSize = 12.sp, color = c.primary)
                            }
                            if (!grid) Controls()
                        }
                        if (grid) Row(Modifier.padding(top = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                            Text(srv.pingLabel, Modifier.weight(1f), fontSize = 12.sp, lineHeight = 14.sp, color = c.primary)
                            Controls()
                        }
                    }
                }
                if (grid && pairs[i].size == 1) Spacer(Modifier.weight(1f))
            }
        }
    }
}

@Composable
private fun LatencyTrace(values: List<Int>) {
    val color = MaterialTheme.colorScheme.primary
    val error = MaterialTheme.colorScheme.error
    Canvas(Modifier.size(54.dp, 24.dp)) {
        val peak = values.max().coerceAtLeast(1)
        var last: Offset? = null
        values.forEachIndexed { index, ms ->
            val point = Offset(size.width * index / (values.size - 1), size.height * (.9f - .8f * ms.coerceAtLeast(0) / peak))
            if (ms > 0) last?.let { drawLine(color, it, point, 1.5.dp.toPx()) }
            drawCircle(if (ms > 0) color else error, 2.dp.toPx(), point)
            last = point.takeIf { ms > 0 }
        }
    }
}
