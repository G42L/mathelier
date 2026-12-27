package dev.quire.ui

import android.app.Application
import android.content.Context
import android.util.AtomicFile
import android.util.LruCache
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.input.TextFieldValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.quire.cas.Cas
import dev.quire.core.At
import dev.quire.core.Comparison
import dev.quire.cas.CasClient
import dev.quire.core.Core
import dev.quire.core.CoreException
import dev.quire.core.Edit
import dev.quire.core.EditorState
import dev.quire.core.EditorText
import dev.quire.core.Feature
import dev.quire.core.Field
import dev.quire.core.GeometryTool
import dev.quire.core.GraphView
import dev.quire.core.Located
import dev.quire.core.MAX_ROWS
import dev.quire.core.MathRow
import dev.quire.core.Model
import dev.quire.core.Outcome
import dev.quire.core.Statistics
import dev.quire.core.SurfacePoint
import dev.quire.core.Touch
import dev.quire.core.View3
import dev.quire.python.PythonClient
import dev.quire.python.ScriptRunner
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.io.File
import java.io.IOException
import org.json.JSONObject
import java.nio.ByteBuffer

enum class Screen { Calculator, Graphs, Geometry, Data, Python }

enum class FeatureKind(val label: String, val key: String) {
    Zeros("Zeros", "zeros"),
    Extrema("Min/max", "extrema"),
    Intersections("Intersections", "intersections"),
}

data class TracePoint(val plot: Long, val x: Double, val y: Double?, val label: String)

class AppViewModel @JvmOverloads constructor(
    app: Application,
    private val cas: Cas = CasClient(app),
    private val python: ScriptRunner = PythonClient(app),
) : AndroidViewModel(app) {
    private val core = Core()
    private val settings = app.getSharedPreferences("settings", Context.MODE_PRIVATE)
    private val file = AtomicFile(File(app.filesDir, "document.json"))

    var tab by mutableStateOf(Screen.Calculator)
        private set
    var document by mutableStateOf(core.snapshot())
        private set
    var view by mutableStateOf(core.view())
        private set
    var running by mutableStateOf(false)
        private set
    /** Plain text with the system keyboard, instead of formulas. */
    var textMode by mutableStateOf(settings.getBoolean(TEXT_MODE, false))
        private set
    var keypadOpen by mutableStateOf(true)
    private val editors = mutableStateMapOf<Field, EditorState>()
    private val plain = mutableStateMapOf<Field, String>()
    /** What is missing in the calculator's formula. */
    var inputError by mutableStateOf<String?>(null)
        private set
    var graphError by mutableStateOf<String?>(null)
        private set
    var featureKind by mutableStateOf<FeatureKind?>(null)
        private set
    var features by mutableStateOf<List<Feature>>(emptyList())
        private set
    var trace by mutableStateOf<TracePoint?>(null)
        private set

    // 3D graphs
    /** The Graphs screen shows surfaces instead of curves. */
    var solid by mutableStateOf(false)
        private set
    var view3 by mutableStateOf(core.view3())
        private set
    var surfacePoint by mutableStateOf<SurfacePoint?>(null)
        private set

    var geometry by mutableStateOf(core.geometry())
        private set
    var geometryTool by mutableStateOf(GeometryTool.Move)
        private set
    var geometryError by mutableStateOf<String?>(null)
        private set

    // Python
    var scripts by mutableStateOf(emptyList<String>())
        private set
    var scriptName by mutableStateOf("")
        private set
    var code by mutableStateOf(TextFieldValue())
        private set
    private val codeUndo = ArrayDeque<TextFieldValue>()
    var canUndoCode by mutableStateOf(false)
        private set
    var scriptError by mutableStateOf<String?>(null)
        private set
    var scriptRunning by mutableStateOf(false)
        private set

    /** The script waits for an answer to `input()`. */
    var scriptWaits by mutableStateOf(false)
        private set

    /** Where the last run of the open script failed. */
    var failedLine by mutableStateOf<Int?>(null)
        private set
    private var ranScript = ""
    val console = Console()
    var showConsole by mutableStateOf(false)
    var consoleLine by mutableStateOf("")

    // Data
    var table by mutableStateOf(core.table())
        private set
    var selected by mutableStateOf(At(0, 0))
        private set
    /** What is in the entry field, for the selected cell. */
    var cellText by mutableStateOf("")
    var tableError by mutableStateOf<String?>(null)
        private set
    var showStatistics by mutableStateOf(false)
    /** The column whose name and formula are being edited. */
    var editedColumn by mutableStateOf<Int?>(null)
        private set

    private var settling = false
    private val formulas = LruCache<String, MathRow>(500)
    private var saving: Job? = null

    init {
        restore()
        loadScripts(settings.getString(SCRIPT, null))
        settle()
    }

    // Input

    /** The formula for a line of text. */
    fun formula(text: String): MathRow =
        formulas.get(text) ?: core.render(text).also { formulas.put(text, it) }

    fun editor(field: Field): EditorState = editors[field] ?: EditorState.Empty

    fun press(field: Field, action: Edit) {
        editors[field] = core.edit(field, action)
        inputError = null
        graphError = null
    }

    /** The text of the formula, or null after showing what is missing. */
    private fun completeText(field: Field): String? = when (val result = core.editorText(field)) {
        is EditorText.Complete -> result.text
        is EditorText.Missing -> {
            editors[field] = result.editor
            if (field == Field.Calculator) inputError = result.message else graphError = result.message
            null
        }
    }

    fun plainText(field: Field): String = plain[field].orEmpty()

    fun changePlainText(field: Field, text: String) {
        plain[field] = text
        inputError = null
        graphError = null
    }

    fun isEmpty(field: Field) = if (textMode) plainText(field).isBlank() else editor(field).empty

    /** Puts a line back into the calculator to change it. */
    fun reuse(text: String) {
        if (textMode) changePlainText(Field.Calculator, text) else press(Field.Calculator, Edit.set(text))
    }

    /** Adds a result to what is being typed. */
    fun insertResult(text: String) {
        val field = Field.Calculator
        if (textMode) changePlainText(field, plainText(field) + "($text)") else press(field, Edit.paste(text))
    }

    fun enter(field: Field) {
        if (running || isEmpty(field)) return
        val text = (if (textMode) plainText(field) else completeText(field)) ?: return
        when (field) {
            Field.Calculator -> submit(text)
            Field.Graph -> if (!addPlot(text)) return
            Field.Surface -> if (!addPlot(text, surface = true)) return
        }
        if (textMode) changePlainText(field, "") else press(field, Edit.Clear)
    }

    /** Carries over what is being typed, so a formula has to be complete. */
    fun changeTextMode(on: Boolean) {
        for (field in Field.entries) {
            if (on) {
                plain[field] = if (editor(field).empty) "" else completeText(field) ?: return
            } else {
                press(field, Edit.set(plainText(field)))
            }
        }
        textMode = on
        settings.edit().putBoolean(TEXT_MODE, on).apply()
    }

    // Calculator

    fun submit(input: String) {
        if (running || input.isBlank()) return
        running = true
        viewModelScope.launch {
            try {
                calculate(input)
            } finally {
                running = false
            }
        }
    }

    private suspend fun calculate(input: String) {
        try {
            val request = core.prepare(input)
            core.commit(input, cas.evaluate(request.setup, request.input))
        } catch (e: CoreException) {
            core.commitError(input, e.message.orEmpty())
        }
        changed()
    }

    fun stop() = cas.stop()

    fun setLive(id: Long, live: Boolean) = change { core.setLive(id, live) }

    fun clearHistory() = change { core.clearHistory() }

    fun deleteDefinition(name: String) = change { core.deleteDefinition(name) }

    // Graphs

    /** Returns whether the graph was added. A definition is made first. */
    fun addPlot(text: String, surface: Boolean = false): Boolean {
        graphError = null
        if (":=" in text) {
            submitThenPlot(text)
            return true
        }
        return try {
            core.addPlot(text, surface)
            solid = surface
            changed()
            true
        } catch (e: CoreException) {
            graphError = e.message
            false
        }
    }

    private fun submitThenPlot(text: String) {
        if (running) return
        running = true
        viewModelScope.launch {
            try {
                calculate(text)
                when (val outcome = document.history.last().outcome) {
                    is Outcome.Defined -> outcome.call?.let { addPlot(it, surface = isSurface(it)) }
                    is Outcome.Error -> graphError = outcome.message
                    is Outcome.Value -> Unit
                }
            } finally {
                running = false
            }
        }
    }

    fun plotFromCalculator(call: String) {
        if (addPlot(call, isSurface(call))) openScreen(Screen.Graphs)
    }

    /** `f(x,y)` rather than `f(x)`. */
    private fun isSurface(call: String) = "," in call

    fun showSolid(on: Boolean) {
        solid = on
        graphError = null
    }

    fun changeView3(new: View3) {
        view3 = core.setView3(new)
        saveSoon()
    }

    fun drawSurfaces(colors: IntArray, width: Int, height: Int, smooth: Int, density: Float, buffer: ByteBuffer) =
        core.drawSurfaces(colors, width, height, smooth, density, buffer)

    fun pickSurface(width: Int, height: Int, x: Float, y: Float) {
        surfacePoint = core.pick(width, height, x, y)
    }

    fun locate(point: SurfacePoint, width: Int, height: Int): Located? = core.locate(point, width, height)

    fun showPlot(id: Long, visible: Boolean) = change { core.showPlot(id, visible) }

    fun deletePlot(id: Long) = change { core.deletePlot(id) }

    fun setVariable(name: String, value: Double) = change { core.setVariable(name, value) }

    fun changeView(new: GraphView) {
        view = core.setView(new)
        viewChanged()
    }

    fun fitView() {
        view = core.fitView()
        viewChanged()
    }

    fun curve(plot: Long, width: Int, height: Int): FloatArray = core.curve(plot, width, height)

    fun heightAt(plot: Long, x: Double): Double? = core.trace(plot, x)?.y

    fun traceAt(plot: Long, x: Double) {
        trace = core.trace(plot, x)?.let { TracePoint(plot, x, it.y, it.label) }
    }

    fun clearTrace() {
        trace = null
    }

    fun toggleFeatures(kind: FeatureKind) {
        featureKind = if (featureKind == kind) null else kind
        refreshFeatures()
    }

    fun openScreen(target: Screen) {
        if (tab == Screen.Data && target != Screen.Data) storeCell()
        tab = target
        keypadOpen = target == Screen.Calculator
    }

    fun solveExactly(expr: String) {
        openScreen(Screen.Calculator)
        submit("solve($expr=0,x)")
    }

    // Geometry

    private fun geometryChanged() {
        geometry = core.geometry()
        saveSoon()
    }

    fun chooseTool(tool: GeometryTool) {
        geometryTool = tool
        geometryError = null
        core.geometryTool(tool)
        geometry = core.geometry()
    }

    fun tapGeometry(touch: Touch) {
        geometryError = null
        try {
            core.geometryTap(touch)
        } catch (e: CoreException) {
            geometryError = e.message
        }
        geometryChanged()
    }

    fun grabGeometry(touch: Touch): Long? = core.geometryGrab(touch)

    fun dragGeometry(id: Long, touch: Touch, dx: Double, dy: Double) {
        core.geometryDrag(id, touch, dx, dy)
        geometryChanged()
    }

    fun undoGeometry() {
        geometryError = null
        core.geometryUndo()
        geometryChanged()
    }

    fun clearGeometry() {
        geometryError = null
        core.geometryClear()
        geometryChanged()
    }

    fun changeGeometryView(view: GraphView, width: Double? = null) {
        core.geometryView(view, width)
        geometryChanged()
    }

    // Python

    /** Opens [name], or the first script. There is always one. */
    private fun loadScripts(name: String? = null) {
        var all = core.scripts()
        if (all.isEmpty()) {
            core.setScript("main", FIRST_SCRIPT)
            all = core.scripts()
        }
        scripts = all.map { it.first }
        val (open, source) = all.firstOrNull { it.first == name } ?: all.first()
        scriptName = open
        settings.edit().putString(SCRIPT, open).apply()
        code = TextFieldValue(source)
        codeUndo.clear()
        canUndoCode = false
        scriptError = null
        failedLine = null
    }

    fun openScript(name: String) = loadScripts(name)

    fun newScript() {
        val name = generateSequence(1) { it + 1 }.map { "script$it" }.first { it !in scripts }
        try {
            core.setScript(name, "")
            loadScripts(name)
            saveSoon()
        } catch (e: CoreException) {
            scriptError = e.message
        }
    }

    fun renameScript(to: String): Boolean {
        try {
            core.renameScript(scriptName, to.trim())
        } catch (e: CoreException) {
            scriptError = e.message
            return false
        }
        loadScripts(to.trim())
        saveSoon()
        return true
    }

    fun deleteScript() {
        core.deleteScript(scriptName)
        loadScripts()
        saveSoon()
    }

    fun changeCode(typed: TextFieldValue) {
        val old = code
        if (typed.text == old.text) {
            code = typed
            return
        }
        val new = afterTyping(old, typed)
        try {
            core.setScript(scriptName, new.text)
        } catch (e: CoreException) {
            scriptError = e.message
            return
        }
        // One step per word.
        val letter = new.text.length == old.text.length + 1 && new.selection.start > 0 &&
            new.text[new.selection.start - 1].isLetterOrDigit()
        if (!letter || codeUndo.isEmpty()) {
            codeUndo.addLast(old)
            if (codeUndo.size > MAX_CODE_UNDO) codeUndo.removeFirst()
            canUndoCode = true
        }
        code = new
        scriptError = null
        failedLine = null
        saveSoon()
    }

    fun undoCode() {
        val old = codeUndo.removeLastOrNull() ?: return
        canUndoCode = codeUndo.isNotEmpty()
        core.setScript(scriptName, old.text)
        code = old.copy(composition = null)
        failedLine = null
        saveSoon()
    }

    fun runScript() {
        if (scriptRunning) return
        console.clear()
        failedLine = null
        ranScript = scriptName
        started()
        python.run(core.prepareScript(scriptName))
    }

    /** Answers the script, or runs a line after it. */
    fun sendLine() {
        val line = consoleLine
        if (scriptWaits) {
            scriptWaits = false
            console.typed(line)
            python.answer(line)
        } else {
            if (scriptRunning || line.isBlank()) return
            console.write(">>> $line\n", Output.Kind.Typed)
            started()
            python.line(line)
        }
        consoleLine = ""
    }

    private fun started() {
        scriptRunning = true
        scriptWaits = false
        showConsole = true
        python.listener = ::scriptDid
    }

    fun stopScript() = python.stop()

    private fun scriptDid(events: List<JSONObject>) {
        var stored = false
        for (e in events) {
            when (e.getString("type")) {
                "text" -> console.write(e.getString("text"), Output.Kind.Normal)
                "error" -> console.write(e.getString("text"), Output.Kind.Error)
                "plot" -> console.show(e)
                "input" -> scriptWaits = true
                "line" -> if (ranScript == scriptName) failedLine = e.getInt("line")
                "put" -> try {
                    core.put(e.getString("name"), e.getString("value"))
                    stored = true
                } catch (error: CoreException) {
                    console.write("${error.message}\n", Output.Kind.Error)
                }
                "done" -> scriptRunning = false
                "lost" -> {
                    if (scriptRunning) console.write("${e.getString("text")}\n", Output.Kind.Error)
                    scriptRunning = false
                    scriptWaits = false
                }
            }
        }
        if (stored) changed()
    }

    // Data

    fun editColumn(column: Int?) {
        if (column != null) storeCell()
        tableError = null
        editedColumn = column
    }

    fun select(at: At) {
        storeCell()
        editedColumn = null
        selected = at
        cellText = typed(at)
    }

    private fun typed(at: At) = table.getOrNull(at.column)?.cells?.getOrNull(at.row)?.typed.orEmpty()

    /** Keeps what was typed when leaving a cell. Returns whether that worked. */
    fun storeCell(): Boolean {
        if (cellText == typed(selected)) return true
        return changeTable { core.setCell(selected, cellText) }
    }

    /** Stores the cell and goes to the one below. */
    fun nextCell() {
        if (!storeCell()) return
        selected = selected.copy(row = (selected.row + 1).coerceAtMost(MAX_ROWS - 1))
        cellText = typed(selected)
    }

    fun paste(text: String) {
        changeTable { core.paste(selected, text) }
        cellText = typed(selected)
    }

    fun copyTable(): String = core.copyTable()

    fun undoTable() {
        changeTable { core.undoTable() }
        cellText = typed(selected)
    }

    fun clearTable() {
        changeTable { core.clearTable() }
        cellText = ""
    }

    fun clearColumn(column: Int) {
        changeTable { core.clearColumn(column) }
        cellText = typed(selected)
        editedColumn = null
    }

    private fun changeTable(action: () -> Unit): Boolean {
        tableError = null
        return try {
            action()
            changed()
            true
        } catch (e: CoreException) {
            tableError = e.message
            false
        }
    }

    /** Closes the dialog if both are accepted. */
    fun setUpColumn(column: Int, name: String, formula: String) {
        tableError = null
        val old = table.getOrNull(column)
        viewModelScope.launch {
            try {
                if (name.trim() != old?.name.orEmpty()) {
                    val check = if (name.isBlank()) null else {
                        val request = core.prepareName(column, name)
                        cas.evaluate(request.setup, request.input)
                    }
                    core.nameColumn(column, name, check)
                }
                if (formula.trim() != old?.formula.orEmpty()) core.setFormula(column, formula)
                editedColumn = null
            } catch (e: CoreException) {
                tableError = e.message
            }
            changed()
            cellText = typed(selected)
        }
    }

    fun statistics(column: Int): Statistics? = core.statistics(column)

    fun compare(x: Int, y: Int, model: Model): Comparison = core.compare(x, y, model)

    fun showData(x: Int, y: Int, model: Model?) {
        tableError = null
        try {
            view = core.showData(x, y, model)
            changed()
            openScreen(Screen.Graphs)
        } catch (e: CoreException) {
            tableError = e.message
        }
    }

    fun showScatter(id: Long, visible: Boolean) = change { core.showScatter(id, visible) }

    fun deleteScatter(id: Long) = change { core.deleteScatter(id) }

    // Keeping everything consistent

    private inline fun change(action: () -> Unit) {
        action()
        changed()
    }

    private fun changed() {
        document = core.snapshot()
        table = core.table()
        refreshFeatures()
        trace?.let { old ->
            val shown = document.plots.any { it.id == old.plot && it.visible }
            if (shown) traceAt(old.plot, old.x) else clearTrace()
        }
        surfacePoint?.let { p ->
            if (document.plots.none { it.id == p.plot && it.visible }) surfacePoint = null
        }
        settle()
        saveSoon()
    }

    private fun viewChanged() {
        refreshFeatures()
        saveSoon()
    }

    private fun refreshFeatures() {
        features = featureKind?.let { core.features(it.key) }.orEmpty()
    }

    /**
     * Brings live calculations and graphs that need the CAS up to date, one
     * at a time, until nothing is left. Each result records the definitions
     * it was made with, so a change in the meantime is noticed.
     */
    private fun settle() {
        if (settling) return
        settling = true
        viewModelScope.launch {
            try {
                while (true) {
                    val entry = document.history.firstOrNull { it.stale }
                    val plot = document.plots.firstOrNull { it.needsCas && it.visible }
                    when {
                        entry != null -> {
                            val request = core.prepareEntry(entry.id)
                            val result = cas.evaluate(request.setup, request.input)
                            core.updateEntry(entry.id, request.setup, result)
                        }
                        plot != null -> {
                            val request = core.preparePlot(plot.id)
                            val result = cas.evaluate(request.setup, request.input)
                            core.reducePlot(plot.id, request.setup, result)
                        }
                        else -> break
                    }
                    document = core.snapshot()
                    refreshFeatures()
                    saveSoon()
                }
            } catch (_: CoreException) {
                // The entry or graph was deleted while it was being calculated.
                document = core.snapshot()
            } finally {
                settling = false
            }
            if (document.history.any { it.stale }) settle()
        }
    }

    // Saving

    private fun saveSoon() {
        saving?.cancel()
        saving = viewModelScope.launch {
            delay(500)
            save()
        }
    }

    fun save() {
        if (tab == Screen.Data) storeCell()
        val out = try {
            file.startWrite()
        } catch (_: IOException) {
            return // Storage full: the previous version stays in place.
        }
        try {
            out.write(core.save().toByteArray())
            file.finishWrite(out)
        } catch (_: IOException) {
            file.failWrite(out)
        }
    }

    private fun restore() {
        val text = try {
            file.readFully().decodeToString()
        } catch (_: IOException) {
            return // First start.
        }
        try {
            core.load(text)
        } catch (_: CoreException) {
            // Keep the unreadable file for inspection and start afresh.
            file.baseFile.renameTo(File(file.baseFile.path + ".unreadable"))
        }
        document = core.snapshot()
        table = core.table()
        cellText = typed(selected)
        view = core.view()
        view3 = core.view3()
        geometry = core.geometry()
    }

    private companion object {
        const val TEXT_MODE = "text_mode"
        const val SCRIPT = "script"
        const val MAX_CODE_UNDO = 200

        val FIRST_SCRIPT = """
            # Tap the triangle to run this script.
            from math import sin
            from quire import *

            for n in range(1, 4):
                print(n, "squared is", n ** 2)

            graph(sin, -6, 6)

        """.trimIndent()
    }

    override fun onCleared() {
        save()
        cas.close()
        python.close()
        core.close()
    }
}
