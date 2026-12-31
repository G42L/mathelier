package io.github.g42l.mathelier.core

import org.json.JSONArray
import org.json.JSONObject

/** A row of a formula, as built by the Rust module `math`. */
data class MathRow(val items: List<MathItem>, /** Where the cursor is, if it is here. */ val cursor: Int? = null) {
    companion object {
        fun parse(array: JSONArray): MathRow {
            var cursor: Int? = null
            val items = ArrayList<MathItem>(array.length())
            for (i in 0 until array.length()) {
                when (val item = array.get(i)) {
                    is JSONObject ->
                        if (item.getString("k") == "cursor") cursor = items.size else items += parseBox(item)
                    else -> items += MathChar(item as String)
                }
            }
            return MathRow(items, cursor)
        }

        private fun parseBox(o: JSONObject): MathBox {
            val slots = o.getJSONArray("s")
            return MathBox(
                o.getString("k"),
                List(slots.length()) { parse(slots.getJSONArray(it)) },
                o.getInt("c"),
                o.getBoolean("p"),
            )
        }

        fun of(vararg items: Any): MathRow = MathRow(
            items.flatMap { item ->
                when (item) {
                    is MathItem -> listOf(item)
                    else -> item.toString().map { MathChar(it.toString()) }
                }
            },
        )
    }
}

sealed interface MathItem

data class MathChar(val text: String) : MathItem

data class MathBox(
    val kind: String,
    val slots: List<MathRow>,
    val columns: Int = 0,
    /** Draw brackets around the body, to show how far a sum or limit goes. */
    val bracketed: Boolean = false,
) : MathItem

data class EditorState(
    val row: MathRow,
    val empty: Boolean,
    /** Empty if incomplete. */
    val text: String,
    /** Rows and columns of the matrix, system or list of cases that the cursor is in. */
    val matrix: Pair<Int, Int>? = null,
    /** Whether that has columns to add, unlike a system or a list of cases. */
    val wide: Boolean = true,
) {
    companion object {
        val Empty = EditorState(MathRow(emptyList(), 0), true, "")

        fun parse(o: JSONObject) =
            EditorState(
                MathRow.parse(o.getJSONArray("row")), o.getBoolean("empty"), o.getString("text"),
                o.optJSONArray("matrix")?.let { it.getInt(0) to it.getInt(1) }, o.optBoolean("wide"),
            )
    }
}

/** A key press for an editor; see `Action` in the Rust module `editor`. */
@JvmInline
value class Edit private constructor(val json: JSONObject) {
    companion object {
        private fun of(name: String) = JSONObject().put("do", name)

        val Left = Edit(of("left"))
        val Right = Edit(of("right"))
        val Up = Edit(of("up"))
        val Down = Edit(of("down"))
        val Backspace = Edit(of("backspace"))
        val Clear = Edit(of("clear"))
        val Undo = Edit(of("undo"))
        val AddRow = Edit(of("add_row"))
        val AddColumn = Edit(of("add_column"))
        val RemoveRow = Edit(of("remove_row"))
        val RemoveColumn = Edit(of("remove_column"))
        fun type(text: String) = Edit(of("type").put("text", text))
        fun call(name: String, after: String = "") = Edit(of("call").put("name", name).put("after", after))
        fun insert(template: String) = Edit(of("insert").put("template", template))
        fun matrix(rows: Int, columns: Int) = Edit(of("matrix").put("rows", rows).put("columns", columns))
        fun put(text: String) = Edit(of("put").put("text", text))
        fun paste(text: String) = Edit(of("paste").put("text", text))
        fun set(text: String) = Edit(of("set").put("text", text))
        fun move(path: List<Pair<Int, Int>>, pos: Int): Edit {
            val steps = JSONArray()
            for ((box, slot) in path) steps.put(JSONArray().put(box).put(slot))
            return Edit(of("move").put("path", steps).put("pos", pos))
        }
    }
}

enum class Field(val key: String) { Calculator("calculator"), Graph("graph"), Surface("surface"), Notes("notes") }

sealed interface EditorText {
    data class Complete(val text: String) : EditorText
    /** The cursor is now at the first gap. */
    data class Missing(val message: String, val editor: EditorState) : EditorText
}
