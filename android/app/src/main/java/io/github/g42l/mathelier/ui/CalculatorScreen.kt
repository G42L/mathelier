package io.github.g42l.mathelier.ui

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.InputChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.g42l.mathelier.core.Entry
import io.github.g42l.mathelier.core.Field
import io.github.g42l.mathelier.core.Numbers
import io.github.g42l.mathelier.core.Outcome
import io.github.g42l.mathelier.core.Shown
import io.github.g42l.mathelier.core.tr
import io.github.g42l.mathelier.math.MathText

@Composable
fun CalculatorScreen(model: AppViewModel) {
    val history = model.document.history
    val list = rememberLazyListState()
    var confirming by rememberSaveable { mutableStateOf(false) }
    if (confirming) {
        ClearHistoryDialog(onDismiss = { confirming = false }, onConfirm = model::clearHistory)
    }
    // Remembered, so that the list stays where it was after a restart.
    var seen by rememberSaveable { mutableStateOf("") }
    LaunchedEffect(history.size, model.keypadOpen) {
        val now = "${history.size} ${model.keypadOpen}"
        // Folding the keypad doesn't move what is being read. The first item is
        // the "Clear" button, so there is one more than the entries.
        val folded = now == "${history.size} false" && seen == "${history.size} true"
        if (now != seen && !folded && history.isNotEmpty()) list.animateScrollToItem(history.size)
        seen = now
    }

    model.steps?.let {
        Centered { StepsScreen(model, it) }
        return
    }

    val wide = LocalSpace.current.wide
    val keypad: @Composable () -> Unit = { FieldKeypad(model, Field.Calculator) }
    Beside(side = if (wide && model.keypadOpen && !model.textMode) keypad else null) {
        Work(model, list, onClear = { confirming = true })
    }
}

@Composable
private fun RowScope.Work(model: AppViewModel, list: LazyListState, onClear: () -> Unit) {
    val history = model.document.history
    val fold = keypadFolder(model)
    Column(Modifier.weight(1f).fillMaxHeight()) {
        LazyColumn(
            // Formulas and buttons take their own taps.
            Modifier.weight(1f).fillMaxWidth().pointerInput(fold) { detectTapGestures { fold() } },
            state = list,
            contentPadding = PaddingValues(horizontal = 16.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            item {
                if (history.isEmpty()) Help()
                else Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                    IconAction(MathelierIcons.Delete, tr("Clear history"), onClick = onClear)
                }
            }
            items(history, key = { it.id }) { HistoryItem(it, newest = it.id == history.last().id, model) }
        }
        Definitions(model)
        model.inputError?.let {
            Text(
                it,
                Modifier.padding(horizontal = 16.dp).semantics { liveRegion = LiveRegionMode.Polite },
                color = MaterialTheme.colorScheme.error,
            )
        }
        InputBar(model, Field.Calculator, label = tr("Expression"), action = tr("Calculate"), icon = MathelierIcons.Enter)
    }
}

/** An icon is easily touched by accident, and this cannot be undone. */
@Composable
private fun ClearHistoryDialog(onDismiss: () -> Unit, onConfirm: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(tr("Clear the history?")) },
        text = { Text(tr("Variables, functions and graphs stay.")) },
        confirmButton = {
            TextButton(
                onClick = {
                    onConfirm()
                    onDismiss()
                },
            ) { Text(tr("Clear")) }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text(tr("Cancel")) } },
    )
}

@Composable
private fun Help() {
    Text(
        tr("Type a formula below. Define a variable with a := 3, or a function with f(x) := a·x²."),
        Modifier.padding(top = 16.dp),
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}

@Composable
private fun Definitions(model: AppViewModel) {
    LazyRow(
        contentPadding = PaddingValues(horizontal = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        // What sin(30) means depends on this, so it is always in sight.
        item {
            val degrees = model.document.degrees
            FilterChip(
                selected = degrees,
                onClick = { model.changeDegrees(!degrees) },
                label = { Text(if (degrees) "deg" else "rad") },
                modifier = Modifier.semantics {
                    contentDescription = if (degrees) tr("Angles in degrees") else tr("Angles in radians")
                },
            )
        }
        // So does what x²=−1 has for an answer.
        item {
            val numbers = model.document.numbers
            FilterChip(
                selected = numbers != Numbers.Real,
                onClick = { model.changeNumbers(numbers.next) },
                label = { Text(numbers.label) },
                modifier = Modifier.semantics { contentDescription = numbers.spoken },
            )
        }
        items(model.document.definitions, key = { it.name }) { definition ->
            InputChip(
                selected = false,
                onClick = { model.reuse(definition.text) },
                label = {
                    Text(
                        definition.text,
                        Modifier.widthIn(max = 200.dp),
                        fontFamily = FontFamily.Monospace,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                },
                trailingIcon = {
                    Icon(
                        MathelierIcons.Close,
                        tr("Delete {0}", definition.name),
                        Modifier
                            .clickable { model.deleteDefinition(definition.name) }
                            .padding(6.dp)
                            .size(18.dp),
                    )
                },
            )
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun HistoryItem(entry: Entry, newest: Boolean, model: AppViewModel) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            MathText(
                model.formula(entry.input),
                entry.input,
                Modifier
                    .horizontalScroll(rememberScrollState())
                    .combinedClickable(
                        onClickLabel = tr("Edit again"),
                        onLongClickLabel = tr("Copy"),
                        onLongClick = { model.copy(entry.input) },
                        onClick = { model.reuse(entry.input) },
                    ),
                fontSize = 18.sp,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            // A new result is read aloud by itself.
            Column(
                Modifier.semantics { if (newest) liveRegion = LiveRegionMode.Polite },
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                when (val outcome = entry.outcome) {
                    is Outcome.Value -> {
                        Result(outcome, entry.shown ?: Shown(outcome.exact, outcome.approx), model)
                        entry.warning?.let {
                            Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
                        }
                        if (entry.degrees) {
                            Text(
                                tr("in degrees"),
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                    is Outcome.Defined -> Text(tr("Defined"))
                    is Outcome.Error -> Text(outcome.message, color = MaterialTheme.colorScheme.error)
                    Outcome.Pending -> Unit
                }
            }
        }
        (entry.outcome as? Outcome.Defined)?.call?.let { call ->
            IconAction(MathelierIcons.Plot, tr("Plot {0}", call), onClick = { model.plotFromCalculator(call) })
        }
        if (entry.steps) {
            IconAction(MathelierIcons.Steps, tr("Show the steps"), onClick = { model.showSteps(entry.id) })
        }
        if (entry.outcome !is Outcome.Error) AddToNotes(model, entry.id, withSteps = false)
        if (entry.linked) {
            FilterChip(
                selected = entry.live,
                onClick = { model.setLive(entry.id, !entry.live) },
                label = { Text(tr("Live")) },
            )
        }
    }
}

/** Tap to use the result in the next formula; hold to copy it as text. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Result(value: Outcome.Value, shown: Shown, model: AppViewModel) {
    // What is copied or used again has all digits.
    @Composable
    fun use(text: String) = Modifier.combinedClickable(
        onClickLabel = tr("Use this result"),
        onLongClickLabel = tr("Copy"),
        onLongClick = { model.copy(text) },
        onClick = { model.insertResult(text) },
    )

    @Composable
    fun Line(sign: String?, text: String, full: String, large: Boolean) = Row(
        Modifier.horizontalScroll(rememberScrollState()).then(use(full)),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        sign?.let { Text(it, fontSize = if (large) 20.sp else TextUnit.Unspecified) }
        MathText(model.formula(text), text, fontSize = if (large) 24.sp else 18.sp)
    }

    val approx = shown.approx
    if (approx != null && model.decimalFirst) {
        Line("≈", approx, value.approx ?: value.exact, large = true)
        Line("=", shown.exact, value.exact, large = false)
    } else {
        Line(null, shown.exact, value.exact, large = true)
        approx?.let { Line("≈", it, value.approx ?: value.exact, large = false) }
    }
}
