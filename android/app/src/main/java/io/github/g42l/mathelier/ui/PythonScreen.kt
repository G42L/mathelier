package io.github.g42l.mathelier.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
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
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.g42l.mathelier.core.tr

private val Code = TextStyle(fontFamily = FontFamily.Monospace, fontSize = 14.sp, lineHeight = 21.sp)
private val CodeKeyboard = KeyboardOptions(
    capitalization = KeyboardCapitalization.None,
    autoCorrectEnabled = false,
    keyboardType = KeyboardType.Ascii,
)

@Composable
fun PythonScreen(model: AppViewModel) {
    val focus = LocalFocusManager.current
    var editing by remember { mutableStateOf(false) }
    val wide = LocalSpace.current.wide
    val console: @Composable () -> Unit = { ConsolePanel(model, Modifier.fillMaxSize()) }
    Parts(
        work = {
            Column(Modifier.fillMaxSize()) {
                ScriptTools(model, onRun = {
                    focus.clearFocus()
                    model.runScript()
                })
                model.scriptError?.let {
                    Text(it, Modifier.padding(horizontal = 16.dp, vertical = 4.dp), color = MaterialTheme.colorScheme.error)
                }
                Editor(
                    model,
                    Modifier.weight(1f).onFocusChanged {
                        editing = it.hasFocus
                        // Both don't fit next to the keyboard.
                        if (it.hasFocus && !wide) model.showConsole = false
                    },
                    onTyped = { if (!wide) model.showConsole = false },
                )
            }
        },
        side = if (model.showConsole) console else null,
        sideShare = 0.5f,
        below = { if (editing && (wide || !model.showConsole)) CodeKeys(model) },
    )
}

@Composable
private fun ScriptTools(model: AppViewModel, onRun: () -> Unit) {
    var menu by rememberSaveable { mutableStateOf(false) }
    var naming by rememberSaveable { mutableStateOf<String?>(null) }
    var deleting by rememberSaveable { mutableStateOf(false) }
    val name = model.scriptName
    Row(Modifier.fillMaxWidth().padding(start = 8.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        val typed = naming
        if (typed != null) {
            BasicTextField(
                typed,
                { naming = it },
                Modifier.weight(1f).padding(8.dp).semantics { contentDescription = tr("Name of the script") },
                textStyle = MaterialTheme.typography.titleMedium.copy(color = MaterialTheme.colorScheme.onSurface),
                singleLine = true,
                cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                keyboardOptions = CodeKeyboard.copy(imeAction = ImeAction.Done),
                keyboardActions = KeyboardActions { if (model.renameScript(typed)) naming = null },
            )
            IconAction(MathelierIcons.Check, tr("Rename"), onClick = { if (model.renameScript(typed)) naming = null })
            IconAction(MathelierIcons.Close, tr("Keep the old name"), onClick = { naming = null })
            return@Row
        }
        Box(Modifier.weight(1f)) {
            TextButton(onClick = { menu = true }, Modifier.semantics { contentDescription = tr("Script {0}", name) }) {
                Text(name, style = MaterialTheme.typography.titleMedium, maxLines = 1)
                Spacer(Modifier.width(4.dp))
                SmallIcon(MathelierIcons.Down, null)
            }
            DropdownMenu(menu, { menu = false }) {
                for (script in model.scripts) {
                    DropdownMenuItem(
                        text = { Text(script, fontWeight = if (script == name) FontWeight.Bold else null) },
                        onClick = {
                            menu = false
                            model.openScript(script)
                        },
                    )
                }
                HorizontalDivider()
                DropdownMenuItem(
                    text = { Text(tr("New script")) },
                    leadingIcon = { SmallIcon(MathelierIcons.Add, null) },
                    onClick = {
                        menu = false
                        model.newScript()
                    },
                )
                DropdownMenuItem(
                    text = { Text(tr("Rename")) },
                    leadingIcon = { SmallIcon(MathelierIcons.Edit, null) },
                    onClick = {
                        menu = false
                        naming = name
                    },
                )
                DropdownMenuItem(
                    text = { Text(tr("Delete")) },
                    leadingIcon = { SmallIcon(MathelierIcons.Delete, null) },
                    onClick = {
                        menu = false
                        deleting = true
                    },
                )
            }
        }
        IconAction(MathelierIcons.Undo, tr("Undo"), onClick = model::undoCode, enabled = model.canUndoCode)
        IconAction(
            MathelierIcons.Console,
            if (model.showConsole) tr("Hide the output") else tr("Show the output"),
            onClick = { model.showConsole = !model.showConsole },
        )
        if (model.scriptRunning) {
            IconAction(MathelierIcons.Stop, tr("Stop"), onClick = model::stopScript, tint = MaterialTheme.colorScheme.error)
        } else {
            IconAction(MathelierIcons.Run, tr("Run"), onClick = onRun, tint = MaterialTheme.colorScheme.primary)
        }
    }
    if (deleting) {
        AlertDialog(
            onDismissRequest = { deleting = false },
            title = { Text(tr("Delete {0}?", name)) },
            text = { Text(tr("This can't be undone.")) },
            confirmButton = {
                TextButton(onClick = {
                    deleting = false
                    model.deleteScript()
                }) { Text(tr("Delete")) }
            },
            dismissButton = { TextButton(onClick = { deleting = false }) { Text(tr("Keep")) } },
        )
    }
}

@Composable
private fun Editor(model: AppViewModel, modifier: Modifier, onTyped: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val colors = mapOf(
        Token.Keyword to curveColor(0),
        Token.Text to curveColor(2),
        Token.Number to curveColor(3),
        Token.Comment to scheme.onSurfaceVariant,
    )
    val code = model.code
    val coloured = remember(colors) {
        VisualTransformation { text ->
            val spans = pythonTokens(text.text).map { (range, token) ->
                AnnotatedString.Range(SpanStyle(color = colors.getValue(token)), range.first, range.last + 1)
            }
            TransformedText(AnnotatedString(text.text, spans), OffsetMapping.Identity)
        }
    }
    val lines = remember(code.text) { code.text.count { it == '\n' } + 1 }
    val failed = model.failedLine
    Row(modifier.fillMaxWidth().background(scheme.surface).verticalScroll(rememberScrollState())) {
        val numbers = remember(lines, failed) {
            val all = (1..lines).joinToString("\n")
            val start = if (failed != null && failed <= lines) (1 until failed).sumOf { "$it".length + 1 } else -1
            val mark = SpanStyle(color = scheme.onError, background = scheme.error)
            AnnotatedString(
                all,
                if (start < 0) emptyList() else listOf(AnnotatedString.Range(mark, start, start + "$failed".length)),
            )
        }
        Text(
            numbers,
            Modifier.widthIn(min = 36.dp).padding(start = 8.dp, end = 8.dp, top = 8.dp),
            style = Code.copy(color = scheme.onSurfaceVariant, textAlign = TextAlign.End),
            softWrap = false,
        )
        BasicTextField(
            code,
            {
                if (it.text != code.text) onTyped()
                model.changeCode(it)
            },
            Modifier
                .weight(1f)
                .horizontalScroll(rememberScrollState())
                .padding(top = 8.dp, end = 16.dp, bottom = 48.dp)
                .widthIn(min = 320.dp)
                .semantics { contentDescription = tr("Code") },
            textStyle = Code.copy(color = scheme.onSurface),
            cursorBrush = SolidColor(scheme.primary),
            keyboardOptions = CodeKeyboard,
            visualTransformation = coloured,
        )
    }
}

/** What takes several taps to find on a phone's keyboard. */
@Composable
private fun CodeKeys(model: AppViewModel) {
    Row(
        Modifier
            .fillMaxWidth()
            .background(MaterialTheme.colorScheme.surfaceVariant)
            .horizontalScroll(rememberScrollState()),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconAction(MathelierIcons.Indent, tr("Indent"), onClick = { model.changeCode(model.code.indented()) })
        for (key in listOf(":", "(", ")", "[", "]", "=", "\"", "'", ",", ".", "_", "+", "-", "*", "/", "<", ">", "#", "{", "}", "%")) {
            Box(
                Modifier
                    .clickable { model.changeCode(model.code.insert(key)) }
                    .width(42.dp)
                    .height(48.dp),
                Alignment.Center,
            ) { Text(key, style = Code.copy(fontSize = 18.sp)) }
        }
    }
}

@Composable
private fun ConsolePanel(model: AppViewModel, modifier: Modifier) {
    val scheme = MaterialTheme.colorScheme
    val output = model.console.output
    val list = rememberLazyListState()
    LaunchedEffect(output.size, output.lastOrNull(), model.scriptWaits) {
        if (output.isNotEmpty()) list.scrollToItem(output.lastIndex, Int.MAX_VALUE / 2)
    }
    Column(modifier.fillMaxWidth().background(scheme.surfaceVariant.copy(alpha = 0.5f))) {
        HorizontalDivider()
        SelectionContainer(Modifier.weight(1f).fillMaxWidth()) {
            LazyColumn(state = list, contentPadding = androidx.compose.foundation.layout.PaddingValues(12.dp)) {
                items(output) { item ->
                    when (item) {
                        is Output.Line -> Text(
                            item.text,
                            style = Code,
                            color = when (item.kind) {
                                Output.Kind.Normal -> scheme.onSurface
                                Output.Kind.Error -> scheme.error
                                Output.Kind.Typed -> scheme.primary
                            },
                        )
                        is Output.Picture -> PictureView(item)
                    }
                }
            }
        }
        // While a script calculates there is nothing to type.
        if (!model.scriptRunning || model.scriptWaits) {
            HorizontalDivider()
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(if (model.scriptWaits) "?" else ">>>", Modifier.padding(start = 12.dp), style = Code, color = scheme.primary)
                BasicTextField(
                    model.consoleLine,
                    { model.consoleLine = it },
                    Modifier
                        .weight(1f)
                        .padding(horizontal = 8.dp, vertical = 12.dp)
                        .semantics { contentDescription = if (model.scriptWaits) tr("Answer") else tr("Python line") },
                    textStyle = Code.copy(color = scheme.onSurface),
                    singleLine = true,
                    cursorBrush = SolidColor(scheme.primary),
                    keyboardOptions = CodeKeyboard.copy(imeAction = ImeAction.Send),
                    keyboardActions = KeyboardActions { model.sendLine() },
                )
                IconAction(MathelierIcons.Enter, tr("Send"), onClick = model::sendLine)
            }
        }
    }
}

@Composable
private fun PictureView(picture: Output.Picture) {
    val scheme = MaterialTheme.colorScheme
    val measurer = rememberTextMeasurer()
    val small = MaterialTheme.typography.labelSmall.copy(color = scheme.onSurfaceVariant)
    val colors = picture.series.indices.map { curveColor(it) }
    Column(Modifier.padding(vertical = 8.dp)) {
        Canvas(
            Modifier
                .fillMaxWidth()
                .height(220.dp)
                .background(scheme.surface)
                .clipToBounds()
                .semantics { contentDescription = tr("Picture with {0} points", picture.series.sumOf { it.points.size }) },
        ) {
            val map = Mapping(picture.view, size.width, size.height)
            drawAxes(map, measurer, small, scheme.outlineVariant, scheme.outline)
            picture.series.forEachIndexed { i, series ->
                if (series.line) {
                    val path = Path()
                    var drawing = false
                    for (p in series.points) {
                        if (p == null) {
                            drawing = false
                            continue
                        }
                        val (x, y) = map.px(p.first) to map.py(p.second)
                        if (drawing) path.lineTo(x, y) else path.moveTo(x, y)
                        drawing = true
                    }
                    drawPath(path, colors[i], style = Stroke(2.5.dp.toPx(), join = StrokeJoin.Round))
                } else {
                    for (p in series.points) {
                        if (p != null) drawCircle(colors[i], 4.dp.toPx(), Offset(map.px(p.first), map.py(p.second)))
                    }
                }
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            picture.series.forEachIndexed { i, s ->
                if (s.label.isNotEmpty()) Text(s.label, color = colors[i], style = MaterialTheme.typography.labelMedium)
            }
        }
    }
}
