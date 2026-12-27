package dev.quire.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AssistChip
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.quire.core.Field
import dev.quire.core.Plot
import dev.quire.core.Scatter
import dev.quire.core.Variable
import dev.quire.math.MathText
import kotlin.math.abs

@Composable
fun GraphScreen(model: AppViewModel) {
    Column(Modifier.fillMaxSize()) {
        GraphCanvas(model, Modifier.weight(1f).fillMaxWidth())
        // The keypad takes the place of the lists.
        val typing = model.keypadOpen && !model.textMode
        if (!typing) {
            Column(Modifier.padding(horizontal = 16.dp)) {
                Tools(model)
                Results(model)
                Column(Modifier.heightIn(max = 220.dp).verticalScroll(rememberScrollState())) {
                    model.document.sliders.forEach { VariableSlider(it) { v -> model.setVariable(it.name, v) } }
                    model.document.scatters.forEach { ScatterRow(it, model) }
                    model.document.plots.forEach { PlotRow(it, model) }
                }
            }
        }
        model.graphError?.let {
            Text(it, Modifier.padding(horizontal = 16.dp), color = MaterialTheme.colorScheme.error)
        }
        InputBar(model, Field.Graph, label = "y =", action = "Plot")
    }
}

@Composable
private fun Tools(model: AppViewModel) {
    Row(
        Modifier.horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        FeatureKind.entries.forEach { kind ->
            FilterChip(
                selected = model.featureKind == kind,
                onClick = { model.toggleFeatures(kind) },
                label = { Text(kind.label) },
            )
        }
        AssistChip(onClick = model::fitView, label = { Text("Fit height") })
        AssistChip(
            onClick = {
                val v = model.view
                val half = 10 * v.height / v.width
                model.changeView(v.copy(xmin = -10.0, xmax = 10.0, ymin = -half, ymax = half))
            },
            label = { Text("Reset") },
        )
    }
}

@Composable
private fun Results(model: AppViewModel) {
    val kind = model.featureKind ?: return
    if (model.features.isEmpty()) {
        Text(
            "None in this part of the graph",
            Modifier.padding(vertical = 8.dp),
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        return
    }
    Row(
        Modifier.horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        if (kind == FeatureKind.Zeros) {
            val plot = model.document.plots.first { it.id == model.features.first().plot }
            AssistChip(
                onClick = { model.solveExactly(plot.expr) },
                label = { Text("Solve exactly") },
            )
        }
        model.features.forEach { feature ->
            val name = when (feature.kind) {
                "minimum" -> "min "
                "maximum" -> "max "
                else -> ""
            }
            AssistChip(
                onClick = { model.traceAt(feature.plot, feature.x) },
                label = { Text(name + feature.label, fontFamily = FontFamily.Monospace) },
            )
        }
    }
}

@Composable
private fun VariableSlider(variable: Variable, onChange: (Double) -> Unit) {
    // The range stays put while dragging and grows if the value leaves it.
    var limit by remember(variable.name) { mutableStateOf(sliderLimit(variable.value)) }
    if (abs(variable.value) > limit) limit = sliderLimit(variable.value)
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(
            "${variable.name} = ${variable.label}",
            Modifier.width(112.dp),
            fontFamily = FontFamily.Monospace,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Slider(
            value = variable.value.toFloat(),
            onValueChange = { onChange(Math.round(it / limit * 100) * limit / 100) },
            valueRange = -limit.toFloat()..limit.toFloat(),
            modifier = Modifier.weight(1f).semantics { contentDescription = "Value of ${variable.name}" },
        )
    }
}

private fun sliderLimit(value: Double): Double = maxOf(10.0, 2 * abs(value))

@Composable
private fun ScatterRow(scatter: Scatter, model: AppViewModel) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(Modifier.size(14.dp).background(curveColor(scatter.color), CircleShape))
        Text(scatter.title, Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
        Switch(
            checked = scatter.visible,
            onCheckedChange = { model.showScatter(scatter.id, it) },
            modifier = Modifier.semantics { contentDescription = "Show ${scatter.title}" },
        )
        TextButton(onClick = { model.deleteScatter(scatter.id) }) { Text("Delete") }
    }
}

@Composable
private fun PlotRow(plot: Plot, model: AppViewModel) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(Modifier.size(14.dp).background(curveColor(plot.color), CircleShape))
        Column(Modifier.weight(1f)) {
            MathText(
                model.formula(plot.shown),
                plot.shown,
                Modifier.horizontalScroll(rememberScrollState()),
                fontSize = 18.sp,
            )
            if (plot.fit) Text("Fitted to the table", style = MaterialTheme.typography.bodySmall)
            if (plot.needsCas) Text("Calculating…", style = MaterialTheme.typography.bodySmall)
            plot.error?.let {
                Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
            }
            plot.undefined.forEach { name ->
                TextButton(onClick = { model.setVariable(name, 1.0) }) { Text("Add a slider for $name") }
            }
        }
        Switch(
            checked = plot.visible,
            onCheckedChange = { model.showPlot(plot.id, it) },
            modifier = Modifier.semantics { contentDescription = "Show ${plot.expr}" },
        )
        TextButton(onClick = { model.deletePlot(plot.id) }) { Text("Delete") }
    }
}
