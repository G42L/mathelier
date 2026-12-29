package io.github.g42l.mathelier.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import io.github.g42l.mathelier.core.CurveKind
import io.github.g42l.mathelier.core.Field
import io.github.g42l.mathelier.math.MathField

/** Where expressions are entered: a formula with the keypad, or plain text. */
@Composable
fun InputBar(model: AppViewModel, field: Field, label: String, action: String, icon: ImageVector) {
    Column {
        Row(
            Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (model.textMode) {
                PlainField(model, field, label, Modifier.weight(1f))
            } else {
                MathField(
                    model.editor(field),
                    label,
                    active = model.keypadOpen,
                    onEdit = { model.press(field, it) },
                    onActivate = { model.keypadOpen = true },
                    modifier = Modifier.weight(1f),
                )
            }
            if (model.running) {
                ActionButton(MathelierIcons.Stop, "Stop", onClick = model::stop)
            } else {
                ActionButton(icon, action, enabled = !model.isEmpty(field)) { model.enter(field) }
            }
        }
        if (model.textMode) {
            TextButton(onClick = { model.changeTextMode(false) }) { Text("Use the maths keypad") }
        } else if (model.keypadOpen) {
            BackHandler { model.keypadOpen = false }
            Keypad(
                onEdit = { model.press(field, it) },
                onEnter = { model.enter(field) },
                onText = { model.changeTextMode(true) },
                onHide = { model.keypadOpen = false },
                matrix = model.editor(field).matrix,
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
    return remember(model, focus) {
        {
            val open = model.keypadOpen && !model.textMode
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
