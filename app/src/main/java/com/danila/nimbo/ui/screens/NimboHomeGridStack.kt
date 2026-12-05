@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)

package com.danila.nimbo.ui.screens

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
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectDragGestures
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
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.DragIndicator
import androidx.compose.material.icons.filled.GridView
import androidx.compose.material.icons.filled.Layers
import androidx.compose.material.icons.filled.OpenInNew
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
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
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.zIndex
import com.danila.nimbo.ui.i18n.t
import com.danila.nimbo.ui.theme.LocalNebulaColors
import com.danila.nimbo.utils.PreferencesManager
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.max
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
    "server" -> 4 to 2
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

private data class PlacedBoardSlot(
    val slotIdx: Int,
    val leadId: String,
    val stack: List<String>,
    val cols: Int,
    val rows: Int,
    val xPx: Float,
    val yPx: Float,
    val widthPx: Float,
    val heightPx: Float
)

/**
 * Interactive 4-cell Home widget board with:
 * - Smooth spring-animated coordinates (x, y, width, height) for every widget — zero snapping jitter;
 * - Direct touch corner resizing (1..4 columns × 1..2 rows) with live elastic drag preview;
 * - Drag-to-stack (drop onto center of another widget) & reorder with crisp visual feedback;
 * - Long-press on any widget stack opens a floating stack popup menu where any widget can be
 *   dragged directly out onto Home (no cluttering "Pop" button or overlapping badges).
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

    // Floating stack popup menu opened on long-press of a stacked widget
    var inspectedStackSlot by remember { mutableIntStateOf(-1) }

    // Drag-and-drop state (reordering + dropping onto another card to stack)
    var draggedLeadId by remember { mutableStateOf<String?>(null) }
    var dragPointerInBoard by remember { mutableStateOf(Offset.Zero) }
    var dragDeltaAccum by remember { mutableStateOf(Offset.Zero) }
    var dropTarget by remember { mutableStateOf<BoardDropTarget?>(null) }

    // Live corner resize state with elastic preview delta
    var resizingLeadId by remember { mutableStateOf<String?>(null) }
    var resizePreview by remember { mutableStateOf<Pair<Int, Int>?>(null) }
    var resizeDragAccum by remember { mutableStateOf(Offset.Zero) }

    val latestSlots = rememberUpdatedState(slots)
    val latestSizes = rememberUpdatedState(widgetSizes)

    val gapDp = if (dense) 8.dp else 10.dp
    val rowUnitDp = if (dense) 112.dp else 124.dp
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
                    t("Тяните уголок · Удержите стопку для списка", "Drag corner · Hold stack for list")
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
                            draggedLeadId = null
                            resizingLeadId = null
                            resizePreview = null
                            resizeDragAccum = Offset.Zero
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

        // 4-column spring-animated absolute grid (smooth move & resize like HyperOS / iOS)
        BoxWithConstraints(modifier = Modifier.fillMaxWidth()) {
            val totalWidthPx = with(density) { maxWidth.toPx() }
            val cellWidthPx = ((totalWidthPx - gapPx * 3f) / 4f).coerceAtLeast(48f)

            val (placed, rowBands, totalBoardHeightPx) = remember(
                slots, widgetSizes, resizingLeadId, resizePreview, totalWidthPx, gapPx, rowUnitPx
            ) {
                data class RawSlot(val idx: Int, val lead: String, val stack: List<String>, val cols: Int, val rows: Int)
                val rowsGrouped = mutableListOf<List<RawSlot>>()
                var curRow = mutableListOf<RawSlot>()
                var usedCols = 0
                slots.forEachIndexed { idx, stack ->
                    val lead = stack.first()
                    val (c, r) = if (resizingLeadId == lead && resizePreview != null) {
                        resizePreview!!
                    } else {
                        parseWidgetCells(widgetSizes, lead)
                    }
                    val cols = c.coerceIn(1, 4)
                    val rows = r.coerceIn(1, 2)
                    if (usedCols > 0 && usedCols + cols > 4) {
                        rowsGrouped.add(curRow)
                        curRow = mutableListOf()
                        usedCols = 0
                    }
                    curRow.add(RawSlot(idx, lead, stack, cols, rows))
                    usedCols += cols
                }
                if (curRow.isNotEmpty()) rowsGrouped.add(curRow)

                val out = ArrayList<PlacedBoardSlot>(slots.size)
                val bands = ArrayList<Pair<Float, Float>>(rowsGrouped.size)
                var yCursor = 0f
                for (group in rowsGrouped) {
                    val maxR = group.maxOf { it.rows }
                    val rowH = maxR * rowUnitPx + (maxR - 1) * gapPx
                    var xCol = 0
                    for (it in group) {
                        val x = xCol * (cellWidthPx + gapPx)
                        val w = it.cols * cellWidthPx + (it.cols - 1) * gapPx
                        out.add(
                            PlacedBoardSlot(
                                slotIdx = it.idx,
                                leadId = it.lead,
                                stack = it.stack,
                                cols = it.cols,
                                rows = it.rows,
                                xPx = x,
                                yPx = yCursor,
                                widthPx = w,
                                heightPx = rowH
                            )
                        )
                        xCol += it.cols
                    }
                    bands.add(yCursor to rowH)
                    yCursor += rowH + gapPx
                }
                Triple(out, bands, (yCursor - gapPx).coerceAtLeast(rowUnitPx))
            }

            val latestPlaced = rememberUpdatedState(placed)
            val animatedBoardHeight by animateDpAsState(
                targetValue = with(density) { (totalBoardHeightPx + if (editMode) 12f else 4f).toDp() },
                animationSpec = spring(dampingRatio = 0.84f, stiffness = 360f),
                label = "board_total_height"
            )

            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(animatedBoardHeight)
            ) {
                // Subtle dashed 4-column guides in edit mode
                if (editMode) {
                    Canvas(Modifier.fillMaxSize()) {
                        val dashEffect = PathEffect.dashPathEffect(floatArrayOf(10f, 8f))
                        val guideColor = colors.panelBorder.copy(alpha = 0.50f)
                        val cr = androidx.compose.ui.geometry.CornerRadius(16.dp.toPx())
                        for ((bandY, bandH) in rowBands) {
                            for (c in 0 until 4) {
                                val cx = c * (cellWidthPx + gapPx)
                                drawRoundRect(
                                    color = guideColor,
                                    topLeft = Offset(cx, bandY),
                                    size = androidx.compose.ui.geometry.Size(cellWidthPx, bandH),
                                    cornerRadius = cr,
                                    style = Stroke(width = 1.dp.toPx(), pathEffect = dashEffect)
                                )
                            }
                        }
                    }
                }

                // Render every slot keyed by leadId so coordinates and dimensions spring smoothly!
                placed.forEach { item ->
                    key(item.leadId) {
                        val slotIdx = item.slotIdx
                        val stack = item.stack
                        val leadId = item.leadId
                        val activeIndex = (stackIndices[leadId] ?: 0).coerceIn(0, stack.lastIndex)
                        val isDragged = draggedLeadId == leadId
                        val isResizing = resizingLeadId == leadId
                        val isStackTarget = dropTarget?.slotIndex == slotIdx && dropTarget?.kind == BoardDropKind.STACK
                        val isBeforeTarget = dropTarget?.slotIndex == slotIdx && dropTarget?.kind == BoardDropKind.BEFORE
                        val isAfterTarget = dropTarget?.slotIndex == slotIdx && dropTarget?.kind == BoardDropKind.AFTER

                        val posSpec = spring<androidx.compose.ui.unit.Dp>(
                            dampingRatio = 0.80f,
                            stiffness = 400f
                        )
                        val animX by animateDpAsState(
                            targetValue = with(density) { item.xPx.toDp() },
                            animationSpec = posSpec,
                            label = "slot_x_$leadId"
                        )
                        val animY by animateDpAsState(
                            targetValue = with(density) { item.yPx.toDp() },
                            animationSpec = posSpec,
                            label = "slot_y_$leadId"
                        )
                        // Elastic resize follow: subtly stretches with finger while resizing, then springs cleanly
                        val targetW = with(density) {
                            val liveW = if (isResizing) {
                                (item.widthPx + (resizeDragAccum.x * 0.14f).coerceIn(-22f, 22f))
                                    .coerceIn(cellWidthPx * 0.85f, totalWidthPx)
                            } else {
                                item.widthPx
                            }
                            liveW.toDp()
                        }
                        val targetH = with(density) {
                            val liveH = if (isResizing) {
                                (item.heightPx + (resizeDragAccum.y * 0.14f).coerceIn(-18f, 18f))
                                    .coerceIn(rowUnitPx * 0.85f, rowUnitPx * 2f + gapPx + 16f)
                            } else {
                                item.heightPx
                            }
                            liveH.toDp()
                        }
                        val animW by animateDpAsState(
                            targetValue = targetW,
                            animationSpec = spring(dampingRatio = 0.78f, stiffness = 420f),
                            label = "slot_w_$leadId"
                        )
                        val animH by animateDpAsState(
                            targetValue = targetH,
                            animationSpec = spring(dampingRatio = 0.78f, stiffness = 420f),
                            label = "slot_h_$leadId"
                        )

                        val cardScale by animateFloatAsState(
                            targetValue = when {
                                isDragged -> 1.035f
                                isResizing -> 1.015f
                                isStackTarget -> 1.025f
                                else -> 1f
                            },
                            animationSpec = spring(dampingRatio = 0.72f, stiffness = 460f),
                            label = "slot_scale_$leadId"
                        )
                        val dragShiftX by animateFloatAsState(
                            targetValue = if (isDragged) dragDeltaAccum.x else 0f,
                            animationSpec = if (isDragged) {
                                spring(stiffness = Spring.StiffnessHigh)
                            } else {
                                spring(dampingRatio = 0.76f, stiffness = 400f)
                            },
                            label = "slot_drag_x_$leadId"
                        )
                        val dragShiftY by animateFloatAsState(
                            targetValue = if (isDragged) dragDeltaAccum.y else 0f,
                            animationSpec = if (isDragged) {
                                spring(stiffness = Spring.StiffnessHigh)
                            } else {
                                spring(dampingRatio = 0.76f, stiffness = 400f)
                            },
                            label = "slot_drag_y_$leadId"
                        )

                        Box(
                            modifier = Modifier
                                .offset(x = animX, y = animY)
                                .size(width = animW, height = animH)
                                .zIndex(
                                    when {
                                        isDragged -> 30f
                                        isResizing -> 25f
                                        isStackTarget -> 12f
                                        else -> 1f
                                    }
                                )
                                .graphicsLayer {
                                    scaleX = cardScale
                                    scaleY = cardScale
                                    translationX = dragShiftX
                                    translationY = dragShiftY
                                    alpha = if (isDragged) 0.92f else 1f
                                }
                                .then(
                                    if (!editMode) {
                                        Modifier.pointerInput(leadId, stack.size) {
                                            detectTapGestures(
                                                onLongPress = {
                                                    haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                                    val curIdx = latestSlots.value.indexOfFirst { it.firstOrNull() == leadId }
                                                    if (stack.size > 1 && curIdx >= 0) {
                                                        // Long-press on a widget stack opens the interactive stack popup menu!
                                                        inspectedStackSlot = curIdx
                                                    } else {
                                                        editMode = true
                                                    }
                                                }
                                            )
                                        }
                                    } else {
                                        Modifier
                                    }
                                )
                        ) {
                            // Main widget or HyperOS 4 animated stack
                            NimboWidgetStackCard(
                                stack = stack,
                                activeIndex = activeIndex,
                                onActiveIndexChange = { next ->
                                    stackIndices[leadId] = next
                                },
                                editMode = editMode,
                                onSwipeLock = onInteractionLockChange,
                                onOpenStackMenu = {
                                    val curIdx = latestSlots.value.indexOfFirst { it.firstOrNull() == leadId }
                                    if (curIdx >= 0) inspectedStackSlot = curIdx
                                },
                                modifier = Modifier.fillMaxSize()
                            ) { activeWidgetId ->
                                renderWidget(
                                    activeWidgetId,
                                    item.cols,
                                    item.rows,
                                    Modifier.fillMaxSize()
                                )
                            }

                            // Clean edit-mode interactive frame (ZERO badges overlapping widget titles!)
                            if (editMode) {
                                val borderCol = when {
                                    isStackTarget || isDragged || isResizing -> colors.accent
                                    else -> colors.accent.copy(alpha = 0.42f)
                                }
                                Box(
                                    modifier = Modifier
                                        .matchParentSize()
                                        .clip(RoundedCornerShape(18.dp))
                                        .border(
                                            width = if (isStackTarget || isDragged || isResizing) 2.dp else 1.2.dp,
                                            color = borderCol,
                                            shape = RoundedCornerShape(18.dp)
                                        )
                                        // Hold in edit mode on a stack opens its popup menu; drag moves/stacks the card.
                                        .pointerInput(leadId, stack.size) {
                                            detectTapGestures(
                                                onLongPress = {
                                                    if (stack.size > 1) {
                                                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                                        val curIdx = latestSlots.value.indexOfFirst { it.firstOrNull() == leadId }
                                                        if (curIdx >= 0) inspectedStackSlot = curIdx
                                                    }
                                                }
                                            )
                                        }
                                        .pointerInput(leadId) {
                                            detectDragGestures(
                                                onDragStart = { startOffset ->
                                                    val curPlaced = latestPlaced.value.firstOrNull { it.leadId == leadId }
                                                        ?: return@detectDragGestures
                                                    haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                                    draggedLeadId = leadId
                                                    dragDeltaAccum = Offset.Zero
                                                    dragPointerInBoard = Offset(
                                                        curPlaced.xPx + startOffset.x,
                                                        curPlaced.yPx + startOffset.y
                                                    )
                                                    dropTarget = null
                                                    onInteractionLockChange(true)
                                                },
                                                onDrag = { change, dragAmount ->
                                                    change.consume()
                                                    dragDeltaAccum += dragAmount
                                                    dragPointerInBoard += dragAmount
                                                    var hit: BoardDropTarget? = null
                                                    for (other in latestPlaced.value) {
                                                        if (other.leadId == leadId) continue
                                                        val rect = Rect(
                                                            left = other.xPx,
                                                            top = other.yPx,
                                                            right = other.xPx + other.widthPx,
                                                            bottom = other.yPx + other.heightPx
                                                        )
                                                        if (rect.inflate(10f).contains(dragPointerInBoard)) {
                                                            val relX = ((dragPointerInBoard.x - rect.left) / rect.width.coerceAtLeast(1f)).coerceIn(0f, 1f)
                                                            val kind = when {
                                                                relX < 0.22f -> BoardDropKind.BEFORE
                                                                relX > 0.78f -> BoardDropKind.AFTER
                                                                else -> BoardDropKind.STACK
                                                            }
                                                            hit = BoardDropTarget(other.slotIdx, kind)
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
                                                    val fromIdx = curList.indexOfFirst { it.firstOrNull() == leadId }
                                                    val target = dropTarget
                                                    if (target != null && fromIdx in curList.indices && target.slotIndex in curList.indices && target.slotIndex != fromIdx) {
                                                        val moved = curList.removeAt(fromIdx)
                                                        val adj = if (fromIdx < target.slotIndex) target.slotIndex - 1 else target.slotIndex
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
                                                    draggedLeadId = null
                                                    dragDeltaAccum = Offset.Zero
                                                    dropTarget = null
                                                    onInteractionLockChange(false)
                                                },
                                                onDragCancel = {
                                                    draggedLeadId = null
                                                    dragDeltaAccum = Offset.Zero
                                                    dropTarget = null
                                                    onInteractionLockChange(false)
                                                }
                                            )
                                        }
                                )

                                // Floating size indicator ONLY while actively resizing — never covers titles at rest
                                androidx.compose.animation.AnimatedVisibility(
                                    visible = isResizing,
                                    enter = fadeIn(tween(110)) + scaleIn(initialScale = 0.85f),
                                    exit = fadeOut(tween(120)) + scaleOut(targetScale = 0.85f),
                                    modifier = Modifier
                                        .align(Alignment.BottomEnd)
                                        .padding(end = 34.dp, bottom = 8.dp)
                                ) {
                                    Surface(
                                        shape = RoundedCornerShape(50),
                                        color = colors.accent
                                    ) {
                                        Text(
                                            text = "${item.cols}×${item.rows}",
                                            style = MaterialTheme.typography.labelSmall,
                                            fontSize = 10.sp,
                                            fontWeight = FontWeight.Bold,
                                            color = onAccent,
                                            modifier = Modifier.padding(horizontal = 8.dp, vertical = 3.dp)
                                        )
                                    }
                                }

                                // Outer corner delete button (sits cleanly on the top-right corner edge, never on title text)
                                if (allActiveIds.size > 1) {
                                    Surface(
                                        onClick = {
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
                                                }
                                                preferencesManager.nimboHomeWidgets = encodeHomeWidgetSlots(curList)
                                            }
                                        },
                                        shape = CircleShape,
                                        color = colors.surface,
                                        border = BorderStroke(1.dp, colors.panelBorder),
                                        modifier = Modifier
                                            .align(Alignment.TopEnd)
                                            .offset(x = 6.dp, y = (-6).dp)
                                            .size(22.dp)
                                    ) {
                                        Box(contentAlignment = Alignment.Center) {
                                            Icon(Icons.Default.Close, null, Modifier.size(12.dp), tint = colors.textSecondary)
                                        }
                                    }
                                }

                                // Bottom-right tactile L-arc resize handle (1..4 cols × 1..2 rows)
                                Box(
                                    modifier = Modifier
                                        .align(Alignment.BottomEnd)
                                        .size(38.dp)
                                        .pointerInput(leadId, cellWidthPx) {
                                            detectDragGestures(
                                                onDragStart = {
                                                    haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                                    resizingLeadId = leadId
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
                                                    resizingLeadId = null
                                                    resizePreview = null
                                                    resizeDragAccum = Offset.Zero
                                                    onInteractionLockChange(false)
                                                },
                                                onDragCancel = {
                                                    resizingLeadId = null
                                                    resizePreview = null
                                                    resizeDragAccum = Offset.Zero
                                                    onInteractionLockChange(false)
                                                }
                                            )
                                        },
                                    contentAlignment = Alignment.BottomEnd
                                ) {
                                    val handleColor = if (isResizing) colors.accent else colors.textSecondary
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
                                            .offset(x = (-4).dp)
                                            .padding(vertical = 10.dp)
                                            .width(3.5.dp)
                                            .height(animH * 0.72f)
                                            .background(colors.accent, RoundedCornerShape(2.dp))
                                    )
                                } else if (isAfterTarget) {
                                    Box(
                                        modifier = Modifier
                                            .align(Alignment.CenterEnd)
                                            .offset(x = 4.dp)
                                            .padding(vertical = 10.dp)
                                            .width(3.5.dp)
                                            .height(animH * 0.72f)
                                            .background(colors.accent, RoundedCornerShape(2.dp))
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Floating Stack Popup Menu opened on long-press of a stack — drag any widget out to Home!
    val openStack = slots.getOrNull(inspectedStackSlot)
    if (openStack != null && openStack.size > 1) {
        val leadId = openStack.first()
        val curActive = (stackIndices[leadId] ?: 0).coerceIn(0, openStack.lastIndex)
        NimboStackPopupMenu(
            stack = openStack,
            activeIndex = curActive,
            onSelectActive = { idx ->
                stackIndices[leadId] = idx
                inspectedStackSlot = -1
            },
            onDragOutToHome = { widgetId ->
                val curList = slots.toMutableList()
                if (inspectedStackSlot in curList.indices) {
                    val curStack = curList[inspectedStackSlot].toMutableList()
                    if (curStack.remove(widgetId)) {
                        if (curStack.isEmpty()) {
                            curList.removeAt(inspectedStackSlot)
                        } else {
                            curList[inspectedStackSlot] = curStack
                            stackIndices[curStack.first()] = 0
                        }
                        curList.add((inspectedStackSlot + 1).coerceAtMost(curList.size), listOf(widgetId))
                        preferencesManager.nimboHomeWidgets = encodeHomeWidgetSlots(curList)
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
                        preferencesManager.nimboHomeWidgets = encodeHomeWidgetSlots(curList)
                    }
                }
            },
            onDismiss = { inspectedStackSlot = -1 }
        )
    } else if (inspectedStackSlot >= 0) {
        inspectedStackSlot = -1
    }
}

/**
 * Floating Stack Popup Menu shown when holding a widget stack.
 * Users can tap any item to bring it to front, reorder within the stack, or drag any widget
 * outside the popup card to pull it back out onto the Home screen.
 */
@Composable
private fun NimboStackPopupMenu(
    stack: List<String>,
    activeIndex: Int,
    onSelectActive: (Int) -> Unit,
    onDragOutToHome: (String) -> Unit,
    onReorderInside: (Int, Int) -> Unit,
    onDismiss: () -> Unit
) {
    val colors = LocalNebulaColors.current
    val onAccent = if (colors.accent.luminance() > 0.45f) Color(0xFF0E1117) else Color.White
    val haptic = LocalHapticFeedback.current
    val density = LocalDensity.current

    var draggedId by remember { mutableStateOf<String?>(null) }
    var dragOffset by remember { mutableStateOf(Offset.Zero) }
    var isOutsideCard by remember { mutableStateOf(false) }
    var menuBounds by remember { mutableStateOf<Rect?>(null) }
    val rowHeightPx = with(density) { 64.dp.toPx() }
    val pullOutThresholdPx = with(density) { 62.dp.toPx() }

    val cardDimAlpha by animateFloatAsState(
        targetValue = if (isOutsideCard) 0.52f else 1f,
        animationSpec = tween(160),
        label = "stack_menu_dim"
    )

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false)
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Color.Black.copy(alpha = 0.50f))
                .pointerInput(Unit) {
                    detectTapGestures(onTap = { if (draggedId == null) onDismiss() })
                },
            contentAlignment = Alignment.Center
        ) {
            Surface(
                shape = RoundedCornerShape(22.dp),
                color = colors.surface,
                border = BorderStroke(
                    width = 1.dp,
                    color = if (isOutsideCard) colors.accent.copy(alpha = 0.65f) else colors.panelBorder
                ),
                shadowElevation = 14.dp,
                modifier = Modifier
                    .padding(horizontal = 24.dp)
                    .widthIn(max = 360.dp)
                    .fillMaxWidth()
                    .graphicsLayer { alpha = cardDimAlpha }
                    .onGloballyPositioned { coords ->
                        menuBounds = coords.boundsInWindow()
                    }
                    .pointerInput(Unit) { detectTapGestures { /* absorb taps inside popup */ } }
            ) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp)
                ) {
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
                                    .background(colors.accent.copy(alpha = 0.16f), RoundedCornerShape(9.dp)),
                                contentAlignment = Alignment.Center
                            ) {
                                Icon(Icons.Default.Layers, null, Modifier.size(16.dp), tint = colors.accent)
                            }
                            Column {
                                Text(
                                    text = t("Виджеты в стопке (${stack.size})", "Stack widgets (${stack.size})"),
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.Bold,
                                    color = colors.textPrimary
                                )
                                Text(
                                    text = t("Потяните за карточку, чтобы вынести на Главную", "Drag any widget out onto Home"),
                                    style = MaterialTheme.typography.labelSmall,
                                    color = colors.textSecondary
                                )
                            }
                        }
                        Surface(
                            onClick = onDismiss,
                            shape = CircleShape,
                            color = colors.controlFill,
                            modifier = Modifier.size(28.dp)
                        ) {
                            Box(contentAlignment = Alignment.Center) {
                                Icon(Icons.Default.Close, null, Modifier.size(15.dp), tint = colors.textSecondary)
                            }
                        }
                    }

                    // Each stacked widget item — tap to select, drag out to pop onto Home!
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        stack.forEachIndexed { idx, widgetId ->
                            val spec = HOME_WIDGET_CATALOG.firstOrNull { it.id == widgetId }
                            val isActive = idx == activeIndex
                            val isThisDragged = draggedId == widgetId
                            val itemScale by animateFloatAsState(
                                targetValue = if (isThisDragged) 1.04f else 1f,
                                animationSpec = spring(dampingRatio = 0.72f, stiffness = 460f),
                                label = "stack_item_scale_$widgetId"
                            )
                            var itemOriginInWindow by remember { mutableStateOf(Offset.Zero) }

                            Surface(
                                shape = RoundedCornerShape(14.dp),
                                color = when {
                                    isThisDragged -> colors.surface
                                    isActive -> colors.accent.copy(alpha = 0.12f)
                                    else -> colors.controlFill
                                },
                                border = BorderStroke(
                                    width = if (isThisDragged || isActive) 1.5.dp else 1.dp,
                                    color = if (isThisDragged || isActive) colors.accent else colors.panelBorder
                                ),
                                shadowElevation = if (isThisDragged) 10.dp else 0.dp,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .zIndex(if (isThisDragged) 40f else 1f)
                                    .onGloballyPositioned { coords ->
                                        itemOriginInWindow = coords.boundsInWindow().center
                                    }
                                    .graphicsLayer {
                                        scaleX = itemScale
                                        scaleY = itemScale
                                        if (isThisDragged) {
                                            translationX = dragOffset.x
                                            translationY = dragOffset.y
                                        }
                                    }
                                    .clickable {
                                        if (draggedId == null) onSelectActive(idx)
                                    }
                                    .pointerInput(widgetId, idx, stack.size) {
                                        awaitEachGesture {
                                            val down = awaitFirstDown(requireUnconsumed = false)
                                            var started = false
                                            var total = Offset.Zero
                                            drag(down.id) { change ->
                                                val delta = change.positionChange()
                                                total += delta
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
                                                    val curPos = itemOriginInWindow + dragOffset
                                                    val bounds = menuBounds
                                                    val outByBounds = bounds != null && !bounds.inflate(16f).contains(curPos)
                                                    val outByDistance = abs(dragOffset.x) > pullOutThresholdPx ||
                                                        abs(dragOffset.y) > max(pullOutThresholdPx, rowHeightPx * (stack.size * 0.6f))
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
                                                    val stepShift = (dragOffset.y / rowHeightPx).roundToInt()
                                                    if (stepShift != 0) {
                                                        val targetIdx = (idx + stepShift).coerceIn(0, stack.lastIndex)
                                                        onReorderInside(idx, targetIdx)
                                                    }
                                                }
                                                draggedId = null
                                                dragOffset = Offset.Zero
                                                isOutsideCard = false
                                            }
                                        }
                                    }
                            ) {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 12.dp, vertical = 11.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                                ) {
                                    Icon(
                                        Icons.Default.DragIndicator,
                                        contentDescription = null,
                                        modifier = Modifier.size(16.dp),
                                        tint = if (isThisDragged) colors.accent else colors.textSecondary
                                    )
                                    Box(
                                        modifier = Modifier
                                            .size(32.dp)
                                            .background(
                                                if (isActive) colors.accent.copy(alpha = 0.18f) else colors.surface,
                                                RoundedCornerShape(9.dp)
                                            ),
                                        contentAlignment = Alignment.Center
                                    ) {
                                        Icon(
                                            imageVector = spec?.icon ?: Icons.Default.Layers,
                                            contentDescription = null,
                                            modifier = Modifier.size(16.dp),
                                            tint = if (isActive || isThisDragged) colors.accent else colors.textPrimary
                                        )
                                    }
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            text = if (spec != null) t(spec.titleRu, spec.titleEn) else widgetId,
                                            style = MaterialTheme.typography.bodyMedium,
                                            fontWeight = FontWeight.SemiBold,
                                            color = colors.textPrimary,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis
                                        )
                                        Text(
                                            text = if (isThisDragged && isOutsideCard) {
                                                t("Отпустите — вынесется на Главную", "Release to place on Home")
                                            } else if (spec != null) {
                                                t(spec.descRu, spec.descEn)
                                            } else {
                                                ""
                                            },
                                            style = MaterialTheme.typography.labelSmall,
                                            color = if (isThisDragged && isOutsideCard) colors.accent else colors.textSecondary,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis
                                        )
                                    }
                                    if (isThisDragged && isOutsideCard) {
                                        Surface(
                                            shape = RoundedCornerShape(50),
                                            color = colors.accent
                                        ) {
                                            Row(
                                                Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
                                                verticalAlignment = Alignment.CenterVertically,
                                                horizontalArrangement = Arrangement.spacedBy(3.dp)
                                            ) {
                                                Icon(Icons.Default.OpenInNew, null, Modifier.size(12.dp), tint = onAccent)
                                                Text(
                                                    t("На Главную", "To Home"),
                                                    style = MaterialTheme.typography.labelSmall,
                                                    fontSize = 10.sp,
                                                    fontWeight = FontWeight.Bold,
                                                    color = onAccent
                                                )
                                            }
                                        }
                                    } else if (isActive) {
                                        Box(
                                            modifier = Modifier
                                                .size(7.dp)
                                                .background(colors.accent, CircleShape)
                                        )
                                    }
                                }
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
    onOpenStackMenu: () -> Unit,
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
        // Normal mode: tap cycles cards; Edit mode: tap opens the floating stack popup menu
        Surface(
            onClick = {
                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                if (editMode) {
                    onOpenStackMenu()
                } else {
                    flipDirection = 1
                    onActiveIndexChange((safeIndex + 1) % stack.size)
                }
            },
            shape = RoundedCornerShape(50),
            color = colors.background.copy(alpha = 0.78f),
            border = BorderStroke(1.dp, if (editMode) colors.accent.copy(alpha = 0.70f) else colors.panelBorder.copy(alpha = 0.85f)),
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
