package io.github.g42l.mathelier.ui

import androidx.compose.runtime.mutableStateListOf
import io.github.g42l.mathelier.core.GraphView
import org.json.JSONObject

sealed interface Output {
    enum class Kind { Normal, Error, Typed }

    data class Line(val text: String, val kind: Kind) : Output

    /** Points that belong to one line or cloud; null is a gap. */
    data class Series(val points: List<Pair<Double, Double>?>, val line: Boolean, val label: String)

    data class Picture(val series: List<Series>) : Output {
        /** Shows every point, with some space around. */
        val view: GraphView = run {
            val all = series.flatMap { it.points }.filterNotNull()
            fun range(values: List<Double>): Pair<Double, Double> {
                val low = values.minOrNull() ?: -1.0
                val high = values.maxOrNull() ?: 1.0
                val margin = if (high > low) (high - low) * 0.06 else maxOf(1.0, kotlin.math.abs(high) * 0.1)
                return low - margin to high + margin
            }
            val (left, right) = range(all.map { it.first })
            val (bottom, top) = range(all.map { it.second })
            GraphView(left, right, bottom, top)
        }
    }
}

/** What scripts printed, line by line. Forgets the oldest lines. */
class Console {
    val output = mutableStateListOf<Output>()

    /** The last line can still grow. */
    private var open = false

    fun write(text: String, kind: Output.Kind) {
        if (text.isEmpty()) return
        val lines = text.split('\n')
        val new = ArrayList<Output>()
        lines.forEachIndexed { i, line ->
            val last = output.lastOrNull() as? Output.Line
            val joins = i == 0 && open && last?.kind == kind && last.text.length < MAX_WIDTH
            when {
                joins -> output[output.lastIndex] = last!!.copy(text = (last.text + line).take(MAX_WIDTH))
                // After the last line break comes nothing yet.
                i == lines.lastIndex && line.isEmpty() -> Unit
                else -> new.add(Output.Line(line.take(MAX_WIDTH), kind))
            }
        }
        open = lines.last().isNotEmpty()
        output.addAll(new.takeLast(MAX_LINES))
        trim()
    }

    /** What the user typed goes behind the question. */
    fun typed(text: String) {
        val last = output.lastOrNull() as? Output.Line
        if (open && last != null) {
            output[output.lastIndex] = last.copy(text = last.text + text)
        } else {
            output.add(Output.Line(text, Output.Kind.Typed))
        }
        open = false
        trim()
    }

    fun show(event: JSONObject) {
        val series = event.getJSONArray("series")
        output.add(
            Output.Picture(
                List(series.length()) { i ->
                    val s = series.getJSONObject(i)
                    val points = s.getJSONArray("points")
                    Output.Series(
                        List(points.length()) { j -> points.optJSONArray(j)?.let { it.getDouble(0) to it.getDouble(1) } },
                        s.getBoolean("line"),
                        s.getString("label"),
                    )
                },
            ),
        )
        open = false
        trim()
    }

    fun clear() {
        output.clear()
        open = false
    }

    private fun trim() {
        if (output.size > MAX_LINES) output.removeRange(0, output.size - MAX_LINES)
    }

    private companion object {
        const val MAX_LINES = 1_000
        const val MAX_WIDTH = 5_000
    }
}
