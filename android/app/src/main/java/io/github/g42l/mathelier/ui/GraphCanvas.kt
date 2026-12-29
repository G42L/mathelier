package io.github.g42l.mathelier.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import io.github.g42l.mathelier.core.GraphView
import kotlin.math.abs
import kotlinx.coroutines.coroutineScope

/** Converts between the plane and pixels. */
internal class Mapping(val view: GraphView, val width: Float, val height: Float) {
    fun px(x: Double) = ((x - view.xmin) / view.width * width).toFloat()
    fun py(y: Double) = ((view.ymax - y) / view.height * height).toFloat()
    fun x(px: Float) = view.xmin + px / width * view.width
    fun y(py: Float) = view.ymax - py / height * view.height
}

@Composable
fun GraphCanvas(model: AppViewModel, modifier: Modifier = Modifier) {
    var size by remember { mutableStateOf(IntSize.Zero) }
    val view = model.view
    val plots = model.document.plots.filter { it.visible && !it.surface }
    // `document` changes with every definition, so sliders redraw the curves.
    val paths = remember(model.document, view, size) {
        plots.associate { it.id to toPath(model.curve(it.id, size.width, size.height)) }
    }
    val scatters = model.document.scatters.filter { it.visible }
    val pointColors = scatters.associate { it.id to curveColor(it.color) }
    val colors = plots.associate { it.id to curveColor(it.color) }
    val measurer = rememberTextMeasurer()
    val labelStyle = MaterialTheme.typography.labelSmall.copy(color = MaterialTheme.colorScheme.onSurfaceVariant)
    val grid = MaterialTheme.colorScheme.outlineVariant
    val axis = MaterialTheme.colorScheme.outline
    val paper = MaterialTheme.colorScheme.surface
    val ink = MaterialTheme.colorScheme.onSurface

    Box(
        modifier
            .clipToBounds()
            .onSizeChanged { new ->
                if (new.width > 0 && new.height > 0) {
                    model.changeView(resized(model.view, size, new))
                    size = new
                }
            }
            .semantics {
                contentDescription =
                    if (plots.isEmpty() && scatters.isEmpty()) "Empty graph"
                    else "Graph of " + (plots.map { it.expr } + scatters.map { it.title }).joinToString()
            },
    ) {
        Canvas(Modifier.fillMaxSize().graphGestures(model)) {
            val map = Mapping(view, this.size.width, this.size.height)
            drawAxes(map, measurer, labelStyle, grid, axis)
            for (plot in plots) {
                drawPath(
                    paths.getValue(plot.id),
                    colors.getValue(plot.id),
                    style = Stroke(2.5.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round),
                )
            }
            for (s in scatters) {
                for ((x, y) in s.points) {
                    // A ring in the paper's colour keeps close points apart.
                    marker(map, x, y, paper, pointColors.getValue(s.id), 4.dp.toPx(), 1.dp.toPx())
                }
            }
            for (f in model.features) marker(map, f.x, f.y, ink, paper, 5.dp.toPx())
            model.trace?.let { t ->
                val y = t.y ?: return@let
                drawLine(axis, Offset(map.px(t.x), 0f), Offset(map.px(t.x), this.size.height), 1.dp.toPx())
                marker(map, t.x, y, paper, Color(0xFFD8402F), 7.dp.toPx())
            }
        }
        model.trace?.let {
            Text(
                it.label,
                Modifier
                    .align(Alignment.TopStart)
                    .padding(12.dp)
                    .background(MaterialTheme.colorScheme.surfaceVariant, RoundedCornerShape(8.dp))
                    .padding(horizontal = 10.dp, vertical = 6.dp),
                fontFamily = FontFamily.Monospace,
            )
        }
    }
}

/** Keeps the same units per pixel; the first time, makes both axes equal. */
private fun resized(view: GraphView, old: IntSize, new: IntSize): GraphView {
    val isNew = view == GraphView(-10.0, 10.0, -10.0, 10.0)
    if (old == IntSize.Zero && !isNew) return view
    val oldRatio = if (old == IntSize.Zero) 1.0 else old.height.toDouble() / old.width
    val scale = new.height.toDouble() / new.width / oldRatio
    val center = (view.ymin + view.ymax) / 2
    val half = view.height / 2 * scale
    return view.copy(ymin = center - half, ymax = center + half)
}

private fun toPath(points: FloatArray): Path {
    val path = Path()
    var drawing = false
    for (i in points.indices step 2) {
        val x = points[i]
        val y = points[i + 1]
        if (x.isNaN()) {
            drawing = false
        } else if (drawing) {
            path.lineTo(x, y)
        } else {
            path.moveTo(x, y)
            // A piece of a single point still shows as a dot.
            path.lineTo(x, y)
            drawing = true
        }
    }
    return path
}

/**
 * One finger moves the trace point if it starts there, and the graph
 * otherwise. Two fingers zoom, and so does a double tap. A tap picks the
 * nearest curve.
 */
private fun Modifier.graphGestures(model: AppViewModel) = pointerInput(model) {
    val reach = 36.dp.toPx()
    coroutineScope {
        val oneFinger = OneFingerZoom(this)
        var before: TracePoint? = null
        awaitEachGesture {
            val down = awaitFirstDown()
            fun map() = Mapping(model.view, size.width.toFloat(), size.height.toFloat())
            oneFinger.touched()
            if (isSecondTap(oneFinger, down)) {
                // The first tap was only the start of this one.
                val old = before
                if (old == null) model.clearTrace() else model.traceAt(old.plot, old.x)
                zoomAfter(oneFinger, down) { model.changeView(transformed(map(), down.position, Offset.Zero, it)) }
                return@awaitEachGesture
            }
            var tracing = model.trace?.takeIf { t ->
                t.y != null && (Offset(map().px(t.x), map().py(t.y)) - down.position).getDistance() < reach
            }?.plot
            var moved = false
            do {
                val event = awaitPointerEvent()
                val fingers = event.changes.count { it.pressed }
                if (fingers >= 2) tracing = null
                val travelled = (event.changes.first().position - down.position).getDistance()
                val starting = !moved && fingers == 1 && travelled > viewConfiguration.touchSlop
                if (fingers >= 2 || starting) moved = true
                if (moved && fingers > 0) {
                    val plot = tracing
                    if (plot != null) {
                        model.traceAt(plot, map().x(event.changes.first().position.x))
                    } else {
                        // Catch up with the distance covered before it counted as a
                        // drag, so the graph stays under the finger.
                        val pan =
                            if (starting) event.changes.first().position - down.position
                            else event.calculatePan()
                        val zoom = event.calculateZoom()
                        val center = event.calculateCentroid(useCurrent = false)
                        if (pan != Offset.Zero || zoom != 1f) {
                            model.changeView(transformed(map(), center, pan, zoom))
                        }
                    }
                    event.changes.forEach { if (it.positionChanged()) it.consume() }
                }
            } while (event.changes.any { it.pressed })
            if (!moved) {
                before = model.trace
                pick(model, map(), down.position, reach)
                oneFinger.tapped(down, currentEvent)
            }
        }
    }
}

internal fun transformed(map: Mapping, center: Offset, pan: Offset, zoom: Float): GraphView {
    val v = map.view
    val cx = if (center == Offset.Unspecified) map.width / 2 else center.x
    val cy = if (center == Offset.Unspecified) map.height / 2 else center.y
    val width = v.width / zoom
    val height = v.height / zoom
    // The point under the fingers stays under the fingers.
    val x = map.x(cx)
    val y = v.ymax - cy / map.height * v.height
    val xmin = x - (cx + pan.x) / map.width * width
    val ymax = y + (cy + pan.y) / map.height * height
    return GraphView(xmin, xmin + width, ymax - height, ymax)
}

private fun pick(model: AppViewModel, map: Mapping, at: Offset, reach: Float) {
    val feature = model.features
        .map { it to (Offset(map.px(it.x), map.py(it.y)) - at).getDistance() }
        .filter { it.second < reach }
        .minByOrNull { it.second }
    if (feature != null) {
        model.traceAt(feature.first.plot, feature.first.x)
        return
    }
    val x = map.x(at.x)
    val nearest = model.document.plots
        .filter { it.visible && !it.surface }
        .mapNotNull { plot -> model.heightAt(plot.id, x)?.let { plot.id to abs(map.py(it) - at.y) } }
        .filter { it.second < 2 * reach }
        .minByOrNull { it.second }
    if (nearest == null) model.clearTrace() else model.traceAt(nearest.first, x)
}

private fun DrawScope.marker(
    map: Mapping,
    x: Double,
    y: Double,
    ring: Color,
    fill: Color,
    radius: Float,
    border: Float = 2.dp.toPx(),
) {
    val at = Offset(map.px(x), map.py(y))
    drawCircle(ring, radius + border, at)
    drawCircle(fill, radius, at)
}

internal fun DrawScope.drawAxes(
    map: Mapping,
    measurer: TextMeasurer,
    style: TextStyle,
    grid: Color,
    axis: Color,
) {
    val thin = 1.dp.toPx()
    val gap = 4.dp.toPx()
    val spacing = 72.dp.toPx()
    val xTicks = ticks(map.view.xmin, map.view.xmax, (size.width / spacing).toInt())
    val yTicks = ticks(map.view.ymin, map.view.ymax, (size.height / spacing).toInt())
    for (t in xTicks) map.px(t.value).let { drawLine(grid, Offset(it, 0f), Offset(it, size.height), thin) }
    for (t in yTicks) map.py(t.value).let { drawLine(grid, Offset(0f, it), Offset(size.width, it), thin) }

    val x0 = map.px(0.0)
    val y0 = map.py(0.0)
    if (x0 in 0f..size.width) drawLine(axis, Offset(x0, 0f), Offset(x0, size.height), 1.5.dp.toPx())
    if (y0 in 0f..size.height) drawLine(axis, Offset(0f, y0), Offset(size.width, y0), 1.5.dp.toPx())

    // Labels follow the axes, but stay on screen when an axis leaves it.
    for (t in xTicks) {
        if (t.value == 0.0) continue
        val text = measurer.measure(t.label, style)
        val x = map.px(t.value) - text.size.width / 2f
        val y = (y0 + gap).coerceIn(gap, maxOf(gap, size.height - text.size.height - gap))
        if (x > 0 && x + text.size.width < size.width) drawText(text, topLeft = Offset(x, y))
    }
    for (t in yTicks) {
        if (t.value == 0.0) continue
        val text = measurer.measure(t.label, style)
        val x = (x0 - text.size.width - gap).coerceIn(gap, maxOf(gap, size.width - text.size.width - gap))
        val y = map.py(t.value) - text.size.height / 2f
        if (y > 0 && y + text.size.height < size.height) drawText(text, topLeft = Offset(x, y))
    }
}
