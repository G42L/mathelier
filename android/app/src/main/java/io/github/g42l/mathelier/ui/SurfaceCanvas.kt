package io.github.g42l.mathelier.ui

import android.graphics.Bitmap
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import io.github.g42l.mathelier.core.AxisLabel
import io.github.g42l.mathelier.core.View3
import io.github.g42l.mathelier.core.tr
import java.nio.ByteBuffer
import kotlin.math.cos
import kotlin.math.sin
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

private class Frame(val image: ImageBitmap, val labels: List<AxisLabel>, /** Screen pixels per image pixel. */ val scale: Float)

/** Bitmaps in turn, because the screen may still be showing the last one. */
private class FramePool(val width: Int, val height: Int) {
    private val bitmaps = List(3) { Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888) }
    private var next = 0
    val buffer: ByteBuffer = ByteBuffer.allocateDirect(width * height * 4)

    fun bitmap(): Bitmap {
        buffer.rewind()
        return bitmaps[next].also {
            it.copyPixelsFromBuffer(buffer)
            next = (next + 1) % bitmaps.size
        }
    }
}

/**
 * The surfaces. While something changes, they are drawn quickly with fewer
 * pixels; once it stops, again in full quality.
 */
@Composable
fun SurfaceCanvas(model: AppViewModel, modifier: Modifier = Modifier) {
    var size by remember { mutableStateOf(IntSize.Zero) }
    var frame by remember { mutableStateOf<Frame?>(null) }
    val density = LocalDensity.current.density
    val scheme = MaterialTheme.colorScheme
    val dark = LocalDark.current
    val curves = List(6) { curveColor(it) }
    val colors = remember(dark) {
        (listOf(scheme.surface, scheme.onSurfaceVariant, scheme.outlineVariant) + curves)
            .map(Color::toArgb).toIntArray()
    }
    val surfaces = model.document.plots.filter { it.surface && it.visible }

    LaunchedEffect(size, colors) {
        if (size.width == 0 || size.height == 0) return@LaunchedEffect
        val quick = FramePool((size.width + 1) / 2, (size.height + 1) / 2)
        val full = FramePool(size.width, size.height)
        suspend fun draw(pool: FramePool, smooth: Int) {
            val scale = size.width.toFloat() / pool.width
            frame = withContext(Dispatchers.Default) {
                model.drawSurfaces(colors, pool.width, pool.height, smooth, density / scale, pool.buffer)
                    ?.let { Frame(pool.bitmap().asImageBitmap(), it, scale) }
            } ?: frame
        }
        val changes = Channel<Unit>(Channel.CONFLATED)
        launch { snapshotFlow { model.view3 to model.document }.collect { changes.trySend(Unit) } }
        while (true) {
            changes.receive()
            do draw(quick, 1) while (withTimeoutOrNull(150) { changes.receive() } != null)
            draw(full, 2)
        }
    }

    val measurer = rememberTextMeasurer(cacheSize = 32)
    val style = MaterialTheme.typography.labelSmall.copy(color = scheme.onSurfaceVariant)
    val point = model.surfacePoint?.let { model.locate(it, size.width, size.height) }.takeIf { model.view3.xmin.isFinite() }
    Box(
        modifier
            .clipToBounds()
            .onSizeChanged { size = it }
            .semantics {
                contentDescription =
                    if (surfaces.isEmpty()) tr("Empty 3D graph")
                    else tr("3D graph of {0}", surfaces.joinToString { it.expr })
            },
    ) {
        val wheel = Modifier.wheelZoom(model) { _, zoom -> model.changeView3(moved(model.view3, Offset.Zero, zoom, size.width)) }
        Canvas(Modifier.fillMaxSize().then(wheel).surfaceGestures(model, keypadFolder(model))) {
            val shown = frame ?: return@Canvas
            drawImage(shown.image, dstSize = IntSize(this.size.width.toInt(), this.size.height.toInt()))
            for (label in shown.labels) {
                val text = measurer.measure(label.text, style)
                drawText(
                    text,
                    topLeft = Offset(
                        label.x * shown.scale - text.size.width / 2f,
                        label.y * shown.scale - text.size.height / 2f,
                    ),
                )
            }
            if (point?.x != null && point.y != null) {
                val at = Offset(point.x, point.y)
                drawCircle(scheme.surface, 9.dp.toPx(), at)
                drawCircle(Color(0xFFD8402F), 7.dp.toPx(), at)
            }
        }
        point?.let {
            Text(
                it.label,
                Modifier
                    .align(Alignment.BottomStart)
                    .padding(12.dp)
                    .background(scheme.surfaceVariant, RoundedCornerShape(8.dp))
                    .padding(horizontal = 10.dp, vertical = 6.dp),
                fontFamily = FontFamily.Monospace,
            )
        }
    }
}

/** One finger turns, two fingers move and zoom, a tap picks a point, a double tap zooms. */
private fun Modifier.surfaceGestures(model: AppViewModel, foldKeypad: () -> Boolean) = pointerInput(model) {
    coroutineScope {
        val oneFinger = OneFingerZoom(this)
        awaitEachGesture {
            val down = awaitFirstDown()
            oneFinger.touched()
            if (isSecondTap(oneFinger, down)) {
                zoomAfter(oneFinger, down) { model.changeView3(moved(model.view3, Offset.Zero, it, size.width)) }
                return@awaitEachGesture
            }
            var moved = false
            do {
                val event = awaitPointerEvent()
                val fingers = event.changes.count { it.pressed }
                val travelled = event.changes.first().position - down.position
                val starting = !moved && fingers == 1 && travelled.getDistance() > viewConfiguration.touchSlop
                if (fingers >= 2 || starting) moved = true
                if (moved && fingers > 0) {
                    val pan = if (starting) travelled else event.calculatePan()
                    val new =
                        if (fingers == 1) turned(model.view3, pan, size.width)
                        else moved(model.view3, pan, event.calculateZoom(), size.width)
                    if (new != model.view3) model.changeView3(new)
                    event.changes.forEach { if (it.positionChanged()) it.consume() }
                }
            } while (event.changes.any { it.pressed })
            if (!moved && !foldKeypad()) {
                model.pickSurface(size.width, size.height, down.position.x, down.position.y)
                oneFinger.tapped(down, currentEvent)
            }
        }
    }
}

/** Dragging across the whole width turns the graph halfway round. */
private fun turned(view: View3, by: Offset, width: Int): View3 {
    val angle = Math.PI / width
    return view.copy(yaw = view.yaw + by.x * angle, pitch = view.pitch + by.y * angle)
}

/** Moves the region along the floor as it is seen, and scales it. */
private fun moved(view: View3, by: Offset, zoom: Float, width: Int): View3 {
    // The box is roughly half as wide as the screen.
    val across = -by.x / width * 1.75
    val away = by.y / width * 1.75
    val x = across * cos(view.yaw) + away * sin(view.yaw)
    val y = -across * sin(view.yaw) + away * cos(view.yaw)
    val cx = (view.xmin + view.xmax) / 2 + x * (view.xmax - view.xmin)
    val cy = (view.ymin + view.ymax) / 2 + y * (view.ymax - view.ymin)
    val halfX = (view.xmax - view.xmin) / 2 / zoom
    val halfY = (view.ymax - view.ymin) / 2 / zoom
    return view.copy(xmin = cx - halfX, xmax = cx + halfX, ymin = cy - halfY, ymax = cy + halfY)
}
