package io.github.g42l.mathelier.core

import org.json.JSONArray
import org.json.JSONObject
import java.nio.ByteBuffer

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

/** The region of the x-y plane under the surfaces, and where from it is seen. */
data class View3(
    val xmin: Double,
    val xmax: Double,
    val ymin: Double,
    val ymax: Double,
    /** Radians. */
    val yaw: Double,
    val pitch: Double,
) {
    fun toJson(): JSONObject = JSONObject()
        .put("xmin", xmin).put("xmax", xmax).put("ymin", ymin).put("ymax", ymax)
        .put("yaw", yaw).put("pitch", pitch)

    companion object {
        val Default = View3(-5.0, 5.0, -5.0, 5.0, 0.6, 0.5)

        fun from(o: JSONObject) = View3(
            o.getDouble("xmin"), o.getDouble("xmax"), o.getDouble("ymin"), o.getDouble("ymax"),
            o.getDouble("yaw"), o.getDouble("pitch"),
        )
    }
}

/** Text beside the axes, at a pixel. */
data class AxisLabel(val text: String, val x: Float, val y: Float)

data class SurfacePoint(val plot: Long, val x: Double, val y: Double)

/** Where a surface point is on the screen, if it is in view. */
data class Located(val x: Float?, val y: Float?, val label: String)

sealed interface Outcome {
    data class Value(val exact: String, val approx: String?) : Outcome
    data class Defined(val call: String?) : Outcome
    data class Error(val message: String) : Outcome
    /** Not calculated yet. Only in notes. */
    data object Pending : Outcome
}

data class Shown(val exact: String, val approx: String?)

enum class Notation(val key: String, val example: String, private val english: String) {
    Normal("normal", "12345.6", word("Without powers of ten")),
    Scientific("scientific", "1.23·10⁴", word("Scientific notation")),
    Engineering("engineering", "12.3·10³", word("Engineering notation, in powers of a thousand"));

    val spoken get() = tr(english)
}

data class Entry(
    val id: Long,
    val input: String,
    val outcome: Outcome,
    /** The result with the chosen number of decimals, only to be looked at. */
    val shown: Shown?,
    /** Follows the definitions it uses. */
    val live: Boolean,
    /** Uses definitions, so it can be made live. */
    val linked: Boolean,
    val stale: Boolean,
    /** The result depends on angles being in degrees. */
    val degrees: Boolean,
    /** It can be shown how to get there. */
    val steps: Boolean,
    /** Why the result can't be trusted. */
    val warning: String?,
)

enum class CurveKind { Function, Polar, Parametric, Equation, Slope, Sequence }

/** What a sequence needs besides its formula. */
data class SequenceInfo(
    /** The number of the first term. */
    val begin: Long,
    /** The terms that have to be given, as text. */
    val first: List<String>,
    /** Drawn as a cobweb instead of dots. */
    val web: Boolean,
    val canWeb: Boolean,
    /** What to ask for the exact formula, if that makes sense. */
    val formula: String?,
)

/** A point that a solution of a differential equation goes through. */
data class Start(val x: Double, val y: Double, val label: String) {
    /** The exact values as people write them: `2` and not `2.0`. */
    val texts get() = plain(x) to plain(y)

    private fun plain(v: Double) = java.math.BigDecimal(v.toString()).stripTrailingZeros().toPlainString()
}

data class Plot(
    val id: Long,
    val expr: String,
    /** For reading; a fitted curve is shown with fewer digits. */
    val shown: String,
    val color: Int,
    val visible: Boolean,
    /** A regression curve that follows the table. */
    val fit: Boolean,
    /** `z = f(x, y)` instead of `y = f(x)`. */
    val surface: Boolean,
    val kind: CurveKind,
    /** Where the parameter of the curve starts and ends. */
    val range: Pair<String, String>?,
    val starts: List<Start>,
    val sequence: SequenceInfo?,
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

/** With which numbers equations are solved, and how complex ones look. */
enum class Numbers(val key: String, val label: String, private val english: String) {
    Real("real", "ℝ", word("Real numbers")),
    Complex("complex", "a+bi", word("Complex numbers as a+bi")),
    Polar("polar", "r·e^iθ", word("Complex numbers as r·e^(iθ)"));

    val spoken get() = tr(english)
    /** What a tap leads to. */
    val next get() = entries[(ordinal + 1) % entries.size]
}

data class Definition(val name: String, val text: String)

data class Variable(val name: String, val value: Double, val label: String)

data class Feature(val plot: Long, val kind: String, val x: Double, val y: Double, val label: String)

data class CasRequest(val setup: List<String>, val input: String)

data class Trace(val y: Double?, val label: String)

/** The line that touches a graph at a point of height [y]. */
data class Tangent(val slope: Double, val y: Double, val text: String, val expr: String)

/** What a graph encloses with the x-axis or with another graph. */
class Enclosed(
    val from: Double,
    val to: Double,
    /** Null if there is no certain number. */
    val integral: String?,
    /** The same, but nothing cancels out. */
    val size: String?,
    /** What to calculate for the exact value. */
    val exact: String,
    /** In threes: x and both heights. */
    val points: DoubleArray,
)

/** The closest point of a curve; [distance] is in pixels. */
data class Near(val x: Double, val y: Double, val distance: Double, val label: String)

data class Snapshot(
    val history: List<Entry>,
    val plots: List<Plot>,
    val definitions: List<Definition>,
    val sliders: List<Variable>,
    val surfaceSliders: List<Variable>,
    val scatters: List<Scatter>,
    val degrees: Boolean,
    val numbers: Numbers,
    /** Curves of angles in degrees need a wide view. */
    val wide: Boolean,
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

    /** Replaces everything. If the text isn't a document, nothing changes. */
    @Throws(CoreException::class)
    fun load(document: String) = run { call("load", "document" to document) }
    /** [decimals] is null for as many as there are. */
    fun setFormat(decimals: Int?, notation: Notation) = run {
        call("set_format", "format" to JSONObject().put("decimals", decimals ?: JSONObject.NULL).put("notation", notation.key))
    }
    fun setNumbers(numbers: Numbers) = run { call("set_numbers", "numbers" to numbers.key) }
    fun setDegrees(degrees: Boolean) = run { call("set_degrees", "degrees" to degrees) }

    @Throws(CoreException::class)
    fun prepare(input: String): CasRequest = casRequest(call("prepare", "input" to input))
    fun commit(input: String, result: String) =
        run { call("commit", "input" to input, "result" to JSONObject(result)) }
    fun commitError(input: String, message: String) =
        run { call("commit_error", "input" to input, "message" to message) }

    fun prepareEntry(id: Long): CasRequest = casRequest(call("prepare_entry", "id" to id))
    fun updateEntry(id: Long, setup: List<String>, result: String) =
        run { call("update_entry", "id" to id, "setup" to JSONArray(setup), "result" to JSONObject(result)) }

    /** What the CAS has to check before the steps are shown. */
    @Throws(CoreException::class)
    fun prepareSteps(id: Long): CasRequest = casRequest(call("prepare_steps", "id" to id))

    /** The steps, if they are right. */
    @Throws(CoreException::class)
    fun steps(id: Long, result: String): Worked {
        val o = call("steps", "id" to id, "result" to JSONObject(result)) as JSONObject
        return Worked(
            equation = o.getString("equation"),
            steps = o.getJSONArray("steps").objects().map { step ->
                val lines = step.getJSONArray("lines")
                Step(step.getString("text"), List(lines.length()) { lines.getString(it) })
            },
            conclusion = o.getString("conclusion"),
            answers = o.getJSONArray("answers").objects().map { it.getString("exact") to it.text("approx") },
        )
    }

    // Notes

    /** Drawings on the page only change together with their key. */
    private val drawings = HashMap<Long, List<Drawn>>()

    @Synchronized
    fun notes(): Notes {
        val o = call("notes") as JSONObject
        val keys = HashSet<Long>()
        val items = o.getJSONArray("notes").objects().map { n ->
            val formula = n.optJSONObject("entry")?.let {
                NoteFormula(entry(it), n.getBoolean("plain"), n.getBoolean("equal"), n.getBoolean("definition"), n.text("changed"),
                    n.getBoolean("unfolded"), n.getString("worked"))
            }
            val graph = n.optJSONObject("graph")?.let { g ->
                NoteGraph(
                    GraphView.from(g.getJSONObject("view")), g.getDouble("ratio"), g.getJSONArray("plots").objects().map(::plot),
                    g.getJSONArray("scatters").objects().map(::scatter), g.getJSONArray("features").objects().map(::feature),
                    variables(g.getJSONArray("variables")),
                    g.optJSONObject("area")?.let { a ->
                        val found = enclosed(a.getJSONObject("found"))
                        NoteArea(a.getLong("plot"), a.getString("from"), a.getString("to"), found.size, found.integral, found)
                    },
                    g.optJSONObject("tangent")?.let { NoteTangent(it.getDouble("x"), line(it.getJSONObject("line"))) },
                )
            }
            val drawing = n.optJSONObject("drawing")?.let { d ->
                val key = d.getLong("key")
                keys += key
                val objects = drawings.getOrPut(key) {
                    (call("note_drawing", "id" to n.getLong("id")) as JSONArray).objects().map(::drawn)
                }
                NoteDrawing(GraphView.from(d.getJSONObject("view")), d.getDouble("ratio"), objects)
            }
            Note(n.getLong("id"), n.optString("text"), n.optBoolean("title"), formula, graph, drawing)
        }
        drawings.keys.retainAll(keys)
        return Notes(items, o.getBoolean("can_undo"), o.getBoolean("can_redo"))
    }

    /** Below [after], or at the end. */
    @Throws(CoreException::class)
    fun addNote(formula: Boolean, text: String, after: Long?): Long =
        (call("add_note", "kind" to if (formula) "formula" else "text", "text" to text, "after" to (after ?: JSONObject.NULL)) as Number).toLong()
    /**
     * A copy of what Geometry shows, or else Graphs. [ratio] is the height of
     * that on the screen for a width of 1, or 0 if it was never there, and
     * [marks] what it shows besides curves.
     */
    @Throws(CoreException::class)
    fun addPicture(drawing: Boolean, after: Long?, ratio: Double, marks: Marks): Long =
        (call(
            "add_picture", "kind" to if (drawing) "drawing" else "graph", "after" to (after ?: JSONObject.NULL),
            "ratio" to ratio, "marks" to json(marks),
        ) as Number).toLong()
    @Throws(CoreException::class)
    fun takePicture(id: Long, ratio: Double, marks: Marks) =
        run { call("take_picture", "id" to id, "ratio" to ratio, "marks" to json(marks)) }

    private fun json(m: Marks) = JSONObject()
        .put("features", m.features ?: JSONObject.NULL)
        .put("area", m.area?.let {
            JSONObject().put("plot", it.plot).put("other", it.other ?: JSONObject.NULL).put("from", it.from).put("to", it.to)
        } ?: JSONObject.NULL)
        .put("tangent", m.tangent?.let { JSONObject().put("plot", it.plot).put("x", it.x) } ?: JSONObject.NULL)


    fun reshapePicture(id: Long, higher: Boolean) = run { call("reshape_picture", "id" to id, "higher" to higher) }
    /** Shows it in Graphs or Geometry, and answers with what to mark there. */
    @Throws(CoreException::class)
    fun openPicture(id: Long, ratio: Double): Marks {
        val o = call("open_picture", "id" to id, "ratio" to ratio) as JSONObject
        return Marks(
            o.text("features"),
            o.optJSONObject("area")?.let {
                MarkedArea(it.getLong("plot"), if (it.isNull("other")) null else it.getLong("other"), it.getString("from"), it.getString("to"))
            },
            o.optJSONObject("tangent")?.let { MarkedTangent(it.getLong("plot"), it.getDouble("x")) },
        )
    }

    /** A line of the calculator with its result, at the end of the page. */
    @Throws(CoreException::class)
    fun addResult(entry: Long, steps: Boolean): Long = (call("add_result", "entry" to entry, "unfolded" to steps) as Number).toLong()
    fun unfoldNote(id: Long, unfolded: Boolean) = run { call("unfold_note", "id" to id, "unfolded" to unfolded) }
    fun setNote(id: Long, text: String) = run { call("set_note", "id" to id, "text" to text) }
    fun setNoteTitle(id: Long, title: Boolean) = run { call("set_note_title", "id" to id, "title" to title) }
    fun moveNote(id: Long, up: Boolean) = run { call("move_note", "id" to id, "up" to up) }
    fun deleteNote(id: Long) = run { call("delete_note", "id" to id) }
    /** Nobody types in a note any more. If it is empty, it goes away. */
    fun noteTyped() = run { call("note_typed") }
    fun undoNotes() = run { call("notes_undo") }
    fun redoNotes() = run { call("notes_redo") }

    fun setLive(id: Long, live: Boolean) = run { call("set_live", "id" to id, "live" to live) }
    fun clearHistory() = run { call("clear_history") }

    fun setVariable(name: String, value: Double) =
        run { call("set_variable", "name" to name, "value" to value) }
    fun deleteDefinition(name: String) = run { call("delete_definition", "name" to name) }

    @Throws(CoreException::class)
    fun addPlot(expr: String, surface: Boolean) =
        run { call("add_plot", "expr" to expr, "surface" to surface) }
    fun editPlot(id: Long, expr: String, surface: Boolean) =
        run { call("edit_plot", "id" to id, "expr" to expr, "surface" to surface) }
    fun preparePlot(id: Long): CasRequest = casRequest(call("prepare_plot", "id" to id))
    fun reducePlot(id: Long, setup: List<String>, result: String) =
        run { call("reduce_plot", "id" to id, "setup" to JSONArray(setup), "result" to JSONObject(result)) }
    fun showPlot(id: Long, visible: Boolean) = run { call("show_plot", "id" to id, "visible" to visible) }
    /** Moves a starting point, or adds one; returns its place in the list. */
    fun setStart(id: Long, index: Int?, x: Double, y: Double): Int =
        (call("set_start", "id" to id, "index" to (index ?: JSONObject.NULL), "x" to x, "y" to y) as Number).toInt()
    fun typeStart(id: Long, index: Int, x: String, y: String) =
        run { call("type_start", "id" to id, "index" to index, "x" to x, "y" to y) }
    fun removeStart(id: Long, index: Int) = run { call("remove_start", "id" to id, "index" to index) }
    fun setRange(id: Long, from: String, to: String) =
        run { call("set_range", "id" to id, "from" to from, "to" to to) }
    fun setFirst(id: Long, begin: String, first: List<String>) =
        run { call("set_first", "id" to id, "begin" to begin, "first" to JSONArray(first)) }
    /** Returns the view that suits a cobweb, or dots. */
    fun setWeb(id: Long, web: Boolean, width: Int, height: Int): GraphView =
        GraphView.from(call("set_web", "id" to id, "web" to web, "width" to width, "height" to height) as JSONObject)
    /** The numbers and values of the first terms of a sequence. */
    fun terms(id: Long, count: Int): List<Pair<Long, String>> {
        val terms = call("terms", "id" to id, "count" to count) as JSONArray
        return List(terms.length()) { terms.getJSONArray(it).run { getLong(0) to getString(1) } }
    }
    fun deletePlot(id: Long) = run { call("delete_plot", "id" to id) }

    fun view(): GraphView = GraphView.from((call("snapshot") as JSONObject).getJSONObject("view"))

    /** Returns the view in use, which is the old one if [view] is out of range. */
    fun setView(view: GraphView): GraphView =
        GraphView.from(call("set_view", "view" to view.toJson()) as JSONObject)
    fun fitView(): GraphView = GraphView.from(call("fit_view") as JSONObject)

    /** Pixel x,y pairs; a NaN pair ends a piece of the curve. */
    fun curve(plot: Long, width: Int, height: Int): FloatArray =
        native.curve(handle, plot, width, height) ?: FloatArray(0)

    fun view3(): View3 = View3.from((call("snapshot") as JSONObject).getJSONObject("view3"))

    /** Returns the view in use, which is the old one if [view] is out of range. */
    fun setView3(view: View3): View3 = View3.from(call("set_view3", "view" to view.toJson()) as JSONObject)

    /**
     * Draws the surfaces as RGBA pixels. Takes a while, but can run on any
     * thread and doesn't hold up the document.
     */
    fun drawSurfaces(
        colors: IntArray,
        width: Int,
        height: Int,
        smooth: Int,
        density: Float,
        buffer: ByteBuffer,
    ): List<AxisLabel>? {
        val labels = native.surfaces(handle, colors, width, height, smooth, density, buffer) ?: return null
        return JSONArray(labels).objects().map {
            AxisLabel(it.getString("text"), it.getDouble("x").toFloat(), it.getDouble("y").toFloat())
        }
    }

    fun pick(width: Int, height: Int, x: Float, y: Float): SurfacePoint? =
        (call("pick", "width" to width, "height" to height, "x" to x.toDouble(), "y" to y.toDouble()) as? JSONObject)
            ?.let { SurfacePoint(it.getLong("plot"), it.getDouble("x"), it.getDouble("y")) }

    fun locate(point: SurfacePoint, width: Int, height: Int): Located? = try {
        val o = call(
            "locate", "id" to point.plot, "width" to width, "height" to height, "x" to point.x, "y" to point.y,
        ) as JSONObject
        val at = o.optJSONArray("at")
        Located(at?.getDouble(0)?.toFloat(), at?.getDouble(1)?.toFloat(), o.getString("label"))
    } catch (_: CoreException) {
        null
    }

    /** Null if the graph cannot be drawn. */
    fun trace(plot: Long, x: Double): Trace? = try {
        val o = call("trace", "id" to plot, "x" to x) as JSONObject
        Trace(if (o.isNull("y")) null else o.getDouble("y"), o.getString("label"))
    } catch (_: CoreException) {
        null
    }

    /** For curves that aren't functions of `x`. Null if there is nothing. */
    fun nearest(plot: Long, x: Double, y: Double, width: Int, height: Int): Near? = try {
        val o = call("nearest", "id" to plot, "x" to x, "y" to y, "width" to width, "height" to height) as JSONObject
        Near(o.getDouble("x"), o.getDouble("y"), o.getDouble("distance"), o.getString("label"))
    } catch (_: CoreException) {
        null
    }

    fun features(kind: String): List<Feature> =
        (call("features", "kind" to kind) as JSONArray).objects().map(::feature)

    private fun feature(o: JSONObject) =
        Feature(o.getLong("plot"), o.getString("kind"), o.getDouble("x"), o.getDouble("y"), o.getString("label"))

    /** Null at a corner or a gap, and for other kinds of curves. */
    fun tangent(plot: Long, x: Double): Tangent? = try {
        (call("tangent", "id" to plot, "x" to x) as? JSONObject)?.let(::line)
    } catch (_: CoreException) {
        null
    }

    private fun line(o: JSONObject) = Tangent(o.getDouble("slope"), o.getDouble("y"), o.getString("text"), o.getString("expr"))

    fun areaEnds(plot: Long, other: Long?): Pair<String, String> =
        (call("area_ends", "id" to plot, "other" to other) as JSONArray).run { getString(0) to getString(1) }

    fun area(plot: Long, other: Long?, from: String, to: String): Enclosed =
        enclosed(call("area", "id" to plot, "other" to other, "from" to from, "to" to to) as JSONObject)

    private fun enclosed(o: JSONObject): Enclosed {
        val points = o.getJSONArray("points")
        return Enclosed(
            o.getDouble("from"),
            o.getDouble("to"),
            if (o.isNull("integral")) null else o.getString("integral"),
            if (o.isNull("size")) null else o.getString("size"),
            o.getString("exact"),
            DoubleArray(3 * points.length()) { points.getJSONArray(it / 3).getDouble(it % 3) },
        )
    }

    /** Rows of `x` and the values of these graphs. */
    fun values(plots: List<Long>, from: String, step: String): List<List<String>> {
        val rows = call("values", "ids" to JSONArray(plots), "from" to from, "step" to step) as JSONArray
        return List(rows.length()) { i -> rows.getJSONArray(i).run { List(length(), ::getString) } }
    }

    /** Translations of the messages. They count for the whole app. */
    fun setWords(words: Map<String, String>) = run { call("set_words", "words" to JSONObject(words)) }

    fun render(text: String): MathRow = MathRow.parse(call("render", "text" to text) as JSONArray)

    fun edit(field: Field, action: Edit): EditorState =
        EditorState.parse(call("edit", "field" to field.key, "action" to action.json) as JSONObject)

    fun editorText(field: Field): EditorText {
        val o = call("editor_text", "field" to field.key) as JSONObject
        return if (o.has("text")) EditorText.Complete(o.getString("text"))
        else EditorText.Missing(o.getString("missing"), EditorState.parse(o.getJSONObject("editor")))
    }

    private var history = emptyList<Entry>()

    /** The history as it is now, although only its changes are sent. */
    private fun update(o: JSONObject): List<Entry>? {
        val changed = o.getJSONArray("history").objects().map(::entry)
        val ids = o.getJSONArray("ids")
        val same = ids.length() == history.size && history.indices.all { ids.getLong(it) == history[it].id }
        if (changed.isEmpty() && same) return history
        val known = HashMap<Long, Entry>()
        history.associateByTo(known) { it.id }
        changed.associateByTo(known) { it.id }
        return List(ids.length()) { known[ids.getLong(it)] ?: return null }
    }

    @Synchronized
    fun snapshot(): Snapshot {
        var o = call("snapshot", "changes" to true) as JSONObject
        // Everything, should an earlier answer have been lost.
        history = update(o) ?: run {
            o = call("snapshot") as JSONObject
            o.getJSONArray("history").objects().map(::entry)
        }
        return Snapshot(
            history = history,
            plots = o.getJSONArray("plots").objects().map(::plot),
            definitions = o.getJSONArray("definitions").objects()
                .map { Definition(it.getString("name"), it.getString("text")) },
            sliders = variables(o.getJSONArray("sliders")),
            surfaceSliders = variables(o.getJSONArray("sliders3")),
            scatters = o.getJSONArray("scatters").objects().map(::scatter),
            degrees = o.getBoolean("degrees"),
            numbers = o.getString("numbers").let { key -> Numbers.entries.first { it.key == key } },
            wide = o.getBoolean("wide"),
        )
    }

    private fun scatter(o: JSONObject) =
        Scatter(o.getLong("id"), o.getString("title"), o.getInt("color"), o.getBoolean("visible"), points(o))

    private fun variables(a: JSONArray) =
        a.objects().map { Variable(it.getString("name"), it.getDouble("value"), it.getString("label")) }

    private fun entry(o: JSONObject): Entry {
        val outcome = o.getJSONObject("outcome")
        return Entry(
            id = o.getLong("id"),
            input = o.getString("input"),
            outcome = when (outcome.getString("type")) {
                "value" -> Outcome.Value(outcome.getString("exact"), outcome.text("approx"))
                "defined" -> Outcome.Defined(outcome.text("call"))
                "pending" -> Outcome.Pending
                else -> Outcome.Error(outcome.getString("message"))
            },
            shown = o.optJSONObject("shown")?.let { Shown(it.getString("exact"), it.text("approx")) },
            live = o.getBoolean("live"),
            linked = o.getBoolean("linked"),
            stale = o.getBoolean("stale"),
            degrees = o.getBoolean("degrees"),
            steps = o.getBoolean("steps"),
            warning = o.text("warning"),
        )
    }

    private fun plot(o: JSONObject) = Plot(
        id = o.getLong("id"),
        expr = o.getString("expr"),
        shown = o.text("shown") ?: o.getString("expr"),
        color = o.getInt("color"),
        visible = o.getBoolean("visible"),
        fit = o.getBoolean("fit"),
        surface = o.getBoolean("surface"),
        kind = CurveKind.valueOf(o.getString("kind").replaceFirstChar(Char::uppercase)),
        starts = o.getJSONArray("starts").objects()
            .map { Start(it.getDouble("x"), it.getDouble("y"), it.getString("label")) },
        sequence = o.optJSONObject("sequence")?.let {
            val first = it.getJSONArray("first")
            SequenceInfo(
                it.getLong("begin"), List(first.length()) { i -> first.getString(i) },
                it.getBoolean("web"), it.getBoolean("can_web"), it.text("formula"),
            )
        },
        range = o.optJSONArray("range")?.let { it.getString(0) to it.getString(1) },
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

    // Geometry

    fun geometry(): Geometry {
        val o = call("geometry") as JSONObject
        return Geometry(
            objects = o.getJSONArray("objects").objects().map(::drawn),
            hint = o.getString("hint"),
            view = GraphView.from(o.getJSONObject("view")),
            canUndo = o.getBoolean("can_undo"),
            canRedo = o.getBoolean("can_redo"),
        )
    }

    private fun drawn(it: JSONObject): Drawn {
        val points = it.getJSONArray("points").objects()
        return Drawn(
            id = it.getLong("id"),
            kind = DrawnKind.valueOf(it.getString("kind").replaceFirstChar(Char::uppercase)),
            text = it.getString("text"),
            name = it.getString("name"),
            points = points.map { p -> p.getDouble("x") to p.getDouble("y") },
            pieces = it.getJSONArray("pieces").let { all ->
                List(all.length()) { i ->
                    val piece = all.getJSONArray(i)
                    DoubleArray(2 * piece.length()) { k -> piece.getJSONObject(k / 2).getDouble(if (k % 2 == 0) "x" else "y") }
                }
            },
            label = it.optJSONObject("label")?.let { p -> p.getDouble("x") to p.getDouble("y") },
            radius = it.getDouble("radius"),
            movable = it.getBoolean("movable"),
            chosen = it.getBoolean("chosen"),
        )
    }

    fun geometryTool(tool: GeometryTool) = run { call("geometry_tool", "tool" to tool.key) }

    /** Answers with the angle or factor of a new image, to be changed. */
    @Throws(CoreException::class)
    fun geometryTap(touch: Touch): Amount? = amount(call("geometry_tap", "touch" to json(touch)))

    /** The angle or factor of the image here, or null. */
    fun geometryAmount(touch: Touch): Amount? = amount(call("geometry_amount", "touch" to json(touch)))

    @Throws(CoreException::class)
    fun geometrySetAmount(id: Long, text: String) = run { call("geometry_set_amount", "id" to id, "text" to text) }

    private fun amount(o: Any?): Amount? =
        (o as? JSONObject)?.let { Amount(it.getLong("id"), it.getString("kind") == "angle", it.getDouble("value")) }

    /** What a drag from here moves, or null. */
    fun geometryGrab(touch: Touch): Long? = (call("geometry_grab", "touch" to json(touch)) as? Number)?.toLong()
    fun geometryDrag(id: Long, touch: Touch, dx: Double, dy: Double) = run {
        call("geometry_drag", "id" to id, "touch" to json(touch), "by" to JSONObject().put("x", dx).put("y", dy))
    }

    /** The measurement here, or null. */
    fun geometryMeasured(touch: Touch): Measured? = (call("geometry_measured", "touch" to json(touch)) as? JSONObject)?.let { o ->
        Measured(o.getLong("id"), o.getJSONArray("quantities").objects().map {
            Quantity(it.getString("what"), it.getString("value"), it.getString("name"))
        })
    }

    @Throws(CoreException::class)
    fun geometryLink(id: Long, names: List<String>) = run { call("geometry_link", "id" to id, "names" to JSONArray(names)) }

    /** Passes measurements on to their variables. Answers whether something changed. */
    fun geometryFollow(): Boolean = call("geometry_follow") as Boolean
    fun geometryUndo() = run { call("geometry_undo") }
    fun geometryRedo() = run { call("geometry_redo") }
    fun geometryClear() = run { call("geometry_clear") }
    /** [width] is that of the screen in dp, if it changed. */
    fun geometryView(view: GraphView, width: Double?) = run {
        call("geometry_view", "view" to view.toJson(), "width" to (width ?: JSONObject.NULL))
    }

    private fun json(t: Touch) = JSONObject().put("x", t.x).put("y", t.y).put("reach", t.reach).put("grid", t.grid)

    // Scripts

    /** Names and sources. */
    fun scripts(): List<Pair<String, String>> =
        (call("scripts") as JSONArray).objects().map { it.getString("name") to it.getString("source") }

    /** Changes a script, or adds it. */
    @Throws(CoreException::class)
    fun setScript(name: String, source: String) = run { call("set_script", "name" to name, "source" to source) }

    @Throws(CoreException::class)
    fun renameScript(from: String, to: String) = run { call("rename_script", "from" to from, "to" to to) }
    fun deleteScript(name: String) = run { call("delete_script", "name" to name) }

    /** Everything that [io.github.g42l.mathelier.python.NativePython] needs, as JSON. */
    fun prepareScript(name: String): String = call("prepare_script", "name" to name).toString()

    /** Stores a value from a script in a variable. */
    @Throws(CoreException::class)
    fun put(name: String, value: String) = run { call("put", "name" to name, "value" to value) }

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

    /** [counts] is a column that says how often each value occurs; an empty [width] means a usual one. */
    @Throws(CoreException::class)
    fun statistics(column: Int, counts: Int?, width: String): Statistics {
        val o = call("statistics", "column" to column, "counts" to (counts ?: JSONObject.NULL), "width" to width) as JSONObject
        val bars = o.getJSONObject("histogram")
        return Statistics(
            lines = o.getJSONArray("lines").objects().map { it.getString("name") to it.getString("value") },
            box = box(o),
            histogram = Histogram(
                bars.getDouble("start"), bars.getDouble("width"),
                bars.getJSONArray("counts").let { a -> List(a.length()) { a.getLong(it) } },
            ),
        )
    }

    private fun box(o: JSONObject): BoxPlot {
        val summary = o.getJSONObject("summary")
        val box = o.getJSONObject("box")
        return BoxPlot(
            box.getDouble("low"), summary.getDouble("q1"), summary.getDouble("median"),
            summary.getDouble("q3"), box.getDouble("high"),
            box.getJSONArray("outliers").let { a -> List(a.length()) { a.getDouble(it) } },
        )
    }

    /** Those of the columns that have numbers. */
    fun boxes(columns: List<Int>): List<ColumnBox> = (call("boxes", "columns" to JSONArray(columns)) as JSONArray).objects().map { o ->
        val summary = o.getJSONObject("summary")
        ColumnBox(
            o.getInt("column"), o.getString("n"), o.getString("mean"), o.getString("median"), o.text("sd"),
            summary.getDouble("min"), summary.getDouble("max"), box(o),
            o.optJSONArray("violin")?.let { pairs(it) },
        )
    }

    private fun pairs(a: JSONArray) = List(a.length()) { a.getJSONArray(it).run { getDouble(0) to getDouble(1) } }

    @Throws(CoreException::class)
    fun chance(family: Family, params: List<String>, from: String, to: String): Chance = chance(
        call("chance", "family" to family.key, "params" to JSONArray(params), "from" to from, "to" to to) as JSONObject,
    )

    @Throws(CoreException::class)
    fun quantile(family: Family, params: List<String>, area: String, side: Side): Chance = chance(
        call(
            "quantile", "family" to family.key, "params" to JSONArray(params), "area" to area, "side" to side.key,
        ) as JSONObject,
    )

    @Throws(CoreException::class)
    fun infer(wanted: Inference): Findings {
        val samples = wanted.samples.map {
            when (it) {
                is Sample.Column -> JSONObject().put("column", it.column)
                is Sample.Known -> JSONObject().put("n", it.n).put("mean", it.mean).put("sd", it.sd)
            }
        }
        val o = call(
            "infer", "test" to wanted.procedure.key, "samples" to JSONArray(samples),
            "counts" to JSONArray(wanted.counts.map { JSONArray(listOf(it.first, it.second)) }),
            "columns" to JSONArray(wanted.columns), "supposed" to wanted.supposed, "sigma" to wanted.sigma,
            "side" to wanted.side.key, "level" to wanted.level,
        ) as JSONObject
        return Findings(
            p = o.getString("p"),
            verdict = o.getString("verdict"),
            lines = o.getJSONArray("lines").objects().map { it.getString("name") to it.getString("value") },
            interval = o.optJSONObject("interval")
                ?.let { Interval(it.getString("about"), it.getString("from"), it.getString("to")) },
            warning = o.text("warning"),
            chance = chance(o.getJSONObject("chance")),
        )
    }

    private fun chance(o: JSONObject): Chance {
        val picture = o.getJSONObject("picture")
        val areas = o.getJSONArray("areas")
        return Chance(
            probability = o.getString("probability"),
            from = o.text("from"),
            to = o.text("to"),
            areas = List(areas.length()) {
                val ends = areas.getJSONArray(it)
                Area(
                    if (ends.isNull(0)) null else ends.getDouble(0),
                    if (ends.isNull(1)) null else ends.getDouble(1),
                )
            },
            discrete = o.getBoolean("discrete"),
            mean = o.text("mean"),
            sd = o.text("sd"),
            points = points(picture),
            low = picture.getDouble("from"),
            high = picture.getDouble("to"),
            top = picture.getDouble("top"),
        )
    }

    @Throws(CoreException::class)
    fun finance(plan: Plan): Money {
        val request = plan.json()
        return money(call("finance", *request.keys().asSequence().map { it to request.get(it) }.toList().toTypedArray()))
    }

    @Throws(CoreException::class)
    fun payMore(plan: Plan, extra: Extra): Money = money(call("pay_more", "plan" to plan.json(), "extra" to extra.json()))

    @Throws(CoreException::class)
    fun compareLoans(first: Plan, second: Plan): TwoLoans {
        val o = call("compare_loans", "first" to first.json(), "second" to second.json()) as JSONObject
        val rows = o.getJSONArray("rows")
        return TwoLoans(
            o.getString("result"),
            List(rows.length()) { rows.getJSONArray(it).run { Triple(getString(0), getString(1), getString(2)) } },
            pairs(o.getJSONArray("first")),
            pairs(o.getJSONArray("second")),
        )
    }

    @Throws(CoreException::class)
    fun payments(plan: Plan, yearly: Boolean, extra: Extra?): List<PaymentLine> {
        val lines = call(
            "payments", "yearly" to yearly, "plan" to plan.json(), "extra" to (extra?.json() ?: JSONObject.NULL),
        ) as JSONArray
        return List(lines.length()) {
            lines.getJSONArray(it).run { PaymentLine(getInt(0), getString(1), getString(2), getString(3)) }
        }
    }

    @Throws(CoreException::class)
    fun convertRate(rate: String, times: String, fromEffective: Boolean): Money =
        money(call("convert_rate", "rate" to rate, "compounds" to times, "from_effective" to fromEffective))

    @Throws(CoreException::class)
    fun cashFlows(column: Int, rate: String): Money = money(call("cash_flows", "column" to column, "rate" to rate))

    private fun money(answer: Any?): Money {
        val o = answer as JSONObject
        val lines = o.getJSONArray("lines")
        return Money(
            o.getString("result"),
            List(lines.length()) { lines.getJSONArray(it).run { getString(0) to getString(1) } },
            o.text("note"),
            if (o.has("points")) points(o) else emptyList(),
        )
    }

    fun compare(x: Int, y: Int, model: Model): Comparison {
        val o = call("compare", "x" to x, "y" to y, "model" to model.key) as JSONObject
        return Comparison(points(o), o.optJSONArray("residuals")?.let { pairs(it) }.orEmpty(), o.text("expr"), o.text("short"), o.text("r2"), o.text("r"), o.text("error"))
    }

    /** The y at the x [at], or with [back] every x where the curve has the y [at]: within the data if possible. */
    @Throws(CoreException::class)
    fun predict(x: Int, y: Int, model: Model, at: String, back: Boolean): Prediction {
        val o = call("predict", "x" to x, "y" to y, "model" to model.key, "at" to at, "back" to back) as JSONObject
        return Prediction(o.getJSONArray("values").let { a -> List(a.length()) { a.getString(it) } }, o.getBoolean("beyond"))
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
