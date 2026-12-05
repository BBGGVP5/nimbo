@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)

package com.danila.nimbo.ui.screens

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Spring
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
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.GridView
import androidx.compose.material.icons.filled.Layers
import androidx.compose.material.icons.filled.OpenInFull
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import com.danila.nimbo.ui.i18n.t
import com.danila.nimbo.ui.theme.LocalNebulaColors
import com.danila.nimbo.utils.PreferencesManager
import kotlin.math.abs
import kotlin.math.roundToInt

/**
 * Parses saved `nimboHomeWidgets` entries into slots where `"a+b"` is a stack `[a, b]`
 * and `"a"` is a single widget `[a]`. Deduplicates across the whole board.
 */
internal fun parseHomeWidgetSlots(saved: List<String>): List<List<String>> {
    val known = HOME_WIDGET_CATALOG.map { it.id }.toSet()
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
        listOf(listOf("server"), listOf("subscriptions"), listOf("speed"))
    } else {
        slots
    }
}

internal fun encodeHomeWidgetSlots(slots: List<List<String>>): List<String> =
    slots.filter { it.isNotEmpty() }.map { it.joinToString("+") }

internal fun defaultWidgetCells(id: String): Pair<Int, Int> = when (id) {
    "server" -> 4 to 1
    "subscriptions" -> 4 to 2
    "timer" -> 2 to 1
    "network" -> 2 to 1
    "speed" -> 4 to 1
    "memory" -> 2 to 1
    "mihomo_groups" -> 4 to 2
    else -> 2 to 1
}

internal fun parseWidgetCells(sizes: Map<String, String>, id: String): Pair<Int, Int> {
    val raw = sizes[id]?.trim() ?: return defaultWidgetCells(id)
    val xIdx = raw.indexOf('x')
    if (xIdx > 0 && xIdx < raw.lastIndex) {
        val c = raw.substring(0, xIdx).toIntOrNull()
        val r = raw.substring(xIdx + 1).toIntOrNull()
        if (c != null && r != null) {
            return c.coerceIn(1, 4) to r.coerceIn(1, 2)
        }
    }
    return when (raw) {
        "compact" -> if (id in setOf("server", "subscriptions", "mihomo_groups")) 2 to 1 else 1 to 1
        "large" -> 4 to 2
        else -> defaultWidgetCells(id)
    }
}

internal fun formatWidgetCells(cols: Int, rows: Int): String =
    "${cols.coerceIn(1, 4)}x${rows.coerceIn(1, 2)}"

internal fun widgetSizeBucket(cols: Int, rows: Int, dense: Boolean): String = when {
    cols <= 2 && rows == 1 -> "compact"
    cols >= 3 && rows >= 2 -> "large"
    dense && rows == 1 -> "compact"
    else -> "medium"
}

private enum class BoardDropKind { STACK, BEFORE, AFTER }
private data class BoardDropTarget(val slotIndex: Int, val kind: BoardDropKind)

/**
 * Interactive 4-cell Home widget board with:
 * - Direct touch corner resizing (1..4 columns × 1..2 rows) right on Home;
 * - Drag-to-stack (drop onto center of another widget to create a Nimbo Stack) & reorder;
 * - HyperOS 4-inspired 3D spring vertical stack swipe animation in Nimbo's visual language.
 */
@Composable
internal fun NimboInteractiveWidgetBoard(
    preferencesManager: PreferencesManager,
    savedWidgets: List<String>,
    widgetSizes: Map<String, String>,
    dense: Boolean,
    onInteractionLockChange: (Boolean) -> Unit,
    renderWidget: @Composable (widgetId: String, cols: Int, rows: Int, modifier: Modifier) -> Unit
) {
    val colors = LocalNebulaColors.current
    val onAccent = if (colors.accent.luminance() > 0.45f) Color(0xFF0E1117) else Color.White
    val haptic = LocalHapticFeedback.current
    val density = LocalDensity.current

    val slots = remember(savedWidgets) { parseHomeWidgetSlots(savedWidgets) }
    val allActiveIds = remember(slots) { slots.flatten().toSet() }
    val hiddenSpecs = remember(allActiveIds) {
        HOME_WIDGET_CATALOG.filterNot { it.id in allActiveIds }
    }

    var editMode by remember { mutableStateOf(false) }
    var showAddBar by remember { mutableStateOf(false) }

    // Per-stack active index keyed by leading widget id
    val stackIndices = remember { mutableStateMapOf<String, Int>() }

    // Drag-and-drop state (reordering + dropping onto another card to stack)
    var draggedSlot by remember { mutableIntStateOf(-1) }
    var dragPointerInBoard by remember { mutableStateOf(Offset.Zero) }
    var dragDeltaAccum by remember { mutableStateOf(Offset.Zero) }
    var dropTarget by remember { mutableStateOf<BoardDropTarget?>(null) }

    // Live corner resize state
    var resizingSlot by remember { mutableIntStateOf(-1) }
    var resizePreview by remember { mutableStateOf<Pair<Int, Int>?>(null) }
    var resizeDragAccum by remember { mutableStateOf(Offset.Zero) }

    // Track measured slot bounds inside the board for accurate hit-testing
    val slotBounds = remember { mutableStateMapOf<Int, Rect>() }
    var boardOriginInParent by remember { mutableStateOf(Offset.Zero) }

    val latestSlots = androidx.compose.runtime.rememberUpdatedState(slots)
    val latestSizes = androidx.compose.runtime.rememberUpdatedState(widgetSizes)

    val gapDp = if (dense) 8.dp else 10.dp
    val rowUnitDp = if (dense) 104.dp else 116.dp
    val gapPx = with(density) { gapDp.toPx() }
    val rowUnitPx = with(density) { rowUnitDp.toPx() }

    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        // Compact Home grid toolbar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 2.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Text(
                text = if (editMode) {
                    t("Тяните уголок (1–4 кл.) · Наложите для стопки", "Drag corner (1–4 cells) · Drop to stack")
                } else {
                    t("Виджеты", "Widgets")
                },
                style = MaterialTheme.typography.labelSmall,
                color = if (editMode) colors.accent else colors.textSecondary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f)
            )
            Spacer(Modifier.width(8.dp))
            Row(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                if (editMode && hiddenSpecs.isNotEmpty()) {
                    Surface(
                        onClick = { showAddBar = !showAddBar },
                        shape = RoundedCornerShape(50),
                        color = if (showAddBar) colors.accent.copy(alpha = 0.16f) else colors.surface,
                        border = BorderStroke(1.dp, if (showAddBar) colors.accent else colors.panelBorder)
                    ) {
                        Row(
                            Modifier.padding(horizontal = 10.dp, vertical = 5.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp)
                        ) {
                            Icon(Icons.Default.Add, null, Modifier.size(13.dp), tint = colors.textPrimary)
                            Text(
                                t("Виджет", "Widget"),
                                style = MaterialTheme.typography.labelSmall,
                                color = colors.textPrimary
                            )
                        }
                    }
                }
                Surface(
                    onClick = {
                        editMode = !editMode
                        if (!editMode) {
                            showAddBar = false
                            draggedSlot = -1
                            resizingSlot = -1
                            resizePreview = null
                            dropTarget = null
                            onInteractionLockChange(false)
                        }
                    },
                    shape = RoundedCornerShape(50),
                    color = if (editMode) colors.accent else colors.surface,
                    border = BorderStroke(1.dp, if (editMode) colors.accent else colors.panelBorder)
                ) {
                    Row(
                        Modifier.padding(horizontal = 10.dp, vertical = 5.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        Icon(
                            imageVector = if (editMode) Icons.Default.Check else Icons.Default.GridView,
                            contentDescription = null,
                            modifier = Modifier.size(13.dp),
                            tint = if (editMode) onAccent else colors.textSecondary
                        )
                        Text(
                            text = if (editMode) t("Готово", "Done") else t("Настроить", "Edit"),
                            style = MaterialTheme.typography.labelSmall,
                            fontWeight = FontWeight.SemiBold,
                            color = if (editMode) onAccent else colors.textSecondary
                        )
                    }
                }
            }
        }

        // Inline quick-add widget drawer right on Home
        AnimatedVisibility(visible = editMode && showAddBar && hiddenSpecs.isNotEmpty()) {
            Surface(
                shape = RoundedCornerShape(14.dp),
                color = colors.surface,
                border = BorderStroke(1.dp, colors.accent.copy(alpha = 0.40f)),
                modifier = Modifier.fillMaxWidth()
            ) {
                FlowRow(
                    modifier = Modifier.padding(10.dp),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    hiddenSpecs.forEach { spec ->
                        Surface(
                            onClick = {
                                val updated = slots.toMutableList().apply { add(listOf(spec.id)) }
                                preferencesManager.nimboHomeWidgets = encodeHomeWidgetSlots(updated)
                            },
                            shape = RoundedCornerShape(10.dp),
                            color = colors.controlFill,
                            border = BorderStroke(1.dp, colors.panelBorder)
                        ) {
                            Row(
                                Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(5.dp)
                            ) {
                                Icon(spec.icon, null, Modifier.size(13.dp), tint = colors.accent)
                                Text(
                                    "+ " + t(spec.titleRu, spec.titleEn),
                                    style = MaterialTheme.typography.labelSmall,
                                    color = colors.textPrimary
                                )
                            }
                        }
                    }
                }
            }
        }

        // 4-column bin-packed interactive grid
        BoxWithConstraints(
            modifier = Modifier
                .fillMaxWidth()
                .onGloballyPositioned { coords ->
                    boardOriginInParent = coords.positionInParent()
                }
        ) {
            val totalWidthPx = with(density) { maxWidth.toPx() }
            val cellWidthPx = ((totalWidthPx - gapPx * 3f) / 4f).coerceAtLeast(48f)

            // Pack slots into 4-column rows
            data class RowSlot(val slotIdx: Int, val cols: Int, val rows: Int)
            val packedRows = remember(slots, widgetSizes, resizingSlot, resizePreview) {
                val out = mutableListOf<List<RowSlot>>()
                var cur = mutableListOf<RowSlot>()
                var usedCols = 0
                slots.forEachIndexed { idx, stack ->
                    val lead = stack.first()
                    val (c, r) = if (resizingSlot == idx && resizePreview != null) {
                        resizePreview!!
                    } else {
                        parseWidgetCells(widgetSizes, lead)
                    }
                    val cols = c.coerceIn(1, 4)
                    val rows = r.coerceIn(1, 2)
                    if (usedCols > 0 && usedCols + cols > 4) {
                        out.add(cur)
                        cur = mutableListOf()
                        usedCols = 0
                    }
                    cur.add(RowSlot(idx, cols, rows))
                    usedCols += cols
                }
                if (cur.isNotEmpty()) out.add(cur)
                out
            }

            Column(
                modifier = Modifier.fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(gapDp)
            ) {
                packedRows.forEach { rowItems ->
                    val rowMaxRows = rowItems.maxOf { it.rows }
                    val filledCols = rowItems.sumOf { it.cols }
                    val rowHeightDp = if (rowMaxRows >= 2) {
                        rowUnitDp * 2 + gapDp
                    } else {
                        // Single-row items keep crisp natural height unless explicitly in a multi-widget row
                        rowUnitDp
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(gapDp),
                        verticalAlignment = Alignment.Top
                    ) {
                        rowItems.forEach { item ->
                            val slotIdx = item.slotIdx
                            val stack = slots[slotIdx]
                            val leadId = stack.first()
                            val activeIndex = (stackIndices[leadId] ?: 0).coerceIn(0, stack.lastIndex)
                            val isDragged = draggedSlot == slotIdx
                            val isStackTarget = dropTarget?.slotIndex == slotIdx && dropTarget?.kind == BoardDropKind.STACK
                            val isBeforeTarget = dropTarget?.slotIndex == slotIdx && dropTarget?.kind == BoardDropKind.BEFORE
                            val isAfterTarget = dropTarget?.slotIndex == slotIdx && dropTarget?.kind == BoardDropKind.AFTER

                            val cardScale by animateFloatAsState(
                                targetValue = when {
                                    isDragged -> 1.03f
                                    isStackTarget -> 1.02f
                                    else -> 1f
                                },
                                animationSpec = spring(stiffness = Spring.StiffnessMediumLow),
                                label = "slot_scale_$leadId"
                            )

                            // Fixed row height when paired or stacked/resized; natural wrap for full-width single cards
                            val useConstrainedHeight = stack.size > 1 || rowItems.size > 1 || editMode || item.rows >= 2
                            val slotBoxModifier = Modifier
                                .weight(item.cols.toFloat())
                                .then(if (useConstrainedHeight) Modifier.height(rowHeightDp) else Modifier)
                                .zIndex(if (isDragged) 20f else if (isStackTarget) 10f else 0f)
                                .graphicsLayer {
                                    scaleX = cardScale
                                    scaleY = cardScale
                                    if (isDragged) {
                                        translationX = dragDeltaAccum.x
                                        translationY = dragDeltaAccum.y
                                        alpha = 0.90f
                                    }
                                }
                                .onGloballyPositioned { coords ->
                                    val pos = coords.positionInParent()
                                    // Record bounds relative to the board container
                                    val sz = coords.size
                                    slotBounds[slotIdx] = Rect(
                                        left = pos.x,
                                        top = pos.y,
                                        right = pos.x + sz.width,
                                        bottom = pos.y + sz.height
                                    )
                                }
                                .then(
                                    if (!editMode) {
                                        Modifier.pointerInput(slotIdx) {
                                            detectTapGestures(
                                                onLongPress = {
                                                    haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                                    editMode = true
                                                }
                                            )
                                        }
                                    } else {
                                        Modifier
                                    }
                                )

                            Box(modifier = slotBoxModifier) {
                                // Main widget or HyperOS 4 animated stack
                                NimboWidgetStackCard(
                                    stack = stack,
                                    activeIndex = activeIndex,
                                    onActiveIndexChange = { next ->
                                        stackIndices[leadId] = next
                                    },
                                    editMode = editMode,
                                    onSwipeLock = onInteractionLockChange,
                                    modifier = Modifier.fillMaxWidth()
                                ) { activeWidgetId ->
                                    renderWidget(
                                        activeWidgetId,
                                        item.cols,
                                        item.rows,
                                        if (useConstrainedHeight) Modifier.fillMaxSize() else Modifier.fillMaxWidth()
                                    )
                                }

                                // Edit-mode interactive overlay: drag body, top pill, pop/delete, corner resize handle
                                if (editMode) {
                                    val borderCol = when {
                                        isStackTarget -> colors.accent
                                        isDragged -> colors.accent
                                        else -> colors.accent.copy(alpha = 0.45f)
                                    }
                                    Box(
                                        modifier = Modifier
                                            .matchParentSize()
                                            .clip(RoundedCornerShape(18.dp))
                                            .border(
                                                width = if (isStackTarget || isDragged) 2.dp else 1.2.dp,
                                                color = borderCol,
                                                shape = RoundedCornerShape(18.dp)
                                            )
                                            .pointerInput(slotIdx, slots.size) {
                                                detectDragGestures(
                                                    onDragStart = { startOffset ->
                                                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                                        draggedSlot = slotIdx
                                                        dragDeltaAccum = Offset.Zero
                                                        val myRect = slotBounds[slotIdx] ?: Rect.Zero
                                                        dragPointerInBoard = Offset(
                                                            myRect.left + startOffset.x,
                                                            myRect.top + startOffset.y
                                                        )
                                                        dropTarget = null
                                                        onInteractionLockChange(true)
                                                    },
                                                    onDrag = { change, dragAmount ->
                                                        change.consume()
                                                        dragDeltaAccum += dragAmount
                                                        dragPointerInBoard += dragAmount
                                                        var hit: BoardDropTarget? = null
                                                        for ((otherIdx, rect) in slotBounds) {
                                                            if (otherIdx == slotIdx) continue
                                                            if (rect.inflate(10f).contains(dragPointerInBoard)) {
                                                                val relX = ((dragPointerInBoard.x - rect.left) / rect.width.coerceAtLeast(1f)).coerceIn(0f, 1f)
                                                                val kind = when {
                                                                    relX < 0.22f -> BoardDropKind.BEFORE
                                                                    relX > 0.78f -> BoardDropKind.AFTER
                                                                    else -> BoardDropKind.STACK
                                                                }
                                                                hit = BoardDropTarget(otherIdx, kind)
                                                                break
                                                            }
                                                        }
                                                        if (hit != dropTarget && hit != null) {
                                                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                                        }
                                                        dropTarget = hit
                                                    },
                                                    onDragEnd = {
                                                        val curList = latestSlots.value.toMutableList()
                                                        val target = dropTarget
                                                        if (target != null && slotIdx in curList.indices && target.slotIndex in curList.indices && target.slotIndex != slotIdx) {
                                                            val moved = curList.removeAt(slotIdx)
                                                            val adj = if (slotIdx < target.slotIndex) target.slotIndex - 1 else target.slotIndex
                                                            when (target.kind) {
                                                                BoardDropKind.STACK -> {
                                                                    val combined = curList[adj] + moved
                                                                    curList[adj] = combined
                                                                    stackIndices[combined.first()] = combined.lastIndex
                                                                }
                                                                BoardDropKind.BEFORE -> {
                                                                    curList.add(adj.coerceIn(0, curList.size), moved)
                                                                }
                                                                BoardDropKind.AFTER -> {
                                                                    curList.add((adj + 1).coerceIn(0, curList.size), moved)
                                                                }
                                                            }
                                                            preferencesManager.nimboHomeWidgets = encodeHomeWidgetSlots(curList)
                                                        }
                                                        draggedSlot = -1
                                                        dragDeltaAccum = Offset.Zero
                                                        dropTarget = null
                                                        onInteractionLockChange(false)
                                                    },
                                                    onDragCancel = {
                                                        draggedSlot = -1
                                                        dragDeltaAccum = Offset.Zero
                                                        dropTarget = null
                                                        onInteractionLockChange(false)
                                                    }
                                                )
                                            }
                                    )

                                    // Top edit bar: cell badge ("2×1") left, Pop/Delete right
                                    Row(
                                        modifier = Modifier
                                            .align(Alignment.TopStart)
                                            .fillMaxWidth()
                                            .padding(6.dp),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                        verticalAlignment = Alignment.CenterVertically
                                    ) {
                                        Surface(
                                            shape = RoundedCornerShape(50),
                                            color = colors.background.copy(alpha = 0.88f),
                                            border = BorderStroke(1.dp, colors.panelBorder)
                                        ) {
                                            Row(
                                                Modifier.padding(horizontal = 7.dp, vertical = 3.dp),
                                                verticalAlignment = Alignment.CenterVertically,
                                                horizontalArrangement = Arrangement.spacedBy(4.dp)
                                            ) {
                                                if (stack.size > 1) {
                                                    Icon(Icons.Default.Layers, null, Modifier.size(11.dp), tint = colors.accent)
                                                }
                                                Text(
                                                    text = if (stack.size > 1) "${item.cols}×${item.rows} · ${activeIndex + 1}/${stack.size}" else "${item.cols}×${item.rows}",
                                                    style = MaterialTheme.typography.labelSmall,
                                                    fontSize = 10.sp,
                                                    fontWeight = FontWeight.Bold,
                                                    color = colors.textPrimary
                                                )
                                            }
                                        }

                                        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                            if (stack.size > 1) {
                                                Surface(
                                                    onClick = {
                                                        val curList = slots.toMutableList()
                                                        val curStack = curList[slotIdx].toMutableList()
                                                        if (curStack.size > 1 && activeIndex in curStack.indices) {
                                                            val popped = curStack.removeAt(activeIndex)
                                                            curList[slotIdx] = curStack
                                                            curList.add((slotIdx + 1).coerceAtMost(curList.size), listOf(popped))
                                                            stackIndices[curStack.first()] = 0
                                                            preferencesManager.nimboHomeWidgets = encodeHomeWidgetSlots(curList)
                                                        }
                                                    },
                                                    shape = RoundedCornerShape(50),
                                                    color = colors.background.copy(alpha = 0.90f),
                                                    border = BorderStroke(1.dp, colors.panelBorder)
                                                ) {
                                                    Text(
                                                        t("Вынести", "Pop"),
                                                        style = MaterialTheme.typography.labelSmall,
                                                        fontSize = 10.sp,
                                                        color = colors.textPrimary,
                                                        modifier = Modifier.padding(horizontal = 7.dp, vertical = 3.dp)
                                                    )
                                                }
                                            }
                                            if (allActiveIds.size > 1) {
                                                Surface(
                                                    onClick = {
                                                        val curList = slots.toMutableList()
                                                        val curStack = curList[slotIdx].toMutableList()
                                                        if (activeIndex in curStack.indices) {
                                                            curStack.removeAt(activeIndex)
                                                            if (curStack.isEmpty()) {
                                                                curList.removeAt(slotIdx)
                                                            } else {
                                                                curList[slotIdx] = curStack
                                                                stackIndices[curStack.first()] = 0
                                                            }
                                                            preferencesManager.nimboHomeWidgets = encodeHomeWidgetSlots(curList)
                                                        }
                                                    },
                                                    shape = CircleShape,
                                                    color = colors.background.copy(alpha = 0.90f),
                                                    border = BorderStroke(1.dp, colors.panelBorder),
                                                    modifier = Modifier.size(22.dp)
                                                ) {
                                                    Box(contentAlignment = Alignment.Center) {
                                                        Icon(Icons.Default.Close, null, Modifier.size(12.dp), tint = colors.textSecondary)
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    // Bottom-right tactile L-arc resize handle (1..4 cols × 1..2 rows)
                                    Box(
                                        modifier = Modifier
                                            .align(Alignment.BottomEnd)
                                            .size(38.dp)
                                            .pointerInput(slotIdx, leadId, cellWidthPx) {
                                                detectDragGestures(
                                                    onDragStart = {
                                                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                                        resizingSlot = slotIdx
                                                        resizeDragAccum = Offset.Zero
                                                        resizePreview = parseWidgetCells(latestSizes.value, leadId)
                                                        onInteractionLockChange(true)
                                                    },
                                                    onDrag = { change, amount ->
                                                        change.consume()
                                                        resizeDragAccum += amount
                                                        val base = parseWidgetCells(latestSizes.value, leadId)
                                                        val startW = base.first * cellWidthPx + (base.first - 1) * gapPx
                                                        val startH = base.second * rowUnitPx + (base.second - 1) * gapPx
                                                        val newCols = ((startW + resizeDragAccum.x + cellWidthPx * 0.35f) / (cellWidthPx + gapPx))
                                                            .roundToInt()
                                                            .coerceIn(1, 4)
                                                        val newRows = ((startH + resizeDragAccum.y + rowUnitPx * 0.35f) / (rowUnitPx + gapPx))
                                                            .roundToInt()
                                                            .coerceIn(1, 2)
                                                        val nextPair = newCols to newRows
                                                        if (nextPair != resizePreview) {
                                                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                                            resizePreview = nextPair
                                                        }
                                                    },
                                                    onDragEnd = {
                                                        resizePreview?.let { (c, r) ->
                                                            preferencesManager.setHomeWidgetSize(
                                                                leadId,
                                                                formatWidgetCells(c, r)
                                                            )
                                                        }
                                                        resizingSlot = -1
                                                        resizePreview = null
                                                        resizeDragAccum = Offset.Zero
                                                        onInteractionLockChange(false)
                                                    },
                                                    onDragCancel = {
                                                        resizingSlot = -1
                                                        resizePreview = null
                                                        resizeDragAccum = Offset.Zero
                                                        onInteractionLockChange(false)
                                                    }
                                                )
                                            },
                                        contentAlignment = Alignment.BottomEnd
                                    ) {
                                        val handleColor = if (resizingSlot == slotIdx) colors.accent else colors.textSecondary
                                        Canvas(Modifier.size(22.dp).padding(end = 5.dp, bottom = 5.dp)) {
                                            drawArc(
                                                color = handleColor,
                                                startAngle = 0f,
                                                sweepAngle = 90f,
                                                useCenter = false,
                                                style = Stroke(width = 3.dp.toPx(), cap = StrokeCap.Round)
                                            )
                                        }
                                    }

                                    // Drop target overlays ("+ В стопку" or edge insertion line)
                                    if (isStackTarget) {
                                        Box(
                                            modifier = Modifier
                                                .matchParentSize()
                                                .clip(RoundedCornerShape(18.dp))
                                                .background(colors.accent.copy(alpha = 0.16f)),
                                            contentAlignment = Alignment.Center
                                        ) {
                                            Surface(
                                                shape = RoundedCornerShape(50),
                                                color = colors.accent
                                            ) {
                                                Row(
                                                    Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
                                                    verticalAlignment = Alignment.CenterVertically,
                                                    horizontalArrangement = Arrangement.spacedBy(5.dp)
                                                ) {
                                                    Icon(Icons.Default.Layers, null, Modifier.size(14.dp), tint = onAccent)
                                                    Text(
                                                        t("+ В стопку", "+ Stack"),
                                                        style = MaterialTheme.typography.labelMedium,
                                                        fontWeight = FontWeight.Bold,
                                                        color = onAccent
                                                    )
                                                }
                                            }
                                        }
                                    } else if (isBeforeTarget) {
                                        Box(
                                            modifier = Modifier
                                                .align(Alignment.CenterStart)
                                                .padding(vertical = 8.dp)
                                                .width(3.5.dp)
                                                .height(rowHeightDp * 0.72f)
                                                .background(colors.accent, RoundedCornerShape(2.dp))
                                        )
                                    } else if (isAfterTarget) {
                                        Box(
                                            modifier = Modifier
                                                .align(Alignment.CenterEnd)
                                                .padding(vertical = 8.dp)
                                                .width(3.5.dp)
                                                .height(rowHeightDp * 0.72f)
                                                .background(colors.accent, RoundedCornerShape(2.dp))
                                        )
                                    }
                                }
                            }
                        }
                        // Fill remaining empty columns in edit mode with subtle dashed 4-cell guides
                        if (filledCols < 4) {
                            val remaining = 4 - filledCols
                            if (editMode) {
                                repeat(remaining) {
                                    Box(
                                        modifier = Modifier
                                            .weight(1f)
                                            .height(rowHeightDp)
                                    ) {
                                        Canvas(Modifier.fillMaxSize()) {
                                            drawRoundRect(
                                                color = colors.panelBorder.copy(alpha = 0.65f),
                                                cornerRadius = androidx.compose.ui.geometry.CornerRadius(16.dp.toPx()),
                                                style = Stroke(
                                                    width = 1.dp.toPx(),
                                                    pathEffect = PathEffect.dashPathEffect(floatArrayOf(10f, 8f))
                                                )
                                            )
                                        }
                                    }
                                }
                            } else {
                                Spacer(Modifier.weight(remaining.toFloat()))
                            }
                        }
                    }
                }
            }
        }
    }
}

/**
 * HyperOS 4-inspired Smart Stack container in Nimbo style:
 * - Subtle layered card-deck edges peek underneath;
 * - Vertical finger swipe flips cards with 3D spring scale + tilt + fade;
 * - Right-edge minimalist vertical dot pill indicator.
 */
@Composable
private fun NimboWidgetStackCard(
    stack: List<String>,
    activeIndex: Int,
    onActiveIndexChange: (Int) -> Unit,
    editMode: Boolean,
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

    val colors = LocalNebulaColors.current
    val haptic = LocalHapticFeedback.current
    var swipeOffsetY by remember { mutableFloatStateOf(0f) }
    var flipDirection by remember { mutableIntStateOf(1) }
    val safeIndex = activeIndex.coerceIn(0, stack.lastIndex)

    val liveScale by animateFloatAsState(
        targetValue = (1f - (abs(swipeOffsetY) / 260f) * 0.08f).coerceIn(0.90f, 1f),
        animationSpec = spring(stiffness = Spring.StiffnessMediumLow),
        label = "stack_live_scale"
    )
    val liveTilt by animateFloatAsState(
        targetValue = (swipeOffsetY / 18f).coerceIn(-8f, 8f),
        animationSpec = spring(stiffness = Spring.StiffnessMediumLow),
        label = "stack_live_tilt"
    )

    Box(
        modifier = modifier
            .padding(bottom = 8.dp)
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
                                val threshold = 38f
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
        // Layered deck sheets peeking below the active widget
        val layers = (stack.size - 1).coerceAtMost(2)
        for (layer in layers downTo 1) {
            val insetH = (layer * 8).dp
            val shiftY = (layer * 4).dp
            val layerAlpha = if (layer == 1) 0.72f else 0.42f
            Box(
                modifier = Modifier
                    .matchParentSize()
                    .offset(y = shiftY)
                    .padding(horizontal = insetH)
                    .clip(RoundedCornerShape(18.dp))
                    .background(colors.surface.copy(alpha = layerAlpha))
                    .border(1.dp, colors.panelBorder.copy(alpha = layerAlpha), RoundedCornerShape(18.dp))
            )
        }

        // Animated front card with HyperOS 4 spring transition (scale + vertical slide + fade)
        Box(
            modifier = Modifier
                .fillMaxSize()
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
                        animationSpec = spring(
                            dampingRatio = Spring.DampingRatioLowBouncy,
                            stiffness = Spring.StiffnessMediumLow
                        )
                    ) { fullH -> if (dir >= 0) (fullH * 0.45f).roundToInt() else -(fullH * 0.45f).roundToInt() } +
                        scaleIn(
                            initialScale = 0.88f,
                            animationSpec = spring(
                                dampingRatio = Spring.DampingRatioLowBouncy,
                                stiffness = Spring.StiffnessMediumLow
                            )
                        ) + fadeIn(tween(180)))
                        .togetherWith(
                            slideOutVertically(animationSpec = tween(200)) { fullH ->
                                if (dir >= 0) -(fullH * 0.35f).roundToInt() else (fullH * 0.35f).roundToInt()
                            } + scaleOut(targetScale = 0.88f, animationSpec = tween(200)) + fadeOut(tween(160))
                        )
                },
                label = "nimbo_stack_flip"
            ) { idx ->
                val id = stack[idx.coerceIn(0, stack.lastIndex)]
                content(id)
            }
        }

        // Minimalist right-edge vertical Nimbo Stack dot indicator
        Surface(
            onClick = {
                if (!editMode) {
                    flipDirection = 1
                    haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    onActiveIndexChange((safeIndex + 1) % stack.size)
                }
            },
            shape = RoundedCornerShape(50),
            color = colors.background.copy(alpha = 0.72f),
            border = BorderStroke(1.dp, colors.panelBorder.copy(alpha = 0.85f)),
            modifier = Modifier
                .align(Alignment.CenterEnd)
                .padding(end = 6.dp)
        ) {
            Column(
                modifier = Modifier.padding(horizontal = 3.5.dp, vertical = 6.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
                horizontalAlignment = Alignment.CenterHorizontally
            ) {
                repeat(stack.size) { d ->
                    val active = d == safeIndex
                    Box(
                        modifier = Modifier
                            .width(4.dp)
                            .height(if (active) 11.dp else 4.dp)
                            .background(
                                color = if (active) colors.accent else colors.textSecondary.copy(alpha = 0.45f),
                                shape = RoundedCornerShape(2.dp)
                            )
                    )
                }
            }
        }
    }
}
