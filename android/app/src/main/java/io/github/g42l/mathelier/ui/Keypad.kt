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
import androidx.compose.runtime.CompositionLocalProvider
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
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.g42l.mathelier.core.Edit
import io.github.g42l.mathelier.core.MathBox
import io.github.g42l.mathelier.core.MathRow
import io.github.g42l.mathelier.core.tr
import io.github.g42l.mathelier.core.word
import io.github.g42l.mathelier.math.MathText

enum class KeypadPage(val label: String) { Numbers("123"), Functions("f(x)"), Letters("abc"), Units("km"), Matrices("[ ]"), Complex("i") }

/** How high keys are, which depends on the space. */
val LocalKeyHeight = compositionLocalOf { 46.dp }
private const val USUAL = 0

/** A key that shows either text or a small formula. */
private class Key(
    val label: String,
    val name: String,
    val edit: Edit,
    val formula: MathRow? = null,
    /** The name as it is read aloud. */
    val spoken: () -> String = { tr(name) },
)

private fun char(c: String, name: String = c) = Key(c, name, Edit.type(c))

private fun call(name: String, after: String = "") = Key(name, name, Edit.call(name, after))

private val Gap = MathRow(emptyList())

private fun template(id: String, name: String, vararg formula: Any) =
    Key("", name, Edit.insert(id), MathRow.of(*formula))

private val NumberKeys = listOf(
    listOf(
        char("x"),
        template("frac", word("Fraction"), MathBox("frac", listOf(Gap, Gap))),
        template("power", word("Power"), "x", MathBox("sup", listOf(Gap))),
        template("sqrt", word("Square root"), MathBox("sqrt", listOf(Gap))),
        template("paren", word("Brackets"), MathBox("paren", listOf(Gap))),
    ),
    listOf(char("7"), char("8"), char("9"), Key("×", word("Times"), Edit.type("·")), char(",", word("Comma"))),
    listOf(char("4"), char("5"), char("6"), char("−", word("Minus")), char("=", word("Equals"))),
    listOf(char("1"), char("2"), char("3"), char("+", word("Plus")), Key(":=", word("Define"), Edit.type("≔"))),
    listOf(char("0"), char(".", word("Decimal point")), char("π", word("Pi")), Key("e", word("Euler's number"), Edit.type("ℯ"))),
)

private val FunctionKeys = listOf(
    listOf(
        call("sin"), call("cos"), call("tan"), call("ln"),
        template("root", word("Root"), MathBox("root", listOf(MathRow.of("n"), Gap))),
    ),
    listOf(
        call("asin"), call("acos"), call("atan"), Key("log₁₀", word("Logarithm, base 10"), Edit.call("log10")),
        template("abs", word("Absolute value"), MathBox("abs", listOf(Gap))),
    ),
    listOf(
        template("integral", word("Integral"), MathBox("integral", listOf(Gap, MathRow.of("x")))),
        template("definite", word("Definite integral"), MathBox("definite", listOf(MathRow.of("a"), MathRow.of("b"), Gap, MathRow.of("x")))),
        template("derivative", word("Derivative"), MathBox("frac", listOf(MathRow.of("d"), MathRow.of("dx")))),
        template("sum", word("Sum"), MathBox("sum", listOf(MathRow.of("k"), MathRow.of("a"), MathRow.of("b"), Gap))),
        template("limit", word("Limit"), "lim"),
    ),
    listOf(
        char("′", word("Prime")), call("desolve", ",y"), call("evalf"), call("ifactor"), call("gcd"),
    ),
    listOf(call("solve", ",x"), call("factor"), call("expand"), call("simplify"), char("!", word("Factorial")),
        template("system", word("System of equations"), MathBox("system", listOf(Gap, Gap), 1)),
    ),
    listOf(
        template("list", word("List"), MathBox("list", listOf(Gap))),
        call("partfrac", ",x"), call("binomial"),
        Key("i", word("Imaginary unit"), Edit.type("ⅈ")),
        char("∞", word("Infinity")),
        // Drawn as a system, which says nothing about the last condition.
        template("piecewise", word("Piecewise function"), MathBox("system", listOf(Gap, Gap, Gap, Gap), 2)),
    ),
)

private val LetterRows = listOf("qwertyuiop", "asdfghjkl", "zxcvbnm")
private val SymbolKeys = listOf(
    char("_", word("Underscore")), char("<", word("Less than")), char(">", word("Greater than")),
    char("≤", word("At most")), char("≥", word("At least")), char("≠", word("Not equal")),
)

private fun unit(name: String, label: String = name) = Key(label, "Unit $name", Edit.type("_$name")) { tr("Unit {0}", name) }

private fun constant(name: String, label: String, what: String) = Key(label, what, Edit.type("_${name}_"))

private val UnitKeys = listOf(
    listOf(unit("mm"), unit("cm"), unit("m"), unit("km"), unit("mi"), unit("ft")),
    listOf(unit("g"), unit("kg"), unit("lb"), unit("L"), unit("ha"), unit("mol")),
    listOf(unit("s"), unit("min"), unit("h"), unit("Hz"), unit("deg", "°"), unit("K")),
    listOf(unit("N"), unit("J"), unit("kWh"), unit("W"), unit("Pa"), unit("bar")),
    listOf(unit("V"), unit("A"), unit("ohm", "Ω"), unit("degC", "°C"), unit("degF", "°F"), char("→", word("Convert to"))),
    listOf(
        constant("c", "c", word("Speed of light")), constant("g", "g₀", word("Gravity on Earth")),
        constant("G", "G", word("Gravitational constant")), constant("h", "ℎ", word("Planck constant")),
        constant("k", "kʙ", word("Boltzmann constant")), constant("NA", "Nₐ", word("Avogadro constant")),
    ),
)

private val MatrixKeys = listOf(
    listOf(
        call("det"), call("inv"), Key("Aᵀ", word("Transpose"), Edit.call("tran")), call("rref"), call("rank"),
    ),
    listOf(
        Key("eigval", word("Eigenvalues"), Edit.call("eigenvals")), Key("eigvec", word("Eigenvectors"), Edit.call("eigenvects")),
        call("trace"), call("lu"), call("qr"),
    ),
    listOf(call("dot"), call("cross"), call("norm"), call("identity"), call("ker")),
    listOf(char("A"), char("B"), char("C"), Key("×", word("Times"), Edit.type("·")), Key(":=", word("Define"), Edit.type("≔"))),
)

private val ComplexKeys = listOf(
    listOf(
        Key("i", word("Imaginary unit"), Edit.type("ⅈ")), call("re"), call("im"), call("conj"), call("arg"),
        template("abs", word("Absolute value"), MathBox("abs", listOf(Gap))),
    ),
    listOf(
        call("csolve", ",x"), call("cfactor"),
        template("turn", word("e to the power of i times an angle"), "ℯ", MathBox("sup", listOf(MathRow.of("ⅈθ")))),
        template("frac", word("Fraction"), MathBox("frac", listOf(Gap, Gap))),
        template("power", word("Power"), "x", MathBox("sup", listOf(Gap))),
        template("sqrt", word("Square root"), MathBox("sqrt", listOf(Gap))),
    ),
    listOf(
        template("paren", word("Brackets"), MathBox("paren", listOf(Gap))),
        char("π", word("Pi")), char("+", word("Plus")), char("−", word("Minus")),
        Key("×", word("Times"), Edit.type("·")), Key(":=", word("Define"), Edit.type("≔")),
    ),
)

/** The largest matrix that the size picker offers. Buttons make it larger. */
private const val PICKER_SIDE = 6

/** `u(n)` counts as one thing, also for a fraction typed after it. */
private fun replacement(text: String) =
    if ("(" in text) Key(text, text, Edit.put(text)) else char(text, SymbolNames[text] ?: text)

private val SymbolNames = mapOf("<" to word("Less than"), ">" to word("Greater than"))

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
    /** Whether that has columns to add. */
    wide: Boolean = true,
    /** Keys on the first page, by name, that have to make room for others. */
    replaced: Map<String, String> = emptyMap(),
    /** Whether the size of a new matrix is being chosen. */
    picking: Boolean = false,
    onPicking: (Boolean) -> Unit = {},
) {
    var shift by remember { mutableStateOf(false) }
    val plain = MaterialTheme.colorScheme.surfaceVariant
    val strong = MaterialTheme.colorScheme.primaryContainer

    if (picking) {
        SizePicker(onDismiss = { onPicking(false) }) { rows, columns ->
            onPicking(false)
            onEdit(Edit.matrix(rows, columns))
        }
    }
    Column(
        Modifier.widthIn(max = 640.dp).fillMaxWidth().padding(horizontal = 8.dp, vertical = 4.dp),
        verticalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        // At the top, so that no key moves under the finger.
        if (matrix != null) MatrixRow(matrix, wide, onEdit)
        KeyRow {
            for (p in KeypadPage.entries) {
                TextKey(p.label, tr("Page {0}", p.label), if (p == page) strong else Color.Transparent, 36, chosen = p == page) { onPage(p) }
            }
            IconKey(MathelierIcons.Keyboard, tr("Type as text"), Color.Transparent, 36, onClick = onText)
            IconKey(MathelierIcons.HideKeyboard, tr("Hide keypad"), Color.Transparent, 36, onClick = onHide)
        }
        KeyRow {
            IconKey(MathelierIcons.Left, tr("Left"), plain) { onEdit(Edit.Left) }
            IconKey(MathelierIcons.Right, tr("Right"), plain) { onEdit(Edit.Right) }
            IconKey(MathelierIcons.Up, tr("Up"), plain) { onEdit(Edit.Up) }
            IconKey(MathelierIcons.Down, tr("Down"), plain) { onEdit(Edit.Down) }
            IconKey(MathelierIcons.Undo, tr("Undo"), plain) { onEdit(Edit.Undo) }
            IconKey(MathelierIcons.Backspace, tr("Delete"), plain, longName = tr("Clear"), onLong = { onEdit(Edit.Clear) }) {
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
                            MathelierIcons.Enter, tr("Enter"), MaterialTheme.colorScheme.primary,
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
            KeypadPage.Complex -> ComplexKeys.forEach { keys ->
                KeyRow { keys.forEach { KeyButton(it, plain, onEdit) } }
            }
            KeypadPage.Matrices -> {
                KeyRow {
                    for ((rows, columns) in listOf(2 to 2, 3 to 3, 2 to 1, 3 to 1)) {
                        TextKey("$rows×$columns", tr("Matrix, {0} by {1}", rows, columns), plain) { onEdit(Edit.matrix(rows, columns)) }
                    }
                    TextKey("m×n", tr("Matrix of any size"), plain) { onPicking(true) }
                }
                MatrixKeys.forEach { keys -> KeyRow { keys.forEach { KeyButton(it, plain, onEdit) } } }
            }
            KeypadPage.Letters -> {
                LetterRows.forEachIndexed { i, letters ->
                    KeyRow {
                        if (i == 2) TextKey("⇧", tr("Shift"), if (shift) strong else plain) { shift = !shift }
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
                    KeyButton(Key("( )", word("Brackets"), Edit.insert("paren")), plain, onEdit)
                    KeyButton(char(",", word("Comma")), plain, onEdit)
                    KeyButton(Key(":=", word("Define"), Edit.type("≔")), plain, onEdit)
                    IconKey(
                        MathelierIcons.Enter, tr("Enter"), MaterialTheme.colorScheme.primary,
                        ink = MaterialTheme.colorScheme.onPrimary, onClick = onEnter,
                    )
                }
            }
        }
    }
}

/** Changes the size of the matrix, system or list of cases that the cursor is in. */
@Composable
private fun MatrixRow(size: Pair<Int, Int>, wide: Boolean, onEdit: (Edit) -> Unit) {
    val color = MaterialTheme.colorScheme.secondaryContainer
    val ink = MaterialTheme.colorScheme.onSecondaryContainer
    KeyRow {
        Box(Modifier.weight(1f).height(36.dp), contentAlignment = Alignment.Center) {
            Text(if (wide) "${size.first} × ${size.second}" else tr("Rows: {0}", size.first), color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 15.sp)
        }
        IconKey(MathelierIcons.AddRow, tr("Add a row"), color, 36, ink) { onEdit(Edit.AddRow) }
        IconKey(MathelierIcons.RemoveRow, tr("Remove the row"), color, 36, ink) { onEdit(Edit.RemoveRow) }
        if (!wide) return@KeyRow
        IconKey(MathelierIcons.AddColumn, tr("Add a column"), color, 36, ink) { onEdit(Edit.AddColumn) }
        IconKey(MathelierIcons.RemoveColumn, tr("Remove the column"), color, 36, ink) { onEdit(Edit.RemoveColumn) }
    }
}

/** A grid of squares: the touched one becomes the last cell. */
@Composable
private fun SizePicker(onDismiss: () -> Unit, onPick: (Int, Int) -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(tr("Size of the matrix")) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
                Text(tr("Touch the last cell. Rows and columns can be added later."))
                for (row in 1..PICKER_SIDE) {
                    KeyRow {
                        for (column in 1..PICKER_SIDE) {
                            TextKey("$row×$column", tr("{0} by {1}", row, column), MaterialTheme.colorScheme.secondaryContainer, 40) {
                                onPick(row, column)
                            }
                        }
                    }
                }
            }
        },
        confirmButton = { TextButton(onClick = onDismiss) { Text(tr("Cancel")) } },
    )
}

@Composable
private fun KeyRow(content: @Composable RowScope.() -> Unit) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(5.dp), content = content)
}

@Composable
private fun RowScope.KeyButton(key: Key, color: Color, onEdit: (Edit) -> Unit) {
    KeyFace(key.spoken(), color, onClick = { onEdit(key.edit) }) {
        if (key.formula != null) {
            // The key itself is already described.
            // Keys don't grow with the text, so their formulas can't either.
            val density = LocalDensity.current
            CompositionLocalProvider(LocalDensity provides Density(density.density, density.fontScale.coerceAtMost(1.15f))) {
                MathText(key.formula, "", fontSize = 15.sp)
            }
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
    /** For keys of which one is chosen. */
    chosen: Boolean? = null,
    onClick: () -> Unit,
) {
    KeyFace(name, color, height, chosen = chosen, onClick = onClick) {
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
    FittingText(label, size, ink, Modifier.padding(horizontal = 2.dp))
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
    chosen: Boolean? = null,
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
            .semantics(mergeDescendants = true) {
                contentDescription = name
                if (chosen != null) selected = chosen
            },
        contentAlignment = Alignment.Center,
    ) { content() }
}
