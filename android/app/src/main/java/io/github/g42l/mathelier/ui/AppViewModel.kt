package io.github.g42l.mathelier.ui

import android.app.Application
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.net.Uri
import android.os.Build
import android.provider.OpenableColumns
import android.util.Log
import android.util.LruCache
import android.view.KeyEvent
import android.widget.Toast
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.IntSize
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import io.github.g42l.mathelier.cas.Cas
import io.github.g42l.mathelier.cas.CasClient
import io.github.g42l.mathelier.core.Amount
import io.github.g42l.mathelier.core.At
import io.github.g42l.mathelier.core.Chance
import io.github.g42l.mathelier.core.ColumnBox
import io.github.g42l.mathelier.core.Comparison
import io.github.g42l.mathelier.core.Core
import io.github.g42l.mathelier.core.CoreException
import io.github.g42l.mathelier.core.CurveKind
import io.github.g42l.mathelier.core.Documents
import io.github.g42l.mathelier.core.Edit
import io.github.g42l.mathelier.core.EditorState
import io.github.g42l.mathelier.core.EditorText
import io.github.g42l.mathelier.core.Enclosed
import io.github.g42l.mathelier.core.Entry
import io.github.g42l.mathelier.core.Extra
import io.github.g42l.mathelier.core.Family
import io.github.g42l.mathelier.core.Feature
import io.github.g42l.mathelier.core.Field
import io.github.g42l.mathelier.core.Findings
import io.github.g42l.mathelier.core.GeometryTool
import io.github.g42l.mathelier.core.GraphView
import io.github.g42l.mathelier.core.Inference
import io.github.g42l.mathelier.core.Language
import io.github.g42l.mathelier.core.Located
import io.github.g42l.mathelier.core.MAX_COLUMNS
import io.github.g42l.mathelier.core.MAX_ROWS
import io.github.g42l.mathelier.core.MarkedArea
import io.github.g42l.mathelier.core.MarkedTangent
import io.github.g42l.mathelier.core.Marks
import io.github.g42l.mathelier.core.MathRow
import io.github.g42l.mathelier.core.Measured
import io.github.g42l.mathelier.core.Model
import io.github.g42l.mathelier.core.Money
import io.github.g42l.mathelier.core.Near
import io.github.g42l.mathelier.core.Notation
import io.github.g42l.mathelier.core.Note
import io.github.g42l.mathelier.core.NoteFormula
import io.github.g42l.mathelier.core.Numbers
import io.github.g42l.mathelier.core.Outcome
import io.github.g42l.mathelier.core.PaymentLine
import io.github.g42l.mathelier.core.Plan
import io.github.g42l.mathelier.core.Plot
import io.github.g42l.mathelier.core.Side
import io.github.g42l.mathelier.core.Statistics
import io.github.g42l.mathelier.core.SurfacePoint
import io.github.g42l.mathelier.core.Tangent
import io.github.g42l.mathelier.core.Touch
import io.github.g42l.mathelier.core.Prediction
import io.github.g42l.mathelier.core.TwoLoans
import io.github.g42l.mathelier.core.View3
import io.github.g42l.mathelier.core.Words
import io.github.g42l.mathelier.core.Worked
import io.github.g42l.mathelier.core.tr
import io.github.g42l.mathelier.core.word
import io.github.g42l.mathelier.python.PythonClient
import io.github.g42l.mathelier.python.ScriptRunner
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream
import java.nio.ByteBuffer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

enum class Screen(private val english: String) {
    Calculator(word("Calculator")),
    Graphs(word("Graphs")),
    Geometry(word("Geometry")),
    Data(word("Data")),
    Python(word("Python")),
    Notes(word("Notes"));

    val label get() = tr(english)
}

/** Tools for graphs. Those with a [key] find points. */
enum class FeatureKind(private val english: String, val key: String?) {
    Zeros(word("Zeros"), "zeros"),
    Extrema(word("Min/max"), "extrema"),
    Intersections(word("Intersections"), "intersections"),
    Area(word("Area"), null),
    Tangent(word("Tangent"), null);

    val label get() = tr(english)
}

/** A result, or what is missing for one. */
data class Answer<T>(val value: T?, val problem: String?)

/** A graph and another one, or the x-axis, between two values of x. */
data class AreaChoice(val plot: Long, val other: Long?, val from: String, val to: String)

data class TracePoint(val plot: Long, val x: Double, val y: Double?, val label: String)

/** Results have 12 digits. */
const val MAX_DECIMALS = 10

/** Rows in the table of a sequence. */
private const val TERMS = 200

class AppViewModel @JvmOverloads constructor(
    app: Application,
    private val cas: Cas = CasClient(app),
    private val python: ScriptRunner = PythonClient(app),
) : AndroidViewModel(app) {
    private val core = Core()
    private val settings = app.getSharedPreferences("settings", Context.MODE_PRIVATE)
    private lateinit var files: Documents

    /** All documents, and the one that is open. */
    var documents by mutableStateOf<List<Documents.Item>>(emptyList())
        private set
    var openDocument by mutableStateOf(Documents.Item(Documents.FIRST, ""))
        private set
    /** Can be brought back until another one is deleted. */
    var deletedDocument by mutableStateOf<Documents.Item?>(null)
        private set

    /** Nothing has ever been saved on this device. */
    private var firstStart = false
    /** The page for people who are new here. */
    var showIntro by mutableStateOf(false)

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
    var keypadPage by mutableStateOf(KeypadPage.Numbers)

    // Settings
    /** The language that somebody chose here, or null for the phone's. */
    var chosenLanguage by mutableStateOf(Language.entries.find { it.code == settings.getString(LANGUAGE, null) })
        private set
    /** The one in use. */
    var language by mutableStateOf(Language.English)
        private set
    var showSettings by mutableStateOf(false)
    var showDocuments by mutableStateOf(false)
    /** Marks what is chosen or active. */
    var accent by mutableStateOf(Color(settings.getInt(ACCENT, Gold.toArgb())))
        private set
    var look by mutableStateOf(Look.entries.find { it.name == settings.getString(LOOK, null) } ?: Look.System)
        private set

    /** How many decimals results have, or null for as many as there are. */
    var decimals by mutableStateOf(settings.getInt(DECIMALS, -1).takeIf { it in 0..MAX_DECIMALS })
        private set
    var notation by mutableStateOf(Notation.entries.find { it.name == settings.getString(NOTATION, null) } ?: Notation.Normal)
        private set
    /** Whether the decimal form of a result is the large one. */
    var decimalFirst by mutableStateOf(settings.getBoolean(DECIMAL_FIRST, false))
        private set

    data class FileMessage(val text: String, val failed: Boolean = false)
    var fileMessage by mutableStateOf<FileMessage?>(null)
        private set

    /** Counts opened documents, so no result ends up in the wrong one. */
    private var generation = 0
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
    /** What is being typed below the graph. */
    var curveKind by mutableStateOf(CurveKind.Function)
    /** The graph on the screen, in pixels. */
    // Also after a restart, in case the phone was turned in the meantime.
    var graphSize = savedSize(GRAPH_SIZE)
    var geometrySize = savedSize(GEOMETRY_SIZE)

    // 3D graphs
    /** The Graphs screen shows surfaces instead of curves. */
    var solid by mutableStateOf(false)
        private set
    var view3 by mutableStateOf(core.view3())
        private set
    var surfacePoint by mutableStateOf<SurfacePoint?>(null)
        private set

    // Notes
    var notes by mutableStateOf(core.notes())
        private set
    /** The note that is being changed. */
    var selectedNote by mutableStateOf<Long?>(null)
        private set
    /** Where the next formula goes, if not to the end. */
    var insertBelow by mutableStateOf<Long?>(null)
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
    /** Whether the keypad asks for the size of a matrix. */
    var pickingSize by mutableStateOf(false)
    var showStatistics by mutableStateOf(false)
    var showFinance by mutableStateOf(false)
    /** The solved equation on the screen, if any. */
    var steps by mutableStateOf<Worked?>(null)
    var loan by mutableStateOf(Plan.Loan)
    /** To compare with [loan]. */
    var otherLoan by mutableStateOf(Plan.Shorter)
    /** What is paid of [loan] on top of the plan. */
    var extra by mutableStateOf(Extra())
    var savings by mutableStateOf(Plan.Savings)
    /** The column whose name and formula are being edited. */
    var editedColumn by mutableStateOf<Int?>(null)
        private set

    private var settling = false
    private val formulas = LruCache<String, MathRow>(500)
    private var saving: Job? = null

    init {
        loadWords()
        core.setFormat(decimals, notation)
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

    private val keys = mutableMapOf<Field, FormulaKeys>()

    /** A key of a real keyboard. Returns whether it was for the formula. */
    fun key(field: Field, event: KeyEvent): Boolean =
        keys.getOrPut(field) { FormulaKeys({ editor(field) }, { press(field, it) }, clipboard) }
            .press(event, onEnter = { enter(field) }, onHide = { keypadOpen = false })

    /** The same when nothing on the screen wanted the key. */
    fun strayKey(event: KeyEvent): Boolean {
        val typing = !textMode && !showSettings && !showIntro && steps == null && event.keyCode != KeyEvent.KEYCODE_ESCAPE
        return when (tab) {
            Screen.Calculator -> typing && key(Field.Calculator, event)
            Screen.Graphs -> typing && key(if (solid) Field.Surface else Field.Graph, event)
            Screen.Notes -> typing && !isWriting && key(Field.Notes, event)
            else -> false
        }
    }

    private val clipboard = object : FormulaKeys.Clipboard {
        private val system get() = getApplication<Application>().getSystemService(ClipboardManager::class.java)
        override fun copy(text: String) = system.setPrimaryClip(ClipData.newPlainText(null, text))
        override fun paste() = system.primaryClip?.getItemAt(0)?.coerceToText(getApplication())?.toString()?.let(::asFormula)
    }

    fun copy(text: String) {
        clipboard.copy(text)
        // Newer versions of Android show what was copied.
        if (Build.VERSION.SDK_INT < 33) Toast.makeText(getApplication(), tr("Copied"), Toast.LENGTH_SHORT).show()
    }

    /** Hands a sheet to another app, as a picture or a PDF. */
    internal fun share(asPdf: Boolean, paper: Color, sheet: Sheet.() -> Unit) {
        val app = getApplication<Application>()
        viewModelScope.launch {
            try {
                val pieces = Sheet(app).apply(sheet)
                val file = withContext(Dispatchers.IO) { pieces.write(sharedFile(app, asPdf), asPdf, paper) }
                app.startActivity(sending(app, file, asPdf))
            } catch (e: Exception) {
                Log.w("Mathelier", "sharing", e)
                Toast.makeText(app, tr("This couldn't be shared"), Toast.LENGTH_LONG).show()
            }
        }
    }

    fun pasteInto(field: Field) {
        clipboard.paste()?.let { press(field, Edit.put(it)) }
    }

    /** The text of the formula, or null after showing what is missing. */
    private fun completeText(field: Field): String? = when (val result = core.editorText(field)) {
        is EditorText.Complete -> result.text
        is EditorText.Missing -> {
            editors[field] = result.editor
            if (field == Field.Calculator || field == Field.Notes) inputError = result.message else graphError = result.message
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
        keypadOpen = true
        if (textMode) changePlainText(Field.Calculator, text) else press(Field.Calculator, Edit.set(text))
    }

    /** Adds a result to what is being typed. */
    fun insertResult(text: String) {
        val field = Field.Calculator
        keypadOpen = true
        if (textMode) changePlainText(field, plainText(field) + "($text)") else press(field, Edit.paste(text))
    }

    fun enter(field: Field) {
        if (running || isEmpty(field)) return
        val text = (if (textMode) plainText(field) else completeText(field)) ?: return
        when (field) {
            Field.Calculator -> submit(text)
            Field.Graph -> if (!addPlot(curveText(text) ?: return, replaced = edited?.id)) return
            Field.Surface -> if (!addPlot(text, surface = true, replaced = edited?.id)) return
            Field.Notes -> if (!enterNote(text)) return
        }
        if (field == Field.Graph || field == Field.Surface) editedPlot = null
        fill(field, "")
    }

    private fun fill(field: Field, text: String) = when {
        textMode -> changePlainText(field, text)
        text.isEmpty() -> press(field, Edit.Clear)
        else -> press(field, Edit.set(text))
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

    /** Greets people, but only once and not those who know the app already. */
    fun welcome() {
        if (firstStart && !settings.getBoolean(WELCOMED, false)) showIntro = true
    }

    fun closeIntro() {
        showIntro = false
        showSettings = false
        settings.edit().putBoolean(WELCOMED, true).apply()
    }

    /** An example from the introduction. */
    fun tryOut(example: String) {
        closeIntro()
        openScreen(Screen.Calculator)
        submit(example)
    }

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
        val opened = generation
        try {
            val request = core.prepare(input)
            val result = cas.evaluate(request.setup, request.input)
            if (opened != generation) return
            core.commit(input, result)
        } catch (e: CoreException) {
            core.commitError(input, e.message.orEmpty())
        }
        changed()
    }

    fun stop() = cas.stop()

    /** Opens the steps of a calculation once the CAS has checked them. */
    /** The line of the calculator whose [steps] are shown. */
    var stepsOf = 0L
        private set

    fun showSteps(id: Long) {
        if (running) return
        running = true
        inputError = null
        viewModelScope.launch {
            val opened = generation
            try {
                val request = core.prepareSteps(id)
                val result = cas.evaluate(request.setup, request.input)
                if (opened == generation) {
                    steps = core.steps(id, result)
                    stepsOf = id
                }
            } catch (e: CoreException) {
                inputError = e.message
            } finally {
                running = false
            }
        }
    }

    fun setLive(id: Long, live: Boolean) = change { core.setLive(id, live) }

    fun clearHistory() = change { core.clearHistory() }

    fun deleteDefinition(name: String) = change { core.deleteDefinition(name) }

    // Graphs

    private var editedPlot by mutableStateOf<Long?>(null)

    /** The graph whose formula is in the entry field, to be corrected. */
    val edited: Plot? get() = document.plots.find { it.id == editedPlot && it.surface == solid }

    fun editPlot(plot: Plot) {
        graphError = null
        // The curve of a regression belongs to its table: this makes another one.
        editedPlot = plot.id.takeIf { !plot.fit }
        if (!plot.surface) curveKind = plot.kind
        // For `f(x)`, what counts is its definition.
        val definition = document.definitions.find { it.text.substringBefore(":=") == plot.expr }
        val text = definition?.text ?: when (plot.kind) {
            CurveKind.Polar -> plot.expr.removePrefix("r=")
            CurveKind.Slope -> plot.expr.removePrefix("y'=")
            CurveKind.Parametric -> plot.expr.removeSurrounding("(", ")")
            else -> plot.expr
        }
        fill(if (plot.surface) Field.Surface else Field.Graph, text)
        keypadOpen = true
    }

    fun stopEditing() {
        graphError = null
        editedPlot = null
        fill(if (solid) Field.Surface else Field.Graph, "")
    }

    /** The core knows most kinds of curves by their form. */
    private fun curveText(typed: String): String? = when {
        ":=" in typed -> typed
        curveKind == CurveKind.Polar && '=' !in typed -> "r=$typed"
        curveKind == CurveKind.Slope && '=' !in typed -> "y'=$typed"
        // The left side follows from the terms on the right.
        curveKind == CurveKind.Sequence && '=' !in typed -> when {
            "u(n+1)" in typed -> "u(n+2)=$typed"
            "u(n)" in typed -> "u(n+1)=$typed"
            else -> "u(n)=$typed"
        }
        curveKind == CurveKind.Equation && typed.none { it in "=<>" } -> {
            graphError = tr("An equation needs =, < or >")
            null
        }
        curveKind == CurveKind.Parametric && ',' !in typed -> {
            graphError = tr("Write two formulas with a comma in between: x(t), y(t)")
            null
        }
        else -> typed
    }

    /** Returns what is wrong, if anything. */
    fun setRange(id: Long, from: String, to: String): String? = try {
        change { core.setRange(id, from, to) }
        null
    } catch (e: CoreException) {
        e.message
    }

    /**
     * Returns whether the graph was added, or took the place of another one. A
     * definition is made first.
     */
    fun addPlot(text: String, surface: Boolean = false, replaced: Long? = null): Boolean {
        graphError = null
        if (":=" in text) {
            submitThenPlot(text, replaced)
            return true
        }
        return try {
            if (replaced != null) core.editPlot(replaced, text, surface) else core.addPlot(text, surface)
            solid = surface
            changed()
            true
        } catch (e: CoreException) {
            graphError = e.message
            false
        }
    }

    private fun submitThenPlot(text: String, replaced: Long?) {
        if (running) return
        running = true
        viewModelScope.launch {
            try {
                calculate(text)
                when (val outcome = document.history.last().outcome) {
                    is Outcome.Defined -> outcome.call?.let { addPlot(it, isSurface(it), replaced) }
                    is Outcome.Error -> graphError = outcome.message
                    is Outcome.Value, Outcome.Pending -> Unit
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

    fun resetView() {
        if (document.wide) {
            view = core.setView(view.copy(xmin = -360.0, xmax = 360.0))
            fitView()
        } else {
            val half = 10 * view.height / view.width
            changeView(GraphView(-10.0, 10.0, -half, half))
        }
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

    fun nearest(plot: Long, x: Double, y: Double): Near? = core.nearest(plot, x, y, graphSize.width, graphSize.height)

    /** The point of any curve that is closest to a place. */
    fun traceNear(plot: Long, x: Double, y: Double) {
        if (document.plots.any { it.id == plot && it.kind == CurveKind.Function }) return traceAt(plot, x)
        nearest(plot, x, y)?.let { trace = TracePoint(plot, it.x, it.y, it.label) }
    }

    fun clearTrace() {
        trace = null
    }

    fun toggleFeatures(kind: FeatureKind) {
        featureKind = if (featureKind == kind) null else kind
        when (featureKind) {
            FeatureKind.Area -> if (areaChoice == null) curves.firstOrNull()?.let { chooseArea(it.id, null) }
            FeatureKind.Tangent -> if (curves.none { it.id == trace?.plot }) {
                curves.firstOrNull()?.let { traceAt(it.id, (view.xmin + 3 * view.xmax) / 4) }
            }
            else -> Unit
        }
        refreshFeatures()
    }

    /** The graphs `y = f(x)` on the screen. */
    val curves: List<Plot>
        get() = document.plots.filter {
            it.visible && !it.surface && it.kind == CurveKind.Function && it.error == null && !it.needsCas && it.undefined.isEmpty()
        }

    val tangent: Tangent? by derivedStateOf {
        val at = trace.takeIf { featureKind == FeatureKind.Tangent && document.plots.isNotEmpty() }
        at?.let { core.tangent(it.plot, it.x) }
    }

    var areaChoice by mutableStateOf<AreaChoice?>(null)
        private set

    val area: Enclosed? by derivedStateOf {
        val choice = areaChoice?.takeIf { featureKind == FeatureKind.Area }
        val there = curves.map { it.id }
        choice?.takeIf { it.plot in there && (it.other == null || it.other in there) }?.let {
            try {
                core.area(it.plot, it.other, it.from, it.to)
            } catch (_: CoreException) {
                null
            }
        }
    }

    /** Between these graphs, with ends that suit them. */
    fun chooseArea(plot: Long, other: Long?) {
        val (from, to) = core.areaEnds(plot, other)
        areaChoice = AreaChoice(plot, other, from, to)
    }

    /** Returns what is wrong, if anything. */
    fun setAreaEnds(from: String, to: String): String? {
        val new = areaChoice?.copy(from = from, to = to) ?: return null
        return try {
            core.area(new.plot, new.other, from, to)
            areaChoice = new
            null
        } catch (e: CoreException) {
            e.message
        }
    }

    /** One of both ends, by a finger. */
    fun moveAreaEnd(isTo: Boolean, x: Double) {
        val text = java.math.BigDecimal.valueOf(x).stripTrailingZeros().toPlainString()
        areaChoice = areaChoice?.run { if (isTo) copy(to = text) else copy(from = text) }
    }

    fun calculateArea(exact: String) {
        openScreen(Screen.Calculator)
        submit(exact)
    }

    /** Throws a [CoreException] about what was typed. */
    fun functionTable(from: String, step: String): List<List<String>> = core.values(curves.map { it.id }, from, step)

    fun openScreen(target: Screen) {
        if (tab == Screen.Data && target != Screen.Data) storeCell()
        if (tab == Screen.Geometry && target != Screen.Geometry) followGeometry()
        if (tab == Screen.Notes && target != Screen.Notes) leaveNote()
        tab = target
        // Results that nobody saw may have waited.
        if (tab == Screen.Notes) settle()
        keypadOpen = target == Screen.Calculator
        keypadPage = KeypadPage.Numbers
    }

    /** Returns the new solution's number, or null if there are too many. */
    fun setStart(plot: Long, index: Int?, x: Double, y: Double): Int? = try {
        graphError = null
        core.setStart(plot, index, x, y).also { changed() }
    } catch (e: CoreException) {
        graphError = e.message
        null
    }

    /** Returns what is wrong, if anything. */
    fun typeStart(plot: Long, index: Int, x: String, y: String): String? = try {
        change { core.typeStart(plot, index, x, y) }
        null
    } catch (e: CoreException) {
        e.message
    }

    fun removeStart(plot: Long, index: Int) = change { core.removeStart(plot, index) }

    /** Returns what is wrong, if anything. */
    fun setFirst(plot: Long, begin: String, first: List<String>): String? = try {
        change { core.setFirst(plot, begin, first) }
        null
    } catch (e: CoreException) {
        e.message
    }

    fun setWeb(plot: Long, web: Boolean) {
        clearTrace()
        view = core.setWeb(plot, web, graphSize.width.coerceAtLeast(1), graphSize.height.coerceAtLeast(1))
        changed()
        viewChanged()
    }

    fun terms(plot: Long): List<Pair<Long, String>> = try {
        core.terms(plot, TERMS)
    } catch (_: CoreException) {
        emptyList()
    }

    fun findFormula(request: String) {
        openScreen(Screen.Calculator)
        submit(request)
    }

    fun solveSlope(plot: Plot) {
        val start = plot.starts.firstOrNull()?.texts
        openScreen(Screen.Calculator)
        submit(if (start == null) "desolve(${plot.expr},y)" else "desolve([${plot.expr},y(${start.first})=${start.second}],y)")
    }

    fun solveExactly(expr: String) {
        openScreen(Screen.Calculator)
        submit("solve($expr=0,x)")
    }

    // Notes

    private fun note(id: Long?) = notes.items.find { it.id == id }

    /** Changing something that isn't a formula, so the keypad is of no use. */
    val isWriting: Boolean get() = note(selectedNote)?.let { it.formula == null } == true

    private fun notesChanged() {
        notes = core.notes()
        settle()
        saveSoon()
    }

    fun selectNote(id: Long) {
        if (id == selectedNote) return
        leaveNote()
        selectedNote = id
        val formula = note(id)?.formula
        keypadOpen = formula != null
        if (formula != null) fill(Field.Notes, formula.entry.input)
    }

    /** Nothing is being changed any more. */
    fun leaveNote() {
        inputError = null
        if (note(selectedNote)?.formula != null) fill(Field.Notes, "")
        selectedNote = null
        insertBelow = null
        core.noteTyped()
        notesChanged()
    }

    fun addText(below: Long? = null) {
        leaveNote()
        try {
            selectedNote = core.addNote(formula = false, "", below?.takeIf { note(it) != null })
            keypadOpen = false
        } catch (e: CoreException) {
            inputError = e.message
        }
        notesChanged()
    }

    /** What Graphs marks, for a picture of it. */
    private fun marked(): Marks {
        val kind = featureKind
        if (solid) return Marks()
        val at = trace.takeIf { kind == FeatureKind.Tangent && tangent != null }
        val between = areaChoice.takeIf { kind == FeatureKind.Area && area != null }
        return Marks(
            kind?.key,
            between?.let { MarkedArea(it.plot, it.other, it.from, it.to) },
            at?.let { MarkedTangent(it.plot, it.x) },
        )
    }

    private fun shape(size: IntSize) = if (size.width > 0) size.height.toDouble() / size.width else 0.0

    /** A copy of what Graphs or Geometry shows now, below the note in question or at the end. */
    fun addPicture(drawing: Boolean) {
        val below = selectedNote ?: insertBelow
        leaveNote()
        try {
            selectedNote = core.addPicture(drawing, below?.takeIf { note(it) != null }, shape(graphSize), marked())
            keypadOpen = false
        } catch (e: CoreException) {
            inputError = e.message
        }
        notesChanged()
    }

    fun takePicture(note: Note) {
        inputError = null
        try {
            core.takePicture(note.id, shape(graphSize), marked())
        } catch (e: CoreException) {
            inputError = e.message
        }
        notesChanged()
    }

    fun reshapePicture(id: Long, higher: Boolean) {
        core.reshapePicture(id, higher)
        notesChanged()
    }

    /** Shows it where it can be changed. */
    fun openPicture(note: Note) {
        val drawing = note.drawing != null
        val marks = try {
            core.openPicture(note.id, shape(if (drawing) geometrySize else graphSize))
        } catch (e: CoreException) {
            inputError = e.message
            return
        }
        openScreen(if (drawing) Screen.Geometry else Screen.Graphs)
        if (drawing) {
            geometryError = null
            geometryChanged()
        } else {
            solid = false
            clearTrace()
            view = core.view()
            document = core.snapshot()
            featureKind = when {
                marks.area != null -> FeatureKind.Area
                marks.tangent != null -> FeatureKind.Tangent
                else -> FeatureKind.entries.find { it.key != null && it.key == marks.features }
            }
            marks.area?.let { areaChoice = AreaChoice(it.plot, it.other, it.from, it.to) }
            marks.tangent?.let { traceAt(it.plot, it.x) }
            changed()
        }
    }

    /** Lines of the calculator that were added to the notes, without and with their steps. */
    private var inNotes by mutableStateOf<Map<Pair<Long, Boolean>, Long>>(emptyMap())

    /** What to scroll to when the page opens. */
    var noteToShow: Long? = null

    fun isInNotes(entry: Long, withSteps: Boolean): Boolean = note(inNotes[entry to withSteps]) != null

    /** Adds a line of the calculator to the notes, or shows it there if that was done already. */
    fun addToNotes(entry: Long, withSteps: Boolean) {
        val there = note(inNotes[entry to withSteps])
        if (there != null) {
            noteToShow = there.id
            return openScreen(Screen.Notes)
        }
        inputError = null
        try {
            inNotes = inNotes + ((entry to withSteps) to core.addResult(entry, withSteps))
        } catch (e: CoreException) {
            inputError = e.message
        }
        notesChanged()
    }

    /** Steps on the page, or why there are none, by [NoteFormula.worked]. */
    var workedNotes by mutableStateOf<Map<String, Result<Worked>>>(emptyMap())
        private set

    fun unfoldNote(id: Long, unfolded: Boolean) {
        core.unfoldNote(id, unfolded)
        notesChanged()
    }

    private fun unworkedNote(): NoteFormula? =
        if (tab != Screen.Notes) null
        else notes.items.firstNotNullOfOrNull { n ->
            n.formula?.takeIf { it.unfolded && it.entry.steps && !it.entry.stale && it.worked !in workedNotes }
        }

    /** The next formula that is entered goes below this note. */
    fun addFormula(below: Long) {
        leaveNote()
        insertBelow = below.takeIf { note(it) != null }
        keypadOpen = true
    }

    private fun enterNote(formula: String): Boolean {
        val changed = selectedNote
        try {
            if (changed != null) core.setNote(changed, formula)
            else {
                val new = core.addNote(formula = true, formula, insertBelow)
                if (insertBelow != null) insertBelow = new
            }
        } catch (e: CoreException) {
            inputError = e.message
            return false
        }
        selectedNote = null
        notesChanged()
        return true
    }

    fun writeNote(id: Long, text: String) {
        core.setNote(id, text)
        notesChanged()
    }

    fun makeTitle(id: Long, title: Boolean) {
        core.setNoteTitle(id, title)
        notesChanged()
    }

    fun moveNote(id: Long, up: Boolean) {
        core.moveNote(id, up)
        notesChanged()
    }

    fun deleteNote(id: Long) {
        leaveNote()
        // An empty text is gone by now.
        if (note(id) != null) core.deleteNote(id)
        notesChanged()
    }

    fun undoNotes() {
        leaveNote()
        core.undoNotes()
        notesChanged()
    }

    fun redoNotes() {
        leaveNote()
        core.redoNotes()
        notesChanged()
    }

    // Geometry

    // Measurements in the calculator

    /** A measurement whose numbers are being given names. */
    var measured by mutableStateOf<Measured?>(null)
        private set
    var linkError by mutableStateOf<String?>(null)

    /** The rotation or scaling whose number is asked for. */
    var amount by mutableStateOf<Amount?>(null)
        private set
    var amountError by mutableStateOf<String?>(null)

    /** Lets variables follow the numbers, or not where the name is empty. */
    fun linkMeasured(names: List<String>) {
        val m = measured ?: return
        try {
            core.geometryLink(m.id, names.map(String::trim))
        } catch (e: CoreException) {
            linkError = e.message
            return
        }
        closeMeasured()
        geometryChanged()
        changed()
        settle()
    }

    fun closeMeasured() {
        measured = null
        linkError = null
    }

    /** Passes on what changed in the drawing. Dragging alone doesn't, to stay fast. */
    private fun followGeometry() {
        if (!core.geometryFollow()) return
        changed()
        settle()
    }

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
        if (geometryTool == GeometryTool.Move) {
            measured = core.geometryMeasured(touch)
            if (measured == null) amount = core.geometryAmount(touch)
            return
        }
        try {
            amount = core.geometryTap(touch)
        } catch (e: CoreException) {
            geometryError = e.message
        }
        geometryChanged()
    }

    /** Closes the dialog if [text] was a good answer. */
    fun setAmount(text: String) {
        val a = amount ?: return
        try {
            core.geometrySetAmount(a.id, text)
        } catch (e: CoreException) {
            amountError = e.message
            return
        }
        closeAmount()
        geometryChanged()
    }

    fun closeAmount() {
        amount = null
        amountError = null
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

    fun redoGeometry() {
        geometryError = null
        core.geometryRedo()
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
            core.setScript("main", firstScript)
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

    /** Keys that go to another cell. */
    fun cellKey(event: KeyEvent): Boolean {
        val (column, row) = when (event.keyCode) {
            KeyEvent.KEYCODE_DPAD_UP -> 0 to -1
            KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER -> 0 to 1
            KeyEvent.KEYCODE_TAB -> (if (event.isShiftPressed) -1 else 1) to 0
            else -> return false
        }
        // The release of the key belongs to it.
        if (event.action != KeyEvent.ACTION_DOWN) return true
        if (!storeCell()) return true
        selected = At((selected.column + column).coerceIn(0, MAX_COLUMNS - 1), (selected.row + row).coerceIn(0, MAX_ROWS - 1))
        cellText = typed(selected)
        return true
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
        val opened = generation
        viewModelScope.launch {
            try {
                if (name.trim() != old?.name.orEmpty()) {
                    val check = if (name.isBlank()) null else {
                        val request = core.prepareName(column, name)
                        cas.evaluate(request.setup, request.input)
                    }
                    if (opened != generation) return@launch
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

    fun statistics(column: Int, counts: Int? = null, width: String = ""): Answer<Statistics> =
        answer { core.statistics(column, counts, width) }

    fun boxes(columns: List<Int>): List<ColumnBox> = core.boxes(columns)

    fun chance(family: Family, params: List<String>, from: String, to: String): Answer<Chance> =
        answer { core.chance(family, params, from, to) }

    fun quantile(family: Family, params: List<String>, area: String, side: Side): Answer<Chance> =
        answer { core.quantile(family, params, area, side) }

    fun infer(wanted: Inference): Answer<Findings> = answer { core.infer(wanted) }

    fun finance(plan: Plan): Answer<Money> = answer { core.finance(plan) }

    fun payMore(plan: Plan, extra: Extra): Answer<Money> = answer { core.payMore(plan, extra) }

    fun compareLoans(): Answer<TwoLoans> = answer { core.compareLoans(loan, otherLoan) }

    fun payments(plan: Plan, yearly: Boolean, extra: Extra?): List<PaymentLine> =
        answer { core.payments(plan, yearly, extra) }.value.orEmpty()

    fun convertRate(rate: String, times: String, fromEffective: Boolean): Answer<Money> =
        answer { core.convertRate(rate, times, fromEffective) }

    fun cashFlows(column: Int, rate: String): Answer<Money> = answer { core.cashFlows(column, rate) }

    private inline fun <T> answer(ask: () -> T): Answer<T> = try {
        Answer(ask(), null)
    } catch (e: CoreException) {
        Answer(null, e.message)
    }

    fun compare(x: Int, y: Int, model: Model): Comparison = core.compare(x, y, model)

    fun predict(x: Int, y: Int, model: Model, at: String, back: Boolean): Answer<Prediction> =
        answer { core.predict(x, y, model, at, back) }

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
        refresh()
        settle()
        saveSoon()
    }

    private fun refresh() {
        val wasWide = document.wide
        document = core.snapshot()
        // Without this, a sine in degrees looks like a flat line. Leaves a view
        // alone that the user has chosen.
        val usual = view.xmin == -10.0 && view.xmax == 10.0
        if (document.wide && !wasWide && usual || !document.wide && wasWide && view.xmax == 360.0) resetView()
        table = core.table()
        refreshFeatures()
        trace?.let { old ->
            val shown = document.plots.any { it.id == old.plot && it.visible }
            if (shown) traceNear(old.plot, old.x, old.y ?: 0.0) else clearTrace()
        }
        surfacePoint?.let { p ->
            if (document.plots.none { it.id == p.plot && it.visible }) surfacePoint = null
        }
        if (notes.items.isNotEmpty()) notes = core.notes()
    }

    /** A graph on the page that needs the CAS, when somebody sees it. */
    private fun stalePicture(): Plot? =
        if (tab != Screen.Notes) null else notes.items.firstNotNullOfOrNull { n -> n.graph?.plots?.firstOrNull { it.needsCas } }

    /** Definitions in notes count everywhere, results only where they are seen. */
    private fun staleNote(definition: Boolean): Entry? =
        if (!definition && tab != Screen.Notes) null
        else notes.items.firstNotNullOfOrNull { n -> n.formula?.takeIf { it.definition == definition && it.entry.stale }?.entry }

    private fun viewChanged() {
        refreshFeatures()
        saveSoon()
    }

    private fun refreshFeatures() {
        features = featureKind?.key?.let(core::features).orEmpty()
        // The graph may be gone by now.
        val there = curves.map { it.id }
        areaChoice?.let { c ->
            if (c.plot !in there) areaChoice = null
            else if (c.other != null && c.other !in there) areaChoice = c.copy(other = null)
        }
        if (featureKind == FeatureKind.Area && areaChoice == null) there.firstOrNull()?.let { chooseArea(it, null) }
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
                    val opened = generation
                    val definition = staleNote(definition = true)
                    val entry = definition ?: document.history.firstOrNull { it.stale }
                    val plot = document.plots.firstOrNull { it.needsCas && it.visible } ?: stalePicture()
                    when {
                        entry != null -> {
                            val request = core.prepareEntry(entry.id)
                            val result = cas.evaluate(request.setup, request.input)
                            if (opened != generation) continue
                            core.updateEntry(entry.id, request.setup, result)
                        }
                        plot != null -> {
                            val request = core.preparePlot(plot.id)
                            val result = cas.evaluate(request.setup, request.input)
                            if (opened != generation) continue
                            core.reducePlot(plot.id, request.setup, result)
                        }
                        else -> {
                            val unworked = unworkedNote().takeIf { staleNote(definition = false) == null }
                            if (unworked != null) {
                                val worked = try {
                                    val request = core.prepareSteps(unworked.entry.id)
                                    val result = cas.evaluate(request.setup, request.input)
                                    if (opened != generation) continue
                                    Result.success(core.steps(unworked.entry.id, result))
                                } catch (e: CoreException) {
                                    Result.failure(e)
                                }
                                // Those that nobody sees any more are forgotten.
                                val there = notes.items.mapNotNullTo(HashSet()) { it.formula?.worked } + unworked.worked
                                workedNotes = workedNotes.filterKeys { it in there } + (unworked.worked to worked)
                                continue
                            }
                            val note = staleNote(definition = false) ?: break
                            val request = core.prepareEntry(note.id)
                            val result = cas.evaluate(request.setup, request.input)
                            if (opened != generation) continue
                            core.updateEntry(note.id, request.setup, result)
                            notes = core.notes()
                            saveSoon()
                            continue
                        }
                    }
                    if (definition != null) refresh()
                    document = core.snapshot()
                    if (entry == null) notes = core.notes()
                    refreshFeatures()
                    saveSoon()
                }
            } catch (_: CoreException) {
                // The entry or graph was deleted while it was being calculated.
                document = core.snapshot()
                notes = core.notes()
            } finally {
                settling = false
            }
            if (document.history.any { it.stale } || staleNote(true) != null || staleNote(false) != null || stalePicture() != null || unworkedNote() != null) settle()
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

    /** Answers whether there was space for it. */
    fun save(): Boolean {
        if (tab == Screen.Data) storeCell()
        followGeometry()
        val saved = files.write(openDocument.id, core.save())
        settings.edit()
            .putString(GRAPH_SIZE, "${graphSize.width} ${graphSize.height}")
            .putString(GEOMETRY_SIZE, "${geometrySize.width} ${geometrySize.height}")
            .apply()
        return saved
    }

    private fun savedSize(name: String): IntSize {
        val numbers = settings.getString(name, null).orEmpty().split(' ').mapNotNull(String::toIntOrNull)
        return if (numbers.size == 2 && numbers.all { it > 0 }) IntSize(numbers[0], numbers[1]) else IntSize.Zero
    }

    private fun restore() {
        files = Documents(getApplication<Application>().filesDir)
        listDocuments()
        val text = try {
            files.read(openDocument.id)
        } catch (_: IOException) {
            firstStart = files.all.size == 1 && openDocument.id == Documents.FIRST
            return
        }
        try {
            core.load(text)
        } catch (_: CoreException) {
            // Keep the unreadable file for inspection and start afresh.
            files.setAside(openDocument.id)
        }
        readAll()
    }

    private fun listDocuments() {
        documents = files.all
        openDocument = files.open
        deletedDocument = files.deleted
    }

    private fun readAll() {
        document = core.snapshot()
        table = core.table()
        cellText = typed(selected)
        view = core.view()
        view3 = core.view3()
        geometry = core.geometry()
        notes = core.notes()
    }

    // Settings and files

    fun changeLanguage(new: Language?) {
        chosenLanguage = new
        settings.edit().putString(LANGUAGE, new?.code).apply()
        followLanguage()
    }

    /** To be called when the phone's language may have changed. */
    fun followLanguage() {
        if (wantedLanguage() == language) return
        loadWords()
        geometry = core.geometry()
        steps = null
        workedNotes = emptyMap()
        inputError = null
        graphError = null
        changed()
    }

    private fun wantedLanguage(): Language = chosenLanguage ?: phoneLanguage()

    fun phoneLanguage(): Language = run {
        val locales = getApplication<Application>().resources.configuration.locales
        (0 until locales.size()).firstNotNullOfOrNull { i ->
            Language.entries.find { it.code == locales[i].language }
        } ?: Language.English
    }

    private fun loadWords() {
        language = wantedLanguage()
        core.setWords(Words.load(language, getApplication<Application>().assets))
    }

    fun changeFormat(newDecimals: Int?, newNotation: Notation) {
        decimals = newDecimals
        notation = newNotation
        settings.edit().putInt(DECIMALS, newDecimals ?: -1).putString(NOTATION, newNotation.name).apply()
        core.setFormat(decimals, notation)
        steps = null
        workedNotes = emptyMap()
        document = core.snapshot()
        notes = core.notes()
        settle()
    }

    fun changeDecimalFirst(new: Boolean) {
        decimalFirst = new
        settings.edit().putBoolean(DECIMAL_FIRST, new).apply()
    }

    fun changeLook(new: Look) {
        look = new
        settings.edit().putString(LOOK, new.name).apply()
    }

    fun changeAccent(new: Color) {
        accent = new
        settings.edit().putInt(ACCENT, new.toArgb()).apply()
    }

    fun changeNumbers(numbers: Numbers) = change { core.setNumbers(numbers) }

    fun changeDegrees(degrees: Boolean) = change { core.setDegrees(degrees) }

    fun saveCopy(uri: Uri) {
        if (tab == Screen.Data) storeCell()
        val text = core.save()
        viewModelScope.launch {
            fileMessage = try {
                withContext(Dispatchers.IO) {
                    // "t": a file that is overwritten may have been longer.
                    val out = getApplication<Application>().contentResolver.openOutputStream(uri, "wt")
                    (out ?: throw IOException()).use { it.write(text.toByteArray()) }
                }
                FileMessage(tr("Saved."))
            } catch (_: Exception) { // Other apps provide the file, so anything can happen.
                FileMessage(tr("The file could not be written."), failed = true)
            }
        }
    }

    fun openFile(uri: Uri) {
        viewModelScope.launch {
            val text = try {
                withContext(Dispatchers.IO) {
                    val input = getApplication<Application>().contentResolver.openInputStream(uri)
                    (input ?: throw IOException()).use { readText(it) }
                }
            } catch (_: Exception) {
                fileMessage = FileMessage(tr("The file could not be read."), failed = true)
                return@launch
            }
            if (text == null) fileMessage = FileMessage(tr("This file is too large to be a document."), failed = true)
            else openNew(text, fileName(uri), tr("Opened."))
        }
    }

    private fun readText(input: InputStream): String? {
        val out = ByteArrayOutputStream()
        val buffer = ByteArray(64 * 1024)
        while (true) {
            val n = input.read(buffer)
            if (n < 0) return out.toString("UTF-8")
            out.write(buffer, 0, n)
            if (out.size() > MAX_FILE) return null
        }
    }

    /** What a file is called, without its ending. */
    private suspend fun fileName(uri: Uri): String? = withContext(Dispatchers.IO) {
        val name = try {
            getApplication<Application>().contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
                ?.use { if (it.moveToFirst()) it.getString(0) else null }
        } catch (_: Exception) { // Other apps answer, so anything can happen.
            null
        }
        (name ?: uri.lastPathSegment)?.substringAfterLast('/')?.removeSuffix(".json")
    }

    fun newDocument() {
        val blank = Core()
        try {
            openNew(blank.save(), null, tr("Started a new document."))
        } finally {
            blank.close()
        }
    }

    fun openDocument(id: String) {
        if (id == openDocument.id) return
        val text = try {
            files.read(id)
        } catch (_: IOException) {
            fileMessage = FileMessage(tr("The file could not be read."), failed = true)
            return
        }
        replace(text, null) { files.choose(id) }
    }

    fun renameDocument(id: String, name: String) {
        files.rename(id, name)
        listDocuments()
    }

    fun copyDocument(id: String) {
        fileMessage = null
        if (id == openDocument.id) save()
        val name = files.all.first { it.id == id }.name
        val copy = try {
            files.add(files.read(id), tr("{0} (copy)", name), after = id)
        } catch (_: IOException) {
            null
        }
        if (copy == null) fileMessage = noSpace()
        listDocuments()
    }

    /** Opens another one first if it is open. There always is one. */
    fun deleteDocument(id: String) {
        fileMessage = null
        if (id == openDocument.id) {
            val at = files.all.indexOfFirst { it.id == id }
            // The next one, or the one before. A damaged one doesn't open.
            for (next in files.all.drop(at + 1) + files.all.take(at).reversed()) {
                openDocument(next.id)
                if (id != openDocument.id) break
            }
            if (id == openDocument.id) newDocument()
            // Without space for a new one, everything stays.
            if (id == openDocument.id) return
            fileMessage = null
        }
        files.delete(id)
        listDocuments()
    }

    fun bringDocumentBack() {
        files.bringBack()
        listDocuments()
    }

    private fun noSpace() = FileMessage(tr("There is no space left on this device."), failed = true)

    /** Opens [text] as another document. */
    private fun openNew(text: String, name: String?, done: String) = replace(text, done) {
        files.add(text, name)?.let { files.choose(it.id) } ?: throw IOException()
    }

    /**
     * Shows [text] instead of what is open, which is saved first. [choose]
     * makes it the open document, or throws an [IOException].
     */
    private fun replace(text: String, done: String?, choose: () -> Unit) {
        if (running) cas.stop()
        if (scriptRunning) stopScript()
        saving?.cancel()
        if (!save()) {
            fileMessage = noSpace()
            return
        }
        val old = core.save()
        try {
            core.load(text)
        } catch (e: CoreException) {
            fileMessage = FileMessage("${e.message}.", failed = true)
            return
        }
        try {
            choose()
        } catch (_: IOException) {
            core.load(old)
            fileMessage = noSpace()
            return
        }
        listDocuments()
        generation++
        inputError = null
        graphError = null
        tableError = null
        geometryError = null
        editedColumn = null
        showStatistics = false
        showFinance = false
        steps = null
        surfacePoint = null
        selectedNote = null
        insertBelow = null
        inNotes = emptyMap()
        workedNotes = emptyMap()
        noteToShow = null
        selected = At(0, 0)
        for (field in Field.entries) core.edit(field, Edit.Clear)
        editors.clear()
        plain.clear()
        console.clear()
        chooseTool(GeometryTool.Move)
        readAll()
        loadScripts()
        clearTrace()
        changed()
        save()
        fileMessage = done?.let { FileMessage(it) }
        settle()
    }

    private companion object {
        private const val WELCOMED = "welcomed"
        const val TEXT_MODE = "text_mode"
        private const val GRAPH_SIZE = "graph_size"
        private const val GEOMETRY_SIZE = "geometry_size"
        const val LOOK = "look"
        private const val DECIMALS = "decimals"
        private const val NOTATION = "notation"
        private const val DECIMAL_FIRST = "decimal_first"
        const val ACCENT = "accent"
        private const val LANGUAGE = "language"
        const val MAX_FILE = 20_000_000
        const val SCRIPT = "script"
        const val MAX_CODE_UNDO = 200

        private val firstScript get() = """
            # ${tr("Tap the triangle to run this script.")}
            from math import sin
            from mathelier import *

            for n in range(1, 4):
                print(n, "${tr("squared is")}", n ** 2)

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
