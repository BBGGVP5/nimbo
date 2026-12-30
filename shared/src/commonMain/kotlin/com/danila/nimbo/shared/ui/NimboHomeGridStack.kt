@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)

package com.danila.nimbo.shared.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.Placeable
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalViewConfiguration
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.zIndex
import kotlinx.coroutines.withTimeoutOrNull
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.roundToInt

internal data class SharedHomeWidgetSpec(
    val id: String,
    val title: String,
    val description: String,
    val icon: NimboIconName
)

internal val SHARED_HOME_WIDGET_CATALOG: List<SharedHomeWidgetSpec> = listOf(
    SharedHomeWidgetSpec(
        id = "subscriptions",
        title = "Мои подписки и трафик",
        description = "Карточка подписки, трафик, срок действия и раскрываемый список серверов",
        icon = NimboIconName.LAYERS
    ),
    SharedHomeWidgetSpec(
        id = "timer",
        title = "Время сессии",
        description = "Цифровой счётчик длительности текущей VPN-сессии",
        icon = NimboIconName.TIMER
    ),
    SharedHomeWidgetSpec(
        id = "network",
        title = "Сеть и защита",
        description = "Статус туннеля, DNS-сервер, блокировка рекламы и протокол",
        icon = NimboIconName.NETWORK
    ),
    SharedHomeWidgetSpec(
        id = "speed",
        title = "Скорость и график",
        description = "Живая скорость загрузки и отдачи со спарклайном и трафиком",
        icon = NimboIconName.STATS
    ),
    SharedHomeWidgetSpec(
        id = "memory",
        title = "Память приложения",
        description = "Потребление оперативной памяти и пиковое значение за окно",
        icon = NimboIconName.MEMORY
    ),
    SharedHomeWidgetSpec(
        id = "server",
        title = "Быстрый сервер",
        description = "Активный узел, пинг и быстрое переключение сервера",
        icon = NimboIconName.POWER
    )
)

internal val DEFAULT_SHARED_HOME_WIDGETS: List<String> = listOf(
    "subscriptions",
    "timer",
    "network",
    "speed"
)

internal val SHARED_HOME_WIDGET_PRESETS: List<Pair<String, List<String>>> = listOf(
    "Классика Nimbo" to listOf("subscriptions", "speed", "memory"),
    "Умная стопка" to listOf("subscriptions", "timer+network+speed"),
    "Дашборд Pro" to listOf("subscriptions", "timer", "network", "speed", "memory", "server"),
    "Минимализм" to listOf("subscriptions", "timer")
)

internal fun parseSharedHomeWidgetSlots(saved: List<String>): List<List<String>> {
    val known = SHARED_HOME_WIDGET_CATALOG.map { it.id }.toSet()
    val seen = LinkedHashSet<String>()
    val slots = mutableListOf<List<String>>()
    for (entry in saved) {
        val stack = mutableListOf<String>()
        for (raw in entry.split('+')) {
            val id = raw.trim()
            if (id in known && seen.add(id)) {
                stack.add(id)
            }
        }
        if (stack.isNotEmpty()) {
            slots.add(stack)
        }
    }
    return if (slots.isEmpty()) {
        DEFAULT_SHARED_HOME_WIDGETS.map { listOf(it) }
    } else {
        slots
    }
}

internal fun encodeSharedHomeWidgetSlots(slots: List<List<String>>): List<String> =
    slots.filter { it.isNotEmpty() }.map { it.joinToString("+") }

internal fun encodeSharedHomeWidgets(slots: List<String>): String =
    encodeSharedHomeWidgetSlots(parseSharedHomeWidgetSlots(slots)).joinToString("|")

internal fun decodeSharedHomeWidgets(raw: String?): List<String> {
    if (raw.isNullOrBlank()) return DEFAULT_SHARED_HOME_WIDGETS
    val parts = raw.split('|', ',').map { it.trim() }.filter { it.isNotEmpty() }
    return encodeSharedHomeWidgetSlots(parseSharedHomeWidgetSlots(parts))
}

internal fun encodeSharedHomeWidgetSizes(sizes: Map<String, String>): String =
    sizes.entries
        .filter { (k, v) -> k.isNotBlank() && v.isNotBlank() }
        .sortedBy { it.key }
        .joinToString(";") { (k, v) -> "$k=$v" }

internal fun decodeSharedHomeWidgetSizes(raw: String?): Map<String, String> {
    if (raw.isNullOrBlank()) return emptyMap()
    val out = linkedMapOf<String, String>()
    for (entry in raw.split(';')) {
        val eq = entry.indexOf('=')
        if (eq > 0 && eq < entry.lastIndex) {
            val id = entry.substring(0, eq).trim()
            val value = entry.substring(eq + 1).trim()
            if (id.isNotEmpty() && value.isNotEmpty()) {
                out[id] = value
            }
        }
    }
    return out
}

internal fun defaultSharedWidgetCells(id: String): Pair<Int, Int> = when (id) {
    "subscriptions" -> 4 to 2
    "timer" -> 2 to 1
    "network" -> 2 to 1
    "speed" -> 4 to 2
    "memory" -> 2 to 1
    "server" -> 4 to 1
    else -> 2 to 1
}

internal fun parseSharedWidgetCells(sizes: Map<String, String>, id: String): Pair<Int, Int> {
    val raw = sizes[id]?.trim() ?: return defaultSharedWidgetCells(id)
    val xIdx = raw.indexOf('x')
    if (xIdx > 0 && xIdx < raw.lastIndex) {
        val c = raw.substring(0, xIdx).toIntOrNull()
        val r = raw.substring(xIdx + 1).toIntOrNull()
        if (c != null && r != null) {
            return c.coerceIn(1, 4) to r.coerceIn(1, 2)
        }
    }
    return when (raw) {
        "compact" -> if (id in setOf("subscriptions", "server")) 2 to 1 else 1 to 1
        "large" -> 4 to 2
        else -> defaultSharedWidgetCells(id)
    }
}

internal fun formatSharedWidgetCells(cols: Int, rows: Int): String =
    "${cols.coerceIn(1, 4)}x${rows.coerceIn(1, 2)}"

private fun isSharedIntrinsicHeightWidget(widgetId: String): Boolean =
    widgetId == "subscriptions" || widgetId == "server"

private enum class SharedDropKind { STACK, BEFORE, AFTER }

private data class SharedDropTarget(
    val slotIndex: Int,
    val kind: SharedDropKind,
    val mergedSize: Pair<Int, Int>? = null
)

private data class PlacedSharedSlot(
    val slotIdx: Int,
    val leadId: String,
    val stack: List<String>,
    val cols: Int,
    val rows: Int,
    val xPx: Float,
    val yPx: Float,
    val widthPx: Float,
    val heightPx: Float
) {
    fun contains(pos: Offset): Boolean =
        pos.x >= xPx && pos.x <= xPx + widthPx && pos.y >= yPx && pos.y <= yPx + heightPx

    fun inResizeCorner(pos: Offset, cornerPx: Float): Boolean =
        pos.x >= xPx + widthPx - cornerPx && pos.x <= xPx + widthPx + 10f &&
            pos.y >= yPx + heightPx - cornerPx && pos.y <= yPx + heightPx + 10f

    fun inDeleteCorner(pos: Offset, cornerPx: Float): Boolean =
        pos.x >= xPx + widthPx - cornerPx && pos.x <= xPx + widthPx + 12f &&
            pos.y >= yPx - 12f && pos.y <= yPx + cornerPx
}

private class SharedBoardLayoutCache {
    var placed: List<PlacedSharedSlot> = emptyList()
    var rowBands: List<Pair<Float, Float>> = emptyList()
}

/**
 * Interactive 4-cell Home widget board for iOS / Shared Compose Multiplatform:
 * - Compact row heights (90dp / 82dp compact) matching Android;
 * - Single stationary board-level pointer handler (zero graphicsLayer feedback jitter at 120 Hz);
 * - Live bottom-right corner resize (1..4 cols x 1..2 rows) + 1:1 drag reorder & stacking;
 * - Smart Stack size harmonization (max(cols) x max(rows)) with pre-stack size restore on pop;
 * - Dynamic intrinsic height measurement for expandable subscriptions/server cards;
 * - HyperOS-style vertical card-deck flip animation + long-press floating stack popup menu;
 * - One-tap "Сброс" button to restore the default Home widget layout.
 */
@Composable
internal fun NimboSharedInteractiveWidgetBoard(
    savedWidgets: List<String>,
    widgetSizes: Map<String, String>,
    layoutMode: String,
    dense: Boolean,
    onSaveWidgets: (List<String>) -> Unit,
    onSaveSizes: (Map<String, String>) -> Unit,
    onResetLayout: () -> Unit,
    onInteractionLockChange: (Boolean) -> Unit,
    renderWidget: @Composable (widgetId: String, cols: Int, rows: Int, inStack: Boolean, modifier: Modifier) -> Unit
) {
    val accent = NimboPalette.Accent
    val onAccent = if (accent.luminance() > 0.45f) Color(0xFF0E1117) else Color.White
    val haptic = LocalHapticFeedback.current
    val density = LocalDensity.current
    val viewConfig = LocalViewConfiguration.current

    val slots = remember(savedWidgets) { parseSharedHomeWidgetSlots(savedWidgets) }
    val allActiveIds = remember(slots) { slots.flatten().toSet() }
    val hiddenSpecs = remember(allActiveIds) {
        SHARED_HOME_WIDGET_CATALOG.filterNot { it.id in allActiveIds }
    }

    var editMode by remember { mutableStateOf(false) }
    var showAddBar by remember { mutableStateOf(false) }

    val stackIndices = remember { mutableStateMapOf<String, Int>() }
    val preStackSizes = remember { mutableStateMapOf<String, Pair<Int, Int>>() }
    val layoutCache = remember { SharedBoardLayoutCache() }

    var inspectedStackSlot by remember { mutableIntStateOf(-1) }

    var draggedLeadId by remember { mutableStateOf<String?>(null) }
    var dragDelta by remember { mutableStateOf(Offset.Zero) }
    var dropTarget by remember { mutableStateOf<SharedDropTarget?>(null) }
    var stackDwellCandidate by remember { mutableIntStateOf(-1) }
    var stackDwellConfirmed by remember { mutableIntStateOf(-1) }

    var resizingLeadId by remember { mutableStateOf<String?>(null) }
    var resizePreview by remember { mutableStateOf<Pair<Int, Int>?>(null) }
    var resizeRawPx by remember { mutableStateOf<Pair<Float, Float>?>(null) }

    val latestSlots = rememberUpdatedState(slots)
    val latestSizes = rememberUpdatedState(widgetSizes)
    val stackMode = layoutMode == "stack"

    LaunchedEffect(stackDwellCandidate, draggedLeadId) {
        val candidate = stackDwellCandidate
        val lead = draggedLeadId
        if (candidate >= 0 && lead != null) {
            kotlinx.coroutines.delay(280L)
            if (stackDwellCandidate == candidate && draggedLeadId == lead) {
                stackDwellConfirmed = candidate
                val other = layoutCache.placed.firstOrNull { it.slotIdx == candidate }
                if (other != null) {
                    val draggedSize = parseSharedWidgetCells(latestSizes.value, lead)
                    val merged = max(draggedSize.first, other.cols) to max(draggedSize.second, other.rows)
                    haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                    dropTarget = SharedDropTarget(candidate, SharedDropKind.STACK, merged)
                }
            }
        }
    }

    fun setSingleSize(id: String, cols: Int, rows: Int) {
        val next = latestSizes.value.toMutableMap()
        next[id] = formatSharedWidgetCells(cols, rows)
        onSaveSizes(next)
    }

    val gapDp = if (dense) 6.dp else 8.dp
    val rowUnitDp = if (dense) 82.dp else 90.dp
    val gapPx = with(density) { gapDp.toPx() }
    val rowUnitPx = with(density) { rowUnitDp.toPx() }
    val cornerHitPx = with(density) { 40.dp.toPx() }
    val deleteHitPx = with(density) { 28.dp.toPx() }

    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        // Compact Home grid toolbar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 2.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            BasicText(
                text = if (editMode) "Тяните уголок · Удержите стопку" else "Виджеты",
                style = NimboBodyStyle.copy(
                    fontSize = 12.sp,
                    color = if (editMode) accent else NimboPalette.TextSecondary
                ),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f)
            )
            Spacer(Modifier.width(8.dp))
            Row(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                if (editMode) {
                    ToolbarPill(
                        label = "Сброс",
                        icon = NimboIconName.RESTART,
                        active = false,
                        accent = accent,
                        onAccent = onAccent,
                        onClick = {
                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                            showAddBar = false
                            inspectedStackSlot = -1
                            stackIndices.clear()
                            preStackSizes.clear()
                            onResetLayout()
                        }
                    )
                }
                if (editMode && hiddenSpecs.isNotEmpty()) {
                    ToolbarPill(
                        label = "Виджет",
                        icon = NimboIconName.ADD,
                        active = showAddBar,
                        accent = accent,
                        onAccent = onAccent,
                        onClick = { showAddBar = !showAddBar }
                    )
                }
                ToolbarPill(
                    label = if (editMode) "Готово" else "Настроить",
                    icon = if (editMode) NimboIconName.SAVE else NimboIconName.WIDGETS,
                    active = editMode,
                    accent = accent,
                    onAccent = onAccent,
                    onClick = {
                        editMode = !editMode
                        if (!editMode) {
                            showAddBar = false
                            draggedLeadId = null
                            dragDelta = Offset.Zero
                            resizingLeadId = null
                            resizePreview = null
                            resizeRawPx = null
                            dropTarget = null
                            onInteractionLockChange(false)
                        }
                    }
                )
            }
        }

        // Inline quick-add widget drawer right on Home
        AnimatedVisibility(visible = editMode && showAddBar && hiddenSpecs.isNotEmpty()) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(NimboPalette.Surface)
                    .border(1.dp, accent.copy(alpha = 0.42f), RoundedCornerShape(14.dp))
                    .padding(10.dp)
            ) {
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    hiddenSpecs.forEach { spec ->
                        Row(
                            modifier = Modifier
                                .nimboLens(RoundedCornerShape(10.dp)).clip(RoundedCornerShape(10.dp))
                                .background(NimboPalette.Control)
                                .border(1.dp, NimboPalette.Border, RoundedCornerShape(10.dp))
                                .clickable(role = Role.Button) {
                                    val updated = slots.toMutableList().apply { add(listOf(spec.id)) }
                                    onSaveWidgets(encodeSharedHomeWidgetSlots(updated))
                                }
                                .padding(horizontal = 10.dp, vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(5.dp)
                        ) {
                            NimboIcon(spec.icon, Modifier.size(13.dp), accent)
                            BasicText(
                                "+ ${spec.title}",
                                style = NimboBodyStyle.copy(fontSize = 12.sp, color = NimboPalette.Text)
                            )
                        }
                    }
                }
            }
        }

        // 4-column Compose Layout grid: measures every expandable & fixed widget in a single pass
        // so rows NEVER overlap (even after Reset, disclosure expand, or stack flip!)
        BoxWithConstraints(modifier = Modifier.fillMaxWidth()) {
            val totalWidthPx = with(density) { maxWidth.toPx() }.coerceAtLeast(1f)
            val cellWidthPx = ((totalWidthPx - gapPx * 3f) / 4f).coerceAtLeast(48f)
            val guideColor = NimboPalette.Border.copy(alpha = 0.55f)
            val guideCornerPx = with(density) { 16.dp.toPx() }
            val guideStrokePx = with(density) { 1.dp.toPx() }

            data class SharedSlotSpec(
                val slotIdx: Int,
                val leadId: String,
                val stack: List<String>,
                val activeIndex: Int,
                val cols: Int,
                val rows: Int,
                val isResizing: Boolean,
                val isIntrinsic: Boolean
            )

            val slotSpecs = slots.mapIndexed { idx, stack ->
                val leadId = stack.first()
                val activeIndex = (stackIndices[leadId] ?: 0).coerceIn(0, stack.lastIndex)
                val isResizing = resizingLeadId == leadId
                val (rawCols, rawRows) = if (isResizing && resizePreview != null) {
                    resizePreview!!
                } else {
                    parseSharedWidgetCells(widgetSizes, leadId)
                }
                val cols = if (stackMode && !isResizing) 4 else rawCols.coerceIn(1, 4)
                val rows = rawRows.coerceIn(1, 2)
                val activeId = stack[activeIndex]
                val isIntrinsic = isSharedIntrinsicHeightWidget(activeId) && !isResizing
                SharedSlotSpec(idx, leadId, stack, activeIndex, cols, rows, isResizing, isIntrinsic)
            }

            Layout(
                modifier = Modifier
                    .fillMaxWidth()
                    .drawBehind {
                        if (!editMode) return@drawBehind
                        val dashEffect = PathEffect.dashPathEffect(floatArrayOf(10f, 8f))
                        val cr = CornerRadius(guideCornerPx)
                        for ((bandY, bandH) in layoutCache.rowBands) {
                            for (c in 0 until 4) {
                                val cx = c * (cellWidthPx + gapPx)
                                drawRoundRect(
                                    color = guideColor,
                                    topLeft = Offset(cx, bandY),
                                    size = Size(cellWidthPx, bandH),
                                    cornerRadius = cr,
                                    style = Stroke(width = guideStrokePx, pathEffect = dashEffect)
                                )
                            }
                        }
                    }
                    .pointerInput(editMode, cellWidthPx, rowUnitPx) {
                        if (!editMode) return@pointerInput
                        val slop = viewConfig.touchSlop
                        awaitEachGesture {
                            val down = awaitFirstDown(requireUnconsumed = false)
                            val startPos = down.position
                            val hitSlot = layoutCache.placed.firstOrNull {
                                it.contains(startPos) || it.inResizeCorner(startPos, cornerHitPx)
                            } ?: return@awaitEachGesture

                            if (hitSlot.inDeleteCorner(startPos, deleteHitPx)) {
                                return@awaitEachGesture
                            }

                            val leadId = hitSlot.leadId
                            if (hitSlot.inResizeCorner(startPos, cornerHitPx)) {
                                down.consume()
                                haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                resizingLeadId = leadId
                                val base = parseSharedWidgetCells(latestSizes.value, leadId)
                                val startW = hitSlot.widthPx
                                val startH = base.second * rowUnitPx + (base.second - 1) * gapPx
                                resizePreview = hitSlot.cols to base.second
                                resizeRawPx = startW to startH
                                onInteractionLockChange(true)
                                try {
                                    drag(down.id) { change ->
                                        change.consume()
                                        val dx = change.position.x - startPos.x
                                        val dy = change.position.y - startPos.y
                                        val rawW = (startW + dx).coerceIn(cellWidthPx * 0.85f, totalWidthPx)
                                        val rawH = (startH + dy).coerceIn(rowUnitPx * 0.85f, rowUnitPx * 2f + gapPx + 8f)
                                        resizeRawPx = rawW to rawH
                                        val newCols = ((rawW + cellWidthPx * 0.30f) / (cellWidthPx + gapPx))
                                            .roundToInt()
                                            .coerceIn(1, 4)
                                        val newRows = ((rawH + rowUnitPx * 0.30f) / (rowUnitPx + gapPx))
                                            .roundToInt()
                                            .coerceIn(1, 2)
                                        val nextPair = newCols to newRows
                                        if (nextPair != resizePreview) {
                                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                            resizePreview = nextPair
                                        }
                                    }
                                    resizePreview?.let { (c, r) ->
                                        setSingleSize(leadId, c, r)
                                    }
                                } finally {
                                    resizingLeadId = null
                                    resizePreview = null
                                    resizeRawPx = null
                                    onInteractionLockChange(false)
                                }
                                return@awaitEachGesture
                            }

                            var mode = 0
                            val holdResult = withTimeoutOrNull(360L) {
                                while (true) {
                                    val event = awaitPointerEvent(PointerEventPass.Main)
                                    val change = event.changes.firstOrNull { it.id == down.id } ?: break
                                    if (!change.pressed) return@withTimeoutOrNull "up"
                                    val dist = hypot(change.position.x - startPos.x, change.position.y - startPos.y)
                                    if (dist > slop) {
                                        mode = 1
                                        change.consume()
                                        return@withTimeoutOrNull "drag"
                                    }
                                }
                                "up"
                            }

                            if (holdResult == null && mode == 0) {
                                if (hitSlot.stack.size > 1) {
                                    mode = 2
                                    haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                    val curIdx = latestSlots.value.indexOfFirst { it.firstOrNull() == leadId }
                                    if (curIdx >= 0) inspectedStackSlot = curIdx
                                    return@awaitEachGesture
                                } else {
                                    mode = 1
                                }
                            }

                            if (mode != 1) return@awaitEachGesture

                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                            draggedLeadId = leadId
                            dragDelta = Offset.Zero
                            dropTarget = null
                            stackDwellCandidate = -1
                            stackDwellConfirmed = -1
                            onInteractionLockChange(true)
                            try {
                                val draggedSize = parseSharedWidgetCells(latestSizes.value, leadId)
                                drag(down.id) { change ->
                                    change.consume()
                                    val pos = change.position
                                    dragDelta = pos - startPos

                                    val pad = gapPx * 0.7f
                                    var bestOther: PlacedSharedSlot? = null
                                    var bestDistSq = Float.MAX_VALUE
                                    for (other in layoutCache.placed) {
                                        if (other.leadId == leadId) continue
                                        val rect = Rect(
                                            left = other.xPx,
                                            top = other.yPx,
                                            right = other.xPx + other.widthPx,
                                            bottom = other.yPx + other.heightPx
                                        )
                                        if (rect.inflate(pad).contains(pos)) {
                                            val dx = pos.x - rect.center.x
                                            val dy = pos.y - rect.center.y
                                            val dSq = dx * dx + dy * dy
                                            if (dSq < bestDistSq) {
                                                bestDistSq = dSq
                                                bestOther = other
                                            }
                                        }
                                    }

                                    var hit: SharedDropTarget? = null
                                    if (bestOther != null) {
                                        val rect = Rect(
                                            left = bestOther.xPx,
                                            top = bestOther.yPx,
                                            right = bestOther.xPx + bestOther.widthPx,
                                            bottom = bestOther.yPx + bestOther.heightPx
                                        )
                                        val relX = ((pos.x - rect.left) / rect.width.coerceAtLeast(1f)).coerceIn(0f, 1f)
                                        val relY = ((pos.y - rect.top) / rect.height.coerceAtLeast(1f)).coerceIn(0f, 1f)
                                        val wideRow = bestOther.cols >= 3
                                        val inBullseye = if (wideRow) {
                                            relX in 0.30f..0.70f && relY in 0.35f..0.65f
                                        } else {
                                            relX in 0.35f..0.65f && relY in 0.30f..0.70f
                                        }
                                        if (inBullseye) {
                                            if (stackDwellCandidate != bestOther.slotIdx) {
                                                stackDwellCandidate = bestOther.slotIdx
                                                stackDwellConfirmed = -1
                                            }
                                        } else {
                                            stackDwellCandidate = -1
                                            stackDwellConfirmed = -1
                                        }

                                        val kind = if (inBullseye && stackDwellConfirmed == bestOther.slotIdx) {
                                            SharedDropKind.STACK
                                        } else if (wideRow) {
                                            if (relY < 0.5f) SharedDropKind.BEFORE else SharedDropKind.AFTER
                                        } else {
                                            when {
                                                relY < 0.24f -> SharedDropKind.BEFORE
                                                relY > 0.76f -> SharedDropKind.AFTER
                                                relX < 0.5f -> SharedDropKind.BEFORE
                                                else -> SharedDropKind.AFTER
                                            }
                                        }
                                        val merged = if (kind == SharedDropKind.STACK) {
                                            max(draggedSize.first, bestOther.cols) to max(draggedSize.second, bestOther.rows)
                                        } else {
                                            null
                                        }
                                        hit = SharedDropTarget(bestOther.slotIdx, kind, merged)
                                    } else {
                                        stackDwellCandidate = -1
                                        stackDwellConfirmed = -1
                                    }
                                    if (hit?.slotIndex != dropTarget?.slotIndex || hit?.kind != dropTarget?.kind) {
                                        if (hit != null) {
                                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                        }
                                        dropTarget = hit
                                    }
                                }

                                val curList = latestSlots.value.toMutableList()
                                val fromIdx = curList.indexOfFirst { it.firstOrNull() == leadId }
                                val target = dropTarget
                                if (target != null && fromIdx in curList.indices && target.slotIndex in curList.indices && target.slotIndex != fromIdx) {
                                    val moved = curList.removeAt(fromIdx)
                                    val adj = if (fromIdx < target.slotIndex) target.slotIndex - 1 else target.slotIndex
                                    when (target.kind) {
                                        SharedDropKind.STACK -> {
                                            val dstStack = curList[adj]
                                            val dstLead = dstStack.first()
                                            val dstSize = parseSharedWidgetCells(latestSizes.value, dstLead)
                                            if (dstStack.size == 1 && dstLead !in preStackSizes) {
                                                preStackSizes[dstLead] = dstSize
                                            }
                                            for (wid in moved) {
                                                if (wid !in preStackSizes) {
                                                    preStackSizes[wid] = parseSharedWidgetCells(latestSizes.value, wid)
                                                }
                                            }
                                            val mergedCols = max(draggedSize.first, dstSize.first).coerceIn(1, 4)
                                            val mergedRows = max(draggedSize.second, dstSize.second).coerceIn(1, 2)
                                            val combined = dstStack + moved
                                            curList[adj] = combined
                                            stackIndices[dstLead] = combined.lastIndex
                                            setSingleSize(dstLead, mergedCols, mergedRows)
                                        }
                                        SharedDropKind.BEFORE -> {
                                            curList.add(adj.coerceIn(0, curList.size), moved)
                                        }
                                        SharedDropKind.AFTER -> {
                                            curList.add((adj + 1).coerceIn(0, curList.size), moved)
                                        }
                                    }
                                    onSaveWidgets(encodeSharedHomeWidgetSlots(curList))
                                }
                            } finally {
                                draggedLeadId = null
                                dragDelta = Offset.Zero
                                dropTarget = null
                                stackDwellCandidate = -1
                                stackDwellConfirmed = -1
                                onInteractionLockChange(false)
                            }
                        }
                    },
                content = {
                    slotSpecs.forEach { spec ->
                        key(spec.leadId) {
                            val slotIdx = spec.slotIdx
                            val stack = spec.stack
                            val leadId = spec.leadId
                            val activeIndex = spec.activeIndex
                            val isDragged = draggedLeadId == leadId
                            val isResizing = spec.isResizing
                            val isIntrinsic = spec.isIntrinsic
                            val activeDrop = dropTarget?.takeIf { it.slotIndex == slotIdx }
                            val isStackTarget = activeDrop?.kind == SharedDropKind.STACK
                            val isBeforeTarget = activeDrop?.kind == SharedDropKind.BEFORE
                            val isAfterTarget = activeDrop?.kind == SharedDropKind.AFTER

                            val cardScale by animateFloatAsState(
                                targetValue = when {
                                    isDragged -> 1.03f
                                    isResizing -> 1.01f
                                    isStackTarget -> 1.02f
                                    else -> 1f
                                },
                                animationSpec = spring(dampingRatio = 0.78f, stiffness = 500f),
                                label = "shared_slot_scale_$leadId"
                            )

                            Box(
                                modifier = Modifier
                                    .graphicsLayer {
                                        scaleX = cardScale
                                        scaleY = cardScale
                                        if (isDragged) {
                                            translationX = dragDelta.x
                                            translationY = dragDelta.y
                                            alpha = 0.94f
                                        }
                                    }
                                    .then(
                                        if (!editMode) {
                                            Modifier.pointerInput(leadId, stack.size) {
                                                val slop = viewConfig.touchSlop
                                                awaitEachGesture {
                                                    val down = awaitFirstDown(
                                                        requireUnconsumed = false,
                                                        pass = PointerEventPass.Initial
                                                    )
                                                    val startPos = down.position
                                                    val endedEarly = withTimeoutOrNull(460L) {
                                                        while (true) {
                                                            val event = awaitPointerEvent(PointerEventPass.Final)
                                                            val change = event.changes.firstOrNull { it.id == down.id } ?: break
                                                            if (!change.pressed) return@withTimeoutOrNull true
                                                            if (hypot(change.position.x - startPos.x, change.position.y - startPos.y) > slop) {
                                                                return@withTimeoutOrNull true
                                                            }
                                                        }
                                                        true
                                                    }
                                                    if (endedEarly == null) {
                                                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                                        val curIdx = latestSlots.value.indexOfFirst { it.firstOrNull() == leadId }
                                                        if (stack.size > 1 && curIdx >= 0) {
                                                            inspectedStackSlot = curIdx
                                                        } else {
                                                            editMode = true
                                                        }
                                                    }
                                                }
                                            }
                                        } else {
                                            Modifier
                                        }
                                    )
                            ) {
                                NimboSharedWidgetStackCard(
                                    stack = stack,
                                    activeIndex = activeIndex,
                                    onActiveIndexChange = { next -> stackIndices[leadId] = next },
                                    editMode = editMode,
                                    isIntrinsic = isIntrinsic,
                                    onSwipeLock = onInteractionLockChange,
                                    modifier = if (isIntrinsic) Modifier.fillMaxWidth() else Modifier.fillMaxSize()
                                ) { activeWidgetId ->
                                    val childMod = if (isSharedIntrinsicHeightWidget(activeWidgetId) && !isResizing) {
                                        Modifier.fillMaxWidth()
                                    } else {
                                        Modifier.fillMaxSize()
                                    }
                                    renderWidget(activeWidgetId, spec.cols, spec.rows, stack.size > 1, childMod)
                                }

                                if (editMode) {
                                    val borderCol = if (isStackTarget || isDragged || isResizing) accent else accent.copy(alpha = 0.42f)
                                    Box(
                                        modifier = Modifier
                                            .matchParentSize()
                                            .clip(RoundedCornerShape(18.dp))
                                            .border(
                                                width = if (isStackTarget || isDragged || isResizing) 2.dp else 1.2.dp,
                                                color = borderCol,
                                                shape = RoundedCornerShape(18.dp)
                                            )
                                    )

                                    androidx.compose.animation.AnimatedVisibility(
                                        visible = isResizing,
                                        enter = fadeIn(tween(90)) + scaleIn(initialScale = 0.85f),
                                        exit = fadeOut(tween(100)) + scaleOut(targetScale = 0.85f),
                                        modifier = Modifier
                                            .align(Alignment.BottomEnd)
                                            .padding(end = 30.dp, bottom = 7.dp)
                                    ) {
                                        Box(
                                            modifier = Modifier
                                                .clip(CircleShape)
                                                .background(accent)
                                                .padding(horizontal = 8.dp, vertical = 3.dp)
                                        ) {
                                            BasicText(
                                                text = "${spec.cols}×${spec.rows}",
                                                style = NimboBodyStyle.copy(
                                                    fontSize = 10.sp,
                                                    fontWeight = FontWeight.Bold,
                                                    color = onAccent
                                                )
                                            )
                                        }
                                    }

                                    if (allActiveIds.size > 1) {
                                        Box(
                                            modifier = Modifier
                                                .align(Alignment.TopEnd)
                                                .offset(x = 5.dp, y = (-5).dp)
                                                .size(22.dp)
                                                .clip(CircleShape)
                                                .background(NimboPalette.Surface)
                                                .border(1.dp, NimboPalette.Border, CircleShape)
                                                .semantics { contentDescription = "Убрать виджет" }
                                                .clickable(role = Role.Button) {
                                                    val curList = latestSlots.value.toMutableList()
                                                    val curIdx = curList.indexOfFirst { it.firstOrNull() == leadId }
                                                    if (curIdx in curList.indices) {
                                                        val curStack = curList[curIdx].toMutableList()
                                                        val idxToDrop = activeIndex.coerceIn(0, curStack.lastIndex)
                                                        curStack.removeAt(idxToDrop)
                                                        if (curStack.isEmpty()) {
                                                            curList.removeAt(curIdx)
                                                        } else {
                                                            curList[curIdx] = curStack
                                                            stackIndices[curStack.first()] = 0
                                                            if (curStack.size == 1) {
                                                                preStackSizes[curStack.first()]?.let { (c, r) ->
                                                                    setSingleSize(curStack.first(), c, r)
                                                                }
                                                            }
                                                        }
                                                        onSaveWidgets(encodeSharedHomeWidgetSlots(curList))
                                                    }
                                                },
                                            contentAlignment = Alignment.Center
                                        ) {
                                            NimboIcon(NimboIconName.CLOSE, Modifier.size(12.dp), NimboPalette.TextSecondary)
                                        }
                                    }

                                    Box(
                                        modifier = Modifier
                                            .align(Alignment.BottomEnd)
                                            .size(24.dp),
                                        contentAlignment = Alignment.BottomEnd
                                    ) {
                                        val handleColor = if (isResizing) accent else NimboPalette.TextSecondary
                                        Canvas(Modifier.size(20.dp).padding(end = 5.dp, bottom = 5.dp)) {
                                            drawArc(
                                                color = handleColor,
                                                startAngle = 0f,
                                                sweepAngle = 90f,
                                                useCenter = false,
                                                style = Stroke(width = 2.8.dp.toPx(), cap = StrokeCap.Round)
                                            )
                                        }
                                    }

                                    if (isStackTarget) {
                                        val merged = activeDrop.mergedSize
                                        val stackHint = if (merged != null && (merged.first != spec.cols || merged.second != spec.rows)) {
                                            "+ В стопку (${merged.first}×${merged.second})"
                                        } else {
                                            "+ В стопку"
                                        }
                                        Box(
                                            modifier = Modifier
                                                .matchParentSize()
                                                .clip(RoundedCornerShape(18.dp))
                                                .background(accent.copy(alpha = 0.16f)),
                                            contentAlignment = Alignment.Center
                                        ) {
                                            Row(
                                                modifier = Modifier
                                                    .clip(CircleShape)
                                                    .background(accent)
                                                    .padding(horizontal = 12.dp, vertical = 6.dp),
                                                verticalAlignment = Alignment.CenterVertically,
                                                horizontalArrangement = Arrangement.spacedBy(5.dp)
                                            ) {
                                                NimboIcon(NimboIconName.LAYERS, Modifier.size(14.dp), onAccent)
                                                BasicText(
                                                    text = stackHint,
                                                    style = NimboBodyStyle.copy(
                                                        fontSize = 12.sp,
                                                        fontWeight = FontWeight.Bold,
                                                        color = onAccent
                                                    )
                                                )
                                            }
                                        }
                                    } else if (isBeforeTarget) {
                                        if (spec.cols >= 3) {
                                            Box(
                                                modifier = Modifier
                                                    .align(Alignment.TopCenter)
                                                    .offset(y = (-4).dp)
                                                    .padding(horizontal = 14.dp)
                                                    .fillMaxWidth(0.76f)
                                                    .height(3.5.dp)
                                                    .background(accent, RoundedCornerShape(2.dp))
                                            )
                                        } else {
                                            Box(
                                                modifier = Modifier
                                                    .align(Alignment.CenterStart)
                                                    .offset(x = (-4).dp)
                                                    .padding(vertical = 8.dp)
                                                    .width(3.5.dp)
                                                    .fillMaxHeight(0.72f)
                                                    .background(accent, RoundedCornerShape(2.dp))
                                            )
                                        }
                                    } else if (isAfterTarget) {
                                        if (spec.cols >= 3) {
                                            Box(
                                                modifier = Modifier
                                                    .align(Alignment.BottomCenter)
                                                    .offset(y = 4.dp)
                                                    .padding(horizontal = 14.dp)
                                                    .fillMaxWidth(0.76f)
                                                    .height(3.5.dp)
                                                    .background(accent, RoundedCornerShape(2.dp))
                                            )
                                        } else {
                                            Box(
                                                modifier = Modifier
                                                    .align(Alignment.CenterEnd)
                                                    .offset(x = 4.dp)
                                                    .padding(vertical = 8.dp)
                                                    .width(3.5.dp)
                                                    .fillMaxHeight(0.72f)
                                                    .background(accent, RoundedCornerShape(2.dp))
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            ) { measurables, constraints ->
                val boardW = constraints.maxWidth.coerceAtLeast(1)
                val boardCellW = ((boardW - gapPx * 3f) / 4f).coerceAtLeast(48f)

                data class MeasuredSlot(
                    val spec: SharedSlotSpec,
                    val placeable: Placeable,
                    val xCol: Int
                )

                val rowGroups = mutableListOf<List<MeasuredSlot>>()
                var curRow = mutableListOf<MeasuredSlot>()
                var usedCols = 0

                measurables.forEachIndexed { idx, measurable ->
                    val spec = slotSpecs[idx]
                    if (usedCols > 0 && usedCols + spec.cols > 4) {
                        rowGroups.add(curRow)
                        curRow = mutableListOf()
                        usedCols = 0
                    }
                    val baseW = spec.cols * boardCellW + (spec.cols - 1) * gapPx
                    val wPx = if (spec.isResizing && resizeRawPx != null) {
                        (baseW * 0.65f + resizeRawPx!!.first * 0.35f)
                            .coerceIn(boardCellW * 0.88f, boardW.toFloat())
                            .roundToInt()
                    } else {
                        baseW.roundToInt()
                    }.coerceIn(1, boardW)

                    val gridH = (spec.rows * rowUnitPx + (spec.rows - 1) * gapPx).roundToInt().coerceAtLeast(1)
                    val placeable = if (spec.isResizing && resizeRawPx != null) {
                        val hPx = (gridH * 0.65f + resizeRawPx!!.second * 0.35f)
                            .coerceIn(rowUnitPx * 0.88f, rowUnitPx * 2f + gapPx + 8f)
                            .roundToInt()
                            .coerceAtLeast(1)
                        measurable.measure(Constraints.fixed(wPx, hPx))
                    } else if (spec.isIntrinsic) {
                        val minH = if (spec.stack.size > 1) gridH else 0
                        measurable.measure(
                            Constraints(
                                minWidth = wPx,
                                maxWidth = wPx,
                                minHeight = minH,
                                maxHeight = Constraints.Infinity
                            )
                        )
                    } else {
                        measurable.measure(Constraints.fixed(wPx, gridH))
                    }
                    curRow.add(MeasuredSlot(spec, placeable, usedCols))
                    usedCols += spec.cols
                }
                if (curRow.isNotEmpty()) rowGroups.add(curRow)

                val placedSlots = ArrayList<PlacedSharedSlot>(slotSpecs.size)
                val bands = ArrayList<Pair<Float, Float>>(rowGroups.size)
                var yCursor = 0f

                for (group in rowGroups) {
                    val rowH = group.maxOf { it.placeable.height }.toFloat().coerceAtLeast(1f)
                    for (entry in group) {
                        val xPx = entry.xCol * (boardCellW + gapPx)
                        placedSlots.add(
                            PlacedSharedSlot(
                                slotIdx = entry.spec.slotIdx,
                                leadId = entry.spec.leadId,
                                stack = entry.spec.stack,
                                cols = entry.spec.cols,
                                rows = entry.spec.rows,
                                xPx = xPx,
                                yPx = yCursor,
                                widthPx = entry.placeable.width.toFloat(),
                                heightPx = entry.placeable.height.toFloat()
                            )
                        )
                    }
                    bands.add(yCursor to rowH)
                    yCursor += rowH + gapPx
                }

                layoutCache.placed = placedSlots
                layoutCache.rowBands = bands

                val totalH = ((yCursor - gapPx).coerceAtLeast(rowUnitPx) + if (editMode) 10f else 2f).roundToInt()
                layout(boardW, totalH) {
                    rowGroups.forEachIndexed { rowIdx, group ->
                        val bandY = bands[rowIdx].first.roundToInt()
                        for (entry in group) {
                            val xPx = (entry.xCol * (boardCellW + gapPx)).roundToInt()
                            val leadId = entry.spec.leadId
                            val isDragged = draggedLeadId == leadId
                            val isStackTarget = dropTarget?.slotIndex == entry.spec.slotIdx && dropTarget?.kind == SharedDropKind.STACK
                            val z = when {
                                isDragged -> 30f
                                entry.spec.isResizing -> 25f
                                isStackTarget -> 12f
                                else -> 1f
                            }
                            entry.placeable.placeRelative(x = xPx, y = bandY, zIndex = z)
                        }
                    }
                }
            }
        }
    }

    // Floating Stack Popup Menu opened on long-press of a stack
    val openStack = slots.getOrNull(inspectedStackSlot)
    if (openStack != null && openStack.size > 1) {
        val leadId = openStack.first()
        val curActive = (stackIndices[leadId] ?: 0).coerceIn(0, openStack.lastIndex)
        NimboSharedStackPopupMenu(
            stack = openStack,
            activeIndex = curActive,
            renderWidget = renderWidget,
            onSelectActive = { idx ->
                stackIndices[leadId] = idx
                inspectedStackSlot = -1
            },
            onDragOutToHome = { widgetId ->
                val curList = slots.toMutableList()
                if (inspectedStackSlot in curList.indices) {
                    val curStack = curList[inspectedStackSlot].toMutableList()
                    if (curStack.remove(widgetId)) {
                        val nextSizes = latestSizes.value.toMutableMap()
                        val restored = preStackSizes.remove(widgetId) ?: defaultSharedWidgetCells(widgetId)
                        nextSizes[widgetId] = formatSharedWidgetCells(restored.first, restored.second)
                        if (curStack.isEmpty()) {
                            curList.removeAt(inspectedStackSlot)
                        } else {
                            curList[inspectedStackSlot] = curStack
                            val remainingLead = curStack.first()
                            stackIndices[remainingLead] = 0
                            if (curStack.size == 1) {
                                val remSize = preStackSizes.remove(remainingLead) ?: defaultSharedWidgetCells(remainingLead)
                                nextSizes[remainingLead] = formatSharedWidgetCells(remSize.first, remSize.second)
                            }
                        }
                        curList.add((inspectedStackSlot + 1).coerceAtMost(curList.size), listOf(widgetId))
                        onSaveSizes(nextSizes)
                        onSaveWidgets(encodeSharedHomeWidgetSlots(curList))
                    }
                }
                inspectedStackSlot = -1
            },
            onReorderInside = { fromIdx, toIdx ->
                val curList = slots.toMutableList()
                if (inspectedStackSlot in curList.indices) {
                    val curStack = curList[inspectedStackSlot].toMutableList()
                    if (fromIdx in curStack.indices && toIdx in curStack.indices && fromIdx != toIdx) {
                        val moved = curStack.removeAt(fromIdx)
                        curStack.add(toIdx, moved)
                        curList[inspectedStackSlot] = curStack
                        stackIndices[curStack.first()] = toIdx
                        onSaveWidgets(encodeSharedHomeWidgetSlots(curList))
                    }
                }
            },
            onDismiss = { inspectedStackSlot = -1 }
        )
    } else if (inspectedStackSlot >= 0) {
        inspectedStackSlot = -1
    }
}

@Composable
private fun ToolbarPill(
    label: String,
    icon: NimboIconName,
    active: Boolean,
    accent: Color,
    onAccent: Color,
    onClick: () -> Unit
) {
    Row(
        modifier = Modifier
            .nimboLens(CircleShape).clip(CircleShape)
            .background(if (active) accent else NimboPalette.Surface)
            .border(1.dp, if (active) accent else NimboPalette.Border, CircleShape)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 5.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        NimboIcon(icon, Modifier.size(13.dp), if (active) onAccent else NimboPalette.TextSecondary)
        BasicText(
            text = label,
            style = NimboBodyStyle.copy(
                fontSize = 11.sp,
                fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
                color = if (active) onAccent else NimboPalette.TextSecondary
            )
        )
    }
}

@Composable
private fun NimboSharedStackPopupMenu(
    stack: List<String>,
    activeIndex: Int,
    renderWidget: @Composable (widgetId: String, cols: Int, rows: Int, inStack: Boolean, modifier: Modifier) -> Unit,
    onSelectActive: (Int) -> Unit,
    onDragOutToHome: (String) -> Unit,
    onReorderInside: (Int, Int) -> Unit,
    onDismiss: () -> Unit
) {
    val accent = NimboPalette.Accent
    val onAccent = if (accent.luminance() > 0.45f) Color(0xFF0E1117) else Color.White
    val haptic = LocalHapticFeedback.current
    val density = LocalDensity.current

    var draggedId by remember { mutableStateOf<String?>(null) }
    var dragOffset by remember { mutableStateOf(Offset.Zero) }
    var isOutsideCard by remember { mutableStateOf(false) }
    var dialogOriginInWindow by remember { mutableStateOf(Offset.Zero) }
    var menuBounds by remember { mutableStateOf<Rect?>(null) }
    val itemBoundsById = remember { mutableStateMapOf<String, Rect>() }
    val previewHeight = 136.dp
    val rowStridePx = with(density) { (previewHeight + 10.dp).toPx() }
    val pullOutThresholdPx = with(density) { 64.dp.toPx() }

    val cardDimAlpha by animateFloatAsState(
        targetValue = if (isOutsideCard) 0.52f else 1f,
        animationSpec = tween(140),
        label = "shared_stack_menu_dim"
    )

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false)
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Color.Black.copy(alpha = 0.56f))
                .onGloballyPositioned { coords ->
                    dialogOriginInWindow = coords.boundsInWindow().topLeft
                }
                .pointerInput(Unit) {
                    detectTapGestures(onTap = { if (draggedId == null) onDismiss() })
                },
            contentAlignment = Alignment.Center
        ) {
            Box(
                modifier = Modifier
                    .padding(horizontal = 18.dp, vertical = 28.dp)
                    .widthIn(max = 400.dp)
                    .heightIn(max = 580.dp)
                    .fillMaxWidth()
                    .graphicsLayer { alpha = cardDimAlpha }
                    .onGloballyPositioned { coords -> menuBounds = coords.boundsInWindow() }
                    .clip(RoundedCornerShape(22.dp))
                    .background(NimboPalette.Surface)
                    .border(
                        width = 1.dp,
                        color = if (isOutsideCard) accent.copy(alpha = 0.65f) else NimboPalette.Border,
                        shape = RoundedCornerShape(22.dp)
                    )
                    .pointerInput(Unit) { detectTapGestures { } }
                    .padding(14.dp)
            ) {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(28.dp)
                                    .background(accent.copy(alpha = 0.16f), RoundedCornerShape(9.dp)),
                                contentAlignment = Alignment.Center
                            ) {
                                NimboIcon(NimboIconName.LAYERS, Modifier.size(16.dp), accent)
                            }
                            Column {
                                BasicText(
                                    text = "Виджеты в стопке (${stack.size})",
                                    style = NimboSectionTitleStyle.copy(fontSize = 14.sp)
                                )
                                BasicText(
                                    text = "Нажмите для выбора или потяните наружу на Главную",
                                    style = NimboBodyStyle.copy(fontSize = 11.sp)
                                )
                            }
                        }
                        Box(
                            modifier = Modifier
                                .size(28.dp)
                                .nimboLens(CircleShape).clip(CircleShape)
                                .background(NimboPalette.Control)
                                .clickable(role = Role.Button, onClick = onDismiss),
                            contentAlignment = Alignment.Center
                        ) {
                            NimboIcon(NimboIconName.CLOSE, Modifier.size(15.dp), NimboPalette.TextSecondary)
                        }
                    }

                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .verticalScroll(rememberScrollState(), enabled = draggedId == null),
                        verticalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        stack.forEachIndexed { idx, widgetId ->
                            val isActive = idx == activeIndex
                            val isThisDragged = draggedId == widgetId

                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(previewHeight)
                                    .onGloballyPositioned { coords ->
                                        itemBoundsById[widgetId] = coords.boundsInWindow()
                                    }
                            ) {
                                if (isThisDragged) {
                                    Box(
                                        modifier = Modifier
                                            .fillMaxSize()
                                            .clip(RoundedCornerShape(18.dp))
                                            .background(accent.copy(alpha = 0.08f))
                                            .border(
                                                1.2.dp,
                                                accent.copy(alpha = 0.48f),
                                                RoundedCornerShape(18.dp)
                                            )
                                    )
                                } else {
                                    Box(
                                        modifier = Modifier
                                            .fillMaxSize()
                                            .clip(RoundedCornerShape(18.dp))
                                            .border(
                                                width = if (isActive) 1.8.dp else 1.dp,
                                                color = if (isActive) accent else NimboPalette.Border,
                                                shape = RoundedCornerShape(18.dp)
                                            )
                                    ) {
                                        renderWidget(widgetId, 4, 1, true, Modifier.fillMaxSize())
                                        if (isActive) {
                                            Box(
                                                modifier = Modifier
                                                    .align(Alignment.TopCenter)
                                                    .padding(top = 5.dp)
                                                    .clip(CircleShape)
                                                    .background(accent)
                                                    .padding(horizontal = 8.dp, vertical = 2.dp)
                                            ) {
                                                BasicText(
                                                    text = "Активен",
                                                    style = NimboBodyStyle.copy(
                                                        fontSize = 9.5.sp,
                                                        fontWeight = FontWeight.Bold,
                                                        color = onAccent
                                                    )
                                                )
                                            }
                                        } else {
                                            Box(
                                                modifier = Modifier
                                                    .align(Alignment.TopCenter)
                                                    .padding(top = 6.dp)
                                                    .width(28.dp)
                                                    .height(3.5.dp)
                                                    .clip(CircleShape)
                                                    .background(NimboPalette.TextSecondary.copy(alpha = 0.36f))
                                            )
                                        }
                                    }
                                }

                                Box(
                                    modifier = Modifier
                                        .matchParentSize()
                                        .pointerInput(widgetId, idx, stack.size) {
                                            awaitEachGesture {
                                                val down = awaitFirstDown(requireUnconsumed = false)
                                                val startPos = down.position
                                                var started = false
                                                drag(down.id) { change ->
                                                    val total = change.position - startPos
                                                    if (!started && hypot(total.x, total.y) > 8f) {
                                                        started = true
                                                        draggedId = widgetId
                                                        dragOffset = total
                                                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                                    } else if (started) {
                                                        dragOffset = total
                                                    }
                                                    if (started) {
                                                        change.consume()
                                                        val originCenter = itemBoundsById[widgetId]?.center ?: Offset.Zero
                                                        val curPos = originCenter + dragOffset
                                                        val bounds = menuBounds
                                                        val outByBounds = bounds != null && !bounds.inflate(16f).contains(curPos)
                                                        val outByDistance = abs(dragOffset.x) > pullOutThresholdPx ||
                                                            abs(dragOffset.y) > max(pullOutThresholdPx, rowStridePx * (stack.size * 0.55f))
                                                        val nowOut = outByBounds || outByDistance
                                                        if (nowOut != isOutsideCard) {
                                                            isOutsideCard = nowOut
                                                            if (nowOut) {
                                                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                                            }
                                                        }
                                                    }
                                                }
                                                if (started) {
                                                    if (isOutsideCard) {
                                                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                                        onDragOutToHome(widgetId)
                                                    } else {
                                                        val stepShift = (dragOffset.y / rowStridePx).roundToInt()
                                                        if (stepShift != 0) {
                                                            val targetIdx = (idx + stepShift).coerceIn(0, stack.lastIndex)
                                                            onReorderInside(idx, targetIdx)
                                                        }
                                                    }
                                                    draggedId = null
                                                    dragOffset = Offset.Zero
                                                    isOutsideCard = false
                                                } else {
                                                    onSelectActive(idx)
                                                }
                                            }
                                        }
                                )
                            }
                        }
                    }
                }
            }

            // Floating live widget overlay when dragging (unclipped outside popup)
            val activeDragId = draggedId
            val dragRect = activeDragId?.let { itemBoundsById[it] }
            if (activeDragId != null && dragRect != null) {
                val dragW = with(density) { dragRect.width.toDp() }
                val dragH = with(density) { dragRect.height.toDp() }
                val localX = dragRect.left - dialogOriginInWindow.x + dragOffset.x
                val localY = dragRect.top - dialogOriginInWindow.y + dragOffset.y
                Box(
                    modifier = Modifier
                        .align(Alignment.TopStart)
                        .zIndex(50f)
                        .graphicsLayer {
                            translationX = localX
                            translationY = localY
                            scaleX = 1.03f
                            scaleY = 1.03f
                        }
                        .width(dragW)
                        .height(dragH)
                        .clip(RoundedCornerShape(18.dp))
                        .background(NimboPalette.Surface)
                        .border(2.dp, accent, RoundedCornerShape(18.dp))
                ) {
                    renderWidget(activeDragId, 4, 1, true, Modifier.fillMaxSize())
                    if (isOutsideCard) {
                        Row(
                            modifier = Modifier
                                .align(Alignment.TopCenter)
                                .padding(top = 8.dp)
                                .clip(CircleShape)
                                .background(accent)
                                .padding(horizontal = 10.dp, vertical = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp)
                        ) {
                            NimboIcon(NimboIconName.OPEN_OUT, Modifier.size(12.dp), onAccent)
                            BasicText(
                                "На Главную",
                                style = NimboBodyStyle.copy(
                                    fontSize = 10.5.sp,
                                    fontWeight = FontWeight.Bold,
                                    color = onAccent
                                )
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun NimboSharedWidgetStackCard(
    stack: List<String>,
    activeIndex: Int,
    onActiveIndexChange: (Int) -> Unit,
    editMode: Boolean,
    isIntrinsic: Boolean,
    onSwipeLock: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable (widgetId: String) -> Unit
) {
    if (stack.size <= 1) {
        Box(modifier = modifier) {
            content(stack.first())
        }
        return
    }

    val accent = NimboPalette.Accent
    val haptic = LocalHapticFeedback.current
    var swipeOffsetY by remember { mutableFloatStateOf(0f) }
    var flipDirection by remember { mutableIntStateOf(1) }
    val safeIndex = activeIndex.coerceIn(0, stack.lastIndex)

    val liveScale by animateFloatAsState(
        targetValue = (1f - (abs(swipeOffsetY) / 260f) * 0.08f).coerceIn(0.90f, 1f),
        animationSpec = spring(stiffness = Spring.StiffnessMediumLow),
        label = "shared_stack_live_scale"
    )
    val liveTilt by animateFloatAsState(
        targetValue = (swipeOffsetY / 18f).coerceIn(-8f, 8f),
        animationSpec = spring(stiffness = Spring.StiffnessMediumLow),
        label = "shared_stack_live_tilt"
    )

    Box(
        modifier = modifier
            .padding(bottom = 6.dp)
            .then(
                if (!editMode) {
                    Modifier.pointerInput(stack, safeIndex) {
                        detectVerticalDragGestures(
                            onDragStart = {
                                swipeOffsetY = 0f
                                onSwipeLock(true)
                            },
                            onVerticalDrag = { change, dragAmount ->
                                change.consume()
                                swipeOffsetY = (swipeOffsetY + dragAmount).coerceIn(-120f, 120f)
                            },
                            onDragEnd = {
                                val threshold = 34f
                                if (swipeOffsetY <= -threshold) {
                                    flipDirection = 1
                                    haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                    onActiveIndexChange((safeIndex + 1) % stack.size)
                                } else if (swipeOffsetY >= threshold) {
                                    flipDirection = -1
                                    haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                    onActiveIndexChange((safeIndex + stack.size - 1) % stack.size)
                                }
                                swipeOffsetY = 0f
                                onSwipeLock(false)
                            },
                            onDragCancel = {
                                swipeOffsetY = 0f
                                onSwipeLock(false)
                            }
                        )
                    }
                } else {
                    Modifier
                }
            )
    ) {
        val layers = (stack.size - 1).coerceAtMost(2)
        for (layer in layers downTo 1) {
            val insetH = (layer * 8).dp
            val shiftY = (layer * 3).dp
            val layerAlpha = if (layer == 1) 0.72f else 0.42f
            Box(
                modifier = Modifier
                    .matchParentSize()
                    .offset(y = shiftY)
                    .padding(horizontal = insetH)
                    .clip(RoundedCornerShape(18.dp))
                    .background(NimboPalette.Surface.copy(alpha = layerAlpha))
                    .border(1.dp, NimboPalette.Border.copy(alpha = layerAlpha), RoundedCornerShape(18.dp))
            )
        }

        Box(
            modifier = (if (isIntrinsic) Modifier.fillMaxWidth() else Modifier.fillMaxSize())
                .graphicsLayer {
                    scaleX = liveScale
                    scaleY = liveScale
                    translationY = swipeOffsetY * 0.35f
                    rotationX = -liveTilt
                    cameraDistance = 14f * density
                }
        ) {
            AnimatedContent(
                targetState = safeIndex,
                transitionSpec = {
                    val dir = flipDirection
                    (slideInVertically(
                        animationSpec = spring(dampingRatio = 0.80f, stiffness = 420f),
                        initialOffsetY = { full -> (full * 0.24f * dir).roundToInt() }
                    ) + fadeIn(tween(180)) + scaleIn(initialScale = 0.94f, animationSpec = tween(220))) togetherWith
                        (slideOutVertically(
                            animationSpec = tween(190),
                            targetOffsetY = { full -> (-full * 0.20f * dir).roundToInt() }
                        ) + fadeOut(tween(140)) + scaleOut(targetScale = 0.92f, animationSpec = tween(190)))
                },
                label = "shared_stack_flip"
            ) { idx ->
                val activeId = stack[idx.coerceIn(0, stack.lastIndex)]
                content(activeId)
            }
        }

        // Right-edge minimalist vertical dot pill indicator (HyperOS 4 style)
        if (!editMode) {
            Column(
                modifier = Modifier
                    .align(Alignment.CenterEnd)
                    .padding(end = 6.dp)
                    .clip(CircleShape)
                    .background(NimboPalette.Surface.copy(alpha = 0.84f))
                    .border(0.75.dp, NimboPalette.Border.copy(alpha = 0.65f), CircleShape)
                    .padding(horizontal = 3.5.dp, vertical = 5.dp),
                verticalArrangement = Arrangement.spacedBy(3.5.dp),
                horizontalAlignment = Alignment.CenterHorizontally
            ) {
                stack.indices.forEach { dotIdx ->
                    val active = dotIdx == safeIndex
                    val dotHeight by animateDpAsState(
                        targetValue = if (active) 10.dp else 4.dp,
                        animationSpec = spring(dampingRatio = 0.78f, stiffness = 500f),
                        label = "shared_stack_dot_$dotIdx"
                    )
                    Box(
                        modifier = Modifier
                            .width(4.dp)
                            .height(dotHeight)
                            .clip(CircleShape)
                            .background(if (active) accent else NimboPalette.TextSecondary.copy(alpha = 0.42f))
                    )
                }
            }
        }
    }
}
