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

class ServerExplorerState internal constructor(initial: Int) {
    var mode by mutableIntStateOf(initial)
    internal var compared by mutableStateOf(emptyList<String>())
    internal var folded by mutableStateOf(emptySet<String>())
    internal var byPing by mutableStateOf(false)
    internal val history = mutableStateMapOf<String, List<Int>>()
    internal var last: Map<String, Pair<Int?, Boolean>> = emptyMap()
}

@Composable
fun rememberServerExplorer(servers: List<NimboServerUi>): ServerExplorerState {
    val state = rememberSaveable(saver = androidx.compose.runtime.saveable.Saver<ServerExplorerState, Int>(
        save = { it.mode }, restore = { ServerExplorerState(it) }
    )) { ServerExplorerState(if (servers.size > 12) 1 else 0) }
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
        state.last = latest
    }
    return state
}

@Composable
fun ServerExplorerTabs(state: ServerExplorerState, modifier: Modifier = Modifier) {
    Row(modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(7.dp)) {
        listOf("Подписки", "Страны", "Сетка", "Недавние").forEachIndexed { index, label ->
            NimboPill(label, selected = state.mode == index, onClick = { state.mode = index })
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
    fun toggle(id: String) {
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
            chosen.forEach { srv ->
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Column(Modifier.weight(1f).clickable { onSelect(srv.id) }) {
                        Text(srv.name, fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, color = MaterialTheme.colorScheme.onBackground)
                        Text(srv.connectionLabel, fontSize = 11.sp, color = MaterialTheme.colorScheme.onBackground.copy(.65f))
                    }
                    val history = state.history[srv.id].orEmpty()
                    if (history.size > 1) LatencyTrace(history)
                    NimboPill(srv.pingLabel, onClick = if (testing) null else ({ onPing(srv.id) }))
                    IconButton({ toggle(srv.id) }, Modifier.size(44.dp).nimboIconLens(diameter = 35.dp)) {
                        Icon(Icons.Default.Close, "Убрать из сравнения", tint = MaterialTheme.colorScheme.onBackground)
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
                            IconButton({ toggle(srv.id) }, Modifier.size(44.dp).nimboIconLens(diameter = 35.dp), enabled = added || chosen.size < 3) {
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
