package io.github.g42l.mathelier.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.toMutableStateList
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import io.github.g42l.mathelier.core.Amount
import io.github.g42l.mathelier.core.Drawn
import io.github.g42l.mathelier.core.DrawnKind
import io.github.g42l.mathelier.core.GeometryTool
import io.github.g42l.mathelier.core.GraphView
import io.github.g42l.mathelier.core.Measured
import io.github.g42l.mathelier.core.Touch
import io.github.g42l.mathelier.core.tr
import kotlin.math.PI
import kotlin.math.atan2
import kotlinx.coroutines.coroutineScope

private val GeometryTool.icon: ImageVector
    get() = when (this) {
        GeometryTool.Move -> MathelierIcons.Move
        GeometryTool.Point -> MathelierIcons.Point
        GeometryTool.Segment -> MathelierIcons.Segment
        GeometryTool.Line -> MathelierIcons.Line
        GeometryTool.Circle -> MathelierIcons.Circle
        GeometryTool.Polygon -> MathelierIcons.Polygon
        GeometryTool.Midpoint -> MathelierIcons.Midpoint
        GeometryTool.Perpendicular -> MathelierIcons.Perpendicular
        GeometryTool.Parallel -> MathelierIcons.Parallel
        GeometryTool.Bisector -> MathelierIcons.Bisector
        GeometryTool.Measure -> MathelierIcons.Measure
        GeometryTool.Angle -> MathelierIcons.Angle
        GeometryTool.Reflect -> MathelierIcons.Reflect
        GeometryTool.Rotate -> MathelierIcons.Rotate
        GeometryTool.Translate -> MathelierIcons.Translate
        GeometryTool.Scale -> MathelierIcons.Scale
        GeometryTool.Locus -> MathelierIcons.Locus
        GeometryTool.Delete -> MathelierIcons.Delete
    }

@Composable
fun GeometryScreen(model: AppViewModel) {
    val wide = LocalSpace.current.wide
    Parts(
        work = {
            Column(Modifier.fillMaxSize()) {
                Drawing(model, Modifier.weight(1f))
                Hint(model)
            }
        },
        side = { Box(Modifier.verticalScroll(rememberScrollState())) { ToolGrid(model, if (wide) 3 else 6) } },
        sideWidth = 176.dp,
    )
    model.measured?.let { MeasuredDialog(model, it) }
    model.amount?.let { AmountDialog(model, it) }
}

/** Asks how far to turn or how much to scale. */
@Composable
private fun AmountDialog(model: AppViewModel, amount: Amount) {
    var text by remember(amount) { mutableStateOf(TextFieldValue(amount.label, TextRange(0, amount.label.length))) }
    val focus = remember { FocusRequester() }
    LaunchedEffect(amount) { focus.requestFocus() }
    AlertDialog(
        onDismissRequest = model::closeAmount,
        title = { Text(if (amount.isAngle) tr("Rotate") else tr("Scale")) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(
                    value = text,
                    onValueChange = {
                        text = it
                        model.amountError = null
                    },
                    modifier = Modifier.focusRequester(focus),
                    label = { Text(if (amount.isAngle) tr("Angle in degrees") else tr("Factor")) },
                    singleLine = true,
                    // Not only digits: 360/5 is fine too.
                    keyboardOptions = KeyboardOptions(
                        capitalization = KeyboardCapitalization.None, autoCorrectEnabled = false, imeAction = ImeAction.Done,
                    ),
                    keyboardActions = KeyboardActions(onDone = { model.setAmount(text.text) }),
                )
                val error = model.amountError
                Text(
                    error
                        ?: if (amount.isAngle) tr("Positive angles turn counter-clockwise.")
                        else tr("0.5 makes it half as big, and negative numbers put it on the other side of the centre."),
                    color = if (error != null) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        },
        confirmButton = { TextButton(onClick = { model.setAmount(text.text) }) { Text(tr("Done")) } },
        dismissButton = { TextButton(onClick = model::closeAmount) { Text(tr("Cancel")) } },
    )
}

/** Gives the numbers of a measurement names for the calculator. */
@Composable
private fun MeasuredDialog(model: AppViewModel, measured: Measured) {
    val names = remember(measured) { measured.quantities.map { it.name }.toMutableStateList() }
    AlertDialog(
        onDismissRequest = model::closeMeasured,
        title = { Text(tr("Use in the calculator")) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                measured.quantities.forEachIndexed { i, q ->
                    OutlinedTextField(
                        value = names[i],
                        onValueChange = {
                            names[i] = it
                            model.linkError = null
                        },
                        label = { Text(tr("Variable for {0} = {1}", q.what, q.value)) },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(
                            capitalization = KeyboardCapitalization.None, autoCorrectEnabled = false, imeAction = ImeAction.Done,
                        ),
                        keyboardActions = KeyboardActions(onDone = { model.linkMeasured(names) }),
                    )
                }
                val error = model.linkError
                Text(
                    error ?: tr("A variable follows the drawing until you give it another value."),
                    color = if (error != null) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        },
        confirmButton = { TextButton(onClick = { model.linkMeasured(names) }) { Text(tr("Done")) } },
        dismissButton = { TextButton(onClick = model::closeMeasured) { Text(tr("Cancel")) } },
    )
}

@Composable
private fun Drawing(model: AppViewModel, modifier: Modifier) {
    Box(modifier.fillMaxWidth()) {
        GeometryCanvas(model)
        Row(
            Modifier
                .align(Alignment.TopEnd)
                .padding(8.dp)
                .background(MaterialTheme.colorScheme.surfaceVariant, CircleShape),
        ) {
            IconAction(MathelierIcons.Undo, tr("Undo"), onClick = model::undoGeometry, enabled = model.geometry.canUndo)
            IconAction(MathelierIcons.Redo, tr("Redo"), onClick = model::redoGeometry, enabled = model.geometry.canRedo)
            IconAction(
                MathelierIcons.Recenter,
                tr("Reset view"),
                onClick = {
                    val v = model.geometry.view
                    val half = 10 * v.height / v.width
                    model.changeGeometryView(GraphView(-10.0, 10.0, -half, half))
                },
            )
            IconAction(MathelierIcons.Close, tr("Clear all"), onClick = model::clearGeometry)
        }
    }
}

@Composable
private fun Hint(model: AppViewModel) {
    val error = model.geometryError
    Text(
        tr("{0}: {1}", model.geometryTool.label, error ?: model.geometry.hint),
        Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
        color = if (error != null) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurface,
    )
}

@Composable
private fun ToolGrid(model: AppViewModel, columns: Int) {
    Column(Modifier.widthIn(max = 640.dp).padding(horizontal = 8.dp).padding(bottom = 8.dp)) {
        for (row in GeometryTool.entries.chunked(columns)) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                for (tool in row) {
                    val chosen = tool == model.geometryTool
                    Box(
                        Modifier
                            .background(
                                if (chosen) MaterialTheme.colorScheme.primaryContainer else Color.Transparent,
                                RoundedCornerShape(12.dp),
                            )
                            .semantics { selected = chosen },
                    ) {
                        IconAction(tool.icon, tool.label, onClick = { model.chooseTool(tool) })
                    }
                }
                // Keeps the columns of a shorter row in line.
                repeat(columns - row.size) { Box(Modifier.padding(24.dp)) }
            }
        }
    }
}

internal class Palette(
    val shape: Color,
    val area: Color,
    val angle: Color,
    val path: Color,
    val movable: Color,
    val fixed: Color,
    val chosen: Color,
    val paper: Color,
)

internal fun palette(ink: Ink) = Palette(
    shape = ink.curves[0],
    area = ink.curves[4],
    angle = ink.curves[2],
    path = ink.curves[3],
    movable = Color(0xFFD8402F),
    fixed = ink.soft,
    chosen = ink.curves[4],
    paper = ink.paper,
)

@Composable
private fun GeometryCanvas(model: AppViewModel) {
    val geometry = model.geometry
    val scheme = MaterialTheme.colorScheme
    val palette = palette(ink())
    val density = LocalDensity.current
    val measurer = rememberTextMeasurer(cacheSize = 64)
    val small = MaterialTheme.typography.labelSmall.copy(color = scheme.onSurfaceVariant)
    val label = MaterialTheme.typography.bodyMedium.copy(color = scheme.onSurface, fontWeight = FontWeight.Medium)
    Canvas(
        Modifier
            .fillMaxSize()
            .clipToBounds()
            .onSizeChanged { size ->
                if (size.width > 0 && size.height > 0) {
                    // Equal units both ways, so circles are round.
                    val v = resized(model.geometry.view, model.geometrySize, size)
                    model.geometrySize = size
                    val half = v.width / 2 * size.height / size.width
                    val middle = (v.ymin + v.ymax) / 2
                    val width = size.width / density.density
                    model.changeGeometryView(v.copy(ymin = middle - half, ymax = middle + half), width.toDouble())
                }
            }
            .semantics {
                contentDescription =
                    if (geometry.objects.isEmpty()) tr("Empty drawing")
                    else tr("Drawing: {0}", geometry.objects.joinToString { it.text })
            }
            .wheelZoom(model) { at, zoom ->
                val size = model.geometrySize
                val map = Mapping(model.geometry.view, size.width.toFloat(), size.height.toFloat())
                model.changeGeometryView(transformed(map, at, Offset.Zero, zoom))
            }
            .geometryGestures(model),
    ) {
        val map = Mapping(geometry.view, size.width, size.height)
        drawAxes(map, measurer, small, scheme.outlineVariant, scheme.outline)
        drawObjects(geometry.objects, map, palette, measurer, label)
    }
}

internal fun DrawScope.drawObjects(all: List<Drawn>, map: Mapping, palette: Palette, measurer: TextMeasurer, label: TextStyle) {
    // Points are in front, so a label never hides one.
    val (points, others) = all.partition { it.kind == DrawnKind.Point }
    for (o in others) drawObject(o, map, palette, measurer, label)
    for (o in others) o.label?.let { (x, y) ->
        note(o.text, Offset(map.px(x), map.py(y)), palette, measurer, label)
    }
    for (o in points) drawObject(o, map, palette, measurer, label)
}

private fun DrawScope.drawObject(o: Drawn, map: Mapping, p: Palette, measurer: TextMeasurer, label: TextStyle) {
    fun at(i: Int) = o.points[i].let { (x, y) -> Offset(map.px(x), map.py(y)) }
    val width = (if (o.chosen) 4f else 2.5f).dp.toPx()
    val color = if (o.chosen) p.chosen else p.shape
    when (o.kind) {
        DrawnKind.Line -> drawLine(color, at(0), at(1), width, StrokeCap.Round)
        DrawnKind.Circle ->
            drawCircle(color, (o.radius / map.view.width * size.width).toFloat(), at(0), style = Stroke(width))
        DrawnKind.Polygon -> {
            val path = Path().apply {
                for (i in o.points.indices) at(i).let { if (i == 0) moveTo(it.x, it.y) else lineTo(it.x, it.y) }
                close()
            }
            drawPath(path, p.area.copy(alpha = 0.2f))
            drawPath(path, color, style = Stroke(width, join = StrokeJoin.Round))
        }
        DrawnKind.Point -> {
            val c = at(0)
            val radius = (if (o.movable) 6f else 4.5f).dp.toPx()
            drawCircle(if (o.chosen) p.chosen else p.paper, radius + (if (o.chosen) 4 else 2).dp.toPx(), c)
            drawCircle(if (o.movable) p.movable else p.fixed, radius, c)
            drawText(measurer.measure(o.name, label), topLeft = c + Offset(8.dp.toPx(), -24.dp.toPx()))
        }
        DrawnKind.Text -> Unit
        DrawnKind.Path -> {
            val path = Path()
            for (piece in o.pieces) for (i in piece.indices step 2) {
                val x = map.px(piece[i])
                val y = map.py(piece[i + 1])
                if (i == 0) path.moveTo(x, y) else path.lineTo(x, y)
            }
            drawPath(path, if (o.chosen) p.chosen else p.path, style = Stroke(width, cap = StrokeCap.Round, join = StrokeJoin.Round))
        }
        DrawnKind.Angle -> angle(at(0), at(1), at(2), o.text.substringAfterLast(' ') == "90°", p.angle)
    }
}

/** Text on a background, so lines don't run through it. */
private fun DrawScope.note(text: String, center: Offset, p: Palette, measurer: TextMeasurer, label: TextStyle) {
    val measured = measurer.measure(text, label)
    val pad = 4.dp.toPx()
    val corner = center - Offset(measured.size.width / 2f, measured.size.height / 2f)
    drawRoundRect(
        p.paper.copy(alpha = 0.85f),
        corner - Offset(pad, 0f),
        Size(measured.size.width + 2 * pad, measured.size.height.toFloat()),
        CornerRadius(pad),
    )
    drawText(measured, topLeft = corner)
}

private fun DrawScope.angle(a: Offset, corner: Offset, c: Offset, right: Boolean, color: Color) {
    val radius = 26.dp.toPx()
    val stroke = Stroke(2.dp.toPx())
    if (right) {
        fun arm(to: Offset) = (to - corner) / (to - corner).getDistance() * (radius * 0.6f)
        val u = corner + arm(a)
        val v = corner + arm(c)
        val square = Path().apply {
            moveTo(u.x, u.y)
            lineTo(u.x + v.x - corner.x, u.y + v.y - corner.y)
            lineTo(v.x, v.y)
        }
        drawPath(square, color, style = stroke)
        return
    }
    fun direction(to: Offset) = (atan2(to.y - corner.y, to.x - corner.x) * 180 / PI).toFloat()
    val from = direction(a)
    var sweep = direction(c) - from
    if (sweep > 180) sweep -= 360
    if (sweep < -180) sweep += 360
    val box = Size(2 * radius, 2 * radius)
    val topLeft = corner - Offset(radius, radius)
    drawArc(color.copy(alpha = 0.2f), from, sweep, true, topLeft, box)
    drawArc(color, from, sweep, false, topLeft, box, style = stroke)
}

/**
 * A tap uses the tool. A drag moves what is under the finger, or else the
 * background; two fingers zoom, and so does a double tap with the Move tool.
 */
private fun Modifier.geometryGestures(model: AppViewModel) = pointerInput(model) {
    val reach = 22.dp.toPx()
    val spacing = 72.dp.toPx()
    coroutineScope {
        val oneFinger = OneFingerZoom(this)
        awaitEachGesture {
            val down = awaitFirstDown()
            fun map() = Mapping(model.geometry.view, size.width.toFloat(), size.height.toFloat())
            fun touch(at: Offset): Touch {
                val m = map()
                val marks = ticks(m.view.xmin, m.view.xmax, (size.width / spacing).toInt())
                val grid = if (marks.size > 1) marks[1].value - marks[0].value else 0.0
                return Touch(m.x(at.x), m.y(at.y), reach / size.width * m.view.width, grid)
            }
            oneFinger.touched()
            if (isSecondTap(oneFinger, down)) {
                zoomAfter(oneFinger, down) { model.changeGeometryView(transformed(map(), down.position, Offset.Zero, it)) }
                return@awaitEachGesture
            }
            var moved = false
            var grabbed: Long? = null
            do {
                val event = awaitPointerEvent()
                val fingers = event.changes.count { it.pressed }
                val finger = event.changes.first().position
                val travelled = finger - down.position
                val starting = !moved && fingers == 1 && travelled.getDistance() > viewConfiguration.touchSlop
                if (starting) grabbed = model.grabGeometry(touch(down.position))
                if (fingers >= 2) grabbed = null
                if (fingers >= 2 || starting) moved = true
                if (moved && fingers > 0) {
                    val pan = if (starting) travelled else event.calculatePan()
                    val target = grabbed
                    val m = map()
                    if (target != null) {
                        val dx = pan.x / m.width * m.view.width
                        val dy = -pan.y / m.height * m.view.height
                        if (pan != Offset.Zero) model.dragGeometry(target, touch(finger), dx, dy)
                    } else {
                        val zoom = event.calculateZoom()
                        if (pan != Offset.Zero || zoom != 1f) {
                            val center = event.calculateCentroid(useCurrent = false)
                            model.changeGeometryView(transformed(m, center, pan, zoom))
                        }
                    }
                    event.changes.forEach { if (it.positionChanged()) it.consume() }
                }
            } while (event.changes.any { it.pressed })
            if (!moved) {
                model.tapGeometry(touch(down.position))
                // With the other tools, every tap counts.
                if (model.geometryTool == GeometryTool.Move) {
                    oneFinger.tapped(down, currentEvent)
                }
            }
        }
    }
}
