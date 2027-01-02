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
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.layer.GraphicsLayer
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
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
import io.github.g42l.mathelier.core.CurveKind
import io.github.g42l.mathelier.core.Enclosed
import io.github.g42l.mathelier.core.GraphView
import io.github.g42l.mathelier.core.Plot
import io.github.g42l.mathelier.core.Scatter
import io.github.g42l.mathelier.core.Tangent
import io.github.g42l.mathelier.core.tr
import kotlin.math.abs
import kotlin.math.sqrt
import kotlinx.coroutines.coroutineScope

/** Draws as usual, and keeps the drawing in [layer] for a picture. */
internal fun Modifier.kept(layer: GraphicsLayer) = drawWithContent {
    layer.record { this@drawWithContent.drawContent() }
    drawLayer(layer)
}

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
        plots.associate { it.id to toShape(model.curve(it.id, size.width, size.height)) }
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
                    model.changeView(resized(model.view, model.graphSize, new))
                    size = new
                    model.graphSize = new
                }
            }
            .semantics {
                contentDescription =
                    if (plots.isEmpty() && scatters.isEmpty()) tr("Empty graph")
                    else tr("Graph of {0}", (plots.map { it.expr } + scatters.map { it.title }).joinToString())
            },
    ) {
        val wheel = Modifier.wheelZoom(model) { at, zoom ->
            model.changeView(transformed(Mapping(model.view, size.width.toFloat(), size.height.toFloat()), at, Offset.Zero, zoom))
        }
        Canvas(Modifier.fillMaxSize().then(wheel).graphGestures(model, keypadFolder(model))) {
            val map = Mapping(view, this.size.width, this.size.height)
            drawAxes(map, measurer, labelStyle, grid, axis)
            drawRegions(plots, paths, colors)
            model.area?.let { shade(map, it, colors[model.areaChoice?.plot] ?: axis) }
            drawCurves(map, plots, paths, colors, paper, scatters, pointColors)
            for (f in model.features) marker(map, f.x, f.y, ink, paper, 5.dp.toPx())
            model.tangent?.let { line -> model.trace?.let { touching(map, line, it.x, ink) } }
            model.area?.let { a ->
                val y = handleHeight(map, 24.dp.toPx())
                for (x in listOf(a.from, a.to)) {
                    drawLine(ink, Offset(map.px(x), 0f), Offset(map.px(x), this.size.height), 1.dp.toPx())
                    drawCircle(paper, 11.dp.toPx(), Offset(map.px(x), y))
                    drawCircle(ink, 9.dp.toPx(), Offset(map.px(x), y))
                }
            }
            model.trace?.let { t ->
                val y = t.y ?: return@let
                if (plots.any { it.id == t.plot && it.kind == CurveKind.Function }) {
                    drawLine(axis, Offset(map.px(t.x), 0f), Offset(map.px(t.x), this.size.height), 1.dp.toPx())
                }
                marker(map, t.x, y, paper, Color(0xFFD8402F), 7.dp.toPx())
            }
        }
        model.trace?.let {
            Text(
                it.label,
                Modifier
                    .align(Alignment.BottomStart)
                    .padding(12.dp)
                    .background(MaterialTheme.colorScheme.surfaceVariant, RoundedCornerShape(8.dp))
                    .padding(horizontal = 10.dp, vertical = 6.dp),
                fontFamily = FontFamily.Monospace,
            )
        }
    }
}

/** What is below everything else: fields of slopes and regions. */
internal fun DrawScope.drawRegions(plots: List<Plot>, paths: Map<Long, CurveShape>, colors: Map<Long, Color>) {
    for (plot in plots) {
        val field = paths.getValue(plot.id).field
        if (field.isEmpty()) continue
        val paint = android.graphics.Paint().apply {
            color = colors.getValue(plot.id).copy(alpha = 0.55f).toArgb()
            strokeWidth = 1.5.dp.toPx()
            isAntiAlias = true
        }
        drawContext.canvas.nativeCanvas.drawLines(field, paint)
    }
    for (plot in plots) region(paths.getValue(plot.id).stripes, colors.getValue(plot.id))
}

/** Curves and points. */
internal fun DrawScope.drawCurves(
    map: Mapping,
    plots: List<Plot>,
    paths: Map<Long, CurveShape>,
    colors: Map<Long, Color>,
    paper: Color,
    scatters: List<Scatter>,
    pointColors: Map<Long, Color>,
) {
    for (plot in plots) {
        val color = colors.getValue(plot.id)
        val shape = paths.getValue(plot.id)
        val width = 2.5.dp.toPx()
        drawPath(shape.solid, color, style = Stroke(width, cap = StrokeCap.Round, join = StrokeJoin.Round))
        val dashes = PathEffect.dashPathEffect(floatArrayOf(8.dp.toPx(), 5.dp.toPx()))
        drawPath(shape.dashed, color, style = Stroke(width, pathEffect = dashes))
    }
    for (plot in plots) dots(paths.getValue(plot.id).dots, colors.getValue(plot.id))
    for (s in scatters) {
        for ((x, y) in s.points) {
            // A ring in the paper's colour keeps close points apart.
            marker(map, x, y, paper, pointColors.getValue(s.id), 4.dp.toPx(), 1.dp.toPx())
        }
    }
    for (plot in plots) {
        for (s in plot.starts) marker(map, s.x, s.y, paper, colors.getValue(plot.id), 6.dp.toPx())
    }
}

/**
 * Keeps the shape of things when the space for them changes; the first time,
 * makes both axes equal. Turning the phone and turning it back changes nothing.
 */
internal fun resized(view: GraphView, old: IntSize, new: IntSize): GraphView {
    val isNew = view == GraphView(-10.0, 10.0, -10.0, 10.0)
    if (old == IntSize.Zero && !isNew) return view
    val ratio = new.height.toDouble() / new.width
    val (x, y) = when {
        isNew -> 1.0 to ratio
        new.width == old.width -> 1.0 to new.height.toDouble() / old.height
        new.height == old.height -> new.width.toDouble() / old.width to 1.0
        else -> sqrt(ratio * old.width / old.height).let { 1 / it to it }
    }
    val across = view.width / 2 * x
    val up = view.height / 2 * y
    val cx = (view.xmin + view.xmax) / 2
    val cy = (view.ymin + view.ymax) / 2
    return GraphView(
        if (x == 1.0) view.xmin else cx - across, if (x == 1.0) view.xmax else cx + across, cy - up, cy + up,
    )
}

internal fun DrawScope.touching(map: Mapping, line: Tangent, at: Double, color: Color) {
    fun point(x: Double) = Offset(map.px(x), map.py(line.y + line.slope * (x - at)))
    val dashes = PathEffect.dashPathEffect(floatArrayOf(9.dp.toPx(), 5.dp.toPx()))
    drawLine(color, point(map.view.xmin), point(map.view.xmax), 2.dp.toPx(), pathEffect = dashes)
}

/** The handles of an area are on the x-axis, or as near as the screen allows. */
private fun handleHeight(map: Mapping, margin: Float) = map.py(0.0).coerceIn(margin, maxOf(margin, map.height - margin))

internal fun DrawScope.shade(map: Mapping, area: Enclosed, color: Color) {
    val count = area.points.size / 3
    if (count < 2) return
    // Far outside of the screen, floats become too coarse.
    fun height(y: Double) = map.py(y).coerceIn(-size.height, 2 * size.height)
    val path = Path()
    for (i in 0 until count) {
        val x = map.px(area.points[3 * i])
        val y = height(area.points[3 * i + 1])
        if (i == 0) path.moveTo(x, y) else path.lineTo(x, y)
    }
    for (i in count - 1 downTo 0) path.lineTo(map.px(area.points[3 * i]), height(area.points[3 * i + 2]))
    path.close()
    drawPath(path, color.copy(alpha = 0.28f))
}

internal class CurveShape(
    val solid: Path,
    val dashed: Path,
    /** Lines that fill a region, for `drawLines`. */
    val stripes: FloatArray,
    /** Short lines with the slopes of a differential equation. */
    val field: FloatArray,
    /** The terms of a sequence. */
    val dots: FloatArray,
)

/** How high the core makes the stripes of a region, in pixels. */
private const val STRIPE = 4f

/** Pairs of infinities separate lines, dashed lines, stripes, the field and dots. */
internal fun toShape(points: FloatArray): CurveShape {
    val gaps = points.indices.filter { points[it].isInfinite() }.filterIndexed { i, _ -> i % 2 == 0 }
    fun start(part: Int) = if (part == 0) 0 else gaps.getOrNull(part - 1)?.plus(2) ?: points.size
    fun end(part: Int) = gaps.getOrNull(part) ?: points.size
    val count = (end(2) - start(2)) / 3
    val stripes = FloatArray(4 * count)
    for (i in 0 until count) {
        val at = start(2) + 3 * i
        stripes[4 * i] = points[at]
        stripes[4 * i + 1] = points[at + 2]
        stripes[4 * i + 2] = points[at + 1]
        stripes[4 * i + 3] = points[at + 2]
    }
    return CurveShape(
        toPath(points, start(0), end(0)),
        toPath(points, start(1), end(1)),
        stripes,
        points.copyOfRange(start(3), end(3)),
        points.copyOfRange(start(4), end(4)),
    )
}

private fun DrawScope.dots(points: FloatArray, color: Color) {
    if (points.isEmpty()) return
    val paint = android.graphics.Paint().apply {
        this.color = color.toArgb()
        strokeWidth = 7.dp.toPx()
        strokeCap = android.graphics.Paint.Cap.ROUND
        isAntiAlias = true
    }
    drawContext.canvas.nativeCanvas.drawPoints(points, paint)
}

private fun DrawScope.region(stripes: FloatArray, color: Color) {
    if (stripes.isEmpty()) return
    val paint = android.graphics.Paint().apply {
        this.color = color.copy(alpha = 0.2f).toArgb()
        strokeWidth = STRIPE
        // The stripes meet at whole pixels, so nothing shows between them.
        isAntiAlias = false
    }
    drawContext.canvas.nativeCanvas.drawLines(stripes, paint)
}

private fun toPath(points: FloatArray, from: Int, to: Int): Path {
    val path = Path()
    var drawing = false
    for (i in from until to step 2) {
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
 * One finger moves the trace point or the start of a solution if it touches
 * one, and the graph otherwise. Two fingers zoom, and so does a double tap. A tap picks the
 * nearest curve, or adds a solution to a field of slopes. While the keypad is
 * open, a tap only folds it away.
 */
private fun Modifier.graphGestures(model: AppViewModel, foldKeypad: () -> Boolean) = pointerInput(model) {
    val reach = 36.dp.toPx()
    coroutineScope {
        val oneFinger = OneFingerZoom(this)
        var before: TracePoint? = null
        var added: Pair<Long, Int>? = null
        awaitEachGesture {
            val down = awaitFirstDown()
            fun map() = Mapping(model.view, size.width.toFloat(), size.height.toFloat())
            oneFinger.touched()
            if (isSecondTap(oneFinger, down)) {
                // The first tap was only the start of this one.
                val old = before
                added?.let { (plot, index) -> model.removeStart(plot, index) }
                added = null
                if (old == null) model.clearTrace() else model.traceNear(old.plot, old.x, old.y ?: 0.0)
                zoomAfter(oneFinger, down) { model.changeView(transformed(map(), down.position, Offset.Zero, it)) }
                return@awaitEachGesture
            }
            var tracing = model.trace?.takeIf { t ->
                t.y != null && (Offset(map().px(t.x), map().py(t.y)) - down.position).getDistance() < reach
            }?.plot
            val start = model.document.plots.filter { it.visible }.firstNotNullOfOrNull { plot ->
                val index = plot.starts.indexOfFirst {
                    (Offset(map().px(it.x), map().py(it.y)) - down.position).getDistance() < reach * 0.7f
                }
                if (index < 0) null else plot.id to index
            }
            val end = model.area?.takeIf { start == null }?.let { a ->
                val y = handleHeight(map(), 24.dp.toPx())
                listOf(a.from, a.to)
                    .map { (Offset(map().px(it), y) - down.position).getDistance() }
                    .withIndex().filter { it.value < reach * 0.7f }.minByOrNull { it.value }?.index
            }
            if (start != null || end != null) tracing = null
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
                    if (start != null && fingers == 1) {
                        val finger = event.changes.first().position
                        model.setStart(start.first, start.second, rounded(map().x(finger.x), map().view.width), rounded(map().y(finger.y), map().view.height))
                    } else if (end != null && fingers == 1) {
                        model.moveAreaEnd(end == 1, rounded(map().x(event.changes.first().position.x), map().view.width))
                    } else if (plot != null) {
                        val finger = event.changes.first().position
                        model.traceNear(plot, map().x(finger.x), map().y(finger.y))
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
            if (!moved && !foldKeypad()) {
                before = model.trace
                added = pick(model, map(), down.position, reach)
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

/** A round number near [value], for a view of this [size]. */
private fun rounded(value: Double, size: Double): Double {
    val digits = 2 - kotlin.math.floor(kotlin.math.log10(size)).toInt()
    return java.math.BigDecimal(value).setScale(digits, java.math.RoundingMode.HALF_UP).toDouble()
}

/** Returns the solution that this tap added, if it did. */
private fun pick(model: AppViewModel, map: Mapping, at: Offset, reach: Float): Pair<Long, Int>? {
    val feature = model.features
        .map { it to (Offset(map.px(it.x), map.py(it.y)) - at).getDistance() }
        .filter { it.second < reach }
        .minByOrNull { it.second }
    if (feature != null) {
        model.traceAt(feature.first.plot, feature.first.x)
        return null
    }
    val x = map.x(at.x)
    val nearest = model.document.plots
        .filter { it.visible && !it.surface }
        .mapNotNull { plot ->
            val distance =
                if (plot.kind == CurveKind.Function) model.heightAt(plot.id, x)?.let { abs(map.py(it) - at.y) }
                else model.nearest(plot.id, x, map.y(at.y))?.distance?.toFloat()
            distance?.let { plot.id to it }
        }
        .filter { it.second < 2 * reach }
        .minByOrNull { it.second }
    if (nearest != null) {
        model.traceNear(nearest.first, x, map.y(at.y))
        return null
    }
    model.clearTrace()
    val field = model.document.plots.lastOrNull { it.visible && it.kind == CurveKind.Slope } ?: return null
    val index = model.setStart(field.id, null, rounded(x, map.view.width), rounded(map.y(at.y), map.view.height))
    return index?.let { field.id to it }
}

internal fun DrawScope.marker(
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
