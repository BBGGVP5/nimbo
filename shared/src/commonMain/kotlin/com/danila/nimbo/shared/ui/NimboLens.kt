package com.danila.nimbo.shared.ui

import androidx.compose.animation.core.*
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.isSpecified

@Immutable
internal data class LensStyle(val accent: Color, val dark: Boolean, val motion: String)

internal val LocalLensStyle = staticCompositionLocalOf<LensStyle?> { null }

/** Apply the material outside the main navigation host as well (onboarding and dialogs). */
@Composable
fun NimboLensTheme(glass: Boolean, accent: Color, dark: Boolean, animate: Boolean, content: @Composable () -> Unit) {
    val style = if (glass) LensStyle(accent, dark, if (animate) "smooth" else "off") else null
    CompositionLocalProvider(LocalLensStyle provides style, content = content)
}

fun Modifier.nimboGlassRow(): Modifier = composed {
    if (LocalLensStyle.current == null) this
    else padding(vertical = 3.dp).nimboLens().padding(horizontal = 10.dp, vertical = 3.dp)
}

// Material reserves more space for touch than it paints. Match the size of the
// visible part, leaving space between adjacent icons and a full-size hit area.
fun Modifier.nimboIconLens(enabled: Boolean = true, diameter: Dp = 40.dp): Modifier =
    nimboLens(CircleShape, enabled = enabled, visualWidth = diameter, visualHeight = diameter)

fun Modifier.nimboSwitchLens(enabled: Boolean = true): Modifier =
    nimboLens(CircleShape, enabled = enabled, visualWidth = 52.dp, visualHeight = 32.dp)

fun Modifier.nimboSliderLens(enabled: Boolean = true): Modifier =
    nimboLens(CircleShape, enabled = enabled, visualHeight = 16.dp)

/** Cached lighting only. The underlying control still owns input, focus, contrast and semantics. */
fun Modifier.nimboLens(
    shape: Shape = RoundedCornerShape(14.dp),
    interactive: Boolean = true,
    primary: Boolean = false,
    enabled: Boolean = true,
    visualHeight: Dp = Dp.Unspecified,
    visualWidth: Dp = Dp.Unspecified,
    floatingLabel: Boolean = false
): Modifier = composed {
    val style = LocalLensStyle.current ?: return@composed this
    val moving = enabled && interactive && style.motion != "off"
    var pressed by remember { mutableStateOf(false) }
    var contact by remember { mutableStateOf(Offset.Zero) }
    val pressure = if (!moving) null else animateFloatAsState(
        if (pressed) 1f else 0f,
        when (style.motion) {
            "bounce" -> spring(.49f, 520f)
            "cascade" -> tween(210, easing = FastOutSlowInEasing)
            else -> spring(.84f, 440f)
        }, label = "glass-contact"
    )
    val tracking = if (!moving) Modifier else Modifier.pointerInput(Unit) {
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            contact = down.position
            pressed = true
            try {
                while (true) {
                    val p = awaitPointerEvent(PointerEventPass.Initial).changes.firstOrNull { it.id == down.id } ?: break
                    if (!p.pressed || (p.position - down.position).getDistance() > viewConfiguration.touchSlop) break
                    contact = p.position
                }
            } finally { pressed = false }
        }
    }
    then(tracking).drawWithCache {
        if (size.minDimension < 1f) return@drawWithCache onDrawWithContent { drawContent() }
        // The extra space in a Material touch target is invisible. Keep the whole target
        // tappable but align reflections with the track or indicator inside it.
        val inset = if (floatingLabel) 8.dp.toPx() * fontScale else 0f
        val w = if (visualWidth.isSpecified) minOf(visualWidth.toPx(), size.width) else size.width
        val h = if (visualHeight.isSpecified) minOf(visualHeight.toPx(), size.height) else size.height - inset
        if (w <= 0f || h <= 0f) return@drawWithCache onDrawWithContent { drawContent() }
        val origin = Offset((size.width - w) / 2f, (size.height - h + inset) / 2f)
        val outline = shape.createOutline(Size(w, h), layoutDirection, this)
        val mask = Path().apply {
            addOutline(outline)
            if (origin != Offset.Zero) translate(origin)
        }
        val strength = (if (!enabled) .45f else if (interactive) 1f else .68f)
        val white = Color.White
        val edge = Brush.linearGradient(
            0f to white.copy(.74f * strength),
            .19f to white.copy(.25f * strength),
            .42f to white.copy(.035f),
            .73f to style.accent.copy(.16f * strength),
            1f to white.copy(.48f * strength)
        )
        val sheen = Brush.verticalGradient(
            0f to white.copy((if (primary) .32f else if (style.dark) .145f else .38f) * strength),
            .12f to white.copy(.065f * strength),
            .48f to Color.Transparent,
            .86f to Color.Transparent,
            1f to Color.Black.copy((if (primary) .17f else .10f) * strength),
            startY = origin.y, endY = origin.y + h
        )
        val gleam = Brush.radialGradient(
            listOf(white.copy(.09f * strength), Color.Transparent),
            Offset(size.width * .15f, -size.height * .25f),
            size.maxDimension * .68f
        )
        val rimWidth = 2.dp.toPx()
        val radius = size.maxDimension * if (style.motion == "cascade") .80f else .53f
        onDrawWithContent {
            drawContent()
            clipPath(mask) {
                drawRect(sheen)
                drawRect(gleam)
                // Labelled fields already draw a notched outline under their label.
                if (!floatingLabel) drawPath(mask, edge, style = Stroke(rimWidth))
                val power = pressure?.value?.coerceIn(0f, 1.18f) ?: 0f
                if (power > .003f) {
                    val spread = radius * (.5f + power * .5f)
                    drawCircle(Brush.radialGradient(listOf(white.copy(.21f * power), style.accent.copy(.065f * power),
                        Color.Transparent), contact, spread), spread, contact)
                    if (!floatingLabel) drawPath(mask, white.copy(.36f * power), style = Stroke(rimWidth * (1f + power)))
                }
            }
        }
    }
}

/** Low contrast reflected light under transparent panels, including in monochrome themes. */
@Composable
fun NimboLensBackdrop() {
    val style = LocalLensStyle.current ?: return
    Canvas(Modifier.fillMaxSize()) {
        val light = style.accent
        val base = if (style.dark) .18f else .11f
        drawRect(Brush.radialGradient(listOf(light.copy(base), Color.Transparent),
            Offset(size.width * .9f, size.height * .08f), size.minDimension * 1.04f))
        drawRect(Brush.radialGradient(listOf(light.copy(base * .72f), Color.Transparent),
            Offset(0f, size.height * .74f), size.minDimension * .94f))
        drawRect(Brush.linearGradient(0f to Color.Transparent, .41f to Color.Transparent,
            .55f to light.copy(.055f), .59f to Color.Transparent, 1f to Color.Transparent,
            start = Offset(0f, size.height * .2f), end = Offset(size.width, size.height * .84f)))
    }
}
