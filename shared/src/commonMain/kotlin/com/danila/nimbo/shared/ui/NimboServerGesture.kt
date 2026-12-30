package com.danila.nimbo.shared.ui

import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.unit.dp

internal fun swipeIndex(size: Int, index: Int, distance: Float, threshold: Float): Int? {
    if (size < 2 || index !in 0 until size || kotlin.math.abs(distance) < threshold) return null
    return (index + (if (distance < 0f) 1 else size - 1)) % size
}

@Composable
fun Modifier.serverSwipe(size: Int, index: Int, enabled: Boolean, onSelect: (Int) -> Unit): Modifier {
    if (!enabled || size < 2 || index !in 0 until size) return this
    val current by rememberUpdatedState(onSelect)
    val feedback = LocalHapticFeedback.current
    return pointerInput(size, index) {
        var distance = 0f
        detectHorizontalDragGestures(
            onDragStart = { distance = 0f },
            onHorizontalDrag = { change, dx -> distance += dx; change.consume() },
            onDragEnd = {
                swipeIndex(size, index, distance, 62.dp.toPx())?.let {
                    feedback.performHapticFeedback(HapticFeedbackType.LongPress)
                    current(it)
                }
            }
        )
    }
}
