package io.github.g42l.mathelier.math

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.unit.Density
import io.github.g42l.mathelier.core.MathBox
import io.github.g42l.mathelier.core.MathChar
import io.github.g42l.mathelier.core.MathRow
import io.github.g42l.mathelier.core.tr
import io.github.g42l.mathelier.core.word
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min

data class MathColors(val ink: Color, val placeholder: Color, val cursor: Color)

/** A place the cursor can go to. */
data class Stop(val path: List<Pair<Int, Int>>, val pos: Int, val x: Float, val top: Float, val bottom: Float)

/**
 * A formula with a size, ready to draw. Coordinates are relative to its left
 * edge and its baseline; `ascent` and `descent` are both positive.
 */
class Block(
    val width: Float,
    val ascent: Float,
    val descent: Float,
    val stops: List<Stop> = emptyList(),
    val cursor: Stop? = null,
    val draw: DrawScope.(x: Float, y: Float) -> Unit,
) {
    val height get() = ascent + descent

    /** The stop nearest to a touch, preferring rows at the height of the finger. */
    fun nearest(x: Float, y: Float): Stop? = stops.minByOrNull {
        val outside = max(0f, max(it.top - y, y - it.bottom))
        abs(it.x - x) + 3 * outside
    }
}

private class Child(val x: Float, val y: Float, val block: Block)

/** Comes before the name of a unit, which would otherwise look like a variable. */
private const val UPRIGHT = "\u2060"

/** Lays out formulas in textbook style. Sizes are in pixels. */
class MathLayout(
    private val measurer: TextMeasurer,
    private val density: Density,
    private val colors: MathColors,
) {
    fun layout(row: MathRow, size: Float): Block = Sizing(size * 0.55f).row(row, size, emptyList())

    private inner class Sizing(private val smallest: Float) {
        private fun smaller(size: Float, factor: Float) = max(size * factor, smallest)

        private fun style(size: Float, italic: Boolean) = TextStyle(
            color = colors.ink,
            fontSize = with(density) { size.toSp() },
            fontFamily = FontFamily.Serif,
            fontStyle = if (italic) FontStyle.Italic else FontStyle.Normal,
        )

        /** The metrics of a line of text, also used for empty rows. */
        private fun lineAscent(size: Float) = size * 0.78f
        private fun lineDescent(size: Float) = size * 0.24f
        /** Height of fraction bars and minus signs above the baseline. */
        private fun axis(size: Float) = size * 0.27f
        private fun line(size: Float) = max(size * 0.055f, 1f)

        private fun text(text: String, size: Float, italic: Boolean = false): Block {
            val result = measurer.measure(text, style(size, italic))
            // Italic letters lean over their advance width.
            val lean = if (italic) size * 0.05f else 0f
            return Block(result.size.width + lean, lineAscent(size), lineDescent(size)) { x, y ->
                drawText(result, topLeft = Offset(x, y - result.firstBaseline))
            }
        }

        private fun compose(
            children: List<Child>,
            width: Float,
            decoration: (DrawScope.(Float, Float) -> Unit)? = null,
            ascent: Float = 0f,
            descent: Float = 0f,
        ) = Block(
            width,
            max(ascent, children.maxOfOrNull { it.block.ascent - it.y } ?: 0f),
            max(descent, children.maxOfOrNull { it.block.descent + it.y } ?: 0f),
            children.flatMap { c -> c.block.stops.map { it.moved(c.x, c.y) } },
            children.firstNotNullOfOrNull { c -> c.block.cursor?.moved(c.x, c.y) },
        ) { x, y ->
            for (c in children) c.block.draw(this, x + c.x, y + c.y)
            decoration?.invoke(this, x, y)
        }

        private fun Stop.moved(dx: Float, dy: Float) =
            copy(x = x + dx, top = top + dy, bottom = bottom + dy)

        fun row(row: MathRow, size: Float, path: List<Pair<Int, Int>>): Block {
            if (row.items.isEmpty()) return placeholder(row, size, path)
            val children = mutableListOf<Child>()
            val stops = FloatArray(row.items.size + 1)
            var x = 0f
            var previous: Block? = null
            fun add(block: Block, before: Float = 0f, after: Float = 0f) {
                children += Child(x + before, 0f, block)
                x += before + block.width + after
                previous = block
            }

            var i = 0
            while (i < row.items.size) {
                stops[i] = x
                val item = row.items[i]
                if (item is MathBox) {
                    val base = previous
                    if (item.kind == "sup") {
                        val block = row(item.slots[0], smaller(size, 0.7f), path + (i to 0))
                        val rise = max(size * 0.42f, (base?.ascent ?: 0f) - size * 0.36f) + block.descent * 0.3f
                        children += Child(x, -rise, block)
                        x += block.width + size * 0.04f
                        // Later exponents and brackets see the combined height.
                        previous = Block(block.width, max(base?.ascent ?: 0f, rise + block.ascent), 0f) { _, _ -> }
                    } else {
                        val gap = size * 0.06f
                        add(box(item, size, path, i), if (item.kind == "paren") 0f else gap, gap)
                    }
                    i++
                    continue
                }
                val c = (item as MathChar).text
                if (c == UPRIGHT) {
                    i++
                    continue
                }
                if (isWord(c)) {
                    val upright = (row.items.getOrNull(i - 1) as? MathChar)?.text == UPRIGHT
                    var end = i
                    while (end < row.items.size && (row.items[end] as? MathChar)?.let { isWord(it.text) } == true) end++
                    word(row, i, end, size, stops, x, upright).let { (block, width) ->
                        children += Child(x, 0f, block)
                        x += width
                        previous = block
                    }
                    i = end
                    continue
                }
                val glyph = text(SHOWN[c] ?: c, size)
                val operand = i > 0 && !isOperator((row.items[i - 1] as? MathChar)?.text)
                when {
                    c == "," -> add(glyph, 0f, size * 0.25f)
                    isOperator(c) && operand -> add(glyph, size * 0.2f, size * 0.2f)
                    else -> add(glyph)
                }
                i++
            }
            stops[row.items.size] = x

            val top = -lineAscent(size)
            val bottom = lineDescent(size)
            val places = stops.mapIndexed { pos, at -> Stop(path, pos, at, top, bottom) }
            val cursor = row.cursor?.let { places[it] }
            val whole = compose(children, x, ascent = lineAscent(size), descent = lineDescent(size))
            return Block(x, whole.ascent, whole.descent, whole.stops + places, cursor ?: whole.cursor, whole.draw)
        }

        /** A name or number, or several in a row such as `2x`. */
        private fun word(
            row: MathRow,
            start: Int,
            end: Int,
            size: Float,
            stops: FloatArray,
            x: Float,
            upright: Boolean,
        ): Pair<Block, Float> {
            val chars = (start until end).joinToString("") { (row.items[it] as MathChar).text }
            val digits = chars.takeWhile { it.isDigit() || it == '.' }
            val name = chars.drop(digits.length)
            val called = (row.items.getOrNull(end) as? MathBox)?.kind in setOf("paren", "list")
            val children = mutableListOf<Child>()
            var at = 0f
            fun part(text: String, from: Int, italic: Boolean, partSize: Float, dy: Float) {
                if (text.isEmpty()) return
                val measured = measurer.measure(text, style(partSize, italic))
                for (k in text.indices) stops[start + from + k] = x + at + measured.getHorizontalPosition(k, true)
                val block = text(text, partSize, italic)
                children += Child(at, dy, block)
                at += block.width
            }
            part(digits, 0, false, size, 0f)
            // Single letters are variables; longer names are upright.
            val index = name.indexOf('_')
            if (index in 1 until name.length - 1 && row.cursor == null) {
                part(name.take(index), digits.length, index == 1, size, 0f)
                part(name.drop(index + 1), digits.length + index + 1, false, smaller(size, 0.7f), size * 0.18f)
            } else {
                part(name, digits.length, name.length == 1 && !called && !upright, size, 0f)
            }
            return compose(children, at) to at
        }

        private fun placeholder(row: MathRow, size: Float, path: List<Pair<Int, Int>>): Block {
            val top = -lineAscent(size)
            val bottom = lineDescent(size)
            if (path.isEmpty()) {
                val stop = Stop(path, 0, 0f, top, bottom)
                return Block(size * 0.1f, -top, bottom, listOf(stop), row.cursor?.let { stop }) { _, _ -> }
            }
            val width = size * 0.62f
            val stop = Stop(path, 0, width / 2, top, bottom)
            val pad = size * 0.08f
            return Block(width + 2 * pad, -top, bottom, listOf(stop), row.cursor?.let { stop }) { x, y ->
                drawRect(
                    colors.placeholder,
                    Offset(x + pad, y + top + pad),
                    Size(width, bottom - top - 2 * pad),
                )
            }
        }

        private fun otherwise(row: MathRow, size: Float, path: List<Pair<Int, Int>>): Block {
            val word = text(tr("otherwise"), smaller(size, 0.75f))
            val stop = Stop(path, 0, 0f, -lineAscent(size), lineDescent(size))
            return Block(word.width, lineAscent(size), lineDescent(size), listOf(stop), row.cursor?.let { stop }, word.draw)
        }

        private fun box(box: MathBox, size: Float, path: List<Pair<Int, Int>>, index: Int): Block {
            fun slot(i: Int, slotSize: Float = size) = row(box.slots[i], slotSize, path + (index to i))
            val small = smaller(size, 0.7f)
            return when (box.kind) {
                "frac" -> fraction(slot(0, smaller(size, 0.92f)), slot(1, smaller(size, 0.92f)), size)
                "sqrt" -> root(null, slot(0), size)
                "root" -> root(slot(0, smaller(size, 0.6f)), slot(1), size)
                "paren" -> fenced(slot(0), size, ::roundBrackets)
                "list" -> fenced(slot(0), size, ::squareBrackets)
                "abs" -> fenced(slot(0), size, ::bars)
                "matrix" -> fenced(grid(box, size, List(box.slots.size) { slot(it) }, 0.5f), size, ::squareBrackets)
                "system", "piecewise" -> {
                    val last = box.slots.lastIndex
                    val cells = List(box.slots.size) {
                        // Without a condition, a value is for everything else.
                        if (box.kind == "piecewise" && it == last && box.slots[it].items.isEmpty()) {
                            otherwise(box.slots[it], size, path + (index to it))
                        } else slot(it)
                    }
                    braced(grid(box, size, cells, 0f), size)
                }
                "integral" -> integral(null, null, slot(0), slot(1), size)
                "definite" -> integral(slot(0, small), slot(1, small), slot(2), slot(3), size)
                "derivative" -> {
                    val below = beside(size * 0.02f, text("d", size), slot(0))
                    beside(size * 0.12f, fraction(text("d", size), below, size), fenced(slot(1), size, ::roundBrackets))
                }
                "sum" -> {
                    val below = beside(0f, slot(0, small), text("=", small), slot(1, small))
                    val sign = stacked(sigma(size), slot(2, small), below, size)
                    beside(size * 0.15f, sign, body(box, slot(3), size))
                }
                "limit" -> {
                    val below = beside(0f, slot(0, small), text("→", small), slot(1, small))
                    beside(size * 0.2f, stacked(text("lim", size), null, below, size), body(box, slot(2), size))
                }
                else -> text("?", size)
            }
        }

        private fun body(box: MathBox, block: Block, size: Float) =
            if (box.bracketed) fenced(block, size, ::roundBrackets) else block

        private fun beside(gap: Float, vararg blocks: Block): Block {
            var x = 0f
            val children = blocks.map { b -> Child(x, 0f, b).also { x += b.width + gap } }
            return compose(children, x - gap)
        }

        private fun fraction(above: Block, below: Block, size: Float): Block {
            val pad = size * 0.12f
            val gap = size * 0.1f
            val width = max(above.width, below.width) + 2 * pad
            val bar = -axis(size)
            val children = listOf(
                Child((width - above.width) / 2, bar - gap - above.descent, above),
                Child((width - below.width) / 2, bar + gap + below.ascent, below),
            )
            return compose(children, width, { x, y ->
                drawLine(colors.ink, Offset(x, y + bar), Offset(x + width, y + bar), line(size))
            })
        }

        /** Something above and below a sign, such as the limits of a sum. */
        private fun stacked(sign: Block, above: Block?, below: Block, size: Float): Block {
            val gap = size * 0.04f
            val width = maxOf(sign.width, above?.width ?: 0f, below.width)
            val children = listOfNotNull(
                Child((width - sign.width) / 2, 0f, sign),
                above?.let { Child((width - it.width) / 2, -sign.ascent - gap - it.descent, it) },
                Child((width - below.width) / 2, sign.descent + gap + below.ascent, below),
            )
            return compose(children, width)
        }

        private fun stroke(size: Float) = Stroke(line(size), cap = StrokeCap.Round, join = StrokeJoin.Round)

        private fun sigma(size: Float): Block {
            val width = size * 0.95f
            val top = -size * 0.95f
            val bottom = size * 0.4f
            return Block(width, -top, bottom) { x, y ->
                val sign = Path().apply {
                    moveTo(x + width * 0.95f, y + top + size * 0.16f)
                    lineTo(x + width * 0.92f, y + top)
                    lineTo(x + width * 0.05f, y + top)
                    lineTo(x + width * 0.52f, y + (top + bottom) / 2)
                    lineTo(x + width * 0.05f, y + bottom)
                    lineTo(x + width * 0.92f, y + bottom)
                    lineTo(x + width * 0.97f, y + bottom - size * 0.18f)
                }
                drawPath(sign, colors.ink, style = Stroke(line(size) * 1.3f, cap = StrokeCap.Round, join = StrokeJoin.Miter))
            }
        }

        private fun root(index: Block?, body: Block, size: Float): Block {
            val gap = size * 0.12f
            val sign = size * 0.5f
            val lead = max(0f, (index?.width ?: 0f) - sign * 0.45f)
            val left = lead + sign
            val top = -body.ascent - gap
            val width = left + body.width + gap
            val tick = body.descent - body.height * 0.45f
            val children = listOfNotNull(
                Child(left, 0f, body),
                index?.let { Child(max(0f, sign * 0.45f - it.width), tick - gap - it.descent, it) },
            )
            return compose(children, width, { x, y ->
                val path = Path().apply {
                    moveTo(x + lead, y + tick + size * 0.06f)
                    lineTo(x + lead + sign * 0.25f, y + tick)
                    lineTo(x + lead + sign * 0.55f, y + body.descent)
                    lineTo(x + left, y + top)
                    lineTo(x + width, y + top)
                }
                drawPath(path, colors.ink, style = stroke(size))
            }, ascent = -top + line(size))
        }

        /** Draws one bracket; `side` is -1 for the left one and 1 for the right. */
        private fun fenced(
            body: Block,
            size: Float,
            bracket: DrawScope.(x: Float, top: Float, bottom: Float, size: Float, side: Int) -> Unit,
        ): Block {
            val fence = size * 0.36f
            val pad = size * 0.04f
            return compose(listOf(Child(fence, 0f, body)), body.width + 2 * fence, { x, y ->
                val top = y - body.ascent - pad
                val bottom = y + body.descent + pad
                bracket(x + fence * 0.78f, top, bottom, size, -1)
                bracket(x + body.width + fence * 1.22f, top, bottom, size, 1)
            }, ascent = body.ascent + pad, descent = body.descent + pad)
        }

        /** A brace on the left only. */
        private fun braced(body: Block, size: Float): Block {
            val width = size * 0.5f
            val pad = size * 0.04f
            return compose(listOf(Child(width, 0f, body)), body.width + width, { x, y ->
                val top = y - body.ascent - pad
                val bottom = y + body.descent + pad
                val middle = (top + bottom) / 2
                val stem = x + size * 0.24f
                val end = x + size * 0.4f
                val point = x + size * 0.07f
                val bend = min(size * 0.3f, (bottom - top) / 4)
                val path = Path().apply {
                    moveTo(end, top)
                    quadraticTo(stem, top, stem, top + bend)
                    lineTo(stem, middle - bend)
                    quadraticTo(stem, middle, point, middle)
                    quadraticTo(stem, middle, stem, middle + bend)
                    lineTo(stem, bottom - bend)
                    quadraticTo(stem, bottom, end, bottom)
                }
                drawPath(path, colors.ink, style = stroke(size))
            }, ascent = body.ascent + pad, descent = body.descent + pad)
        }

        private fun roundBrackets(scope: DrawScope, x: Float, top: Float, bottom: Float, size: Float, side: Int) {
            val depth = size * 0.17f
            val path = Path().apply {
                moveTo(x, top)
                cubicTo(
                    x + side * depth * 1.35f, top + (bottom - top) * 0.27f,
                    x + side * depth * 1.35f, bottom - (bottom - top) * 0.27f,
                    x, bottom,
                )
            }
            scope.drawPath(path, colors.ink, style = stroke(size))
        }

        private fun squareBrackets(scope: DrawScope, x: Float, top: Float, bottom: Float, size: Float, side: Int) {
            val out = x + side * size * 0.12f
            val path = Path().apply {
                moveTo(x, top)
                lineTo(out, top)
                lineTo(out, bottom)
                lineTo(x, bottom)
            }
            scope.drawPath(path, colors.ink, style = stroke(size))
        }

        private fun bars(scope: DrawScope, x: Float, top: Float, bottom: Float, size: Float, side: Int) {
            val at = x + side * size * 0.04f
            scope.drawLine(colors.ink, Offset(at, top), Offset(at, bottom), line(size))
        }

        /** Cells in rows and columns. [align] is 0 for the left side and 0.5 for the middle. */
        private fun grid(box: MathBox, size: Float, cells: List<Block>, align: Float): Block {
            val columnGap = size * 0.7f
            val rowGap = size * 0.25f
            val rows = cells.chunked(box.columns)
            val widths = List(box.columns) { c -> rows.maxOf { it[c].width } }
            val total = rows.sumOf { r -> (r.maxOf { it.ascent } + r.maxOf { it.descent }).toDouble() }.toFloat() +
                rowGap * (rows.size - 1)
            var y = -axis(size) - total / 2
            val children = mutableListOf<Child>()
            for (r in rows) {
                y += r.maxOf { it.ascent }
                var x = 0f
                r.forEachIndexed { c, cell ->
                    children += Child(x + (widths[c] - cell.width) * align, y, cell)
                    x += widths[c] + columnGap
                }
                y += r.maxOf { it.descent } + rowGap
            }
            return compose(children, widths.sum() + columnGap * (box.columns - 1))
        }

        private fun integral(lower: Block?, upper: Block?, body: Block, variable: Block, size: Float): Block {
            val extra = size * 0.3f
            val top = -max(body.ascent + extra, size * 1.05f)
            val bottom = max(body.descent + extra, size * 0.55f)
            val width = size * 0.62f
            val sign = Block(width, -top, bottom) { x, y ->
                // Two hooks joined by a slanted stem.
                val path = Path().apply {
                    moveTo(x + width, y + top + size * 0.13f)
                    cubicTo(
                        x + width * 0.88f, y + top - size * 0.08f,
                        x + width * 0.62f, y + top,
                        x + width * 0.57f, y + top + size * 0.3f,
                    )
                    lineTo(x + width * 0.43f, y + bottom - size * 0.3f)
                    cubicTo(
                        x + width * 0.38f, y + bottom,
                        x + width * 0.12f, y + bottom + size * 0.08f,
                        x, y + bottom - size * 0.13f,
                    )
                }
                drawPath(path, colors.ink, style = Stroke(line(size) * 1.25f, cap = StrokeCap.Round))
            }
            val limits = max((upper?.width ?: 0f) + width * 0.15f, lower?.width?.minus(width * 0.3f) ?: 0f)
            val after = width + (if (upper == null) 0f else limits) + size * 0.12f
            val d = beside(size * 0.02f, text("d", size), variable)
            val children = listOfNotNull(
                Child(0f, 0f, sign),
                upper?.let { Child(width * 1.15f, top + it.ascent * 0.9f, it) },
                lower?.let { Child(width * 0.7f, bottom - it.descent * 0.4f, it) },
                Child(after, 0f, body),
                Child(after + body.width + size * 0.18f, 0f, d),
            )
            return compose(children, after + body.width + size * 0.18f + d.width)
        }
    }

    private companion object {
        /** Constants are upright, which tells them from the variables e and i. */
        val SHOWN = mapOf("≔" to ":=", "ℯ" to "e", "ⅈ" to "i")
        val OPERATORS = setOf("+", "−", "-", "·", "×", "*", "=", "<", ">", "≤", "≥", "≠", "≔", "→")

        fun isOperator(c: String?) = c in OPERATORS || c == ","

        fun isWord(c: String) = c[0] !in "πℯⅈ∞" && (c[0].isLetterOrDigit() || c[0] == '_' || c[0] == '.')
    }
}
