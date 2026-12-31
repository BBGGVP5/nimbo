package com.danila.nimbo.shared.ui

import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.Icon
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.*
import androidx.compose.ui.geometry.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.layer.GraphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.input.key.*
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.*
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.*
import kotlin.math.*

@Immutable
data class FlowColors(val surface: Color, val ink: Color, val accent: Color, val stroke: Color)

data class FlowServer(val title: String, val detail: String, val ping: String, val selected: Boolean, val countryName: String = title)

data class FlowItem(val title: String, val icon: ImageVector, val danger: Boolean = false, val onClick: () -> Unit)

internal class FlowPicker(
    val rows: List<FlowServer>, val choose: (Int) -> Unit, val all: () -> Unit
)

@Stable
class NimboFlowState {
    internal var picker by mutableStateOf<FlowPicker?>(null)
    internal var anchor by mutableStateOf<Rect?>(null)
    internal var actions: List<FlowItem> = emptyList()
    internal var hot by mutableIntStateOf(-1)
    internal var closing by mutableStateOf(false)
    internal var origin = Offset.Zero
    internal var rowAt: (Offset) -> Int = { -1 }
    val visible get() = anchor != null || picker != null
    val sheetVisible get() = picker != null
    fun dismiss() { if (visible) closing = true }
    internal fun finish() {
        anchor = null
        actions = emptyList()
        picker = null
        hot = -1
        closing = false
        rowAt = { -1 }
    }
    fun showServers(rows: List<FlowServer>, all: () -> Unit, choose: (Int) -> Unit) {
        if (rows.isEmpty()) return all()
        if (!visible) picker = FlowPicker(rows, choose, all)
    }
}

internal data class FlowConfig(
    val state: NimboFlowState, val colors: FlowColors, val glass: Boolean, val motion: String,
    val backdrop: GraphicsLayer?, val english: Boolean, val onImport: (Int) -> Unit,
    val onCreateWarp: (() -> Unit)? = null
) {
    fun tr(ru: String, en: String) = if (english) en else ru
    fun select(index: Int) {
        if (!state.closing && index in state.actions.indices) {
            state.dismiss()
            state.actions[index].onClick()
        }
    }
    fun springSpec(): AnimationSpec<Float> = when (motion) {
        "off" -> snap()
        "bounce" -> spring(.56f, 430f)
        else -> spring(.82f, 480f)
    }
}

private val LocalFlow = staticCompositionLocalOf<FlowConfig?> { null }
val LocalNimboFlowState: NimboFlowState?
    @Composable get() = LocalFlow.current?.state

@Composable
fun NimboFlowHost(
    state: NimboFlowState, colors: FlowColors, style: String, motion: String,
    animate: Boolean, english: Boolean = false, reduceTransparency: Boolean = false, blurSupported: Boolean = true,
    onCreateWarp: (() -> Unit)? = null, onImport: (Int) -> Unit, content: @Composable () -> Unit
) {
    val glass = style == "glass" && !reduceTransparency && blurSupported
    val preset = when {
        !animate || motion == "off" -> "off"
        style == "material" -> "cascade"
        // Android before API 31 still supports the motion presets on opaque surfaces.
        style == "glass" -> motion
        else -> "smooth"
    }
    val layer = if (glass && (state.sheetVisible || state.visible && preset != "cascade")) rememberGraphicsLayer() else null
    val config = FlowConfig(state, colors, glass, preset, layer, english, onImport, onCreateWarp)
    val lens = if (style == "glass" && !reduceTransparency)
        LensStyle(colors.accent, colors.surface.luminance() < .5f, preset) else null
    CompositionLocalProvider(LocalFlow provides config, LocalLensStyle provides lens) {
        Box(Modifier.fillMaxSize().onGloballyPositioned { state.origin = it.positionInRoot() }) {
            Box(Modifier.fillMaxSize().then(if (layer == null) Modifier else Modifier.drawWithContent {
                layer.record { this@drawWithContent.drawContent() }
                drawLayer(layer)
            }).then(if (state.visible) Modifier.semantics { hideFromAccessibility() } else Modifier)) {
                content()
            }
            if (state.visible) {
                NimboRegisterBack { state.dismiss() }
                Box(Modifier.matchParentSize().nimboEdgeBack { state.dismiss() }) {
                    state.anchor?.let { FlowMenu(config, it) }
                    state.picker?.let { FlowServerSheet(config, it) }
                }
            }
        }
    }
}

// Capture the original press, so the same pointer can continue into a new menu.
@Composable
fun NimboFlowAdd(modifier: Modifier = Modifier, fallback: () -> Unit) {
    val c = LocalFlow.current
    if (c == null) {
        Box(modifier.clip(CircleShape).clickable(onClick = fallback), contentAlignment = Alignment.Center) {
            Icon(Icons.Default.Add, "Добавить", tint = NimboPalette.Text)
        }
        return
    }
    NimboFlowButton(modifier, c.tr("Добавить подписку", "Add subscription"), listOf(
        FlowItem(c.tr("Ввести ссылку", "Enter link"), Icons.Default.Link) { c.onImport(0) },
        FlowItem(c.tr("Из буфера", "Paste"), Icons.Default.ContentPaste) { c.onImport(1) },
        FlowItem(c.tr("Из файла", "Open file"), Icons.Default.FileUpload) { c.onImport(2) },
        FlowItem(c.tr("QR-код", "Scan QR code"), Icons.Default.QrCodeScanner) { c.onImport(3) }
    ) + listOfNotNull(c.onCreateWarp?.let { create ->
        FlowItem("Cloudflare WARP", Icons.Default.Cloud, onClick = create)
    }), add = true)
}

@Composable
fun NimboFlowButton(modifier: Modifier, label: String, items: List<FlowItem>, add: Boolean = false) {
    val c = LocalFlow.current ?: return
    val state = c.state
    val latest by rememberUpdatedState(c)
    val latestItems by rememberUpdatedState(items)
    var bounds by remember { mutableStateOf(Rect.Zero) }
    fun open() {
        if (!state.visible && !bounds.isEmpty && latestItems.isNotEmpty()) {
            state.actions = latestItems
            state.anchor = bounds
        }
    }
    Box(modifier.nimboLens(CircleShape).onGloballyPositioned {
        bounds = Rect(it.positionInRoot() - state.origin, it.size.toSize())
    }.clip(CircleShape).then(if (add) Modifier.background(c.colors.surface).border(1.dp, c.colors.stroke, CircleShape) else Modifier)
        .onKeyEvent {
            if (it.type == KeyEventType.KeyUp && it.key in listOf(Key.Enter, Key.Spacebar, Key.DirectionCenter)) {
                open()
                true
            } else false
        }.focusable()
        .semantics {
            role = Role.Button
            contentDescription = label
            onClick { open(); true }
        }
        .pointerInput(state) {
            awaitEachGesture {
                val down = awaitFirstDown()
                down.consume()
                open()
                var moved = false
                while (true) {
                    val p = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: break
                    if (p.isConsumed) { state.dismiss(); break }
                    if ((p.position - down.position).getDistance() > viewConfiguration.touchSlop) moved = true
                    if (moved) state.hot = state.rowAt(bounds.topLeft + p.position)
                    p.consume()
                    if (!p.pressed) {
                        if (moved && state.hot >= 0) latest.select(state.hot)
                        else if (moved) state.dismiss()
                        break
                    }
                }
            }
        }, contentAlignment = Alignment.Center) {
        Icon(if (add) Icons.Default.Add else Icons.Default.MoreVert, null, Modifier.size(22.dp), tint = c.colors.ink)
    }
}

@Composable
internal fun FlowSurface(c: FlowConfig, shape: Shape, modifier: Modifier, solid: Float = 0f) {
    val base = c.colors.surface.copy(alpha = 1f)
    if (solid >= .999f) {
        Box(modifier.background(base))
        return
    }
    if (!c.glass) {
        Box(modifier.background(base, shape).border(1.dp, c.colors.stroke, shape))
        return
    }
    var origin by remember { mutableStateOf(Offset.Zero) }
    Box(modifier.clip(shape).onGloballyPositioned { origin = it.positionInRoot() - c.state.origin }) {
        c.backdrop?.let { layer ->
            Box(Modifier.matchParentSize().blur(22.dp).drawBehind {
                translate(-origin.x, -origin.y) { drawLayer(layer) }
            })
        }
        Box(Modifier.matchParentSize().background(base.copy(alpha = .73f + .27f * solid))
            .background(Brush.linearGradient(listOf(Color.White.copy(.15f), Color.Transparent,
                c.colors.accent.copy(.055f), Color.White.copy(.08f))))
            .border(1.dp, Brush.linearGradient(listOf(Color.White.copy(.6f), c.colors.stroke,
                Color.White.copy(.08f), Color.White.copy(.36f))), shape))
    }
}

@Composable
private fun FlowMenu(c: FlowConfig, anchor: Rect) {
    val s = c.state
    val reveal = remember { Animatable(0f) }
    LaunchedEffect(s.closing) {
        reveal.animateTo(if (s.closing) 0f else 1f, if (s.closing && c.motion != "off") tween(210) else c.springSpec())
        if (s.closing) s.finish()
    }
    val t = reveal.value.coerceIn(0f, 1.07f)
    val cascade = c.motion == "cascade"
    val items = s.actions
    val count = items.size
    val add = items.first().icon == Icons.Default.Link
    BoxWithConstraints(Modifier.fillMaxSize().background(Color.Black.copy(.19f * t))
        .clickable(interactionSource = null, indication = null, onClickLabel = c.tr("Закрыть", "Close")) { s.dismiss() }) {
        val density = LocalDensity.current
        val bounds = with(density) {
            val w = min(((if (add) 220.dp else 264.dp) * fontScale.coerceIn(1f, 1.45f)).toPx(), constraints.maxWidth - 20.dp.toPx())
            val padding = 8.dp.toPx()
            val minY = WindowInsets.safeDrawing.getTop(density) + padding
            val maxY = constraints.maxHeight - WindowInsets.safeDrawing.getBottom(density) - padding
            val h = min((52.dp * fontScale.coerceIn(1f, 1.5f)).toPx() * count + padding * 2,
                (maxY - minY).coerceAtLeast(padding * 2 + count))
            val below = if (cascade) anchor.bottom + padding else anchor.top
            val above = if (cascade) anchor.top - padding else anchor.bottom
            val top = if (below + h <= maxY || maxY - below >= above - minY) below else above - h
            val x = (anchor.right - w).coerceIn(padding, max(padding, constraints.maxWidth - w - padding))
            Rect(Offset(x, top.coerceIn(minY, max(minY, maxY - h))), Size(w, h))
        }
        val pad = with(density) { 8.dp.toPx() }
        val rh = (bounds.height - 2 * pad) / count
        SideEffect {
            s.rowAt = { p ->
                if (bounds.contains(p) && !anchor.contains(p)) floor((p.y - bounds.top - pad) / rh).toInt().takeIf { it in items.indices } ?: -1 else -1
            }
        }
        fun frame(r: Rect) = Modifier.offset { IntOffset(r.left.roundToInt(), r.top.roundToInt()) }
            .size(with(density) { r.width.toDp() }, with(density) { r.height.toDp() })
        val up = bounds.center.y < anchor.center.y
        val rect = Rect(lerp(anchor.left, bounds.left, t), lerp(anchor.top, bounds.top, t),
            lerp(anchor.right, bounds.right, t), lerp(anchor.bottom, bounds.bottom, t))
        val shape = if (c.glass && t < .99f) DropShape(t, anchor.width / 2, up) else RoundedCornerShape(24.dp)
        if (cascade) {
            Box(frame(anchor).clip(CircleShape).background(c.colors.accent)
                .clickable { s.dismiss() }, contentAlignment = Alignment.Center) {
                Icon(Icons.Default.Add, c.tr("Закрыть", "Close"), Modifier.rotate(45f * t),
                    tint = if (c.colors.accent.luminance() > .36f) Color.Black else Color.White)
            }
        } else {
            FlowSurface(c, shape, frame(rect).shadow(10.dp * t, shape, clip = false))
            if (t < .45f) Box(frame(anchor).alpha((1 - t / .45f).coerceIn(0f, 1f)), contentAlignment = Alignment.Center) {
                Icon(if (add) Icons.Default.Add else Icons.Default.MoreVert, null, tint = c.colors.ink)
            }
        }
        val enter = if (s.closing) .76f else .32f
        val mask = if (cascade || t >= .99f) null else Path().apply {
            addOutline(shape.createOutline(rect.size, LayoutDirection.Ltr, density))
            translate(rect.topLeft)
        }
        Box(Modifier.fillMaxSize().drawWithContent {
            if (mask == null) drawContent() else clipPath(mask) { this@drawWithContent.drawContent() }
        }) {
            items.forEachIndexed { i, item ->
                val fade = ((t - enter) / (1 - enter)).coerceIn(0f, 1f)
                val order = if (up) count - i - 1 else i
                val a = if (cascade) ((t - order * .4f / count) / .64f).coerceIn(0f, 1f) else fade
                if (a > 0) {
                    val y = bounds.top + pad + i * rh
                    val r = Rect(bounds.left + pad, y, bounds.right - pad, y + rh - if (cascade) pad * .65f else 0f)
                    Row(frame(r).graphicsLayer {
                        alpha = a
                        translationY = (if (up) 1 else -1) * (1 - a) * if (cascade) rh * (order + 1) else 12.dp.toPx()
                    }.clip(RoundedCornerShape(if (cascade) 22.dp else 16.dp))
                        .background(when {
                            i == s.hot -> lerp(c.colors.surface, c.colors.accent, .22f)
                            cascade -> c.colors.surface.copy(alpha = 1f)
                            else -> Color.Transparent
                        }).clickable(enabled = !s.closing) { c.select(i) }.padding(horizontal = 13.dp)
                        .then(if (a < .98f && c.glass) Modifier.blur(4.dp * (1f - a)) else Modifier),
                        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        val tint = if (!item.danger) c.colors.ink else if (c.colors.surface.luminance() < .36f) Color(0xFFFF9090) else Color(0xFFAB2036)
                        Icon(item.icon, null, Modifier.size(20.dp), tint = tint)
                        BasicText(item.title, style = TextStyle(color = tint, fontSize = 15.sp, fontWeight = FontWeight.Medium),
                            maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
            }
        }
    }
}

private fun lerp(a: Float, b: Float, t: Float) = a + (b - a) * t

// The two rounded shapes share an interior point. Trace their smooth union
// along rays from that point, so the neck, highlight and blur use one contour.
internal data class DropShape(val progress: Float, val radius: Float, val up: Boolean) : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density): Outline {
        val q = sin(progress * PI.toFloat())
        val r = radius * (1 - .34f * q)
        val d = min(radius * .57f * q, (size.minDimension - 2 * r).coerceAtLeast(0f))
        val cx = size.width - radius
        val cy = radius
        val hw = (size.width - d) / 2
        val hh = (size.height - d) / 2
        val round = min(min(hw, hh), radius * (1 + .22f * q))
        val k = max(.01f, r * .8f * q)
        val path = Path()
        // Uniform angles undersample the far corners of long menus.
        val corners = listOf(Offset.Zero, Offset(size.width, 0f), Offset(size.width, size.height),
            Offset(0f, size.height), Offset.Zero)
        for (i in 0 until 160) {
            val edge = i / 40
            val point = androidx.compose.ui.geometry.lerp(corners[edge], corners[edge + 1], (i % 40) / 40f)
            val dx = point.x - cx
            val dy = point.y - cy
            var lo = 0f
            var hi = 1f
            repeat(12) {
                val mid = (lo + hi) / 2
                val x = abs(cx + mid * dx - hw) - hw + round
                val y = abs(cy + mid * dy - d - hh) - hh + round
                val a = hypot(max(x, 0f), max(y, 0f)) + min(max(x, y), 0f) - round
                val b = hypot(mid * dx - (radius - r), mid * dy + (radius - r)) - r
                val neck = max(0f, k - abs(a - b))
                if (min(a, b) - neck * neck / (4 * k) < 0f) lo = mid else hi = mid
            }
            val x = cx + lo * dx
            val y = if (up) size.height - (cy + lo * dy) else cy + lo * dy
            if (i == 0) path.moveTo(x, y) else path.lineTo(x, y)
        }
        path.close()
        return Outline.Generic(path)
    }
}

@Composable
fun NimboMotionChoices(selected: String, ink: Color, accent: Color, english: Boolean = false, onChange: (String) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        BasicText(if (english) "Glass motion" else "Движение стекла",
            style = TextStyle(color = ink, fontWeight = FontWeight.SemiBold, fontSize = 15.sp))
        val labels = if (english) listOf("Smooth", "Spring", "Cascade", "Off")
            else listOf("Плавно", "Пружина", "Каскад", "Без анимации")
        val keys = listOf("smooth", "bounce", "cascade", "off")
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            labels.forEachIndexed { i, title ->
                val active = selected == keys[i]
                Box(Modifier.heightIn(min = 44.dp).nimboLens(CircleShape, primary = active).clip(CircleShape).background(if (active) accent else ink.copy(.08f))
                    .semantics { this.selected = active }.clickable(role = Role.RadioButton) { onChange(keys[i]) }
                    .padding(horizontal = 13.dp, vertical = 10.dp), contentAlignment = Alignment.Center) {
                    BasicText(title, style = TextStyle(color = if (!active) ink else if (accent.luminance() > .36f) Color.Black else Color.White,
                        fontSize = 13.sp, fontWeight = FontWeight.SemiBold))
                }
            }
        }
    }
}
