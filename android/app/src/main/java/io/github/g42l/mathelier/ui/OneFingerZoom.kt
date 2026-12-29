package io.github.g42l.mathelier.ui

import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.AwaitPointerEventScope
import androidx.compose.ui.input.pointer.PointerEvent
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import kotlin.math.pow
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/** How far apart two taps may be. */
private val NEAR = 48.dp

/** The way that the finger moves to make everything twice as large. */
private val DOUBLING = 100.dp

private const val ZOOM_MILLIS = 200

/**
 * Zooming with one finger, as in maps: tap twice to zoom in, or keep the finger
 * down the second time and slide it down to zoom in or up to zoom out.
 *
 * The first tap does what it always does, without waiting for a second one.
 */
internal class OneFingerZoom(private val scope: CoroutineScope) {
    private var tap: PointerInputChange? = null
    private var tapEnd = 0L
    private var animation: Job? = null

    /** To be called for every touch, before anything else. */
    fun touched() {
        animation?.cancel()
    }

    fun tapped(down: PointerInputChange, up: PointerEvent) {
        tap = down
        tapEnd = up.changes.first().uptimeMillis
    }

    /** The last tap, if [now] is soon enough after it. Only returns it once. */
    fun recentTap(now: Long, limit: Long): PointerInputChange? =
        tap.takeIf { now - tapEnd < limit }.also { tap = null }

    fun zoomInSmoothly(zoom: (Float) -> Unit) {
        animation = scope.launch {
            var done = 0f
            animate(0f, 1f, animationSpec = tween(ZOOM_MILLIS)) { part, _ ->
                zoom(2f.pow(part - done))
                done = part
            }
        }
    }
}

/** Whether this touch belongs to the tap before it. */
internal fun AwaitPointerEventScope.isSecondTap(oneFinger: OneFingerZoom, down: PointerInputChange): Boolean {
    val first = oneFinger.recentTap(down.uptimeMillis, viewConfiguration.doubleTapTimeoutMillis) ?: return false
    return (down.position - first.position).getDistance() < NEAR.toPx()
}

/** Follows the second tap to its end. [zoom] gets one factor after another. */
internal suspend fun AwaitPointerEventScope.zoomAfter(
    oneFinger: OneFingerZoom,
    down: PointerInputChange,
    zoom: (Float) -> Unit,
) {
    val doubling = DOUBLING.toPx()
    var moved = false
    do {
        val event = awaitPointerEvent()
        val finger = event.changes.first()
        val fingers = event.changes.count { it.pressed }
        if (fingers >= 2) {
            moved = true
            zoom(event.calculateZoom())
        } else if (moved && fingers == 1) {
            zoom(2f.pow((finger.position.y - finger.previousPosition.y) / doubling))
        } else if (abs(finger.position.y - down.position.y) > viewConfiguration.touchSlop) {
            moved = true
        }
        event.changes.forEach { if (it.positionChanged()) it.consume() }
    } while (event.changes.any { it.pressed })
    if (!moved) oneFinger.zoomInSmoothly(zoom)
}
