package io.github.g42l.mathelier.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.AssistChip
import androidx.compose.material3.FilterChip
import androidx.compose.material3.IconButton
import androidx.compose.material3.InputChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.toMutableStateList
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.layer.GraphicsLayer
import androidx.compose.ui.graphics.rememberGraphicsLayer
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.g42l.mathelier.core.CurveKind
import io.github.g42l.mathelier.core.Field
import io.github.g42l.mathelier.core.Plot
import io.github.g42l.mathelier.core.Scatter
import io.github.g42l.mathelier.core.Variable
import io.github.g42l.mathelier.core.View3
import io.github.g42l.mathelier.core.tr
import io.github.g42l.mathelier.math.MathText
import kotlin.math.abs
import kotlinx.coroutines.launch

@Composable
fun GraphScreen(model: AppViewModel) {
    val typing = model.keypadOpen && !model.textMode
    val field = if (model.solid) Field.Surface else Field.Graph
    val wide = LocalSpace.current.wide
    val keypad: @Composable () -> Unit = { FieldKeypad(model, field) }
    val lists: @Composable () -> Unit = { Lists(model, if (wide) Modifier.fillMaxSize() else Modifier) }
    Parts(
        work = { Plane(model, Modifier.fillMaxSize()) },
        // The keypad takes the place of the lists. Upright, it is part of the
        // entry.
        side = if (!typing) lists else if (wide) keypad else null,
        below = { Column { Entry(model, field, typing) } },
    )
}

@Composable
private fun Plane(model: AppViewModel, modifier: Modifier) {
    val layer = rememberGraphicsLayer()
    Box(modifier.fillMaxWidth()) {
        Box(Modifier.fillMaxSize().kept(layer).background(MaterialTheme.colorScheme.surface)) {
            if (model.solid) SurfaceCanvas(model, Modifier.fillMaxSize()) else GraphCanvas(model, Modifier.fillMaxSize())
        }
        ViewActions(
            model,
            layer,
            Modifier
                .align(Alignment.TopEnd)
                .padding(8.dp)
                .background(MaterialTheme.colorScheme.surfaceVariant, CircleShape),
        )
    }
}

/** Sliders and graphs, with what can be found on them. */
@Composable
private fun Lists(model: AppViewModel, modifier: Modifier) {
    Column(modifier.padding(horizontal = 16.dp)) {
        if (!model.solid) {
            Tools(model)
            Results(model)
        }
        val height = if (LocalSpace.current.wide) Modifier.weight(1f) else Modifier.heightIn(max = 220.dp)
        Column(height.verticalScroll(rememberScrollState())) {
            val sliders = if (model.solid) model.document.surfaceSliders else model.document.sliders
            sliders.forEach { VariableSlider(it) { v -> model.setVariable(it.name, v) } }
            if (!model.solid) model.document.scatters.forEach { ScatterRow(it, model) }
            val plots = model.document.plots.filter { it.surface == model.solid }
            plots.forEach { PlotRow(it, model) }
            if (plots.isEmpty() && LocalSpace.current.wide) {
                Text(tr("Your graphs are listed here"), color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}

@Composable
private fun Entry(model: AppViewModel, field: Field, typing: Boolean) {
    model.graphError?.let {
        Text(it, Modifier.padding(horizontal = 16.dp), color = MaterialTheme.colorScheme.error)
    }
    val edited = model.edited
    // Back leaves the keypad first.
    BackHandler(enabled = edited != null && !typing, onBack = model::stopEditing)
    Row(
        Modifier.padding(horizontal = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (edited != null) EditedPlot(edited, model)
        if (!model.solid && (typing || model.textMode)) CurveKinds(model)
    }
    InputBar(
        model,
        field,
        label = if (model.solid) "z =" else model.curveKind.label,
        action = if (edited != null) tr("Change the graph") else tr("Plot"),
        icon = if (edited != null) MathelierIcons.Check else if (model.solid) MathelierIcons.Cube else MathelierIcons.Plot,
    )
}

/** Shows whose formula is below. A tap leaves the graph as it is. */
@Composable
private fun EditedPlot(plot: Plot, model: AppViewModel) {
    val name = tr("Stop editing {0}", plot.expr)
    InputChip(
        selected = true,
        onClick = model::stopEditing,
        label = { Text(tr("Edit")) },
        modifier = Modifier.semantics { contentDescription = name },
        leadingIcon = { Box(Modifier.size(14.dp).background(curveColor(plot.color), CircleShape)) },
        trailingIcon = { SmallIcon(MathelierIcons.Close, null) },
    )
}

private val CurveKind.label
    get() = when (this) {
        CurveKind.Function -> "y ="
        CurveKind.Parametric -> "x(t), y(t)"
        CurveKind.Polar -> "r ="
        CurveKind.Equation -> tr("Equation")
        CurveKind.Slope -> "y′ ="
        CurveKind.Sequence -> tr("u(n), or u(n+1) from u(n)")
    }

/** What is typed below: a function of x, or another kind of curve. */
@Composable
private fun CurveKinds(model: AppViewModel) {
    Row(
        Modifier.horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        for ((kind, text) in listOf(
            CurveKind.Function to "y = f(x)",
            CurveKind.Parametric to "x(t), y(t)",
            CurveKind.Polar to "r(t)",
            CurveKind.Equation to "= < >",
            CurveKind.Slope to "y′",
            CurveKind.Sequence to "u(n)",
        )) {
            val name = when (kind) {
                CurveKind.Equation -> tr("Equations and inequalities")
                CurveKind.Slope -> tr("Differential equations")
                CurveKind.Sequence -> tr("Sequences")
                else -> tr("Curves {0}", text)
            }
            FilterChip(
                selected = model.curveKind == kind,
                onClick = { model.curveKind = kind },
                label = { Text(text) },
                modifier = Modifier.semantics { contentDescription = name },
            )
        }
    }
}

/** `0 ≤ t ≤ 2π`; a tap changes it. */
@Composable
private fun Range(plot: Plot, model: AppViewModel) {
    val (from, to) = plot.range ?: return
    var editing by rememberSaveable { mutableStateOf(false) }
    val nice = { text: String -> text.replace("*", "").replace("pi", "π") }
    TextButton(onClick = { editing = true }) { Text("${nice(from)} ≤ t ≤ ${nice(to)}") }
    if (editing) {
        TwoValues(tr("Range of t"), tr("From") to from, tr("To") to to, onClose = { editing = false }) { a, b ->
            model.setRange(plot.id, a, b)
        }
    }
}

/** The solutions of a differential equation; a tap changes a starting point. */
@Composable
private fun Solutions(plot: Plot, model: AppViewModel) {
    if (plot.kind != CurveKind.Slope) return
    if (plot.starts.isEmpty()) {
        Text(tr("Tap the graph for a solution through that point"), style = MaterialTheme.typography.bodySmall)
    }
    var edited by rememberSaveable { mutableStateOf<Int?>(null) }
    Row(
        Modifier.horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        AssistChip(onClick = { model.solveSlope(plot) }, label = { Text(tr("Solve exactly")) })
        plot.starts.forEachIndexed { i, start ->
            InputChip(
                selected = false,
                onClick = { edited = i },
                label = { Text(start.label, fontFamily = FontFamily.Monospace) },
                trailingIcon = {
                    IconButton(onClick = { model.removeStart(plot.id, i) }, Modifier.size(24.dp)) {
                        SmallIcon(MathelierIcons.Close, tr("Delete the solution through {0}", start.label))
                    }
                },
            )
        }
    }
    val index = edited ?: return
    val start = plot.starts.getOrNull(index) ?: return
    TwoValues(tr("A point of the solution"), "x" to start.texts.first, "y" to start.texts.second, onClose = { edited = null }) { a, b ->
        model.typeStart(plot.id, index, a, b)
    }
}

/** The first terms, the table, the cobweb and the exact formula. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SequenceTools(plot: Plot, model: AppViewModel) {
    val sequence = plot.sequence ?: return
    var editing by rememberSaveable { mutableStateOf(false) }
    var table by rememberSaveable { mutableStateOf(false) }
    val names = sequence.first.indices.map { "u(${sequence.begin + it})" }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        AssistChip(
            onClick = { editing = true },
            label = {
                val first = names.zip(sequence.first) { name, value -> "$name = $value" }
                Text(first.joinToString().ifEmpty { "n ≥ ${sequence.begin}" }, fontFamily = FontFamily.Monospace)
            },
            modifier = Modifier.semantics { contentDescription = tr("First terms") },
        )
        AssistChip(onClick = { table = true }, label = { Text(tr("Table")) })
        if (sequence.canWeb) {
            FilterChip(sequence.web, onClick = { model.setWeb(plot.id, !sequence.web) }, label = { Text(tr("Cobweb")) })
        }
        sequence.formula?.let { AssistChip(onClick = { model.findFormula(it) }, label = { Text(tr("Exact formula")) }) }
    }
    if (editing) {
        val fields = listOf(tr("First n") to sequence.begin.toString()) +
            sequence.first.mapIndexed { i, value -> (if (i == 0) tr("First term") else tr("Second term")) to value }
        Values(tr("Start of the sequence"), fields, onClose = { editing = false }) {
            model.setFirst(plot.id, it.first(), it.drop(1))
        }
    }
    if (table) TermsTable(plot, model, onClose = { table = false })
}

@Composable
private fun TermsTable(plot: Plot, model: AppViewModel, onClose: () -> Unit) {
    val terms = remember(model.document, plot.id) { model.terms(plot.id) }
    AlertDialog(
        onDismissRequest = onClose,
        title = { MathText(model.formula(plot.shown), plot.shown, Modifier.horizontalScroll(rememberScrollState()), fontSize = 20.sp) },
        text = {
            LazyColumn(Modifier.heightIn(max = 420.dp)) {
                items(terms, key = { it.first }) { (n, value) ->
                    Row(Modifier.fillMaxWidth().padding(vertical = 5.dp)) {
                        Text("$n", Modifier.width(72.dp), color = MaterialTheme.colorScheme.onSurfaceVariant)
                        Text(value, fontFamily = FontFamily.Monospace)
                    }
                }
            }
        },
        confirmButton = { TextButton(onClick = onClose) { Text(tr("Close")) } },
    )
}

/** A dialog for two short values. [onDone] returns what is wrong, if anything. */
@Composable
internal fun TwoValues(
    title: String,
    first: Pair<String, String>,
    second: Pair<String, String>,
    onClose: () -> Unit,
    onDone: (String, String) -> String?,
) {
    Values(title, listOf(first, second), onClose) { (a, b) -> onDone(a, b) }
}

/** A dialog for short values with names. [onDone] returns what is wrong, if anything. */
@Composable
private fun Values(
    title: String,
    fields: List<Pair<String, String>>,
    onClose: () -> Unit,
    onDone: (List<String>) -> String?,
) {
    val typed = rememberSaveable(saver = listSaver({ it.toList() }, { it.toMutableStateList() })) {
        fields.map { it.second }.toMutableStateList()
    }
    var error by rememberSaveable { mutableStateOf<String?>(null) }
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text(title) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                fields.forEachIndexed { i, (name, _) ->
                    OutlinedTextField(typed[i], { typed[i] = it }, label = { Text(name) }, singleLine = true)
                }
                error?.let { Text(it, color = MaterialTheme.colorScheme.error) }
            }
        },
        confirmButton = {
            TextButton(
                onClick = {
                    error = onDone(typed.toList())
                    if (error == null) onClose()
                },
            ) { Text("OK") }
        },
        dismissButton = { TextButton(onClick = onClose) { Text(tr("Cancel")) } },
    )
}

@Composable
private fun ViewActions(model: AppViewModel, layer: GraphicsLayer, modifier: Modifier) {
    val scope = rememberCoroutineScope()
    val colors = List(6) { curveColor(it) }
    val scheme = MaterialTheme.colorScheme
    Row(modifier) {
        val shown = model.document.plots.filter { it.visible && it.surface == model.solid }
        if (shown.isNotEmpty() || !model.solid && model.document.scatters.any { it.visible }) {
            ShareButton { asPdf ->
                scope.launch {
                    val picture = layer.toImageBitmap()
                    model.share(asPdf, scheme.surface) { graphSheet(model, picture, shown, colors, scheme.onSurface) }
                }
            }
        }
        IconAction(
            if (model.solid) MathelierIcons.Plot else MathelierIcons.Cube,
            if (model.solid) tr("Flat graphs") else tr("3D graphs"),
            onClick = { model.showSolid(!model.solid) },
        )
        if (!model.solid) IconAction(MathelierIcons.FitHeight, tr("Fit height"), onClick = model::fitView)
        IconAction(
            MathelierIcons.Recenter,
            tr("Reset view"),
            onClick = {
                if (model.solid) model.changeView3(View3.Default) else model.resetView()
            },
        )
    }
}

@Composable
private fun Tools(model: AppViewModel) {
    Row(
        Modifier.horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        FeatureKind.entries.forEach { kind ->
            FilterChip(
                selected = model.featureKind == kind,
                onClick = { model.toggleFeatures(kind) },
                label = { Text(kind.label) },
            )
        }
        if (model.curves.isNotEmpty()) {
            var table by rememberSaveable { mutableStateOf(false) }
            AssistChip(onClick = { table = true }, label = { Text(tr("Table")) }, leadingIcon = { SmallIcon(MathelierIcons.Table, null) })
            if (table) FunctionTable(model, onClose = { table = false })
        }
    }
}

@Composable
private fun Results(model: AppViewModel) {
    val kind = model.featureKind ?: return
    when {
        kind == FeatureKind.Area -> return AreaResult(model)
        kind == FeatureKind.Tangent -> return TangentResult(model)
    }
    if (model.features.isEmpty()) {
        Text(
            tr("None in this part of the graph"),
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
                label = { Text(tr("Solve exactly")) },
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
    var playing by remember(variable.name) { mutableStateOf(false) }
    if (playing) Play(variable.value, limit, onChange)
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
            onValueChange = {
                playing = false
                onChange(Math.round(it / limit * 100) * limit / 100)
            },
            valueRange = -limit.toFloat()..limit.toFloat(),
            modifier = Modifier.weight(1f).semantics { contentDescription = tr("Value of {0}", variable.name) },
        )
        IconAction(
            if (playing) MathelierIcons.Stop else MathelierIcons.Run,
            if (playing) tr("Stop {0}", variable.name) else tr("Play {0}", variable.name),
            onClick = { playing = !playing },
        )
    }
}

/** Moves a variable to and fro between -[limit] and [limit], for as long as it is on the screen. */
@Composable
private fun Play(start: Double, limit: Double, onChange: (Double) -> Unit) {
    val change by rememberUpdatedState(onChange)
    LaunchedEffect(limit) {
        var at = start
        var shown = start
        var direction = 1
        var before = withFrameNanos { it }
        while (true) {
            val now = withFrameNanos { it }
            // After a pause it goes on where it was.
            val seconds = minOf((now - before) / 1e9, 0.1)
            before = now
            at += direction * seconds * 2 * limit / SWEEP_SECONDS
            if (abs(at) >= limit) {
                at = at.coerceIn(-limit, limit)
                direction = if (at > 0) -1 else 1
            }
            val value = Math.round(at / limit * 500) * limit / 500
            if (value != shown) change(value)
            shown = value
        }
    }
}

private const val SWEEP_SECONDS = 5

private fun sliderLimit(value: Double): Double = maxOf(10.0, 2 * abs(value))

/** Show or hide, and delete. */
@Composable
private fun RowActions(name: String, visible: Boolean, onShow: (Boolean) -> Unit, onDelete: () -> Unit) {
    Row {
        IconAction(
            if (visible) MathelierIcons.Shown else MathelierIcons.Hidden,
            if (visible) tr("Hide {0}", name) else tr("Show {0}", name),
            onClick = { onShow(!visible) },
            tint = if (visible) null else MaterialTheme.colorScheme.outline,
        )
        IconAction(MathelierIcons.Delete, tr("Delete {0}", name), onClick = onDelete)
    }
}

@Composable
private fun ScatterRow(scatter: Scatter, model: AppViewModel) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(Modifier.size(14.dp).background(curveColor(scatter.color), CircleShape))
        Text(scatter.title, Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
        RowActions(
            scatter.title,
            scatter.visible,
            onShow = { model.showScatter(scatter.id, it) },
            onDelete = { model.deleteScatter(scatter.id) },
        )
    }
}

/** Tap the formula to correct it, hold it to copy it, as in the calculator. */
@OptIn(ExperimentalFoundationApi::class)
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
                Modifier
                    .horizontalScroll(rememberScrollState())
                    .combinedClickable(
                        onClickLabel = tr("Edit"),
                        onLongClickLabel = tr("Copy"),
                        onLongClick = { model.copy(plot.expr) },
                        onClick = { model.editPlot(plot) },
                    )
                    // Short formulas are hard to hit.
                    .defaultMinSize(minWidth = 48.dp, minHeight = 48.dp)
                    .wrapContentHeight(),
                fontSize = 18.sp,
            )
            Range(plot, model)
            Solutions(plot, model)
            SequenceTools(plot, model)
            if (plot.fit) Text(tr("Fitted to the table"), style = MaterialTheme.typography.bodySmall)
            if (plot.needsCas) Text(tr("Calculating…"), style = MaterialTheme.typography.bodySmall)
            plot.error?.let {
                Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
            }
            plot.undefined.forEach { name ->
                TextButton(onClick = { model.setVariable(name, 1.0) }) { Text(tr("Add a slider for {0}", name)) }
            }
        }
        RowActions(
            plot.expr,
            plot.visible,
            onShow = { model.showPlot(plot.id, it) },
            onDelete = { model.deletePlot(plot.id) },
        )
    }
}
