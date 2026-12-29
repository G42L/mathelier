package io.github.g42l.mathelier.ui

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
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
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.g42l.mathelier.core.Entry
import io.github.g42l.mathelier.core.Field
import io.github.g42l.mathelier.core.Outcome
import io.github.g42l.mathelier.math.MathText

@Composable
fun CalculatorScreen(model: AppViewModel) {
    val history = model.document.history
    val list = rememberLazyListState()
    var confirming by remember { mutableStateOf(false) }
    if (confirming) {
        ClearHistoryDialog(onDismiss = { confirming = false }, onConfirm = model::clearHistory)
    }
    LaunchedEffect(history.size, model.keypadOpen) {
        // One more than the entries: the first item is the "Clear" button.
        if (history.isNotEmpty()) list.animateScrollToItem(history.size)
    }

    val wide = LocalFrame.current.wide
    val keypad: @Composable () -> Unit = { FieldKeypad(model, Field.Calculator) }
    Beside(side = if (wide && model.keypadOpen && !model.textMode) keypad else null) {
        Work(model, list, onClear = { confirming = true })
    }
}

@Composable
private fun RowScope.Work(model: AppViewModel, list: LazyListState, onClear: () -> Unit) {
    val history = model.document.history
    Column(Modifier.weight(1f).fillMaxHeight()) {
        LazyColumn(
            Modifier.weight(1f).fillMaxWidth(),
            state = list,
            contentPadding = PaddingValues(horizontal = 16.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            item {
                if (history.isEmpty()) Help()
                else Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                    IconAction(MathelierIcons.Delete, "Clear history", onClick = onClear)
                }
            }
            items(history, key = { it.id }) { HistoryItem(it, model) }
        }
        Definitions(model)
        model.inputError?.let {
            Text(it, Modifier.padding(horizontal = 16.dp), color = MaterialTheme.colorScheme.error)
        }
        InputBar(model, Field.Calculator, label = "Expression", action = "Calculate", icon = MathelierIcons.Enter)
    }
}

/** An icon is easily touched by accident, and this cannot be undone. */
@Composable
private fun ClearHistoryDialog(onDismiss: () -> Unit, onConfirm: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Clear the history?") },
        text = { Text("Variables, functions and graphs stay.") },
        confirmButton = {
            TextButton(
                onClick = {
                    onConfirm()
                    onDismiss()
                },
            ) { Text("Clear") }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Cancel") } },
    )
}

@Composable
private fun Help() {
    Text(
        "Type a formula below. Define a variable with a := 3, or a function with f(x) := a·x².",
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
                    contentDescription = if (degrees) "Angles in degrees" else "Angles in radians"
                },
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
                        "Delete ${definition.name}",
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

@Composable
private fun HistoryItem(entry: Entry, model: AppViewModel) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            MathText(
                model.formula(entry.input),
                entry.input,
                Modifier
                    .horizontalScroll(rememberScrollState())
                    .clickable(onClickLabel = "Edit again") { model.reuse(entry.input) },
                fontSize = 18.sp,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            when (val outcome = entry.outcome) {
                is Outcome.Value -> {
                    Result(outcome, model)
                    if (entry.degrees) {
                        Text(
                            "in degrees",
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
                is Outcome.Defined -> Text("Defined")
                is Outcome.Error -> Text(outcome.message, color = MaterialTheme.colorScheme.error)
            }
        }
        (entry.outcome as? Outcome.Defined)?.call?.let { call ->
            IconAction(MathelierIcons.Plot, "Plot $call", onClick = { model.plotFromCalculator(call) })
        }
        if (entry.linked) {
            FilterChip(
                selected = entry.live,
                onClick = { model.setLive(entry.id, !entry.live) },
                label = { Text("Live") },
            )
        }
    }
}

/** Tap to use the result in the next formula; hold to copy it as text. */
@OptIn(ExperimentalFoundationApi::class)
@Suppress("DEPRECATION") // The replacement clipboard is asynchronous for no gain here.
@Composable
private fun Result(value: Outcome.Value, model: AppViewModel) {
    val clipboard = LocalClipboardManager.current
    MathText(
        model.formula(value.exact),
        value.exact,
        Modifier
            .horizontalScroll(rememberScrollState())
            .combinedClickable(
                onClickLabel = "Use this result",
                onLongClickLabel = "Copy",
                onLongClick = { clipboard.setText(AnnotatedString(value.exact)) },
                onClick = { model.insertResult(value.exact) },
            ),
        fontSize = 24.sp,
    )
    value.approx?.let {
        Row(
            Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("≈")
            MathText(model.formula(it), it, fontSize = 18.sp)
        }
    }
}
