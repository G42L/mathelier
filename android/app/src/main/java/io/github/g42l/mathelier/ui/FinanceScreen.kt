package io.github.g42l.mathelier.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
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
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import io.github.g42l.mathelier.core.Extra
import io.github.g42l.mathelier.core.Money
import io.github.g42l.mathelier.core.PaymentLine
import io.github.g42l.mathelier.core.Plan
import io.github.g42l.mathelier.core.Purpose
import io.github.g42l.mathelier.core.Unknown
import io.github.g42l.mathelier.core.tr
import io.github.g42l.mathelier.core.word

private enum class FinancePart(private val english: String) {
    Loan(word("Loan")), Two(word("Two loans")), Savings(word("Savings")), Rates(word("Interest rates")), Flows(word("Cash flows"));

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
    var table by rememberSaveable { mutableStateOf(false) }
    val plan = if (part == FinancePart.Savings) model.savings else model.loan
    if (table) {
        BackHandler { table = false }
        PaymentTable(model, plan, model.extra.takeIf { part == FinancePart.Loan && !it.none }) { table = false }
        return
    }
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            IconAction(MathelierIcons.Back, tr("Back to the table"), onClick = { model.showFinance = false })
            Title(tr("Finance"))
        }
        Options(FinancePart.entries, part, { it.label }) { part = it }
        when (part) {
            FinancePart.Loan -> PlanForm(model, plan, { table = true }) { model.loan = it }
            FinancePart.Two -> TwoLoansForm(model)
            FinancePart.Savings -> PlanForm(model, plan, { table = true }) { model.savings = it }
            FinancePart.Rates -> Rates(model)
            FinancePart.Flows -> Flows(model)
        }
    }
}

@Composable
private fun PlanForm(model: AppViewModel, plan: Plan, onTable: () -> Unit, onChange: (Plan) -> Unit) {
    val answer = remember(model.document, plan) { model.finance(plan) }
    val wide = LocalSpace.current.run { wide && width >= 800.dp }
    val part: (@Composable () -> Unit) -> @Composable () -> Unit = { content ->
        { Column(verticalArrangement = Arrangement.spacedBy(12.dp)) { content() } }
    }
    // One layout for both, so that typing goes on when a phone unfolds. The
    // answer stays next to the numbers, also with a keyboard open.
    val parts = listOf(
        part { PlanNumbers(plan, onChange) },
        part { Answered(plan, answer) },
        part { PlanChoices(plan, onChange) },
        part { Details(model, plan, answer.value, onTable) },
    )
    Layout(parts, Modifier.fillMaxWidth()) { measurables, space ->
        val gap = 12.dp.roundToPx()
        val between = if (wide) 24.dp.roundToPx() else 0
        val width = if (wide) (space.maxWidth - between) / 2 else space.maxWidth
        val placed = measurables.map { it.first().measure(Constraints(minWidth = width, maxWidth = width)) }
        val columns = if (wide) listOf(listOf(0, 2), listOf(1, 3)) else listOf(listOf(0, 1, 2, 3))
        layout(space.maxWidth, columns.maxOf { c -> c.sumOf { placed[it].height + gap } - gap }) {
            columns.forEachIndexed { i, column ->
                var y = 0
                for (k in column) {
                    placed[k].place(i * (width + between), y)
                    y += placed[k].height + gap
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun PlanNumbers(plan: Plan, onChange: (Plan) -> Unit) {
    Text(tr("Find:"))
    // All of them are visible, because the chosen one matters.
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        for (u in Unknown.entries) {
            FilterChip(
                u == plan.unknown,
                onClick = { onChange(plan.copy(unknown = u)) },
                label = { Text(u.label(plan.purpose)) },
            )
        }
    }
    for (pair in Unknown.entries.filter { it != plan.unknown }.chunked(2)) {
        Fields(
            *pair.map { u ->
                Triple(u.label(plan.purpose), plan.values[u].orEmpty()) { new: String ->
                    onChange(plan.copy(values = plan.values + (u to new)))
                }
            }.toTypedArray(),
        )
    }
}

@Composable
private fun PlanChoices(plan: Plan, onChange: (Plan) -> Unit) {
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
}

@Composable
private fun Answered(plan: Plan, answer: Answer<Money>) {
    Problem(answer.problem)
    answer.value?.let { Result(plan.unknown.label(plan.purpose), it) }
}

@Composable
private fun Result(name: String, found: Money) {
    Column {
        Text(name, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Text(found.result, style = MaterialTheme.typography.headlineSmall)
    }
    found.note?.let { Text(it) }
}

@Composable
private fun Details(model: AppViewModel, plan: Plan, found: Money?, onTable: () -> Unit) {
    if (found == null) return
    Lines(found.lines)
    if (found.points.isNotEmpty()) {
        val loan = plan.purpose == Purpose.Loan
        val more = if (!loan || model.extra.none) null else remember(model.document, plan, model.extra) { model.payMore(plan, model.extra) }
        BalancePicture(listOfNotNull(found.points, more?.value?.points), listOf(tr("As planned"), tr("With extra repayments")))
        if (loan) PayMore(model, more)
        Button(onClick = onTable) { Text(tr("Show every payment")) }
    }
    Problem(tr("Banks round every payment and may add fees, so their numbers can differ a little."))
}

/** The balance over the years. */
@Composable
private fun BalancePicture(all: List<List<Pair<Double, Double>>>, names: List<String>) {
    val colors = all.indices.map { curveColor(it) }
    val grid = MaterialTheme.colorScheme.outlineVariant
    val axis = MaterialTheme.colorScheme.outline
    val measurer = rememberTextMeasurer()
    val style = MaterialTheme.typography.labelSmall.copy(color = MaterialTheme.colorScheme.onSurfaceVariant)
    Text(tr("Balance over the years"), style = MaterialTheme.typography.titleMedium)
    Canvas(
        Modifier.fillMaxWidth().height(190.dp).semantics { contentDescription = tr("Balance over the years") },
    ) {
        val years = all.maxOf { it.last().first }
        val low = minOf(0.0, all.minOf { points -> points.minOf { it.second } })
        val high = maxOf(all.maxOf { points -> points.maxOf { it.second } }, low + 1e-9) * 1.04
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
        for ((points, color) in all zip colors) {
            val line = Path()
            points.forEachIndexed { i, (x, y) -> if (i == 0) line.moveTo(px(x), py(y)) else line.lineTo(px(x), py(y)) }
            val filled = Path().apply {
                addPath(line)
                lineTo(px(points.last().first), py(0.0))
                lineTo(px(0.0), py(0.0))
                close()
            }
            drawPath(filled, color.copy(alpha = 0.12f))
            drawPath(line, color, style = Stroke(2.dp.toPx()))
        }
        drawLine(axis, Offset(left, py(0.0)), Offset(size.width, py(0.0)), 1.dp.toPx())
    }
    if (all.size > 1) {
        for ((name, color) in names zip colors) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(10.dp).background(color, CircleShape))
                Text(name)
            }
        }
    }
}

/** What it saves to pay back more than planned. */
@Composable
private fun PayMore(model: AppViewModel, answer: Answer<Money>?) {
    val extra = model.extra
    Text(tr("Extra repayments"), style = MaterialTheme.typography.titleMedium)
    Fields(Triple(tr("More with every payment"), extra.every) { model.extra = extra.copy(every = it) }, hint = "0")
    Fields(
        Triple(tr("Once"), extra.once) { model.extra = extra.copy(once = it) },
        Triple(tr("With payment number"), extra.at) { model.extra = extra.copy(at = it) },
        hint = "0",
    )
    Problem(answer?.problem)
    answer?.value?.let {
        Result(tr("Interest saved"), it)
        Lines(it.lines)
        Problem(tr("The usual payment stays the same, so the loan ends earlier. Some banks charge a fee for extra repayments."))
    }
}

/** Two offers, to see which one costs less. */
@Composable
private fun TwoLoansForm(model: AppViewModel) {
    var second by rememberSaveable { mutableStateOf(false) }
    val answer = remember(model.document, model.loan, model.otherLoan) { model.compareLoans() }
    Problem(answer.problem)
    answer.value?.let { found ->
        Text(found.result, style = MaterialTheme.typography.titleLarge)
        val style = MaterialTheme.typography.bodyMedium
        Row {
            Spacer(Modifier.weight(1.3f))
            for (name in listOf("A", "B")) Text(name, Modifier.weight(1f), fontWeight = FontWeight.Bold, textAlign = TextAlign.End, style = style)
        }
        for ((name, a, b) in found.rows) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(name, Modifier.weight(1.3f), color = MaterialTheme.colorScheme.onSurfaceVariant, style = style)
                for (value in listOf(a, b)) Text(value, Modifier.weight(1f), textAlign = TextAlign.End, style = style)
            }
        }
        BalancePicture(listOf(found.first, found.second), listOf(tr("Loan {0}", "A"), tr("Loan {0}", "B")))
    }
    Toggle(listOf(false, true), second, { tr("Loan {0}", if (it) "B" else "A") }, { second = it }, modifier = Modifier)
    val plan = if (second) model.otherLoan else model.loan
    val change = { new: Plan -> if (second) model.otherLoan = new else model.loan = new }
    PlanNumbers(plan, change)
    PlanChoices(plan, change)
}

@Suppress("DEPRECATION") // The replacement clipboard is asynchronous for no gain here.
@Composable
private fun PaymentTable(model: AppViewModel, plan: Plan, extra: Extra?, onClose: () -> Unit) {
    var yearly by rememberSaveable { mutableStateOf(true) }
    val lines = remember(plan, yearly, extra) { model.payments(plan, yearly, extra) }
    val clipboard = LocalClipboardManager.current
    val heading = PaymentLine(
        0, if (plan.purpose == Purpose.Loan) tr("Paid") else tr("Deposited"), tr("Interest"), tr("Balance"),
    )
    Column(Modifier.fillMaxSize()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            IconAction(MathelierIcons.Back, tr("Back"), onClick = onClose)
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
        PaymentRow("", heading)
        HorizontalDivider()
        LazyColumn(Modifier.weight(1f)) {
            items(lines, key = { it.number }) { PaymentRow("${it.number}", it) }
        }
    }
}

@Composable
private fun PaymentRow(number: String, line: PaymentLine) {
    Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 5.dp)) {
        val style = MaterialTheme.typography.bodyMedium
        Text(number, Modifier.width(40.dp), style = style, color = MaterialTheme.colorScheme.onSurfaceVariant)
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
    answer.value?.let { Lines(it.lines) }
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
    answer.value?.let { Lines(it.lines) }
}
