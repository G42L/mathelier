package io.github.g42l.mathelier.ui

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.AssistChip
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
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
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.g42l.mathelier.core.CoreException
import io.github.g42l.mathelier.core.GraphView
import io.github.g42l.mathelier.core.tr
import io.github.g42l.mathelier.math.MathText
import java.math.BigDecimal
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.log10
import kotlin.math.pow

internal fun readable(text: String) = text.replace('-', '−').replace("*", "").replace("pi", "π")

@Composable
private fun Hint(text: String) =
    Text(text, Modifier.padding(vertical = 8.dp), color = MaterialTheme.colorScheme.onSurfaceVariant)

@Composable
private fun ToolRow(content: @Composable () -> Unit) = Row(
    Modifier.horizontalScroll(rememberScrollState()),
    horizontalArrangement = Arrangement.spacedBy(8.dp),
    verticalAlignment = Alignment.CenterVertically,
) { content() }

/** The line at the traced point, which can become a graph. */
@Composable
internal fun TangentResult(model: AppViewModel) {
    if (model.curves.isEmpty()) return Hint(tr("Add a graph y = f(x) first"))
    val tangent = model.tangent
    if (tangent == null) {
        return Hint(if (model.trace == null) tr("Tap a graph to see its tangent there") else tr("There is no tangent at this point"))
    }
    ToolRow {
        Text("y = ${readable(tangent.text)}", fontFamily = FontFamily.Monospace)
        AssistChip(onClick = { model.addPlot(tangent.expr) }, label = { Text(tr("Add as a graph")) })
    }
}

/** How large an area is, and what it lies between. */
@Composable
internal fun AreaResult(model: AppViewModel) {
    val choice = model.areaChoice ?: return Hint(tr("Add a graph y = f(x) first"))
    val area = model.area
    var typing by rememberSaveable { mutableStateOf(false) }
    val curves = model.curves
    fun name(id: Long?) = curves.find { it.id == id }?.shown?.let(::readable) ?: tr("x-axis")
    ToolRow {
        val size = area?.size
        val integral = area?.integral
        if (size == null) {
            Text(tr("There is no certain value"), color = MaterialTheme.colorScheme.onSurfaceVariant)
        } else {
            Text(tr("Area = {0}", readable(size)), fontFamily = FontFamily.Monospace)
            if (integral != null && integral != size) Text("∫ = ${readable(integral)}", Modifier.padding(horizontal = 6.dp), fontFamily = FontFamily.Monospace)
        }
        AssistChip(
            onClick = { typing = true },
            label = { Text("${readable(choice.from)} ≤ x ≤ ${readable(choice.to)}", fontFamily = FontFamily.Monospace) },
        )
        if (curves.size > 1) {
            Choice(name(choice.plot), curves.map { it.id }.filter { it != choice.other }, ::name) { model.chooseArea(it!!, choice.other) }
            Choice(name(choice.other), listOf(null) + curves.map { it.id }.filter { it != choice.plot }, ::name) { model.chooseArea(choice.plot, it) }
        }
        if (area != null) {
            AssistChip(onClick = { model.calculateArea(area.exact) }, label = { Text(tr("Solve exactly")) })
        }
    }
    if (typing) {
        TwoValues(tr("Ends of the area"), tr("From") to choice.from, tr("To") to choice.to, onClose = { typing = false }, model::setAreaEnds)
    }
}

/** A chip with a menu. */
@Composable
private fun Choice(shown: String, all: List<Long?>, name: (Long?) -> String, onChoice: (Long?) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        AssistChip(
            onClick = { open = true },
            label = { Text(shown, fontFamily = FontFamily.Monospace) },
            trailingIcon = { SmallIcon(MathelierIcons.Down, null) },
        )
        DropdownMenu(open, { open = false }) {
            for (id in all) {
                DropdownMenuItem(
                    text = { Text(name(id), fontFamily = FontFamily.Monospace) },
                    onClick = {
                        open = false
                        onChoice(id)
                    },
                )
            }
        }
    }
}

/** A round first value and step for a table of what is on the screen. */
internal fun tableStart(view: GraphView): Pair<String, String> {
    val step = 10.0.pow(floor(log10(view.width / 10)))
    fun text(v: Double) = BigDecimal(v).setScale(10, java.math.RoundingMode.HALF_UP).stripTrailingZeros().toPlainString()
    return text(ceil(view.xmin / step - 1e-9) * step) to text(step)
}

/** All graphs `y = f(x)` side by side. */
@Composable
internal fun FunctionTable(model: AppViewModel, onClose: () -> Unit) {
    val start = remember { tableStart(model.view) }
    var from by rememberSaveable { mutableStateOf(start.first) }
    var step by rememberSaveable { mutableStateOf(start.second) }
    val rows = remember(model.document, from, step) {
        try {
            Result.success(model.functionTable(from, step))
        } catch (e: CoreException) {
            Result.failure(e)
        }
    }
    val column = 112.dp
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text(tr("Table of values")) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(from, { from = it }, Modifier.weight(1f), label = { Text(tr("From")) }, singleLine = true)
                    OutlinedTextField(step, { step = it }, Modifier.weight(1f), label = { Text(tr("Step")) }, singleLine = true)
                }
                rows.exceptionOrNull()?.let { Text(it.message.orEmpty(), color = MaterialTheme.colorScheme.error) }
                Column(Modifier.horizontalScroll(rememberScrollState())) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        MathText(model.formula("x"), "x", Modifier.width(80.dp), fontSize = 18.sp)
                        for (plot in model.curves) {
                            Box(Modifier.width(column).horizontalScroll(rememberScrollState())) {
                                MathText(model.formula(plot.shown), plot.shown, fontSize = 18.sp, color = curveColor(plot.color))
                            }
                        }
                    }
                    HorizontalDivider(Modifier.width(80.dp + column * model.curves.size).padding(vertical = 4.dp))
                    LazyColumn(Modifier.heightIn(max = 360.dp)) {
                        items(rows.getOrDefault(emptyList())) { row ->
                            Row(Modifier.padding(vertical = 5.dp)) {
                                row.forEachIndexed { i, text ->
                                    Text(
                                        if (text.isEmpty()) "–" else readable(text),
                                        Modifier.width(if (i == 0) 80.dp else column),
                                        color = if (i == 0) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
                                        fontFamily = FontFamily.Monospace,
                                    )
                                }
                            }
                        }
                    }
                }
            }
        },
        confirmButton = { TextButton(onClick = onClose) { Text(tr("Close")) } },
    )
}
