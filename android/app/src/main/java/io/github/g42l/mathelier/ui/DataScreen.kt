package io.github.g42l.mathelier.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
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
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.g42l.mathelier.core.At
import io.github.g42l.mathelier.core.Cell
import io.github.g42l.mathelier.core.CellKind
import io.github.g42l.mathelier.core.Column as TableColumn
import io.github.g42l.mathelier.core.MAX_COLUMNS
import io.github.g42l.mathelier.core.MAX_ROWS
import io.github.g42l.mathelier.core.tr

private val CellWidth = 96.dp
private val CellHeight = 44.dp
private val NumberWidth = 44.dp

@Composable
fun DataScreen(model: AppViewModel) {
    if (model.showStatistics) {
        BackHandler { model.showStatistics = false }
        Centered { StatisticsScreen(model) }
        return
    }
    if (model.showFinance) {
        BackHandler { model.showFinance = false }
        Centered { FinanceScreen(model) }
        return
    }
    Parts(
        top = { TableTools(model) },
        work = { Grid(model, Modifier.fillMaxSize()) },
        below = { Column(Modifier.verticalScroll(rememberScrollState())) { TableEntry(model) } },
        belowAtSide = true,
    )
}

@Composable
private fun TableEntry(model: AppViewModel) {
    model.tableError?.let {
        Text(it, Modifier.padding(horizontal = 16.dp), color = MaterialTheme.colorScheme.error)
    }
    when (val column = model.editedColumn) {
        null -> CellEntry(model)
        else -> ColumnPanel(column, model)
    }
}

@Suppress("DEPRECATION") // The replacement clipboard is asynchronous for no gain here.
@Composable
private fun TableTools(model: AppViewModel) {
    val clipboard = LocalClipboardManager.current
    val space = LocalSpace.current
    // Everything stays in one line: phones only have room for icons.
    val named = (if (space.wide) space.side else space.width) >= 560.dp
    Row(
        Modifier.fillMaxWidth().padding(start = 8.dp, end = 4.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row {
            Opener(MathelierIcons.Bars, tr("Statistics"), named) {
                model.storeCell()
                model.showStatistics = true
            }
            Opener(MathelierIcons.Money, tr("Finance"), named) {
                model.storeCell()
                model.showFinance = true
            }
        }
        Row {
            IconAction(MathelierIcons.Undo, tr("Undo"), onClick = model::undoTable)
            IconAction(
                MathelierIcons.Copy,
                tr("Copy the table"),
                onClick = { clipboard.setText(AnnotatedString(model.copyTable())) },
            )
            IconAction(
                MathelierIcons.Paste,
                tr("Paste at {0}", model.selected.name),
                onClick = { clipboard.getText()?.let { model.paste(it.text) } },
            )
            IconAction(MathelierIcons.Delete, tr("Clear the table"), onClick = model::clearTable)
        }
    }
}

/** Opens another screen, so it stands out from what changes the table. */
@Composable
private fun Opener(icon: ImageVector, name: String, named: Boolean, onClick: () -> Unit) {
    if (named) {
        Button(onClick = onClick, Modifier.padding(horizontal = 4.dp)) {
            SmallIcon(icon, null)
            Spacer(Modifier.width(8.dp))
            Text(name)
        }
    } else {
        Named(name) {
            FilledIconButton(onClick = onClick) { Icon(icon, name) }
        }
    }
}

@Composable
private fun Grid(model: AppViewModel, modifier: Modifier) {
    val table = model.table
    val selected = model.selected
    // Always some empty space to grow into.
    val fitting = (LocalSpace.current.width / CellWidth).toInt() + 1
    val columns = maxOf(table.size + 2, selected.column + 2, fitting).coerceAtMost(MAX_COLUMNS)
    val rows = maxOf((table.maxOfOrNull { it.cells.size } ?: 0) + 20, selected.row + 20).coerceAtMost(MAX_ROWS)
    val across = rememberScrollState()
    val list = rememberLazyListState()
    LaunchedEffect(selected) {
        val visible = list.layoutInfo.visibleItemsInfo
        if (visible.isEmpty()) return@LaunchedEffect
        // The last visible row may be cut off.
        if (selected.row <= visible.first().index || selected.row >= visible.last().index - 1) {
            list.animateScrollToItem((selected.row - visible.size / 2).coerceAtLeast(0))
        }
    }

    Column(modifier) {
        Row {
            Box(Modifier.width(NumberWidth).height(CellHeight + 8.dp))
            Row(Modifier.horizontalScroll(across)) {
                repeat(columns) { c -> Header(c, table.getOrNull(c)) { model.editColumn(c) } }
            }
        }
        LazyColumn(state = list) {
            items(rows) { r ->
                Row {
                    Box(Modifier.width(NumberWidth).height(CellHeight), Alignment.Center) {
                        Text("${r + 1}", color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    Row(Modifier.horizontalScroll(across)) {
                        repeat(columns) { c ->
                            val at = At(c, r)
                            CellBox(at, table.getOrNull(c)?.cells?.getOrNull(r), at == selected, model)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun Header(index: Int, column: TableColumn?, onClick: () -> Unit) {
    val letter = "${'A' + index}"
    Column(
        Modifier
            .width(CellWidth)
            .height(CellHeight + 8.dp)
            .background(MaterialTheme.colorScheme.surfaceVariant)
            .border(0.5.dp, MaterialTheme.colorScheme.outlineVariant)
            .clickable(onClickLabel = tr("Name or formula"), onClick = onClick)
            .semantics(mergeDescendants = true) { contentDescription = tr("Column {0}", letter) },
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        val name = column?.name.orEmpty()
        Text(if (name.isEmpty()) letter else "$letter  $name", fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        if (!column?.formula.isNullOrEmpty()) {
            Text(
                "= ${column?.formula}",
                style = MaterialTheme.typography.bodySmall,
                fontFamily = FontFamily.Monospace,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun CellBox(at: At, cell: Cell?, selected: Boolean, model: AppViewModel) {
    val colors = MaterialTheme.colorScheme
    // While typing, the cell already shows the new text.
    val editing = selected && model.cellText != cell?.typed.orEmpty()
    val text = if (editing) model.cellText else cell?.shown.orEmpty()
    val isError = !editing && cell?.kind == CellKind.Error
    Box(
        Modifier
            .width(CellWidth)
            .height(CellHeight)
            .border(
                if (selected) 2.dp else 0.5.dp,
                if (selected) colors.primary else colors.outlineVariant,
            )
            .clickable { model.select(at) }
            .semantics(mergeDescendants = true) { contentDescription = "${at.name} $text" }
            .padding(horizontal = 8.dp),
        contentAlignment = if (cell?.kind == CellKind.Number) Alignment.CenterEnd else Alignment.CenterStart,
    ) {
        Text(
            if (isError) tr("Error") else text,
            color = if (isError) colors.error else colors.onSurface,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            textAlign = if (cell?.kind == CellKind.Number) TextAlign.End else TextAlign.Start,
        )
    }
}

/** Numbers by default; `=` switches to the full keyboard for a formula. */
@Composable
private fun CellEntry(model: AppViewModel) {
    val at = model.selected
    val column = model.table.getOrNull(at.column)
    val cell = column?.cells?.getOrNull(at.row)
    var words by remember(at) { mutableStateOf(false) }
    val calculated = !column?.formula.isNullOrEmpty()
    Column(Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) {
        if (cell?.kind == CellKind.Error && model.cellText == cell.typed) {
            Text("${at.name}: ${cell.shown}", color = MaterialTheme.colorScheme.error)
        }
        if (calculated) {
            Text(
                tr("Column {0} is calculated. Tap its heading to change the formula.", column?.title),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            return@Column
        }
        Row(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            // With a real keyboard, a chosen cell can be typed into at once.
            val keyboard = hasKeyboard()
            val focus = remember { FocusRequester() }
            LaunchedEffect(at, keyboard) { if (keyboard) focus.requestFocus() }
            OutlinedTextField(
                value = model.cellText,
                onValueChange = { model.cellText = it },
                modifier = Modifier.weight(1f).focusRequester(focus).onPreviewKeyEvent { model.cellKey(it.nativeKeyEvent) },
                label = { Text(at.name) },
                singleLine = true,
                keyboardOptions = KeyboardOptions(
                    capitalization = KeyboardCapitalization.None,
                    autoCorrectEnabled = false,
                    keyboardType =
                        if (words || model.cellText.startsWith("=")) KeyboardType.Text else KeyboardType.Decimal,
                    imeAction = ImeAction.Next,
                ),
                keyboardActions = KeyboardActions(onNext = { model.nextCell() }),
            )
            TextButton(
                onClick = {
                    words = true
                    if (model.cellText.isEmpty()) model.cellText = "="
                },
            ) { Text(if (words) "abc" else "=") }
            ActionButton(MathelierIcons.Next, tr("Next cell"), onClick = model::nextCell)
        }
    }
}

/** Name and formula of a column, in place of the cell entry. */
@Composable
private fun ColumnPanel(index: Int, model: AppViewModel) {
    BackHandler { model.editColumn(null) }
    val column = model.table.getOrNull(index)
    var name by rememberSaveable(index) { mutableStateOf(column?.name.orEmpty()) }
    var formula by rememberSaveable(index) { mutableStateOf(column?.formula.orEmpty()) }
    val plain = KeyboardOptions(capitalization = KeyboardCapitalization.None, autoCorrectEnabled = false)
    Column(
        Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Text(tr("Column {0}", 'A' + index), style = MaterialTheme.typography.titleMedium)
        OutlinedTextField(
            name, { name = it },
            Modifier.fillMaxWidth(),
            label = { Text(tr("Name")) },
            supportingText = { Text(tr("For the calculator, as in mean(name)")) },
            singleLine = true,
            keyboardOptions = plain,
        )
        OutlinedTextField(
            formula, { formula = it },
            Modifier.fillMaxWidth(),
            label = { Text(tr("Formula for every row")) },
            supportingText = { Text(tr("Such as A^2 or B-mean(B). Replaces typed cells.")) },
            singleLine = true,
            keyboardOptions = plain,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            IconAction(MathelierIcons.Delete, tr("Clear column"), onClick = { model.clearColumn(index) })
            Spacer(Modifier.weight(1f))
            TextButton(onClick = { model.editColumn(null) }) { Text(tr("Cancel")) }
            Button(onClick = { model.setUpColumn(index, name, formula) }) { Text(tr("Save")) }
        }
    }
}
