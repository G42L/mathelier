package dev.quire.core

import org.json.JSONArray
import org.json.JSONObject

/** The visible part of the plane. */
data class GraphView(val xmin: Double, val xmax: Double, val ymin: Double, val ymax: Double) {
    val width get() = xmax - xmin
    val height get() = ymax - ymin

    fun toJson(): JSONObject =
        JSONObject().put("xmin", xmin).put("xmax", xmax).put("ymin", ymin).put("ymax", ymax)

    companion object {
        fun from(o: JSONObject) =
            GraphView(o.getDouble("xmin"), o.getDouble("xmax"), o.getDouble("ymin"), o.getDouble("ymax"))
    }
}

sealed interface Outcome {
    data class Value(val exact: String, val approx: String?) : Outcome
    data class Defined(val call: String?) : Outcome
    data class Error(val message: String) : Outcome
}

data class Entry(
    val id: Long,
    val input: String,
    val outcome: Outcome,
    /** Follows the definitions it uses. */
    val live: Boolean,
    /** Uses definitions, so it can be made live. */
    val linked: Boolean,
    val stale: Boolean,
)

data class Plot(
    val id: Long,
    val expr: String,
    /** For reading; a fitted curve is shown with fewer digits. */
    val shown: String,
    val color: Int,
    val visible: Boolean,
    /** A regression curve that follows the table. */
    val fit: Boolean,
    val needsCas: Boolean,
    val error: String?,
    val undefined: List<String>,
)

/** Points on the graph, from two columns of the table. */
data class Scatter(
    val id: Long,
    val title: String,
    val color: Int,
    val visible: Boolean,
    val points: List<Pair<Double, Double>>,
)

data class Definition(val name: String, val text: String)

data class Variable(val name: String, val value: Double, val label: String)

data class Feature(val plot: Long, val kind: String, val x: Double, val y: Double, val label: String)

data class CasRequest(val setup: List<String>, val input: String)

data class Trace(val y: Double?, val label: String)

data class Snapshot(
    val history: List<Entry>,
    val plots: List<Plot>,
    val definitions: List<Definition>,
    val sliders: List<Variable>,
    val scatters: List<Scatter>,
)

class CoreException(message: String) : Exception(message)

/** The document, owned by Rust. Every method is quick and thread-safe. */
class Core {
    private val native = NativeCore()
    private var handle = native.create()

    fun close() {
        native.destroy(handle)
        handle = 0
    }

    private fun call(op: String, vararg arguments: Pair<String, Any?>): Any? {
        val request = JSONObject().put("op", op)
        for ((key, value) in arguments) request.put(key, value)
        val answer = JSONObject(native.call(handle, request.toString()))
        if (answer.has("error")) throw CoreException(answer.getString("error"))
        return answer.opt("ok")
    }

    fun save(): String = call("save") as String
    fun load(document: String) = run { call("load", "document" to document) }

    @Throws(CoreException::class)
    fun prepare(input: String): CasRequest = casRequest(call("prepare", "input" to input))
    fun commit(input: String, result: String) =
        run { call("commit", "input" to input, "result" to JSONObject(result)) }
    fun commitError(input: String, message: String) =
        run { call("commit_error", "input" to input, "message" to message) }

    fun prepareEntry(id: Long): CasRequest = casRequest(call("prepare_entry", "id" to id))
    fun updateEntry(id: Long, setup: List<String>, result: String) =
        run { call("update_entry", "id" to id, "setup" to JSONArray(setup), "result" to JSONObject(result)) }
    fun setLive(id: Long, live: Boolean) = run { call("set_live", "id" to id, "live" to live) }
    fun clearHistory() = run { call("clear_history") }

    fun setVariable(name: String, value: Double) =
        run { call("set_variable", "name" to name, "value" to value) }
    fun deleteDefinition(name: String) = run { call("delete_definition", "name" to name) }

    @Throws(CoreException::class)
    fun addPlot(expr: String) = run { call("add_plot", "expr" to expr) }
    fun preparePlot(id: Long): CasRequest = casRequest(call("prepare_plot", "id" to id))
    fun reducePlot(id: Long, setup: List<String>, result: String) =
        run { call("reduce_plot", "id" to id, "setup" to JSONArray(setup), "result" to JSONObject(result)) }
    fun showPlot(id: Long, visible: Boolean) = run { call("show_plot", "id" to id, "visible" to visible) }
    fun deletePlot(id: Long) = run { call("delete_plot", "id" to id) }

    fun view(): GraphView = GraphView.from((call("snapshot") as JSONObject).getJSONObject("view"))

    /** Returns the view in use, which is the old one if [view] is out of range. */
    fun setView(view: GraphView): GraphView =
        GraphView.from(call("set_view", "view" to view.toJson()) as JSONObject)
    fun fitView(): GraphView = GraphView.from(call("fit_view") as JSONObject)

    /** Pixel x,y pairs; a NaN pair ends a piece of the curve. */
    fun curve(plot: Long, width: Int, height: Int): FloatArray =
        native.curve(handle, plot, width, height) ?: FloatArray(0)

    /** Null if the graph cannot be drawn. */
    fun trace(plot: Long, x: Double): Trace? = try {
        val o = call("trace", "id" to plot, "x" to x) as JSONObject
        Trace(if (o.isNull("y")) null else o.getDouble("y"), o.getString("label"))
    } catch (_: CoreException) {
        null
    }

    fun features(kind: String): List<Feature> =
        (call("features", "kind" to kind) as JSONArray).objects().map {
            Feature(it.getLong("plot"), it.getString("kind"), it.getDouble("x"), it.getDouble("y"), it.getString("label"))
        }

    fun render(text: String): MathRow = MathRow.parse(call("render", "text" to text) as JSONArray)

    fun edit(field: Field, action: Edit): EditorState =
        EditorState.parse(call("edit", "field" to field.key, "action" to action.json) as JSONObject)

    fun editorText(field: Field): EditorText {
        val o = call("editor_text", "field" to field.key) as JSONObject
        return if (o.has("text")) EditorText.Complete(o.getString("text"))
        else EditorText.Missing(o.getString("missing"), EditorState.parse(o.getJSONObject("editor")))
    }

    fun snapshot(): Snapshot {
        val o = call("snapshot") as JSONObject
        return Snapshot(
            history = o.getJSONArray("history").objects().map(::entry),
            plots = o.getJSONArray("plots").objects().map(::plot),
            definitions = o.getJSONArray("definitions").objects()
                .map { Definition(it.getString("name"), it.getString("text")) },
            sliders = o.getJSONArray("sliders").objects()
                .map { Variable(it.getString("name"), it.getDouble("value"), it.getString("label")) },
            scatters = o.getJSONArray("scatters").objects().map {
                Scatter(it.getLong("id"), it.getString("title"), it.getInt("color"), it.getBoolean("visible"), points(it))
            },
        )
    }

    private fun entry(o: JSONObject): Entry {
        val outcome = o.getJSONObject("outcome")
        return Entry(
            id = o.getLong("id"),
            input = o.getString("input"),
            outcome = when (outcome.getString("type")) {
                "value" -> Outcome.Value(outcome.getString("exact"), outcome.text("approx"))
                "defined" -> Outcome.Defined(outcome.text("call"))
                else -> Outcome.Error(outcome.getString("message"))
            },
            live = o.getBoolean("live"),
            linked = o.getBoolean("linked"),
            stale = o.getBoolean("stale"),
        )
    }

    private fun plot(o: JSONObject) = Plot(
        id = o.getLong("id"),
        expr = o.getString("expr"),
        shown = o.text("shown") ?: o.getString("expr"),
        color = o.getInt("color"),
        visible = o.getBoolean("visible"),
        fit = o.getBoolean("fit"),
        needsCas = o.getString("state") == "needs_cas",
        error = o.text("error"),
        undefined = o.getJSONArray("undefined").let { a -> List(a.length()) { a.getString(it) } },
    )

    private fun casRequest(answer: Any?): CasRequest {
        val o = answer as JSONObject
        val setup = o.getJSONArray("setup")
        return CasRequest(List(setup.length()) { setup.getString(it) }, o.getString("input"))
    }

    private fun points(o: JSONObject): List<Pair<Double, Double>> {
        val a = o.getJSONArray("points")
        return List(a.length()) { a.getJSONArray(it).let { p -> p.getDouble(0) to p.getDouble(1) } }
    }

    // The table

    fun table(): List<Column> = (call("table") as JSONArray).objects().map { o ->
        Column(
            letter = o.getString("letter"),
            name = o.getString("name"),
            formula = o.getString("formula"),
            numbers = o.getInt("numbers"),
            cells = o.getJSONArray("cells").objects().map {
                Cell(it.getString("typed"), it.getString("shown"), CellKind.valueOf(it.getString("kind").replaceFirstChar(Char::uppercase)))
            },
        )
    }

    @Throws(CoreException::class)
    fun setCell(at: At, text: String) =
        run { call("set_cell", "column" to at.column, "row" to at.row, "text" to text) }

    @Throws(CoreException::class)
    fun paste(at: At, text: String) =
        run { call("paste", "column" to at.column, "row" to at.row, "text" to text) }
    fun copyTable(): String = call("copy") as String
    fun undoTable() = run { call("undo_table") }
    fun clearTable() = run { call("clear_table") }
    fun clearColumn(column: Int) = run { call("clear_column", "column" to column) }

    @Throws(CoreException::class)
    fun prepareName(column: Int, name: String): CasRequest =
        casRequest(call("prepare_name", "column" to column, "name" to name))

    @Throws(CoreException::class)
    fun nameColumn(column: Int, name: String, result: String?) =
        run { call("name_column", "column" to column, "name" to name, "result" to (result?.let(::JSONObject) ?: JSONObject.NULL)) }

    @Throws(CoreException::class)
    fun setFormula(column: Int, formula: String) =
        run { call("set_formula", "column" to column, "formula" to formula) }

    /** Null without numbers. */
    fun statistics(column: Int): Statistics? {
        val o = try {
            call("statistics", "column" to column) as JSONObject
        } catch (_: CoreException) {
            return null
        }
        val summary = o.getJSONObject("summary")
        val box = o.getJSONObject("box")
        val bars = o.getJSONObject("histogram")
        return Statistics(
            lines = o.getJSONArray("lines").objects().map { it.getString("name") to it.getString("value") },
            box = BoxPlot(
                box.getDouble("low"), summary.getDouble("q1"), summary.getDouble("median"),
                summary.getDouble("q3"), box.getDouble("high"),
                box.getJSONArray("outliers").let { a -> List(a.length()) { a.getDouble(it) } },
            ),
            histogram = Histogram(
                bars.getDouble("start"), bars.getDouble("width"),
                bars.getJSONArray("counts").let { a -> List(a.length()) { a.getInt(it) } },
            ),
        )
    }

    fun compare(x: Int, y: Int, model: Model): Comparison {
        val o = call("compare", "x" to x, "y" to y, "model" to model.key) as JSONObject
        return Comparison(points(o), o.text("expr"), o.text("r2"), o.text("r"), o.text("error"))
    }

    @Throws(CoreException::class)
    fun showData(x: Int, y: Int, model: Model?): GraphView = GraphView.from(
        call("show_data", "x" to x, "y" to y, "model" to (model?.key ?: JSONObject.NULL)) as JSONObject,
    )
    fun showScatter(id: Long, visible: Boolean) = run { call("show_scatter", "id" to id, "visible" to visible) }
    fun deleteScatter(id: Long) = run { call("delete_scatter", "id" to id) }

    private fun JSONObject.text(key: String): String? = if (isNull(key)) null else getString(key)

    private fun JSONArray.objects(): List<JSONObject> = List(length()) { getJSONObject(it) }
}
