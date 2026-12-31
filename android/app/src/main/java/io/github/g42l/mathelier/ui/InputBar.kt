package io.github.g42l.mathelier.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import io.github.g42l.mathelier.core.CurveKind
import io.github.g42l.mathelier.core.Edit
import io.github.g42l.mathelier.core.Field
import io.github.g42l.mathelier.core.tr
import io.github.g42l.mathelier.math.MathField

/** Where expressions are entered: a formula with the keypad, or plain text. */
@Composable
fun InputBar(
    model: AppViewModel,
    field: Field,
    label: String,
    action: String,
    icon: ImageVector,
    leading: @Composable () -> Unit = {},
) {
    Column {
        Row(
            Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            leading()
            if (model.textMode) {
                PlainField(model, field, label, Modifier.weight(1f))
            } else {
                Box(Modifier.weight(1f)) {
                    var menu by remember { mutableStateOf(false) }
                    MathField(
                        model.editor(field),
                        label,
                        active = model.keypadOpen,
                        onEdit = { model.press(field, it) },
                        onActivate = { model.keypadOpen = true },
                        onHold = { menu = true },
                        modifier = Modifier.fillMaxWidth(),
                        onKey = { model.key(field, it) },
                        ready = hasKeyboard(),
                    )
                    CopyMenu(model, field, menu, onClose = { menu = false })
                }
            }
            if (model.running) {
                ActionButton(MathelierIcons.Stop, tr("Stop"), onClick = model::stop)
            } else {
                ActionButton(icon, action, enabled = !model.isEmpty(field)) { model.enter(field) }
            }
        }
        if (model.textMode) {
            TextButton(onClick = { model.changeTextMode(false) }) { Text(tr("Use the maths keypad")) }
        } else if (model.keypadOpen && !LocalSpace.current.wide) {
            FieldKeypad(model, field)
        }
    }
}

@Composable
private fun CopyMenu(model: AppViewModel, field: Field, open: Boolean, onClose: () -> Unit) {
    // There is no text yet while something is missing in a formula.
    val copyable = model.editor(field).text.isNotEmpty()
    DropdownMenu(open, onClose) {
        @Composable
        fun item(name: String, icon: ImageVector, enabled: Boolean, action: () -> Unit) = DropdownMenuItem(
            text = { Text(name) },
            leadingIcon = { Icon(icon, null) },
            enabled = enabled,
            onClick = {
                onClose()
                action()
            },
        )
        item(tr("Copy"), MathelierIcons.Copy, copyable) { model.copy(model.editor(field).text) }
        item(tr("Cut"), MathelierIcons.Cut, copyable) {
            model.copy(model.editor(field).text)
            model.press(field, Edit.Clear)
        }
        item(tr("Paste"), MathelierIcons.Paste, enabled = true) { model.pasteInto(field) }
    }
}

/** The keypad for a field. In a wide space it takes the side. */
@Composable
fun FieldKeypad(model: AppViewModel, field: Field) {
    BackHandler { model.keypadOpen = false }
    val frame = LocalSpace.current
    val editor = model.editor(field)
    val matrix = editor.matrix
    BoxWithConstraints(contentAlignment = Alignment.BottomCenter, modifier = if (frame.wide) Modifier.fillMaxSize() else Modifier.fillMaxWidth()) {
        // Up to seven rows of keys, below the row with the pages. In a tall
        // frame, about half of the height is for the keypad.
        val fixed = 80.dp + if (matrix != null) 41.dp else 0.dp
        val key =
            if (frame.wide) ((maxHeight - fixed) / 7).coerceIn(30.dp, 56.dp)
            else ((frame.height * 0.55f - fixed) / 6).coerceIn(32.dp, if (frame.width < 600.dp) 46.dp else 56.dp)
        CompositionLocalProvider(LocalKeyHeight provides key) {
            Keypad(
                page = model.keypadPage,
                onPage = { model.keypadPage = it },
                onEdit = { model.press(field, it) },
                onEnter = { model.enter(field) },
                onText = { model.changeTextMode(true) },
                onHide = { model.keypadOpen = false },
                matrix = matrix,
                wide = editor.wide,
                picking = model.pickingSize,
                onPicking = { model.pickingSize = it },
                replaced = when {
                    field == Field.Surface -> mapOf("Define" to "y")
                    field != Field.Graph -> emptyMap()
                    else -> when (model.curveKind) {
                        CurveKind.Function -> emptyMap()
                        CurveKind.Polar, CurveKind.Parametric -> mapOf("x" to "t")
                        CurveKind.Slope -> mapOf("Define" to "y")
                        CurveKind.Sequence -> mapOf("x" to "n", "Define" to "u(n)", "Comma" to "u(n+1)")
                        CurveKind.Equation -> mapOf("Define" to "y", "Comma" to "<", "Euler's number" to ">")
                    }
                },
            )
        }
    }
}

/**
 * For a tap outside the entry field. Returns whether the keypad was open: then
 * the graph just grew, and the tap no longer means the place it was at.
 */
@Composable
internal fun keypadFolder(model: AppViewModel): () -> Boolean {
    val focus = LocalFocusManager.current
    // In a wide space the graph keeps its size.
    val wide = LocalSpace.current.wide
    return remember(model, focus, wide) {
        {
            val open = model.keypadOpen && !model.textMode && !wide
            model.keypadOpen = false
            // Closes the system keyboard.
            if (model.textMode) focus.clearFocus()
            open
        }
    }
}

/** The main button beside an entry field. */
@Composable
fun ActionButton(icon: ImageVector, name: String, enabled: Boolean = true, onClick: () -> Unit) {
    Named(name) {
        FilledIconButton(onClick = onClick, modifier = Modifier.size(52.dp), enabled = enabled) {
            Icon(icon, name)
        }
    }
}

@Composable
private fun PlainField(model: AppViewModel, field: Field, label: String, modifier: Modifier) {
    OutlinedTextField(
        value = model.plainText(field),
        onValueChange = { model.changePlainText(field, it) },
        modifier = modifier,
        label = { Text(label) },
        singleLine = true,
        keyboardOptions = KeyboardOptions(
            capitalization = KeyboardCapitalization.None,
            autoCorrectEnabled = false,
            imeAction = ImeAction.Done,
        ),
        keyboardActions = KeyboardActions(onDone = { model.enter(field) }),
    )
}
