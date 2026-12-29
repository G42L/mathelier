package io.github.g42l.mathelier.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.DialogProperties
import io.github.g42l.mathelier.core.Money
import io.github.g42l.mathelier.core.PaymentLine
import io.github.g42l.mathelier.core.Plan
import io.github.g42l.mathelier.core.Purpose
import io.github.g42l.mathelier.core.Unknown
import io.github.g42l.mathelier.core.tr
import io.github.g42l.mathelier.core.word

private enum class FinancePart(private val english: String) {
    Loan(word("Loan")), Savings(word("Savings")), Rates(word("Interest rates")), Flows(word("Cash flows"));

    val label get() = tr(english)
}

private val Rhythms = listOf(
    12 to word("Monthly"), 4 to word("Quarterly"), 2 to word("Twice a year"), 1 to word("Yearly"),
    26 to word("Every two weeks"), 52 to word("Weekly"),
)
private val Additions = listOf(
    0 to word("With every payment"), 1 to word("Yearly"), 2 to word("Twice a year"), 4 to word("Quarterly"),
    12 to word("Monthly"), 365 to word("Daily"),
)

@Composable
fun FinanceScreen(model: AppViewModel) {
    var part by rememberSaveable { mutableStateOf(FinancePart.Loan) }
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            IconAction(MathelierIcons.Back, tr("Back to the table"), onClick = { model.showFinance = false })
            Text(tr("Finance"), style = MaterialTheme.typography.titleLarge)
        }
        Options(FinancePart.entries, part, { it.label }) { part = it }
        when (part) {
            FinancePart.Loan -> PlanForm(model, model.loan) { model.loan = it }
            FinancePart.Savings -> PlanForm(model, model.savings) { model.savings = it }
            FinancePart.Rates -> Rates(model)
            FinancePart.Flows -> Flows(model)
        }
    }
}

@Composable
private fun PlanForm(model: AppViewModel, plan: Plan, onChange: (Plan) -> Unit) {
    var table by remember { mutableStateOf(false) }
    Text(tr("Find:"))
    Options(Unknown.entries, plan.unknown, { it.label(plan.purpose) }) { onChange(plan.copy(unknown = it)) }
    for (pair in Unknown.entries.filter { it != plan.unknown }.chunked(2)) {
        Fields(
            *pair.map { u ->
                Triple(u.label(plan.purpose), plan.values[u].orEmpty()) { new: String ->
                    onChange(plan.copy(values = plan.values + (u to new)))
                }
            }.toTypedArray(),
        )
    }
    Text(if (plan.purpose == Purpose.Loan) tr("Payments:") else tr("Deposits:"))
    Options(Rhythms, Rhythms.find { it.first == plan.perYear }, { tr(it.second) }) { onChange(plan.copy(perYear = it.first)) }
    FilterChip(
        plan.early,
        onClick = { onChange(plan.copy(early = !plan.early)) },
        label = { Text(tr("At the start of each period")) },
    )
    Text(tr("Interest is added:"))
    Options(Additions, Additions.find { it.first == plan.compounds }, { tr(it.second) }) {
        onChange(plan.copy(compounds = it.first))
    }
    HorizontalDivider()
    val answer = remember(model.document, plan) { model.finance(plan) }
    Problem(answer.problem)
    val found = answer.value ?: return
    Result(plan.unknown.label(plan.purpose), found)
    if (found.points.isNotEmpty()) {
        BalancePicture(found.points)
        Button(onClick = { table = true }) { Text(tr("Show every payment")) }
    }
    Problem(tr("Banks round every payment and may add fees, so their numbers can differ a little."))
    if (table) PaymentTable(model, plan) { table = false }
}

@Composable
private fun Result(name: String, found: Money) {
    Text(name, color = MaterialTheme.colorScheme.onSurfaceVariant)
    Text(found.result, style = MaterialTheme.typography.headlineSmall)
    found.note?.let { Text(it) }
    Lines(found.lines)
}

/** The balance over the years. */
@Composable
private fun BalancePicture(points: List<Pair<Double, Double>>) {
    val color = curveColor(0)
    val grid = MaterialTheme.colorScheme.outlineVariant
    val axis = MaterialTheme.colorScheme.outline
    val measurer = rememberTextMeasurer()
    val style = MaterialTheme.typography.labelSmall.copy(color = MaterialTheme.colorScheme.onSurfaceVariant)
    Text(tr("Balance over the years"), style = MaterialTheme.typography.titleMedium)
    Canvas(
        Modifier.fillMaxWidth().height(190.dp).semantics { contentDescription = tr("Balance over the years") },
    ) {
        val years = points.last().first
        val low = minOf(0.0, points.minOf { it.second })
        val high = maxOf(points.maxOf { it.second }, low + 1e-9) * 1.04
        val base = size.height - 24.dp.toPx()
        val top = 8.dp.toPx()
        val amounts = ticks(low, high, 4).map { it to measurer.measure(it.label, style) }
        val left = (amounts.maxOfOrNull { it.second.size.width } ?: 0) + 8.dp.toPx()
        fun px(x: Double) = (left + x / years * (size.width - left)).toFloat()
        fun py(y: Double) = (base - (y - low) / (high - low) * (base - top)).toFloat()
        for ((t, text) in amounts) {
            drawLine(grid, Offset(left, py(t.value)), Offset(size.width, py(t.value)), 1.dp.toPx())
            drawText(text, topLeft = Offset(left - 8.dp.toPx() - text.size.width, py(t.value) - text.size.height / 2f))
        }
        for (t in ticks(0.0, years, (size.width / 64.dp.toPx()).toInt())) {
            val text = measurer.measure(t.label, style)
            val x = (px(t.value) - text.size.width / 2f).coerceIn(0f, size.width - text.size.width)
            drawText(text, topLeft = Offset(x, base + 5.dp.toPx()))
        }
        val line = Path()
        points.forEachIndexed { i, (x, y) -> if (i == 0) line.moveTo(px(x), py(y)) else line.lineTo(px(x), py(y)) }
        val filled = Path().apply {
            addPath(line)
            lineTo(px(years), py(0.0))
            lineTo(px(0.0), py(0.0))
            close()
        }
        drawPath(filled, color.copy(alpha = 0.15f))
        drawPath(line, color, style = Stroke(2.dp.toPx()))
        drawLine(axis, Offset(left, py(0.0)), Offset(size.width, py(0.0)), 1.dp.toPx())
    }
}

@Suppress("DEPRECATION") // The replacement clipboard is asynchronous for no gain here.
@Composable
private fun PaymentTable(model: AppViewModel, plan: Plan, onClose: () -> Unit) {
    var yearly by remember { mutableStateOf(true) }
    val lines = remember(plan, yearly) { model.payments(plan, yearly) }
    val clipboard = LocalClipboardManager.current
    val heading = PaymentLine(
        0, if (plan.purpose == Purpose.Loan) tr("Paid") else tr("Deposited"), tr("Interest"), tr("Balance"),
    )
    AlertDialog(
        onDismissRequest = onClose,
        modifier = Modifier.padding(horizontal = 16.dp),
        properties = DialogProperties(usePlatformDefaultWidth = false),
        title = {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Options(listOf(true, false), yearly, { if (it) tr("By year") else tr("By payment") }) { yearly = it }
                Spacer(Modifier.weight(1f))
                IconAction(
                    MathelierIcons.Copy,
                    tr("Copy the table"),
                    // Without the spaces, so that spreadsheets read numbers.
                    onClick = {
                        val rows = lines.joinToString("\n") { l ->
                            "${l.number}\t" + listOf(l.payment, l.interest, l.balance).joinToString("\t") { it.replace("\u00a0", "") }
                        }
                        clipboard.setText(AnnotatedString(rows))
                    },
                )
            }
        },
        text = {
            Column {
                PaymentRow("", heading)
                HorizontalDivider(Modifier.padding(vertical = 4.dp))
                LazyColumn(Modifier.heightIn(max = 460.dp)) {
                    items(lines, key = { it.number }) { PaymentRow("${it.number}", it) }
                }
            }
        },
        confirmButton = { TextButton(onClick = onClose) { Text(tr("Close")) } },
    )
}

@Composable
private fun PaymentRow(number: String, line: PaymentLine) {
    Row(Modifier.fillMaxWidth().padding(vertical = 3.dp)) {
        val style = MaterialTheme.typography.bodySmall
        Text(number, Modifier.width(32.dp), style = style, color = MaterialTheme.colorScheme.onSurfaceVariant)
        for (cell in listOf(line.payment, line.interest, line.balance)) {
            Text(cell, Modifier.weight(1f), style = style, textAlign = TextAlign.End, maxLines = 1)
        }
    }
}

/** What a rate means if interest is added several times a year. */
@Composable
private fun Rates(model: AppViewModel) {
    var effective by rememberSaveable { mutableStateOf(false) }
    var rate by rememberSaveable { mutableStateOf("5") }
    var times by rememberSaveable { mutableStateOf("12") }
    Text(tr("The rate is:"))
    Options(listOf(false, true), effective, { if (it) tr("Effective") else tr("Nominal") }) { effective = it }
    Fields(
        Triple(tr("Interest % per year"), rate) { new: String -> rate = new },
        Triple(tr("Times a year"), times) { new: String -> times = new },
    )
    Problem(tr("The effective rate includes interest on interest: it is what a year really brings or costs."))
    HorizontalDivider()
    val answer = remember(model.document, effective, rate, times) { model.convertRate(rate, times, effective) }
    Problem(answer.problem)
    answer.value?.let { Result(if (effective) tr("Nominal rate") else tr("Effective yearly rate"), it) }
}

/** What payments at different times are worth today. */
@Composable
private fun Flows(model: AppViewModel) {
    val columns = model.table.indices.filter { model.table[it].numbers > 0 }
    var chosen by rememberSaveable { mutableStateOf(0) }
    var rate by rememberSaveable { mutableStateOf("5") }
    Text(tr("A column of the table: today in the first row, then one row for each period. Money that you pay is negative."))
    if (columns.isEmpty()) {
        Problem(tr("Type some numbers in the table first."))
        return
    }
    val column = if (chosen in columns) chosen else columns.first()
    Options(columns, column, { model.table[it].title }) { chosen = it }
    Fields(Triple(tr("Interest % per period"), rate) { new: String -> rate = new })
    HorizontalDivider()
    val answer = remember(model.document, model.table, column, rate) { model.cashFlows(column, rate) }
    Problem(answer.problem)
    answer.value?.let { Result(tr("Worth today (net present value)"), it) }
}
