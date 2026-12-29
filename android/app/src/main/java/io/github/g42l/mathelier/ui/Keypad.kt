package io.github.g42l.mathelier.ui

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.g42l.mathelier.core.Edit
import io.github.g42l.mathelier.core.MathBox
import io.github.g42l.mathelier.core.MathRow
import io.github.g42l.mathelier.math.MathText

enum class KeypadPage(val label: String) { Numbers("123"), Functions("f(x)"), Letters("abc"), Units("km"), Matrices("[ ]") }

/** How high keys are, which depends on the space. */
val LocalKeyHeight = compositionLocalOf { 46.dp }
private const val USUAL = 0

/** A key that shows either text or a small formula. */
private class Key(val label: String, val name: String, val edit: Edit, val formula: MathRow? = null)

private fun char(c: String, name: String = c) = Key(c, name, Edit.type(c))

private fun call(name: String, after: String = "") = Key(name, name, Edit.call(name, after))

private val Gap = MathRow(emptyList())

private fun template(id: String, name: String, vararg formula: Any) =
    Key("", name, Edit.insert(id), MathRow.of(*formula))

private val NumberKeys = listOf(
    listOf(
        char("x"),
        template("frac", "Fraction", MathBox("frac", listOf(Gap, Gap))),
        template("power", "Power", "x", MathBox("sup", listOf(Gap))),
        template("sqrt", "Square root", MathBox("sqrt", listOf(Gap))),
        template("paren", "Brackets", MathBox("paren", listOf(Gap))),
    ),
    listOf(char("7"), char("8"), char("9"), Key("×", "Times", Edit.type("·")), char(",", "Comma")),
    listOf(char("4"), char("5"), char("6"), char("−", "Minus"), char("=", "Equals")),
    listOf(char("1"), char("2"), char("3"), char("+", "Plus"), Key(":=", "Define", Edit.type("≔"))),
    listOf(char("0"), char(".", "Point"), char("π", "Pi"), Key("e", "Euler's number", Edit.type("ℯ"))),
)

private val FunctionKeys = listOf(
    listOf(
        call("sin"), call("cos"), call("tan"), call("ln"),
        template("root", "Root", MathBox("root", listOf(MathRow.of("n"), Gap))),
    ),
    listOf(
        call("asin"), call("acos"), call("atan"), Key("log₁₀", "Logarithm, base 10", Edit.call("log10")),
        template("abs", "Absolute value", MathBox("abs", listOf(Gap))),
    ),
    listOf(
        template("integral", "Integral", MathBox("integral", listOf(Gap, MathRow.of("x")))),
        template("definite", "Definite integral", MathBox("definite", listOf(MathRow.of("a"), MathRow.of("b"), Gap, MathRow.of("x")))),
        template("derivative", "Derivative", MathBox("frac", listOf(MathRow.of("d"), MathRow.of("dx")))),
        template("sum", "Sum", MathBox("sum", listOf(MathRow.of("k"), MathRow.of("a"), MathRow.of("b"), Gap))),
        template("limit", "Limit", "lim"),
    ),
    listOf(
        char("′", "Prime"), call("desolve", ",y"), call("evalf"), call("ifactor"), call("gcd"),
    ),
    listOf(call("solve", ",x"), call("factor"), call("expand"), call("simplify"), char("!", "Factorial")),
    listOf(
        template("list", "List", MathBox("list", listOf(Gap))),
        call("partfrac", ",x"), call("binomial"),
        Key("i", "Imaginary unit", Edit.type("ⅈ")),
        char("∞", "Infinity"),
    ),
)

private val LetterRows = listOf("qwertyuiop", "asdfghjkl", "zxcvbnm")
private val SymbolKeys = listOf(
    char("_", "Underscore"), char("<", "Less than"), char(">", "Greater than"),
    char("≤", "At most"), char("≥", "At least"), char("≠", "Not equal"),
)

private fun unit(name: String, label: String = name) = Key(label, "Unit $name", Edit.type("_$name"))

private fun constant(name: String, label: String, what: String) = Key(label, what, Edit.type("_${name}_"))

private val UnitKeys = listOf(
    listOf(unit("mm"), unit("cm"), unit("m"), unit("km"), unit("mi"), unit("ft")),
    listOf(unit("g"), unit("kg"), unit("lb"), unit("L"), unit("ha"), unit("mol")),
    listOf(unit("s"), unit("min"), unit("h"), unit("Hz"), unit("deg", "°"), unit("K")),
    listOf(unit("N"), unit("J"), unit("kWh"), unit("W"), unit("Pa"), unit("bar")),
    listOf(unit("V"), unit("A"), unit("ohm", "Ω"), unit("degC", "°C"), unit("degF", "°F"), char("→", "Convert to")),
    listOf(
        constant("c", "c", "Speed of light"), constant("g", "g₀", "Gravity on Earth"),
        constant("G", "G", "Gravitational constant"), constant("h", "ℎ", "Planck constant"),
        constant("k", "kʙ", "Boltzmann constant"), constant("NA", "Nₐ", "Avogadro constant"),
    ),
)

private val MatrixKeys = listOf(
    listOf(
        call("det"), call("inv"), Key("Aᵀ", "Transpose", Edit.call("tran")), call("rref"), call("rank"),
    ),
    listOf(
        Key("eigval", "Eigenvalues", Edit.call("eigenvals")), Key("eigvec", "Eigenvectors", Edit.call("eigenvects")),
        call("trace"), call("lu"), call("qr"),
    ),
    listOf(call("dot"), call("cross"), call("norm"), call("identity"), call("ker")),
    listOf(char("A"), char("B"), char("C"), Key("×", "Times", Edit.type("·")), Key(":=", "Define", Edit.type("≔"))),
)

/** The largest matrix that the size picker offers. Buttons make it larger. */
private const val PICKER_SIDE = 6

/** `u(n)` counts as one thing, also for a fraction typed after it. */
private fun replacement(text: String) =
    if ("(" in text) Key(text, text, Edit.put(text)) else char(text, SymbolNames[text] ?: text)

private val SymbolNames = mapOf("<" to "Less than", ">" to "Greater than")

@Composable
fun Keypad(
    page: KeypadPage,
    onPage: (KeypadPage) -> Unit,
    onEdit: (Edit) -> Unit,
    onEnter: () -> Unit,
    onText: () -> Unit,
    onHide: () -> Unit,
    /** Rows and columns of the matrix that the cursor is in. */
    matrix: Pair<Int, Int>? = null,
    /** Keys on the first page, by name, that have to make room for others. */
    replaced: Map<String, String> = emptyMap(),
) {
    var shift by remember { mutableStateOf(false) }
    var picking by remember { mutableStateOf(false) }
    val plain = MaterialTheme.colorScheme.surfaceVariant
    val strong = MaterialTheme.colorScheme.primaryContainer

    if (picking) {
        SizePicker(onDismiss = { picking = false }) { rows, columns ->
            picking = false
            onEdit(Edit.matrix(rows, columns))
        }
    }
    Column(
        Modifier.widthIn(max = 640.dp).fillMaxWidth().padding(horizontal = 8.dp, vertical = 4.dp),
        verticalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        // At the top, so that no key moves under the finger.
        if (matrix != null) MatrixRow(matrix, onEdit)
        KeyRow {
            for (p in KeypadPage.entries) {
                TextKey(p.label, "Page ${p.label}", if (p == page) strong else Color.Transparent, 36) { onPage(p) }
            }
            IconKey(MathelierIcons.Keyboard, "Type as text", Color.Transparent, 36, onClick = onText)
            IconKey(MathelierIcons.HideKeyboard, "Hide keypad", Color.Transparent, 36, onClick = onHide)
        }
        KeyRow {
            IconKey(MathelierIcons.Left, "Left", plain) { onEdit(Edit.Left) }
            IconKey(MathelierIcons.Right, "Right", plain) { onEdit(Edit.Right) }
            IconKey(MathelierIcons.Up, "Up", plain) { onEdit(Edit.Up) }
            IconKey(MathelierIcons.Down, "Down", plain) { onEdit(Edit.Down) }
            IconKey(MathelierIcons.Undo, "Undo", plain) { onEdit(Edit.Undo) }
            IconKey(MathelierIcons.Backspace, "Delete", plain, longName = "Clear", onLong = { onEdit(Edit.Clear) }) {
                onEdit(Edit.Backspace)
            }
        }
        when (page) {
            KeypadPage.Numbers -> NumberKeys.forEachIndexed { i, keys ->
                KeyRow {
                    keys.map { key -> replaced[key.name]?.let(::replacement) ?: key }
                        .forEach { KeyButton(it, if (it.name.length == 1) Color.Transparent else plain, onEdit) }
                    if (i == NumberKeys.lastIndex) {
                        IconKey(
                            MathelierIcons.Enter, "Enter", MaterialTheme.colorScheme.primary,
                            ink = MaterialTheme.colorScheme.onPrimary, onClick = onEnter,
                        )
                    }
                }
            }
            KeypadPage.Functions -> FunctionKeys.forEach { keys ->
                KeyRow { keys.forEach { KeyButton(it, plain, onEdit) } }
            }
            KeypadPage.Units -> UnitKeys.forEach { keys ->
                KeyRow { keys.forEach { KeyButton(it, plain, onEdit) } }
            }
            KeypadPage.Matrices -> {
                KeyRow {
                    for ((rows, columns) in listOf(2 to 2, 3 to 3, 2 to 1, 3 to 1)) {
                        TextKey("$rows×$columns", "Matrix, $rows by $columns", plain) { onEdit(Edit.matrix(rows, columns)) }
                    }
                    TextKey("m×n", "Matrix of any size", plain) { picking = true }
                }
                MatrixKeys.forEach { keys -> KeyRow { keys.forEach { KeyButton(it, plain, onEdit) } } }
            }
            KeypadPage.Letters -> {
                LetterRows.forEachIndexed { i, letters ->
                    KeyRow {
                        if (i == 2) TextKey("⇧", "Shift", if (shift) strong else plain) { shift = !shift }
                        letters.forEach { c ->
                            val letter = if (shift) c.uppercase() else c.toString()
                            TextKey(letter, letter, Color.Transparent) {
                                onEdit(Edit.type(letter))
                                shift = false
                            }
                        }
                    }
                }
                KeyRow { SymbolKeys.forEach { KeyButton(it, plain, onEdit) } }
                KeyRow {
                    KeyButton(Key("( )", "Brackets", Edit.insert("paren")), plain, onEdit)
                    KeyButton(char(",", "Comma"), plain, onEdit)
                    KeyButton(Key(":=", "Define", Edit.type("≔")), plain, onEdit)
                    IconKey(
                        MathelierIcons.Enter, "Enter", MaterialTheme.colorScheme.primary,
                        ink = MaterialTheme.colorScheme.onPrimary, onClick = onEnter,
                    )
                }
            }
        }
    }
}

/** Changes the size of the matrix that the cursor is in. */
@Composable
private fun MatrixRow(size: Pair<Int, Int>, onEdit: (Edit) -> Unit) {
    val color = MaterialTheme.colorScheme.secondaryContainer
    val ink = MaterialTheme.colorScheme.onSecondaryContainer
    KeyRow {
        Box(Modifier.weight(1f).height(36.dp), contentAlignment = Alignment.Center) {
            Text("${size.first} × ${size.second}", color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 15.sp)
        }
        IconKey(MathelierIcons.AddRow, "Add a row", color, 36, ink) { onEdit(Edit.AddRow) }
        IconKey(MathelierIcons.RemoveRow, "Remove the row", color, 36, ink) { onEdit(Edit.RemoveRow) }
        IconKey(MathelierIcons.AddColumn, "Add a column", color, 36, ink) { onEdit(Edit.AddColumn) }
        IconKey(MathelierIcons.RemoveColumn, "Remove the column", color, 36, ink) { onEdit(Edit.RemoveColumn) }
    }
}

/** A grid of squares: the touched one becomes the last cell. */
@Composable
private fun SizePicker(onDismiss: () -> Unit, onPick: (Int, Int) -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Size of the matrix") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
                Text("Touch the last cell. Rows and columns can be added later.")
                for (row in 1..PICKER_SIDE) {
                    KeyRow {
                        for (column in 1..PICKER_SIDE) {
                            TextKey("$row×$column", "$row by $column", MaterialTheme.colorScheme.secondaryContainer, 40) {
                                onPick(row, column)
                            }
                        }
                    }
                }
            }
        },
        confirmButton = { TextButton(onClick = onDismiss) { Text("Cancel") } },
    )
}

@Composable
private fun KeyRow(content: @Composable RowScope.() -> Unit) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(5.dp), content = content)
}

@Composable
private fun RowScope.KeyButton(key: Key, color: Color, onEdit: (Edit) -> Unit) {
    KeyFace(key.name, color, onClick = { onEdit(key.edit) }) {
        if (key.formula != null) {
            // The key itself is already described.
            MathText(key.formula, "", fontSize = 15.sp)
        } else {
            KeyLabel(key.label, MaterialTheme.colorScheme.onSurface)
        }
    }
}

@Composable
private fun RowScope.TextKey(
    label: String,
    name: String,
    color: Color,
    height: Int = USUAL,
    onClick: () -> Unit,
) {
    KeyFace(name, color, height, onClick = onClick) {
        KeyLabel(label, MaterialTheme.colorScheme.onSurface)
    }
}

@Composable
private fun RowScope.IconKey(
    icon: ImageVector,
    name: String,
    color: Color,
    height: Int = USUAL,
    ink: Color = MaterialTheme.colorScheme.onSurface,
    longName: String? = null,
    onLong: (() -> Unit)? = null,
    onClick: () -> Unit,
) {
    // The key itself is already described.
    KeyFace(name, color, height, longName, onLong, onClick) { Icon(icon, null, tint = ink) }
}

@Composable
private fun KeyLabel(label: String, ink: Color) {
    val size = when {
        label.length <= 2 -> 20.sp
        label.length <= 5 -> 15.sp
        else -> 13.sp
    }
    Text(label, color = ink, fontSize = size, maxLines = 1, softWrap = false)
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun RowScope.KeyFace(
    name: String,
    color: Color,
    height: Int = USUAL,
    longName: String? = null,
    onLong: (() -> Unit)? = null,
    onClick: () -> Unit,
    content: @Composable () -> Unit,
) {
    Box(
        Modifier
            .weight(1f)
            .height(if (height == USUAL) LocalKeyHeight.current else height.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(color)
            .combinedClickable(
                role = Role.Button,
                onLongClickLabel = longName,
                onLongClick = onLong,
                onClick = onClick,
            )
            .semantics(mergeDescendants = true) { contentDescription = name },
        contentAlignment = Alignment.Center,
    ) { content() }
}
