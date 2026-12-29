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
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.g42l.mathelier.core.Model
import io.github.g42l.mathelier.core.Statistics
import io.github.g42l.mathelier.core.tr
import io.github.g42l.mathelier.core.word
import io.github.g42l.mathelier.math.MathText

private enum class Part(private val english: String) {
    Columns(word("Columns")), Distributions(word("Distributions")), Tests(word("Tests"));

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
            Text(tr("Statistics"), style = MaterialTheme.typography.titleLarge)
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
        Choice(tr("Column"), usable, column, model) { chosen = it }
        model.statistics(column)?.let { stats ->
            Distribution(stats, model.table[column].title)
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
        Row(Modifier.horizontalScroll(rememberScrollState()), verticalAlignment = Alignment.CenterVertically) {
            MathText(model.formula("y=$expr"), "y = $expr", fontSize = 20.sp)
        }
        val quality = listOfNotNull(result.r2?.let { "R² = $it" }, result.r?.let { "r = $it" })
        if (quality.isNotEmpty()) Text(quality.joinToString("     "), fontFamily = FontFamily.Monospace)
    } else {
        Text(result.error.orEmpty(), color = MaterialTheme.colorScheme.error)
    }
    Button(
        onClick = { model.showData(x, y, if (expr == null) null else kind) },
        enabled = result.points.isNotEmpty(),
        modifier = Modifier.padding(bottom = 16.dp),
    ) {
        SmallIcon(MathelierIcons.Plot, null)
        Spacer(Modifier.width(8.dp))
        Text(if (expr == null) tr("Show points on the graph") else tr("Show on the graph"))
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
        val line = 1.5.dp.toPx()
        drawLine(ink, Offset(px(box.low), y), Offset(px(box.q1), y), line)
        drawLine(ink, Offset(px(box.q3), y), Offset(px(box.high), y), line)
        for (end in listOf(box.low, box.high)) {
            drawLine(ink, Offset(px(end), y - half / 2), Offset(px(end), y + half / 2), line)
        }
        val boxWidth = maxOf(px(box.q3) - px(box.q1), line)
        drawRect(bar.copy(alpha = 0.25f), Offset(px(box.q1), y - half), Size(boxWidth, 2 * half))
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

        val axis = y + half + 12.dp.toPx()
        drawLine(grid, Offset(left, axis), Offset(right, axis), 1.dp.toPx())
        for (t in ticks(low, high, 5)) {
            val text = measurer.measure(t.label, style)
            val x = (px(t.value) - text.size.width / 2f).coerceIn(0f, size.width - text.size.width)
            drawLine(grid, Offset(px(t.value), axis), Offset(px(t.value), axis + 4.dp.toPx()), 1.dp.toPx())
            drawText(text, topLeft = Offset(x, axis + 6.dp.toPx()))
        }
    }
}
