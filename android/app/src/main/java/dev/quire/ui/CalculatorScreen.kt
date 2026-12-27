package dev.quire.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.InputChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dev.quire.core.Entry
import dev.quire.core.Outcome

@Composable
fun CalculatorScreen(model: AppViewModel) {
    var input by rememberSaveable(stateSaver = TextFieldValue.Saver) { mutableStateOf(TextFieldValue()) }
    val history = model.document.history
    val list = rememberLazyListState()
    LaunchedEffect(history.size) {
        if (history.isNotEmpty()) list.animateScrollToItem(history.lastIndex)
    }

    Column(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
        LazyColumn(
            Modifier.weight(1f).fillMaxWidth(),
            state = list,
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            if (history.isEmpty()) {
                item { Help() }
            } else {
                item {
                    TextButton(onClick = model::clearHistory) { Text("Clear history") }
                }
            }
            items(history, key = { it.id }) { entry ->
                HistoryItem(
                    entry,
                    onReuse = { input = TextFieldValue(entry.input, TextRange(entry.input.length)) },
                    onLive = { model.setLive(entry.id, it) },
                    onPlot = model::plotFromCalculator,
                )
            }
        }
        Definitions(
            model,
            onEdit = { input = TextFieldValue(it, TextRange(it.length)) },
        )
        EntryRow(
            value = input,
            onValueChange = { input = it },
            label = "Expression",
            action = "Enter",
            running = model.running,
            onStop = model::stop,
            onSubmit = {
                model.submit(input.text)
                input = TextFieldValue()
            },
        )
    }
}

@Composable
private fun Help() {
    Text(
        "Try integrate(x*sin(x),x), or define a variable with a:=3 and a function with f(x):=a*x^2.",
        Modifier.padding(top = 16.dp),
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}

@Composable
private fun Definitions(model: AppViewModel, onEdit: (String) -> Unit) {
    LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        items(model.document.definitions, key = { it.name }) { definition ->
            InputChip(
                selected = false,
                onClick = { onEdit(definition.text) },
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
                    Text(
                        "✕",
                        Modifier
                            .clickable(onClickLabel = "Delete ${definition.name}") {
                                model.deleteDefinition(definition.name)
                            }
                            .padding(8.dp),
                    )
                },
            )
        }
    }
}

@Composable
private fun HistoryItem(entry: Entry, onReuse: () -> Unit, onLive: (Boolean) -> Unit, onPlot: (String) -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(
                entry.input,
                Modifier.clickable(onClickLabel = "Edit again", onClick = onReuse),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                fontFamily = FontFamily.Monospace,
            )
            when (val outcome = entry.outcome) {
                is Outcome.Value -> SelectionContainer {
                    Column {
                        Text(
                            outcome.exact,
                            fontFamily = FontFamily.Monospace,
                            style = MaterialTheme.typography.titleMedium,
                        )
                        outcome.approx?.let { Text("≈ $it", fontFamily = FontFamily.Monospace) }
                    }
                }
                is Outcome.Defined -> Text("Defined")
                is Outcome.Error -> Text(outcome.message, color = MaterialTheme.colorScheme.error)
            }
        }
        (entry.outcome as? Outcome.Defined)?.call?.let { call ->
            TextButton(onClick = { onPlot(call) }) { Text("Plot") }
        }
        if (entry.linked) {
            FilterChip(selected = entry.live, onClick = { onLive(!entry.live) }, label = { Text("Live") })
        }
    }
}

/** A text field with its button, shared by both screens. */
@Composable
fun EntryRow(
    value: TextFieldValue,
    onValueChange: (TextFieldValue) -> Unit,
    label: String,
    action: String,
    running: Boolean,
    onStop: () -> Unit,
    onSubmit: () -> Unit,
) {
    Row(
        Modifier.fillMaxWidth().padding(vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        OutlinedTextField(
            value = value,
            onValueChange = onValueChange,
            modifier = Modifier.weight(1f),
            label = { Text(label) },
            singleLine = true,
            keyboardOptions = KeyboardOptions(
                capitalization = KeyboardCapitalization.None,
                autoCorrectEnabled = false,
                imeAction = ImeAction.Done,
            ),
            keyboardActions = KeyboardActions(onDone = { if (!running) onSubmit() }),
        )
        if (running) {
            Button(onClick = onStop) { Text("Stop") }
        } else {
            Button(onClick = onSubmit, enabled = value.text.isNotBlank()) { Text(action) }
        }
    }
}
