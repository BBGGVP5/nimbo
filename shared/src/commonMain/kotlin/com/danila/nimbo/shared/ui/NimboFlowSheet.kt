package com.danila.nimbo.shared.ui

import androidx.compose.animation.core.animate
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.Icon
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.*
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.*
import androidx.compose.ui.input.nestedscroll.*
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.*
import kotlin.math.*

// Positions are proportions of the usable window. A flick is measured in dp/s.
internal fun flowStop(height: Float, peek: Float, velocity: Float): Float = when {
    velocity < -760f -> 1f
    velocity > 1450f -> 0f
    velocity > 620f -> if (height <= peek + .08f) 0f else if (height <= .56f) peek else .52f
    height < peek * .55f -> 0f
    height < (peek + .52f) / 2 -> peek
    height < .76f -> .52f
    else -> 1f
}

@Composable
internal fun FlowServerSheet(c: FlowConfig, picker: FlowPicker) {
    val state = c.state
    val density = LocalDensity.current
    val focus = LocalFocusManager.current
    val ink = c.colors.ink
    val muted = ink.copy(alpha = .68f)
    val color = c.colors.accent
    var query by remember { mutableStateOf("") }
    val rows = remember(query, picker) {
        val term = query.trim()
        picker.rows.withIndex().filter { (_, row) ->
            row.title.contains(term, true) || row.detail.contains(term, true)
        }.sortedByDescending { it.value.selected }
    }
    val list = rememberLazyListState()
    LaunchedEffect(query) { list.scrollToItem(0) }
    var fraction by remember { mutableFloatStateOf(0f) }
    var stop by remember { mutableFloatStateOf(.52f) }
    var dragging by remember { mutableStateOf(false) }
    val full = !dragging && stop == 1f && fraction >= .999f && !state.closing
    LaunchedEffect(state.closing, stop, dragging) {
        if (dragging && !state.closing) return@LaunchedEffect
        val target = if (state.closing) 0f else stop
        animate(fraction, target, animationSpec = c.springSpec()) { value, _ -> fraction = value.coerceIn(0f,1f) }
        if (target == 0f) state.finish()
    }
    Box(Modifier.fillMaxSize()) {
        Box(Modifier.matchParentSize().background(Color.Black.copy(.35f * fraction))
            .clickable(interactionSource = null, indication = null, onClickLabel = c.tr("Закрыть", "Close")) { state.dismiss() })
        BoxWithConstraints(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing).imePadding()) {
            val height = constraints.maxHeight.toFloat().coerceAtLeast(1f)
            val peek = min(.38f, with(density) { 176.dp.toPx() } / height)
            val openness = ((fraction - peek) / (1 - peek)).coerceIn(0f, 1f)
            val gap = 10.dp * (1 - openness)
            val shape = RoundedCornerShape(38.dp * (1 - openness))
            fun move(dy: Float) {
                if (state.closing) return
                if (!dragging) focus.clearFocus()
                dragging = true
                fraction = (fraction - dy / height).coerceIn(0f, 1f)
            }
            fun settle(velocity: Float) {
                dragging = false
                val next = flowStop(fraction, peek, velocity / density.density)
                if (next == 0f) state.dismiss() else stop = next
            }
            val drag = rememberDraggableState { move(it) }
            val dragHandle = Modifier.draggable(drag, Orientation.Vertical, onDragStopped = { settle(it) })
            // A downward pull at the top transfers the gesture back to the sheet.
            val nested = remember(height, list, density) {
                object : NestedScrollConnection {
                    override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
                        if (source != NestedScrollSource.UserInput || !dragging && (available.y <= 0f || list.canScrollBackward)) return Offset.Zero
                        move(available.y)
                        return Offset(0f, available.y)
                    }
                    override suspend fun onPreFling(available: Velocity): Velocity {
                        if (!dragging) return Velocity.Zero
                        settle(available.y)
                        return available
                    }
                }
            }
            val title = c.tr("Выбор сервера", "Choose server")
            Box(Modifier.align(Alignment.BottomCenter).widthIn(max = 780.dp).fillMaxWidth()
                .padding(start = gap, end = gap, bottom = gap)
                .height((maxHeight * fraction - gap).coerceAtLeast(0.dp)).clip(shape)
                .semantics { paneTitle = title }) {
                FlowSurface(c, shape, Modifier.matchParentSize(), openness * openness)
                Column(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
                    Box(Modifier.fillMaxWidth().height(36.dp).then(dragHandle)
                        .clickable(role = Role.Button, onClickLabel = c.tr("Изменить высоту", "Resize")) {
                            stop = when (stop) { 1f -> peek; .52f -> 1f; else -> .52f }
                            focus.clearFocus()
                        }.semantics { contentDescription = c.tr("Высота списка", "List height") },
                        contentAlignment = Alignment.Center) {
                        Box(Modifier.width(42.dp).height(5.dp).background(ink.copy(.34f), CircleShape))
                    }
                    Row(Modifier.fillMaxWidth().then(dragHandle), verticalAlignment = Alignment.CenterVertically) {
                        BasicText(title, Modifier.weight(1f),
                            style = TextStyle(color = ink, fontWeight = FontWeight.Bold, fontSize = 21.sp),
                            maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Box(Modifier.heightIn(min = 44.dp).nimboLens(CircleShape).clip(CircleShape).clickable(enabled = !state.closing) {
                            state.dismiss()
                            picker.all()
                        }.padding(horizontal = 12.dp), contentAlignment = Alignment.Center) {
                            BasicText(c.tr("Все", "All"), style = TextStyle(color = ink, fontSize = 14.sp, fontWeight = FontWeight.SemiBold))
                        }
                        Box(Modifier.size(44.dp).nimboLens(CircleShape).clip(CircleShape).background(ink.copy(.07f)).clickable { state.dismiss() },
                            contentAlignment = Alignment.Center) {
                            Icon(Icons.Default.Close, c.tr("Закрыть", "Close"), Modifier.size(19.dp), tint = ink)
                        }
                    }
                    // Reveal search continuously with the sheet. Keep text at its measured size.
                    val searchEnd = if (this@BoxWithConstraints.maxHeight < 408.dp) .88f else .52f
                    val search = ((fraction - peek) / (searchEnd - peek)).coerceIn(0f, 1f)
                    if (search > 0f) {
                        Spacer(Modifier.height(10.dp * search))
                        Row(Modifier.fillMaxWidth().clipToBounds().alpha(search)
                            .layout { child, limits ->
                                val field = child.measure(limits)
                                layout(field.width, (field.height * search).roundToInt()) { field.place(0, 0) }
                            }.heightIn(min = 46.dp).background(ink.copy(.075f), RoundedCornerShape(16.dp))
                            .padding(horizontal = 13.dp), verticalAlignment = Alignment.CenterVertically) {
                            Icon(Icons.Default.Search, null, Modifier.size(19.dp), tint = muted)
                            Spacer(Modifier.width(9.dp))
                            val hint = c.tr("Поиск сервера", "Search servers")
                            val type = TextStyle(color = ink, fontSize = 15.sp)
                            BasicTextField(query, { query = it }, Modifier.weight(1f).onFocusChanged { if (it.isFocused) stop = 1f }
                                .semantics { contentDescription = hint }.padding(vertical = 12.dp), singleLine = true,
                                textStyle = type, cursorBrush = SolidColor(color), decorationBox = { input ->
                                    if (query.isEmpty()) BasicText(hint, style = type.copy(color = muted))
                                    input()
                                })
                        }
                    }
                    Spacer(Modifier.height(6.dp))
                    val canScroll = full || dragging && list.isScrollInProgress
                    LazyColumn(Modifier.fillMaxWidth().weight(1f).nestedScroll(nested)
                        .then(if (!canScroll) dragHandle else Modifier), state = list,
                        userScrollEnabled = canScroll, contentPadding = PaddingValues(bottom = 16.dp)) {
                        if (rows.isEmpty()) item {
                            BasicText(c.tr("Ничего не найдено", "No matches"), Modifier.padding(14.dp), style = TextStyle(color = muted))
                        }
                        itemsIndexed(rows, key = { _, indexed -> indexed.index }) { _, indexed ->
                            val row = indexed.value
                            Row(Modifier.fillMaxWidth().padding(vertical = 2.dp).clip(RoundedCornerShape(17.dp))
                                .background(if (row.selected) color.copy(.14f) else Color.Transparent)
                                .semantics { selected = row.selected }
                                .clickable(role = Role.Button, enabled = !state.closing) {
                                    state.dismiss()
                                    picker.choose(indexed.index)
                                }.heightIn(min = 62.dp).padding(horizontal = 12.dp, vertical = 9.dp),
                                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                if (density.fontScale < 1.45f) CountryTile(row.countryName, ink)
                                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                                    BasicText(withoutFlagEmoji(row.title), style = TextStyle(color = ink, fontSize = 15.sp, fontWeight = FontWeight.SemiBold),
                                        maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    if (row.detail.isNotBlank()) BasicText(row.detail,
                                        style = TextStyle(color = muted, fontSize = 12.sp), maxLines = 1, overflow = TextOverflow.Ellipsis)
                                }
                                BasicText(row.ping, style = TextStyle(color = muted, fontSize = 13.sp))
                                if (row.selected) Icon(Icons.Default.Check, null, Modifier.size(20.dp), tint = color)
                            }
                        }
                    }
                }
            }
        }
    }
}
