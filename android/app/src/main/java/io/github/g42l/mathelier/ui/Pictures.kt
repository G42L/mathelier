package io.github.g42l.mathelier.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.g42l.mathelier.core.NoteDrawing
import io.github.g42l.mathelier.core.NoteGraph
import io.github.g42l.mathelier.core.tr
import io.github.g42l.mathelier.math.MathText

/** The colours of graphs and drawings. */
internal class Ink(val curves: List<Color>, val paper: Color, val text: Color, val soft: Color, val grid: Color, val axis: Color) {
    fun curve(index: Int) = curves[index % curves.size]

    companion object {
        /** On white paper, whatever the phone looks like. */
        val Print = Ink(LightCurves, Color.White, Color(0xFF1B1F24), Color(0xFF55595F), Color(0xFFE2E0DA), Color(0xFF8A8778))
    }
}

@Composable
internal fun ink(): Ink {
    val scheme = MaterialTheme.colorScheme
    return Ink(List(6) { curveColor(it) }, scheme.surface, scheme.onSurface, scheme.onSurfaceVariant, scheme.outlineVariant, scheme.outline)
}

/** Text on a picture. */
private class Letters(val small: TextStyle, val label: TextStyle)

private fun letters(ink: Ink) =
    Letters(TextStyle(ink.soft, 11.sp), TextStyle(ink.text, 14.sp, FontWeight.Medium))

/** Fills the space with a graph. [paths] are for exactly that size. */
internal fun DrawScope.drawGraph(graph: NoteGraph, paths: Map<Long, CurveShape>, ink: Ink, measurer: TextMeasurer) {
    val map = Mapping(graph.view, size.width, size.height)
    drawAxes(map, measurer, letters(ink).small, ink.grid, ink.axis)
    val colors = graph.plots.associate { it.id to ink.curve(it.color) }
    drawRegions(graph.plots, paths, colors)
    graph.area?.let { shade(map, it.shade, colors[it.plot] ?: ink.axis) }
    drawCurves(map, graph.plots, paths, colors, ink.paper, graph.scatters, graph.scatters.associate { it.id to ink.curve(it.color) })
    for (f in graph.features) marker(map, f.x, f.y, ink.text, ink.paper, 5.dp.toPx())
    graph.tangent?.let {
        touching(map, it.line, it.x, ink.text)
        marker(map, it.x, it.line.y, ink.text, ink.paper, 5.dp.toPx())
    }
}

internal fun DrawScope.drawDrawing(drawing: NoteDrawing, ink: Ink, measurer: TextMeasurer) {
    val map = Mapping(drawing.view, size.width, size.height)
    val letters = letters(ink)
    drawAxes(map, measurer, letters.small, ink.grid, ink.axis)
    drawObjects(drawing.objects, map, palette(ink), measurer, letters.label)
}

internal fun AppViewModel.shapes(graph: NoteGraph, size: IntSize): Map<Long, CurveShape> =
    graph.plots.associate { it.id to toShape(curve(it.id, size.width, size.height)) }

/** Variables with their values, marked points, and the numbers of an area and a tangent. */
internal fun remarks(graph: NoteGraph): List<String> = listOf(
    graph.variables.joinToString("    ") { "${it.name} = ${it.label.replace('-', '−')}" },
    graph.features.joinToString("    ") { it.label.replace('-', '−') },
    graph.area?.let { a ->
        val size = a.size?.let { tr("Area = {0}", readable(it)) } ?: tr("There is no certain value")
        val integral = a.integral?.takeIf { it != a.size }?.let { "    ∫ = ${readable(it)}" }.orEmpty()
        "$size$integral    ${readable(a.from)} ≤ x ≤ ${readable(a.to)}"
    }.orEmpty(),
    graph.tangent?.let { tr("Tangent") + ": y = " + readable(it.line.text) }.orEmpty(),
).filter(String::isNotEmpty)

@Composable
internal fun GraphPicture(model: AppViewModel, graph: NoteGraph) {
    var size by remember { mutableStateOf(IntSize.Zero) }
    // What a function is doesn't show in the graph's own formula.
    val definitions = model.document.definitions
    val degrees = model.document.degrees
    val paths = remember(graph, definitions, degrees, size) { model.shapes(graph, size) }
    val ink = ink()
    val measurer = rememberTextMeasurer()
    val names = graph.plots.map { it.shown } + graph.scatters.map { it.title }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Canvas(Modifier.picture(graph.ratio, tr("Graph of {0}", names.joinToString())).onSizeChanged { size = it }) {
            drawGraph(graph, paths, ink, measurer)
        }
        for (plot in graph.plots) {
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(10.dp).background(ink.curve(plot.color), CircleShape))
                Column {
                    MathText(model.formula(plot.shown), plot.shown, Modifier.horizontalScroll(rememberScrollState()), fontSize = 16.sp)
                    plot.error?.let { Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall) }
                }
            }
        }
        for (line in remarks(graph)) Text(line, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
    }
}

@Composable
internal fun DrawingPicture(drawing: NoteDrawing) {
    val ink = ink()
    val measurer = rememberTextMeasurer()
    val name = tr("Drawing: {0}", drawing.objects.joinToString { it.text })
    Canvas(Modifier.picture(drawing.ratio, name)) { drawDrawing(drawing, ink, measurer) }
}

@Composable
private fun Modifier.picture(ratio: Double, name: String) = this
    // Larger ones on a tablet would only push the text away.
    .widthIn(max = 520.dp)
    .fillMaxWidth()
    .aspectRatio((1 / ratio).toFloat())
    .clip(RoundedCornerShape(8.dp))
    .background(MaterialTheme.colorScheme.surface)
    .border(1.dp, MaterialTheme.colorScheme.outlineVariant, RoundedCornerShape(8.dp))
    .padding(1.dp)
    .semantics { contentDescription = name }
