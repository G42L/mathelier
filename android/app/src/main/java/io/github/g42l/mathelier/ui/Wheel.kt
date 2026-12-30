package io.github.g42l.mathelier.ui

import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import kotlin.math.pow

/** The wheel of a mouse zooms at the pointer: [onZoom] gets the place and the factor. */
fun Modifier.wheelZoom(key: Any, onZoom: (Offset, Float) -> Unit) = pointerInput(key) {
    awaitPointerEventScope {
        while (true) {
            val event = awaitPointerEvent()
            if (event.type != PointerEventType.Scroll) continue
            val change = event.changes.first()
            onZoom(change.position, 1.15f.pow(-change.scrollDelta.y.coerceIn(-5f, 5f)))
            change.consume()
        }
    }
}
