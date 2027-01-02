package io.github.g42l.mathelier.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.g42l.mathelier.core.BoxPlot
import io.github.g42l.mathelier.core.ColumnBox
import io.github.g42l.mathelier.core.Model
import io.github.g42l.mathelier.core.Statistics
import io.github.g42l.mathelier.core.tr
import io.github.g42l.mathelier.core.word
import io.github.g42l.mathelier.math.MathText
import java.util.Locale
import kotlin.math.abs

private enum class Part(private val english: String) {
    Columns(word("Columns")), Compare(word("Compare")), Distributions(word("Distributions")), Tests(word("Tests"));

    val label get() = tr(english)
}

@Composable
fun StatisticsScreen(model: AppViewModel) {
    val usable = model.table.indices.filter { model.table[it].numbers > 0 }
    var chosen by rememberSaveable { mutableIntStateOf(-1) }
    var other by rememberSaveable { mutableIntStateOf(-1) }
    val column = if (chosen in usable) chosen else usable.firstOrNull()
    val against = other.takeIf { it in usable && it != column }

    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            IconAction(MathelierIcons.Back, tr("Back to the table"), onClick = { model.showStatistics = false })
            Title(tr("Statistics"))
        }
        var part by rememberSaveable { mutableStateOf(if (usable.isEmpty()) Part.Distributions else Part.Columns) }
        Options(Part.entries, part, { it.label }) { part = it }
        if (part == Part.Distributions) {
            Distributions(model)
            return@Column
        }
        if (part == Part.Tests) {
            Tests(model)
            return@Column
        }
        if (column == null) {
            Text(tr("Type some numbers in the table first."))
            return@Column
        }
        if (part == Part.Compare) {
            SideBySide(model, usable)
            return@Column
        }
        Choice(tr("Column"), usable, column, model) { chosen = it }
        var howOften by rememberSaveable { mutableIntStateOf(-1) }
        val counts = howOften.takeIf { it in usable && it != column }
        if (usable.size > 1) {
            Row(
                Modifier.horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(tr("How often:"))
                FilterChip(counts == null, onClick = { howOften = -1 }, label = { Text(tr("Each once")) })
                for (c in usable - column) FilterChip(c == counts, onClick = { howOften = c }, label = { Text(model.table[c].title) })
            }
        }
        // A width suits one column only.
        var width by rememberSaveable(column) { mutableStateOf("") }
        val usual = remember(model.document, model.table, column, counts) { model.statistics(column, counts) }
        val answer = if (width.isBlank()) usual else remember(model.document, model.table, column, counts, width) { model.statistics(column, counts, width) }
        answer.value?.let { Distribution(it, model.table[column].title) }
        answer.problem?.let { Text(it, color = MaterialTheme.colorScheme.error) }
        usual.value?.let { stats ->
            Fields(Triple(tr("Bar width"), width) { width = it }, hint = plain(stats.histogram.width))
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                stats.lines.forEach { (name, value) ->
                    Row {
                        Text(name, Modifier.weight(1f), color = MaterialTheme.colorScheme.onSurfaceVariant)
                        Text(value, fontFamily = FontFamily.Monospace)
                    }
                }
            }
        }
        if (usable.size > 1) {
            HorizontalDivider()
            Text(tr("Relationship"), style = MaterialTheme.typography.titleMedium)
            Text(
                tr("{0} is x. Choose y:", model.table[column].title),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Choice(null, usable - column, against, model) { other = it }
            if (against != null) Relationship(column, against, model)
        }
        model.tableError?.let { Text(it, color = MaterialTheme.colorScheme.error) }
    }
}

@Composable
private fun Choice(label: String?, columns: List<Int>, chosen: Int?, model: AppViewModel, onChoose: (Int) -> Unit) {
    Row(
        Modifier.horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        label?.let { Text(it) }
        columns.forEach { c ->
            FilterChip(selected = c == chosen, onClick = { onChoose(c) }, label = { Text(model.table[c].title) })
        }
    }
}

@Composable
private fun Relationship(x: Int, y: Int, model: AppViewModel) {
    var kind by rememberSaveable { mutableStateOf(Model.Linear) }
    Row(
        Modifier.horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Model.entries.forEach {
            FilterChip(selected = it == kind, onClick = { kind = it }, label = { Text(it.label) })
        }
    }
    val result = remember(model.document, model.table, x, y, kind) { model.compare(x, y, kind) }
    val expr = result.expr
    if (expr != null) {
        val short = result.short ?: expr
        Row(Modifier.horizontalScroll(rememberScrollState()), verticalAlignment = Alignment.CenterVertically) {
            MathText(model.formula("y=$short"), "y = $short", fontSize = 20.sp)
        }
        val quality = listOfNotNull(result.r2?.let { "R² = $it" }, result.r?.let { "r = $it" })
        if (quality.isNotEmpty()) Text(quality.joinToString("     "), fontFamily = FontFamily.Monospace)
    } else {
        Text(result.error.orEmpty(), color = MaterialTheme.colorScheme.error)
    }
    Button(
        onClick = { model.showData(x, y, if (expr == null) null else kind) },
        enabled = result.points.isNotEmpty(),
    ) {
        SmallIcon(MathelierIcons.Plot, null)
        Spacer(Modifier.width(8.dp))
        Text(if (expr == null) tr("Show points on the graph") else tr("Show on the graph"))
    }
    if (expr != null) {
        Predict(x, y, kind, model)
        Text(tr("Residuals"), style = MaterialTheme.typography.titleMedium)
        Residuals(result.residuals, curveColor(y))
        Text(
            tr("How far each point lies above or below the curve. Without a pattern, the curve suits the data. With one, another curve may suit it better."),
            Modifier.padding(bottom = 16.dp),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

/** Reads the fitted curve in both directions. */
@Composable
private fun Predict(x: Int, y: Int, kind: Model, model: AppViewModel) {
    var atX by rememberSaveable { mutableStateOf("") }
    var atY by rememberSaveable { mutableStateOf("") }
    Text(tr("Predict"), style = MaterialTheme.typography.titleMedium)
    Fields(Triple("x", atX) { atX = it }, Triple("y", atY) { atY = it })
    val answers = listOf(atX to false, atY to true).filter { it.first.isNotBlank() }.map { (at, back) ->
        Triple(at, back, remember(model.document, model.table, x, y, kind, at, back) { model.predict(x, y, kind, at, back) })
    }
    for ((at, back, answer) in answers) {
        Problem(answer.problem)
        val values = answer.value?.values ?: continue
        val label = if (back) tr("x where y = {0}", at.trim()) else tr("y at x = {0}", at.trim())
        Lines(values.mapIndexed { i, value -> (if (i == 0) label else "") to value })
    }
    if (answers.any { it.third.value?.beyond == true }) Problem(tr("This goes beyond the data, so it is only a guess."))
}

@Composable
private fun Residuals(points: List<Pair<Double, Double>>, color: Color) {
    val line = MaterialTheme.colorScheme.onSurface
    val grid = MaterialTheme.colorScheme.outlineVariant
    val measurer = rememberTextMeasurer()
    val style = MaterialTheme.typography.labelSmall.copy(color = MaterialTheme.colorScheme.onSurfaceVariant)
    val most = points.maxOfOrNull { abs(it.second) } ?: return
    val spoken = tr("Residuals of {0} points, up to {1}", points.size, "%.3g".format(Locale.ROOT, most))
    Canvas(Modifier.fillMaxWidth().height(170.dp).semantics { contentDescription = spoken }) {
        // The same distance above and below, so that the middle is the curve.
        val reach = if (most > 0) 1.1 * most else 1.0
        val base = size.height - 28.dp.toPx()
        val right = size.width - 8.dp.toPx()
        fun py(v: Double) = ((reach - v) / (2 * reach) * base).toFloat()
        val labels = ticks(-reach, reach, 4).map { it to measurer.measure(it.label, style) }
        val left = labels.maxOf { it.second.size.width } + 14.dp.toPx()
        val (min, max) = points.minOf { it.first } to points.maxOf { it.first }
        val space = if (max > min) 0.03 * (max - min) else 1.0
        val (low, high) = min - space to max + space
        fun px(v: Double) = left + ((v - low) / (high - low) * (right - left)).toFloat()
        for ((tick, text) in labels) {
            drawLine(grid, Offset(left, py(tick.value)), Offset(right, py(tick.value)), 1.dp.toPx())
            val top = (py(tick.value) - text.size.height / 2f).coerceIn(0f, base - text.size.height)
            drawText(text, topLeft = Offset(left - text.size.width - 6.dp.toPx(), top))
        }
        drawLine(line, Offset(left, py(0.0)), Offset(right, py(0.0)), 1.5.dp.toPx())
        for ((x, y) in points) drawCircle(color, 3.5.dp.toPx(), Offset(px(x), py(y)))
        scale(low, high, left, right, base, grid, measurer, style, ::px)
    }
}

/** A histogram above a box plot, on the same scale. */
@Composable
private fun Distribution(stats: Statistics, title: String) {
    val bar = curveColor(0)
    val ink = MaterialTheme.colorScheme.onSurface
    val paper = MaterialTheme.colorScheme.surface
    val grid = MaterialTheme.colorScheme.outlineVariant
    val measurer = rememberTextMeasurer()
    val style = MaterialTheme.typography.labelSmall.copy(color = MaterialTheme.colorScheme.onSurfaceVariant)
    val bars = stats.histogram
    val box = stats.box
    val median = stats.lines.first { it.first == tr("Median") }.second
    Canvas(
        Modifier.fillMaxWidth().height(230.dp).semantics {
            contentDescription = tr("Histogram and box plot of {0}: {1} values per bar, median {2}", title, bars.counts.joinToString(), median)
        },
    ) {
        val left = 28.dp.toPx()
        val right = size.width - 12.dp.toPx()
        val top = 10.dp.toPx()
        val base = size.height * 0.62f
        val low = bars.start
        val high = bars.start + bars.width * bars.counts.size
        fun px(v: Double) = left + ((v - low) / (high - low) * (right - left)).toFloat()

        val most = bars.counts.max()
        for (t in ticks(0.0, most.toDouble(), 3)) {
            if (t.value % 1.0 != 0.0) continue
            val y = base - (t.value / most).toFloat() * (base - top)
            drawLine(grid, Offset(left, y), Offset(right, y), 1.dp.toPx())
            val text = measurer.measure(t.label, style)
            drawText(text, topLeft = Offset(left - text.size.width - 6.dp.toPx(), y - text.size.height / 2f))
        }
        bars.counts.forEachIndexed { i, count ->
            val x0 = px(low + i * bars.width) + 1.dp.toPx()
            val x1 = px(low + (i + 1) * bars.width) - 1.dp.toPx()
            val height = count.toFloat() / most * (base - top)
            drawRect(bar, Offset(x0, base - height), Size(maxOf(x1 - x0, 1f), height))
        }

        // Box plot
        val y = base + 34.dp.toPx()
        val half = 14.dp.toPx()
        boxPlot(box, y, half, bar, ink, paper, ::px)

        scale(low, high, left, right, y + half + 12.dp.toPx(), grid, measurer, style, ::px)
    }
}

/** What belongs to the numbers from [low] to [high], below a picture. */
private fun DrawScope.scale(
    low: Double, high: Double, left: Float, right: Float, axis: Float,
    color: Color, measurer: TextMeasurer, style: TextStyle, px: (Double) -> Float,
) {
    drawLine(color, Offset(left, axis), Offset(right, axis), 1.dp.toPx())
    for (t in ticks(low, high, 5)) {
        val text = measurer.measure(t.label, style)
        val x = (px(t.value) - text.size.width / 2f).coerceIn(0f, size.width - text.size.width)
        drawLine(color, Offset(px(t.value), axis), Offset(px(t.value), axis + 4.dp.toPx()), 1.dp.toPx())
        drawText(text, topLeft = Offset(x, axis + 6.dp.toPx()))
    }
}

private fun DrawScope.boxPlot(box: BoxPlot, y: Float, half: Float, color: Color, ink: Color, paper: Color, px: (Double) -> Float) {
    val line = 1.5.dp.toPx()
    drawLine(ink, Offset(px(box.low), y), Offset(px(box.q1), y), line)
    drawLine(ink, Offset(px(box.q3), y), Offset(px(box.high), y), line)
    for (end in listOf(box.low, box.high)) {
        drawLine(ink, Offset(px(end), y - half / 2), Offset(px(end), y + half / 2), line)
    }
    val boxWidth = maxOf(px(box.q3) - px(box.q1), line)
    drawRect(color.copy(alpha = 0.25f), Offset(px(box.q1), y - half), Size(boxWidth, 2 * half))
    for (edge in listOf(box.q1, box.q3)) {
        drawLine(ink, Offset(px(edge), y - half), Offset(px(edge), y + half), line)
    }
    drawLine(ink, Offset(px(box.q1), y - half), Offset(px(box.q3), y - half), line)
    drawLine(ink, Offset(px(box.q1), y + half), Offset(px(box.q3), y + half), line)
    drawLine(ink, Offset(px(box.median), y - half), Offset(px(box.median), y + half), 2 * line)
    for (o in box.outliers) {
        drawCircle(ink, 4.dp.toPx(), Offset(px(o), y))
        drawCircle(paper, 2.5.dp.toPx(), Offset(px(o), y))
    }
}

private fun plain(v: Double) = v.toBigDecimal().stripTrailingZeros().toPlainString()

private enum class Shape(private val english: String) {
    Box(word("Box")), Violin(word("Violin"));

    val label get() = tr(english)
}

/** Several columns below each other, on the same scale. */
@Composable
private fun SideBySide(model: AppViewModel, usable: List<Int>) {
    // Those that somebody took away, so that new columns appear by themselves.
    var without by rememberSaveable { mutableStateOf(ArrayList<Int>()) }
    var shape by rememberSaveable { mutableStateOf(Shape.Box) }
    val columns = usable - without.toSet()
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        for (c in usable) {
            FilterChip(
                c in columns,
                onClick = { without = ArrayList(if (c in columns) without + c else without - c) },
                label = { Text(model.table[c].title) },
            )
        }
    }
    val boxes = remember(model.document, model.table, columns) { model.boxes(columns) }
    if (boxes.isEmpty()) {
        Text(tr("Choose at least one column"))
        return
    }
    Toggle(Shape.entries, shape, { it.label }, { shape = it }, modifier = Modifier)
    Boxes(boxes, model, shape)
    if (shape == Shape.Violin) {
        Text(
            tr("The wider a violin, the more values are there. Its smooth shape is a guess, so columns with fewer than 20 values keep their box."),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
    Facts(listOf("", tr("Count"), tr("Mean"), tr("Median"), "s"), heading = true)
    for (b in boxes) Facts(listOf(model.table[b.column].title, b.n, b.mean, b.median, b.sd ?: "–"), heading = false)
    Spacer(Modifier.height(16.dp))
}

@Composable
private fun Facts(cells: List<String>, heading: Boolean) {
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        cells.forEachIndexed { i, cell ->
            Text(
                cell,
                Modifier.weight(1f),
                color = if (heading || i == 0) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
                fontFamily = if (heading || i == 0) null else FontFamily.Monospace,
                textAlign = if (i == 0) TextAlign.Start else TextAlign.End,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                style = MaterialTheme.typography.bodyMedium,
            )
        }
    }
}

@Composable
private fun Boxes(boxes: List<ColumnBox>, model: AppViewModel, shape: Shape) {
    val ink = MaterialTheme.colorScheme.onSurface
    val paper = MaterialTheme.colorScheme.surface
    val grid = MaterialTheme.colorScheme.outlineVariant
    val measurer = rememberTextMeasurer()
    val style = MaterialTheme.typography.labelSmall.copy(color = MaterialTheme.colorScheme.onSurfaceVariant)
    val colors = boxes.map { curveColor(it.column) }
    val names = boxes.map { model.table[it.column].title }
    val spoken = boxes.indices.joinToString("; ") { tr("{0}: median {1}, from {2} to {3}", names[it], boxes[it].median, plain(boxes[it].min), plain(boxes[it].max)) }
    Canvas(Modifier.fillMaxWidth().height(72.dp * boxes.size + 32.dp).semantics { contentDescription = spoken }) {
        val row = 72.dp.toPx()
        val left = 8.dp.toPx()
        val right = size.width - 8.dp.toPx()
        val (min, max) = boxes.minOf { it.min } to boxes.maxOf { it.max }
        // The same number everywhere still needs a scale.
        val space = if (max > min) 0.03 * (max - min) else 1.0
        val (low, high) = min - space to max + space
        fun px(v: Double) = left + ((v - low) / (high - low) * (right - left)).toFloat()
        for (t in ticks(low, high, 5)) drawLine(grid, Offset(px(t.value), 0f), Offset(px(t.value), row * boxes.size), 1.dp.toPx())
        boxes.forEachIndexed { i, b ->
            val y = row * i + 44.dp.toPx()
            val name = measurer.measure(names[i], style.copy(color = ink), maxLines = 1, overflow = TextOverflow.Ellipsis)
            val corner = Offset(left, row * i + 4.dp.toPx())
            // So that no line of the scale runs through it.
            drawRect(paper, corner, Size(name.size.width.toFloat(), name.size.height.toFloat()))
            drawText(name, topLeft = corner)
            val violin = b.violin.takeIf { shape == Shape.Violin }
            if (violin == null) boxPlot(b.box, y, 13.dp.toPx(), colors[i], ink, paper, ::px)
            else violin(violin, b.box, y, 20.dp.toPx(), colors[i], ink, paper, ::px)
        }
        scale(low, high, left, right, row * boxes.size, grid, measurer, style, ::px)
    }
}

/** With the quartiles as a thick line inside, and the median as a dot. */
private fun DrawScope.violin(
    shape: List<Pair<Double, Double>>, box: BoxPlot, y: Float, half: Float, color: Color, ink: Color, paper: Color, px: (Double) -> Float,
) {
    val path = Path()
    shape.forEachIndexed { i, (x, d) -> if (i == 0) path.moveTo(px(x), y - half * d.toFloat()) else path.lineTo(px(x), y - half * d.toFloat()) }
    for ((x, d) in shape.asReversed()) path.lineTo(px(x), y + half * d.toFloat())
    path.close()
    drawPath(path, color.copy(alpha = 0.3f))
    drawPath(path, color, style = Stroke(1.5.dp.toPx()))
    drawLine(ink, Offset(px(box.low), y), Offset(px(box.high), y), 1.5.dp.toPx())
    drawLine(ink, Offset(px(box.q1), y), Offset(px(box.q3), y), 7.dp.toPx(), StrokeCap.Round)
    drawCircle(paper, 2.5.dp.toPx(), Offset(px(box.median), y))
}
