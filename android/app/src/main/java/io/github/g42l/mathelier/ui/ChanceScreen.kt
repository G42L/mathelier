package io.github.g42l.mathelier.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import io.github.g42l.mathelier.core.Chance
import io.github.g42l.mathelier.core.Family
import io.github.g42l.mathelier.core.Inference
import io.github.g42l.mathelier.core.Procedure
import io.github.g42l.mathelier.core.Sample
import io.github.g42l.mathelier.core.Side
import io.github.g42l.mathelier.core.tr

/** One of several, in a row that scrolls. */
@Composable
internal fun <T> Options(all: List<T>, chosen: T?, label: (T) -> String, onChoose: (T) -> Unit) {
    Row(
        Modifier.horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        for (one in all) FilterChip(one == chosen, onClick = { onChoose(one) }, label = { Text(label(one)) })
    }
}

/** Small fields for numbers, side by side. */
@Composable
internal fun Fields(vararg fields: Triple<String, String, (String) -> Unit>, hint: String = "") {
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        for ((label, value, onChange) in fields) {
            OutlinedTextField(
                value = value,
                onValueChange = onChange,
                modifier = Modifier.weight(1f),
                label = { Text(label) },
                placeholder = { Text(hint) },
                singleLine = true,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal, imeAction = ImeAction.Next),
            )
        }
    }
}

@Composable
internal fun Lines(lines: List<Pair<String, String?>>) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        for ((name, value) in lines) {
            if (value == null) continue
            Row {
                Text(name, Modifier.weight(1f), color = MaterialTheme.colorScheme.onSurfaceVariant)
                Text(value, fontFamily = FontFamily.Monospace)
            }
        }
    }
}

@Composable
internal fun Problem(text: String?) {
    if (text != null) Text(text, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

private fun interval(from: String?, to: String?) = when {
    from == null && to == null -> tr("any X")
    from == null -> "X ≤ $to"
    to == null -> "X ≥ $from"
    else -> "$from ≤ X ≤ $to"
}

/** Probabilities of intervals, and intervals with a probability. */
@Composable
internal fun Distributions(model: AppViewModel) {
    var family by rememberSaveable { mutableStateOf(Family.Normal) }
    var params by rememberSaveable(family) { mutableStateOf(ArrayList(family.usual)) }
    var search by rememberSaveable { mutableStateOf(false) }
    var from by rememberSaveable { mutableStateOf("") }
    var to by rememberSaveable { mutableStateOf("1") }
    var area by rememberSaveable { mutableStateOf("0.95") }
    var side by rememberSaveable { mutableStateOf(Side.Both) }

    Options(Family.entries, family, { it.label }) { family = it }
    Fields(
        *family.names.mapIndexed { i, name ->
            Triple(name, params[i]) { new: String -> params = ArrayList(params).also { it[i] = new } }
        }.toTypedArray(),
    )
    Options(listOf(false, true), search, { if (it) tr("Find an interval") else tr("Find a probability") }) { search = it }
    if (search) {
        Fields(Triple(tr("Probability"), area) { new: String -> area = new })
        Options(Side.entries, side, {
            when (it) {
                Side.Less -> tr("On the left")
                Side.Both -> tr("In the middle")
                Side.Greater -> tr("On the right")
            }
        }) { side = it }
    } else {
        Fields(
            Triple(tr("From"), from) { new: String -> from = new },
            Triple(tr("To"), to) { new: String -> to = new },
            hint = "∞",
        )
    }
    val answer = remember(model.document, family, params, search, from, to, area, side) {
        if (search) model.quantile(family, params, area, side) else model.chance(family, params, from, to)
    }
    Problem(answer.problem)
    val chance = answer.value ?: return
    Text(
        "P(${interval(chance.from, chance.to)}) = ${chance.probability}",
        style = MaterialTheme.typography.titleLarge,
    )
    ChancePicture(chance)
    Lines(listOf(tr("Mean") to chance.mean, tr("Standard deviation") to chance.sd))
}

/** The curve or bars of a distribution, with the areas that count shaded. */
@Composable
private fun ChancePicture(chance: Chance) {
    val color = curveColor(0)
    val grid = MaterialTheme.colorScheme.outlineVariant
    val axis = MaterialTheme.colorScheme.outline
    val measurer = rememberTextMeasurer()
    val style = MaterialTheme.typography.labelSmall.copy(color = MaterialTheme.colorScheme.onSurfaceVariant)
    Canvas(
        Modifier.fillMaxWidth().height(190.dp).semantics {
            contentDescription = tr("Distribution with a shaded area of {0}", chance.probability)
        },
    ) {
        val points = chance.points
        // Bars stand around their whole number.
        val half = if (chance.discrete) (points.getOrNull(1)?.let { it.first - points[0].first } ?: 1.0) / 2 else 0.0
        val low = chance.low - half
        val high = chance.high + half
        val base = size.height - 24.dp.toPx()
        val top = 8.dp.toPx()
        fun px(x: Double) = ((x - low) / (high - low) * size.width).toFloat().coerceIn(-size.width, 2 * size.width)
        fun py(y: Double) = (base - y / chance.top * (base - top)).toFloat().coerceAtLeast(-size.height)

        for (t in ticks(low, high, (size.width / 64.dp.toPx()).toInt())) {
            drawLine(grid, Offset(px(t.value), top), Offset(px(t.value), base), 1.dp.toPx())
            val text = measurer.measure(t.label, style)
            val x = (px(t.value) - text.size.width / 2f).coerceIn(0f, size.width - text.size.width)
            drawText(text, topLeft = Offset(x, base + 5.dp.toPx()))
        }
        clipRect(0f, 0f, size.width, base) {
            if (chance.discrete) {
                val gap = if (px(2 * half) - px(0.0) > 6.dp.toPx()) 1.dp.toPx() else 0f
                for ((k, p) in points) {
                    val inside = chance.areas.any { (from, to) -> (from == null || k >= from) && (to == null || k <= to) }
                    val left = px(k - half) + gap
                    val width = maxOf(px(k + half) - gap - left, 1f)
                    drawRect(color.copy(alpha = if (inside) 1f else 0.25f), Offset(left, py(p)), Size(width, base - py(p)))
                }
            } else {
                val curve = Path()
                points.forEachIndexed { i, (x, y) ->
                    val height = if (y.isFinite()) py(y) else -size.height
                    if (i == 0) curve.moveTo(px(x), height) else curve.lineTo(px(x), height)
                }
                val filled = Path().apply {
                    addPath(curve)
                    lineTo(px(points.last().first), base)
                    lineTo(px(points.first().first), base)
                    close()
                }
                for ((from, to) in chance.areas) {
                    val left = if (from == null) 0f else px(from).coerceIn(0f, size.width)
                    val right = if (to == null) size.width else px(to).coerceIn(0f, size.width)
                    if (right > left) clipRect(left, 0f, right, base) { drawPath(filled, color.copy(alpha = 0.4f)) }
                }
                drawPath(curve, color, style = Stroke(2.dp.toPx()))
            }
        }
        drawLine(axis, Offset(0f, base), Offset(size.width, base), 1.dp.toPx())
    }
}

/** What a hypothesis is about, and what it says. */
private val Procedure.hypothesis
    get() = when (this) {
        Procedure.Mean -> tr("The mean is")
        Procedure.TwoMeans -> tr("The means differ by (first − second)")
        Procedure.Paired -> tr("The first is larger than the second, on average by")
        Procedure.Proportion -> tr("The proportion is")
        Procedure.TwoProportions -> tr("Both proportions are the same.")
        Procedure.Independence -> tr("Rows and columns have nothing to do with each other.")
        Procedure.Goodness -> tr("The counts follow the expected ones.")
        Procedure.Correlation -> tr("There is no linear relationship.")
    }

/** Hypothesis tests, always with a confidence interval if there is one. */
@Composable
internal fun Tests(model: AppViewModel) {
    var procedure by rememberSaveable { mutableStateOf(Procedure.Mean) }
    var supposed by rememberSaveable(procedure) { mutableStateOf(if (procedure == Procedure.Proportion) "0.5" else "0") }
    var sigma by rememberSaveable { mutableStateOf("") }
    var side by rememberSaveable { mutableStateOf(Side.Both) }
    var level by rememberSaveable { mutableStateOf("95") }
    var chosen by rememberSaveable { mutableStateOf(ArrayList<Int>()) }

    val columns = model.table.indices.filter { model.table[it].numbers > 0 }
    val title = { c: Int -> model.table[c].title }
    Options(Procedure.entries, procedure, { it.label }) { procedure = it }

    val samples = mutableListOf<Sample>()
    val counts = mutableListOf<Pair<String, String>>()
    var used = emptyList<Int>()
    when (procedure) {
        Procedure.Mean -> samples += sampleInput(model, null, columns)
        Procedure.TwoMeans -> {
            samples += sampleInput(model, tr("First sample"), columns)
            samples += sampleInput(model, tr("Second sample"), columns)
        }
        Procedure.Proportion -> counts += countInput(null)
        Procedure.TwoProportions -> {
            counts += countInput(tr("First sample"))
            counts += countInput(tr("Second sample"))
        }
        Procedure.Independence -> {
            used = chosen.filter { it in columns }.sorted()
            Text(tr("Columns of the table of counts:"))
            if (columns.isEmpty()) Problem(tr("Type the counts in the table first."))
            Row(
                Modifier.horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                for (c in columns) {
                    FilterChip(
                        c in used,
                        onClick = { chosen = ArrayList(if (c in used) used - c else used + c) },
                        label = { Text(title(c)) },
                    )
                }
            }
        }
        Procedure.Paired, Procedure.Goodness, Procedure.Correlation -> {
            var first by rememberSaveable { mutableStateOf(0) }
            var second by rememberSaveable { mutableStateOf(1) }
            val (a, b) = when (procedure) {
                Procedure.Goodness -> tr("Counts:") to tr("Expected counts or proportions:")
                Procedure.Correlation -> "x:" to "y:"
                else -> tr("First:") to tr("Second:")
            }
            if (columns.size < 2) Problem(tr("Type two columns of numbers in the table first."))
            Text(a)
            Options(columns, first, title) { first = it }
            Text(b)
            Options(columns, second, title) { second = it }
            used = listOf(first, second).filter { it in columns }
        }
    }

    HorizontalDivider()
    Text(tr("Hypothesis: {0}", procedure.hypothesis))
    val asksValue = procedure in listOf(Procedure.Mean, Procedure.TwoMeans, Procedure.Paired, Procedure.Proportion)
    val directed = procedure != Procedure.Independence && procedure != Procedure.Goodness
    Fields(
        *listOfNotNull(
            Triple(tr("Value"), supposed) { new: String -> supposed = new }.takeIf { asksValue },
            Triple(tr("σ, if known"), sigma) { new: String -> sigma = new }.takeIf { procedure == Procedure.Mean },
            Triple(tr("Confidence %"), level) { new: String -> level = new },
        ).toTypedArray(),
    )
    if (directed) {
        Text(tr("Look for evidence that it is"))
        Options(Side.entries, side, {
            when (it) {
                Side.Less -> tr("Less")
                Side.Both -> tr("Different")
                Side.Greater -> tr("More")
            }
        }) { side = it }
    }

    val wanted = Inference(procedure, samples, counts, used, supposed, sigma, side, level)
    val answer = remember(model.document, model.table, wanted) { model.infer(wanted) }
    Problem(answer.problem)
    val found = answer.value ?: return
    Text("p ${found.p}", style = MaterialTheme.typography.titleLarge)
    Text(found.verdict)
    found.warning?.let { Text(it, color = MaterialTheme.colorScheme.error) }
    ChancePicture(found.chance)
    Lines(found.lines)
    found.interval?.let {
        Text(it.about, style = MaterialTheme.typography.titleMedium)
        Text(tr("{0} to {1}", it.from, it.to), fontFamily = FontFamily.Monospace)
    }
}

/** A column with values, or their number, mean and standard deviation. */
@Composable
private fun sampleInput(model: AppViewModel, name: String?, columns: List<Int>): Sample {
    val first = columns.getOrNull(if (name == tr("Second sample")) 1 else 0) ?: -1
    var column by rememberSaveable(name) { mutableStateOf(first) }
    var n by rememberSaveable(name) { mutableStateOf("") }
    var mean by rememberSaveable(name) { mutableStateOf("") }
    var sd by rememberSaveable(name) { mutableStateOf("") }
    name?.let { Text(it, style = MaterialTheme.typography.titleMedium) }
    val current = if (column in columns) column else -1
    Options(columns + -1, current, { if (it < 0) tr("Type a summary") else model.table[it].title }) { column = it }
    if (current >= 0) return Sample.Column(current)
    Fields(
        Triple("n", n) { new: String -> n = new },
        Triple(tr("Mean"), mean) { new: String -> mean = new },
        Triple(tr("Std. dev."), sd) { new: String -> sd = new },
    )
    return Sample.Known(n, mean, sd)
}

@Composable
private fun countInput(name: String?): Pair<String, String> {
    var hits by rememberSaveable(name) { mutableStateOf("") }
    var n by rememberSaveable(name) { mutableStateOf("") }
    name?.let { Text(it, style = MaterialTheme.typography.titleMedium) }
    Fields(
        Triple(tr("Successes"), hits) { new: String -> hits = new },
        Triple(tr("Trials"), n) { new: String -> n = new },
    )
    return hits to n
}
