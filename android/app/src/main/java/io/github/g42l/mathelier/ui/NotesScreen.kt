package io.github.g42l.mathelier.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.g42l.mathelier.core.Field
import io.github.g42l.mathelier.core.Note
import io.github.g42l.mathelier.core.NoteFormula
import io.github.g42l.mathelier.core.Outcome
import io.github.g42l.mathelier.core.tr
import io.github.g42l.mathelier.math.MathText

/** A page of text and formulas, whose results follow the variables. */
@Composable
fun NotesScreen(model: AppViewModel) {
    val wide = LocalSpace.current.wide
    val keypad: @Composable () -> Unit = { FieldKeypad(model, Field.Notes) }
    Beside(side = if (wide && model.keypadOpen && !model.textMode && !model.isWriting) keypad else null) { Page(model) }
}

@Composable
private fun RowScope.Page(model: AppViewModel) {
    val notes = model.notes
    val list = rememberLazyListState()
    val fold = keypadFolder(model)
    var before by remember { mutableIntStateOf(notes.items.size) }
    LaunchedEffect(Unit) {
        val at = notes.items.indexOfFirst { it.id == model.noteToShow }
        model.noteToShow = null
        if (at >= 0) list.scrollToItem(at)
    }
    LaunchedEffect(notes.items.size, model.keypadOpen) {
        val changed = model.selectedNote ?: model.insertBelow
        val at = notes.items.indexOfFirst { it.id == changed }
        // What was added at the end, or what is being changed above the keypad.
        val target = if (at >= 0) at else if (notes.items.size > before) notes.items.lastIndex else -1
        before = notes.items.size
        if (target >= 0 && list.layoutInfo.visibleItemsInfo.none { it.index == target && it.offset + it.size <= list.layoutInfo.viewportEndOffset }) {
            list.animateScrollToItem(target)
        }
    }
    val busy = model.selectedNote != null || model.insertBelow != null
    BackHandler(enabled = busy && !model.keypadOpen, onBack = model::leaveNote)
    Column(Modifier.weight(1f).fillMaxHeight(), horizontalAlignment = Alignment.CenterHorizontally) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp)) {
            IconAction(MathelierIcons.Plot, tr("Add the graph"), onClick = { model.addPicture(drawing = false) })
            IconAction(MathelierIcons.Polygon, tr("Add the drawing"), onClick = { model.addPicture(drawing = true) })
            Spacer(Modifier.weight(1f))
            IconAction(MathelierIcons.Undo, tr("Undo"), onClick = model::undoNotes, enabled = notes.canUndo)
            IconAction(MathelierIcons.Redo, tr("Redo"), onClick = model::redoNotes, enabled = notes.canRedo)
            if (notes.items.isNotEmpty()) ShareButton { asPdf ->
                model.leaveNote()
                model.share(asPdf, Color.White) { notesSheet(model) }
            }
        }
        LazyColumn(
            Modifier.weight(1f).fillMaxWidth().pointerInput(fold) {
                detectTapGestures {
                    fold()
                    model.leaveNote()
                }
            },
            state = list,
            contentPadding = PaddingValues(start = 8.dp, end = 8.dp, bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            if (notes.items.isEmpty()) item { Help() }
            items(notes.items, key = { it.id }) { note ->
                val chosen = note.id == model.selectedNote
                Box(
                    Modifier
                        // Longer lines are hard to read.
                        .widthIn(max = 840.dp)
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(12.dp))
                        .background(if (chosen) MaterialTheme.colorScheme.surfaceVariant else Color.Transparent),
                ) {
                    when {
                        note.formula != null -> Column {
                            FormulaNote(model, note, note.formula)
                            Steps(model, note.formula)
                        }
                        note.isPicture -> Picture(model, note, chosen)
                        chosen -> Writing(model, note)
                        else -> TextNote(model, note)
                    }
                }
                if (note.id == model.insertBelow) HorizontalDivider(Modifier.padding(8.dp), 3.dp, MaterialTheme.colorScheme.primary)
            }
        }
        model.notes.items.find { it.id == model.selectedNote }?.let { NoteTools(model, it) }
        model.inputError?.let {
            Text(
                it,
                Modifier.padding(horizontal = 16.dp).semantics { liveRegion = LiveRegionMode.Polite },
                color = MaterialTheme.colorScheme.error,
            )
        }
        if (!model.isWriting) {
            val changing = model.selectedNote != null
            InputBar(
                model, Field.Notes,
                label = if (changing) tr("Change the formula") else tr("Formula"),
                action = if (changing) tr("Done") else tr("Add the formula"),
                icon = if (changing) MathelierIcons.Check else MathelierIcons.Enter,
                leading = {
                    if (!changing) IconAction(MathelierIcons.Letter, tr("Add text"), onClick = { model.addText(model.insertBelow) })
                },
            )
        }
    }
}

@Composable
private fun Help() {
    Text(
        tr("Write down how you solve a problem: text with the T, formulas in the field below. Results follow when a variable changes. The icons above add a copy of your graph or your drawing."),
        Modifier.padding(horizontal = 8.dp),
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}

@Composable
private fun noteStyle(title: Boolean): TextStyle =
    if (title) MaterialTheme.typography.titleLarge.copy(fontWeight = FontWeight.Bold) else MaterialTheme.typography.bodyLarge

/** Lines that begin with a hyphen are items of a list. */
private fun withDots(text: String) = text.lines().joinToString("\n") { if (it.startsWith("- ")) "•" + it.drop(1) else it }

@Composable
private fun TextNote(model: AppViewModel, note: Note) {
    Text(
        withDots(note.text),
        Modifier
            .fillMaxWidth()
            .clickable(onClickLabel = tr("Edit")) { model.selectNote(note.id) }
            .padding(8.dp)
            .semantics { if (note.title) heading() },
        color = MaterialTheme.colorScheme.onSurface,
        style = noteStyle(note.title),
    )
}

@Composable
private fun Writing(model: AppViewModel, note: Note) {
    val focus = remember { FocusRequester() }
    var value by remember { mutableStateOf(TextFieldValue(note.text, TextRange(note.text.length))) }
    LaunchedEffect(Unit) { focus.requestFocus() }
    BasicTextField(
        value,
        {
            val typed = it.text != value.text
            value = it
            if (typed) model.writeNote(note.id, it.text)
        },
        Modifier
            .fillMaxWidth()
            .focusRequester(focus)
            .padding(8.dp)
            .semantics { contentDescription = tr("Text") },
        textStyle = noteStyle(note.title).copy(color = MaterialTheme.colorScheme.onSurface),
        cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
        decorationBox = { field ->
            if (value.text.isEmpty()) Text(tr("Text"), style = noteStyle(note.title), color = MaterialTheme.colorScheme.onSurfaceVariant)
            field()
        },
    )
}

/** The result with its sign, in the order that somebody chose, and how to copy it. */
internal class Said(val sign: String, val text: String, val full: String)

internal fun said(formula: NoteFormula, decimalFirst: Boolean): List<Said> {
    val value = formula.entry.outcome as? Outcome.Value ?: return emptyList()
    if (formula.plain) return emptyList()
    val exact = Said(if (formula.equal) "=" else "→", formula.entry.shown?.exact ?: value.exact, value.exact)
    val approx = (formula.entry.shown?.approx ?: value.approx)?.let { Said("≈", it, value.approx ?: it) }
    return if (decimalFirst && approx != null) listOf(approx, exact) else listOfNotNull(exact, approx)
}

@OptIn(ExperimentalFoundationApi::class, ExperimentalLayoutApi::class)
@Composable
private fun FormulaNote(model: AppViewModel, note: Note, formula: NoteFormula) {
    val entry = formula.entry
    val scheme = MaterialTheme.colorScheme

    /** A long formula scrolls on its own. */
    @Composable
    fun Piece(sign: String?, text: String, full: String, size: TextUnit, color: Color) = Row(
        Modifier
            .combinedClickable(
                onClickLabel = tr("Edit"),
                onLongClickLabel = tr("Copy"),
                onLongClick = { model.copy(full) },
                onClick = { model.selectNote(note.id) },
            )
            .horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        sign?.let { Text(it, fontSize = size, color = color) }
        MathText(model.formula(text), text, fontSize = size, color = color)
    }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(
            Modifier.weight(1f).clickable(onClickLabel = tr("Edit")) { model.selectNote(note.id) }.padding(8.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
                itemVerticalAlignment = Alignment.CenterVertically,
            ) {
                Piece(null, entry.input, entry.input, 20.sp, scheme.onSurface)
                for (s in said(formula, model.decimalFirst)) Piece(s.sign, s.text, s.full, 20.sp, scheme.primary)
                if (entry.outcome == Outcome.Pending) Text("…", fontSize = 20.sp, color = scheme.onSurfaceVariant)
            }
            (entry.outcome as? Outcome.Error)?.let { Text(it.message, color = scheme.error) }
            entry.warning?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = scheme.error) }
            formula.changed?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = scheme.onSurfaceVariant) }
            if (entry.degrees) Text(tr("in degrees"), style = MaterialTheme.typography.labelSmall, color = scheme.onSurfaceVariant)
        }
        (entry.outcome as? Outcome.Defined)?.call?.let { call ->
            IconAction(MathelierIcons.Plot, tr("Plot {0}", call), onClick = { model.plotFromCalculator(call) })
        }
        if (entry.steps) {
            IconAction(
                MathelierIcons.Steps, if (formula.unfolded) tr("Hide the steps") else tr("Show the steps"),
                onClick = { model.unfoldNote(note.id, !formula.unfolded) },
                tint = if (formula.unfolded) scheme.primary else null,
            )
        }
    }
}

/** How a result comes about, below its formula. */
@Composable
private fun Steps(model: AppViewModel, formula: NoteFormula) {
    if (!formula.unfolded || !formula.entry.steps) return
    Column(Modifier.padding(start = 16.dp, end = 8.dp, bottom = 8.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        val worked = model.workedNotes[formula.worked] ?: return@Column Text("…", color = MaterialTheme.colorScheme.onSurfaceVariant)
        worked.exceptionOrNull()?.let { Text(it.message.orEmpty(), color = MaterialTheme.colorScheme.error) }
        worked.getOrNull()?.steps?.forEachIndexed { i, step -> StepItem(model, i + 1, step, 18.sp) }
    }
}

@Composable
private fun Picture(model: AppViewModel, note: Note, chosen: Boolean) {
    Box(Modifier.fillMaxWidth().clickable(onClickLabel = tr("Edit")) { model.selectNote(note.id) }.padding(8.dp)) {
        note.graph?.let { GraphPicture(model, it) }
        note.drawing?.let { DrawingPicture(it) }
        if (!chosen) return@Box
        Row(Modifier.align(Alignment.TopEnd).padding(4.dp).background(MaterialTheme.colorScheme.surfaceVariant, RoundedCornerShape(24.dp))) {
            IconAction(MathelierIcons.FitHeight, tr("Higher"), onClick = { model.reshapePicture(note.id, higher = true) })
            IconAction(MathelierIcons.Flatter, tr("Lower"), onClick = { model.reshapePicture(note.id, higher = false) })
            IconAction(
                MathelierIcons.Edit, if (note.graph != null) tr("Open in Graphs") else tr("Open in Geometry"),
                onClick = { model.openPicture(note) },
            )
            IconAction(MathelierIcons.Again, tr("Take it again as it is now"), onClick = { model.takePicture(note) })
        }
    }
}

/** What can be done with the chosen note. */
@Composable
private fun NoteTools(model: AppViewModel, note: Note) {
    val items = model.notes.items
    // An empty text goes away as soon as something else is chosen.
    val written = note.formula != null || note.isPicture || note.text.isNotBlank()
    Row(
        Modifier
            .padding(horizontal = 8.dp)
            .padding(top = 4.dp, bottom = 8.dp)
            .background(MaterialTheme.colorScheme.surfaceVariant, RoundedCornerShape(24.dp))
            .horizontalScroll(rememberScrollState()),
    ) {
        if (note.formula == null && !note.isPicture) {
            IconAction(
                MathelierIcons.Heading, tr("Title"), onClick = { model.makeTitle(note.id, !note.title) },
                tint = if (note.title) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outline,
            )
        }
        IconAction(MathelierIcons.Letter, tr("Add text below"), onClick = { model.addText(note.id) }, enabled = written)
        IconAction(MathelierIcons.Formula, tr("Add a formula below"), onClick = { model.addFormula(note.id) }, enabled = written)
        IconAction(MathelierIcons.Up, tr("Move up"), onClick = { model.moveNote(note.id, up = true) }, enabled = note.id != items.first().id)
        IconAction(MathelierIcons.Down, tr("Move down"), onClick = { model.moveNote(note.id, up = false) }, enabled = note.id != items.last().id)
        IconAction(MathelierIcons.Delete, tr("Delete the note"), onClick = { model.deleteNote(note.id) })
        if (note.formula == null) IconAction(MathelierIcons.Check, tr("Done"), onClick = model::leaveNote)
    }
}

/** On paper, texts have the size that people print. */
internal fun Sheet.notesSheet(model: AppViewModel) {
    val ink = Color(0xFF1B1F24)
    model.notes.items.forEachIndexed { i, note ->
        val formula = note.formula
        if (i > 0) space(if (note.title) 20 else 10)
        note.graph?.let { graph ->
            val paths = model.shapes(graph, drawingSize(graph.ratio))
            drawing(graph.ratio) { drawGraph(graph, paths, Ink.Print, it) }
            for (plot in graph.plots) {
                space(5)
                formula(model.formula(plot.shown), 13f, ink, indent = 18, dot = Ink.Print.curve(plot.color))
            }
            for (line in remarks(graph)) {
                space(4)
                text(line, 11.sp, indent = 18)
            }
        }
        note.drawing?.let { drawing(it.ratio) { measurer -> drawDrawing(it, Ink.Print, measurer) } }
        if (note.isPicture) return@forEachIndexed
        if (formula == null) {
            // A page can end after each line, and after a while within one.
            for (line in withDots(note.text).lines().flatMap(::inParts)) {
                if (note.title) text(line, 17.sp, Color(0xFF16304A), bold = true) else text(line, 12.sp, ink)
            }
        } else {
            formula(model.formula(formula.entry.input), 16f, ink)
            for (s in said(formula, model.decimalFirst)) {
                space(5)
                formula(model.formula(s.text), 16f, Color(0xFF16304A), indent = 18, mark = s.sign)
            }
            (formula.entry.outcome as? Outcome.Error)?.let { text(it.message, color = Color(0xFFB3261E), indent = 18) }
            if (formula.unfolded) model.workedNotes[formula.worked]?.getOrNull()?.let { steps(model, it, 10, 13f, 18) }
        }
    }
    space(18)
    text("Mathelier", 9.sp, Color(0xFF8A8778))
}

private const val LONG = 2_000

private fun inParts(line: String): List<String> {
    if (line.length <= LONG) return listOf(line)
    val end = line.lastIndexOf(' ', LONG).takeIf { it > 0 } ?: LONG
    return listOf(line.take(end)) + inParts(line.drop(end).trimStart())
}
