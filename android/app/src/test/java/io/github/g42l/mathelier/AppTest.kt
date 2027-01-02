package io.github.g42l.mathelier

import android.app.Application
import android.graphics.Bitmap
import android.graphics.Canvas
import android.net.Uri
import android.os.Handler
import android.os.Looper
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.material3.Surface
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.click
import androidx.compose.ui.test.doubleClick
import androidx.compose.ui.test.hasAnyDescendant
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToIndexAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipe
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ApplicationProvider
import io.github.g42l.mathelier.cas.Cas
import io.github.g42l.mathelier.cas.NativeCas
import io.github.g42l.mathelier.core.At
import io.github.g42l.mathelier.core.Core
import io.github.g42l.mathelier.core.Documents
import io.github.g42l.mathelier.core.Edit
import io.github.g42l.mathelier.core.Field
import io.github.g42l.mathelier.core.DrawnKind
import io.github.g42l.mathelier.core.Extra
import io.github.g42l.mathelier.core.Model
import io.github.g42l.mathelier.core.GeometryTool
import io.github.g42l.mathelier.core.GraphView
import io.github.g42l.mathelier.core.Language
import io.github.g42l.mathelier.core.Notation
import io.github.g42l.mathelier.core.Outcome
import io.github.g42l.mathelier.core.Shown
import io.github.g42l.mathelier.core.Touch
import io.github.g42l.mathelier.core.Unknown
import io.github.g42l.mathelier.python.EventQueue
import io.github.g42l.mathelier.python.NativePython
import io.github.g42l.mathelier.python.ScriptRunner
import io.github.g42l.mathelier.python.events
import io.github.g42l.mathelier.ui.App
import io.github.g42l.mathelier.ui.AppViewModel
import io.github.g42l.mathelier.ui.ColorPicker
import io.github.g42l.mathelier.ui.FeatureKind
import io.github.g42l.mathelier.ui.FormulaKeys
import io.github.g42l.mathelier.ui.Gold
import io.github.g42l.mathelier.ui.Look
import io.github.g42l.mathelier.ui.MathelierTheme
import io.github.g42l.mathelier.ui.Output
import io.github.g42l.mathelier.ui.Screen
import io.github.g42l.mathelier.ui.Sheet
import io.github.g42l.mathelier.ui.Toggle
import io.github.g42l.mathelier.ui.Token
import io.github.g42l.mathelier.ui.afterTyping
import io.github.g42l.mathelier.ui.colorFrom
import io.github.g42l.mathelier.ui.contrast
import io.github.g42l.mathelier.ui.hex
import io.github.g42l.mathelier.ui.insert
import io.github.g42l.mathelier.ui.pythonTokens
import io.github.g42l.mathelier.ui.resized
import io.github.g42l.mathelier.ui.schemeFor
import io.github.g42l.mathelier.ui.notesSheet
import io.github.g42l.mathelier.ui.stepsSheet
import io.github.g42l.mathelier.ui.tableStart
import java.io.File
import java.util.concurrent.Executors
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Giac in this process: the tests don't cover Android's process isolation. */
private class DirectCas : Cas {
    private val native = NativeCas()
    override suspend fun evaluate(setup: List<String>, expression: String) =
        withContext(Dispatchers.IO) { native.evaluate(setup.toTypedArray(), expression, 10_000) }
    override fun stop() = Unit
    override fun close() = Unit
}

/** Python in this process, for the same reason. It can't be stopped here. */
private class DirectPython : ScriptRunner {
    override var listener: (List<JSONObject>) -> Unit = {}
    private val main = Handler(Looper.getMainLooper())
    private val native = NativePython()
    private val thread = Executors.newSingleThreadExecutor { Thread(null, it, "python", NativePython.STACK_BYTES) }
    private val queue: EventQueue = EventQueue { main.post { deliver() } }
    private fun deliver() {
        queue.take()?.let { listener(events(it)) }
    }
    private fun work(task: () -> Unit) = thread.execute {
        task()
        queue.done()
    }
    override fun run(program: String) = work { native.run(program, queue) }
    override fun line(line: String) = work { native.line(line, queue) }
    override fun answer(line: String) = queue.answer(line)
    override fun stop() = Unit
    override fun close() = Unit
}

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "w411dp-h891dp-xhdpi")
class AppTest {
    @get:Rule
    val compose = createAndroidComposeRule<ComponentActivity>()

    private fun start(): AppViewModel {
        val model = AppViewModel(ApplicationProvider.getApplicationContext<Application>(), DirectCas())
        compose.setContent { App(model) }
        return model
    }

    /** Giac answers from another thread through the main looper. */
    private fun waitFor(condition: () -> Boolean) {
        val end = System.currentTimeMillis() + 20_000
        while (!condition()) {
            check(System.currentTimeMillis() < end) { "timed out" }
            Thread.sleep(10)
            shadowOf(Looper.getMainLooper()).idle()
        }
        compose.waitForIdle()
    }

    private fun AppViewModel.enter(input: String) {
        compose.runOnUiThread { submit(input) }
        waitFor { !running }
    }

    private fun AppViewModel.lastValue() = (document.history.last().outcome as Outcome.Value).exact

    /** Presses keys on the keypad by their spoken names. */
    private fun press(vararg keys: String) {
        for (key in keys) compose.onNode(hasContentDescription(key) and hasClickAction()).performClick()
    }

    private fun screenshot(name: String) {
        compose.waitForIdle()
        val view = compose.activity.window.decorView
        val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
        compose.runOnUiThread { view.draw(Canvas(bitmap)) }
        val file = File("build/screenshots/$name.png").apply { parentFile!!.mkdirs() }
        file.outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    @Test
    fun calculator() {
        val model = start()
        press("Page f(x)", "Integral", "Page 123", "x", "Times", "Page f(x)", "sin", "Page 123", "x")
        assertEquals("integrate(x*sin(x),x)", model.editor(Field.Calculator).text)
        press("Enter")
        waitFor { model.document.history.isNotEmpty() }
        compose.onNodeWithContentDescription("-x*cos(x)+sin(x)").assertIsDisplayed()

        model.enter("a:=2")
        model.enter("f(x):=a*sin(x)")
        model.enter("f(pi/4)")
        assertEquals("√2", model.lastValue())
        model.enter("sin(")
        screenshot("calculator")

        // A live result follows its variables.
        val entry = model.document.history[3]
        compose.runOnUiThread { model.setLive(entry.id, true) }
        compose.runOnUiThread { model.setVariable("a", 6.0) }
        waitFor { !model.document.history[3].stale }
        assertEquals(Outcome.Value("3*√2", "4.24264068712"), model.document.history[3].outcome)

        // Clearing asks first.
        compose.runOnUiThread { model.keypadOpen = false }
        compose.onNodeWithContentDescription("Clear history").performScrollTo().performClick()
        compose.onNodeWithText("Cancel").performClick()
        assertEquals(5, model.document.history.size)
    }

    @Test
    fun graphs() {
        val model = start()
        model.enter("a:=2")
        model.enter("f(x):=a*sin(x)")
        compose.onNodeWithContentDescription("Plot f(x)").performClick()
        assertEquals(Screen.Graphs, model.tab)
        compose.runOnUiThread {
            model.addPlot("diff(f(x),x)")
        }
        waitFor { model.document.plots.none { it.needsCas } }
        assertTrue(model.document.plots.all { it.error == null })
        compose.runOnUiThread {
            model.toggleFeatures(FeatureKind.Intersections)
            model.traceAt(model.document.plots[0].id, 1.0)
        }
        assertEquals("(1, 1.6829)", model.trace!!.label)
        screenshot("graphs")

        compose.runOnUiThread { model.setVariable("a", 5.0) }
        assertEquals("the trace follows the slider", "(1, 4.2074)", model.trace!!.label)

        compose.onNodeWithContentDescription("y =").performClick()
        press("x", "Power", "3")
        screenshot("graph-keypad")
        press("Enter")
        val traced = model.trace
        compose.onNodeWithContentDescription("Graph of", substring = true).performTouchInput { click(center) }
        assertEquals("a tap on the graph folds the keypad", false, model.keypadOpen)
        assertEquals("and does nothing else", traced, model.trace)
        assertEquals("x^3", model.document.plots.last().expr)

        compose.onNodeWithContentDescription("Hide x^3").performClick()
        assertEquals(false, model.document.plots.last().visible)
        compose.onNodeWithContentDescription("Show x^3").performClick()
        compose.onNodeWithContentDescription("Delete x^3").performClick()
        assertTrue(model.document.plots.none { it.expr == "x^3" })

        compose.runOnUiThread { model.addPlot("k*x") }
        compose.onNodeWithText("Add a slider for k").assertExists()
    }

    /** Sheets for other apps, always on white paper. */
    @Test
    fun sharedSteps() {
        val model = start()
        fun sheet(input: String, name: String) {
            model.enter(input)
            compose.onAllNodesWithContentDescription("Show the steps").onLast().performClick()
            waitFor { model.steps != null }
            val sheet = Sheet(compose.activity).apply { stepsSheet(model, model.steps!!) }
            val file = sheet.write(File("build/screenshots", "$name.png"), false, androidx.compose.ui.graphics.Color.White)
            assertTrue(file.length() > 5_000)
            screenshot("steps-$name")
            compose.runOnUiThread { model.steps = null }
        }
        sheet("solve([2x+3y=7,5x-2y=8],[x,y])", "sheet-system")
        sheet("solve(x^2-5x+6<0,x)", "sheet-inequality")
        sheet("limit((1-cos(x))/x^2,x,0)", "sheet-limit")
        sheet("diff(ln(x^2+1),x,2)", "sheet-second")
    }

    @Test
    fun graphTools() {
        val model = start()
        compose.runOnUiThread { model.openScreen(Screen.Graphs) }
        compose.runOnUiThread { model.toggleFeatures(FeatureKind.Area) }
        compose.onNodeWithText("Add a graph y = f(x) first").assertExists()
        compose.runOnUiThread { model.toggleFeatures(FeatureKind.Area) }
        compose.runOnUiThread { listOf("x^2-4", "x+2").forEach(model::addPlot) }

        compose.onNodeWithText("Area").performScrollTo().performClick()
        assertEquals("-2" to "2", model.areaChoice!!.run { from to to })
        compose.onNodeWithText("Area = 10.66667").assertExists()
        compose.onNodeWithText("∫ = −10.66667").assertExists()
        screenshot("area")
        compose.onNodeWithText("x-axis").performScrollTo().performClick()
        compose.onNodeWithText("x+2").performClick()
        assertEquals("-2" to "3", model.areaChoice!!.run { from to to })
        compose.onNodeWithText("Area = 20.83333").assertExists()
        screenshot("area-between")

        // A handle follows the finger, and the graph stays.
        val view = model.view
        compose.onNodeWithContentDescription("Graph of", substring = true).performTouchInput {
            fun x(v: Double) = ((v - view.xmin) / view.width * width).toFloat()
            val y = ((view.ymax - 0) / view.height * height).toFloat()
            down(androidx.compose.ui.geometry.Offset(x(3.0), y))
            for (k in 1..10) moveTo(androidx.compose.ui.geometry.Offset(x(3.0 - 0.2 * k), y))
            up()
        }
        assertEquals(view, model.view)
        assertEquals("-2", model.areaChoice!!.from)
        assertEquals(1.0, model.areaChoice!!.to.toDouble(), 0.2)
        assertEquals("an end that isn't a number", true, model.setAreaEnds("0", "?") != null)
        assertEquals(null, model.setAreaEnds("0", "pi"))
        compose.onNodeWithText("0 ≤ x ≤ π").assertExists()

        compose.onNodeWithText("Tangent").performScrollTo().performClick()
        compose.runOnUiThread { model.traceAt(model.document.plots[0].id, 1.0) }
        compose.onNodeWithText("y = 2x−5").assertExists()
        screenshot("tangent")
        compose.onNodeWithText("Add as a graph").performScrollTo().performClick()
        assertEquals("2*x-5", model.document.plots.last().expr)
        compose.runOnUiThread { model.openScreen(Screen.Calculator); model.openScreen(Screen.Graphs) }

        assertEquals(listOf("0", "-4", "2", "-5"), model.functionTable("0", "0.5")[0])
        assertEquals("-10" to "1", tableStart(io.github.g42l.mathelier.core.GraphView(-10.0, 10.0, -5.0, 5.0)))
        assertEquals("-0.2" to "0.1", tableStart(io.github.g42l.mathelier.core.GraphView(-0.27, 0.8, -5.0, 5.0)))

        compose.runOnUiThread { model.document.plots.forEach { model.deletePlot(it.id) } }
        assertEquals(null, model.tangent)
        assertEquals(null, model.areaChoice)
    }

    /** Tap to correct, hold to copy, as in the calculator. */
    @Test
    fun graphsCanBeCorrected() {
        val model = start()
        model.enter("f(x):=x^2")
        compose.runOnUiThread {
            model.openScreen(Screen.Graphs)
            listOf("x^3", "r=2cos(t)", "(cos(t),sin(2t))", "y'=x-y", "f(x)").forEach(model::addPlot)
        }
        val before = model.document.plots
        fun row(formula: String) = compose.onNodeWithContentDescription(formula).performScrollTo()
        fun typed() = model.editor(Field.Graph).text

        row("x^3").performTouchInput { longClick() }
        val clipboard = compose.activity.getSystemService(android.content.ClipboardManager::class.java)
        assertEquals("x^3", clipboard.primaryClip?.getItemAt(0)?.text.toString())
        assertEquals(null, model.edited)

        row("x^3").performClick()
        assertEquals("x^3", typed())
        assertTrue(model.keypadOpen)
        screenshot("graph-editing")
        press("Plus", "1", "Enter")
        assertEquals(before[0].copy(expr = "x^3+1", shown = "x^3+1"), model.document.plots[0])
        assertEquals(before.size, model.document.plots.size)
        assertEquals(null, model.edited)
        assertTrue(model.isEmpty(Field.Graph))

        // Every kind comes back as it was.
        for (plot in before.subList(1, 4)) {
            compose.runOnUiThread { model.keypadOpen = false }
            row(plot.shown).performClick()
            assertEquals(plot.kind, model.curveKind)
            press("Enter")
            assertEquals(null, model.graphError)
        }
        assertEquals(before.drop(1), model.document.plots.drop(1))

        // The definition of a function, whose graph only says f(x).
        compose.runOnUiThread { model.keypadOpen = false }
        row("f(x)").performClick()
        assertEquals("f(x):=x^2", typed())
        press("Plus", "1", "Enter")
        waitFor { !model.running }
        assertEquals("f(x):=x^2+1", model.document.definitions.single { it.name == "f" }.text)
        assertEquals(before.size, model.document.plots.size)

        // Changing one's mind.
        compose.runOnUiThread { model.keypadOpen = false }
        row("x^3+1").performClick()
        press("Plus", "7")
        compose.onNodeWithContentDescription("Stop editing x^3+1").performClick()
        assertTrue(model.edited == null && model.isEmpty(Field.Graph))
        assertEquals("x^3+1", model.document.plots[0].expr)
        press("x", "Enter")
        assertEquals("a new graph again", before.size + 1, model.document.plots.size)
    }

    @Test
    fun otherCurves() {
        val model = start()
        compose.runOnUiThread { model.openScreen(Screen.Graphs) }
        compose.onNodeWithContentDescription("y =").performClick()
        compose.onNodeWithContentDescription("Curves r(t)").performClick()
        press("4", "Page f(x)", "cos", "Page 123", "3", "t", "Enter")
        assertEquals("r=4cos(3t)", model.document.plots.last().expr)
        compose.onNodeWithContentDescription("Curves x(t), y(t)").performClick()
        press("7", "Page f(x)", "cos", "Page 123", "t", "Right", "Comma", "6", "Page f(x)", "sin", "Page 123", "2", "t", "Enter")
        assertEquals("(7cos(t),6sin(2t))", model.document.plots.last().expr)
        compose.onNodeWithContentDescription("Equations and inequalities").performClick()
        press("x", "Power", "2", "Right", "Plus", "y", "Power", "2", "Right", "Less than", "9", "Enter")
        assertEquals("x^2+y^2<9", model.document.plots.last().expr)
        press("x", "y", "Enter")
        assertEquals("An equation needs =, < or >", model.graphError)
        compose.runOnUiThread { model.press(Field.Graph, Edit.Clear) }
        screenshot("curve-kinds")
        press("Hide keypad")
        compose.runOnUiThread { assertTrue(model.addPlot("y>=x^2-9 and x>0")) }
        assertTrue(model.document.plots.all { it.error == null })

        // Tracing works on all of them.
        val graph = compose.onNodeWithContentDescription("Graph of", substring = true)
        graph.performTouchInput {
            val unit = width / model.view.width
            click(Offset(((4 - model.view.xmin) * unit).toFloat(), (model.view.ymax * unit).toFloat()))
        }
        compose.waitForIdle()
        assertEquals(4.0, model.trace!!.x, 0.05)
        assertTrue(model.trace!!.label, "r = " in model.trace!!.label)
        screenshot("curves")

        // DeviceTest does this with the dialog, whose text fields never come to
        // rest in the simulator.
        compose.runOnUiThread {
            val rose = model.document.plots.first().id
            assertTrue(model.setRange(rose, "3", "1") != null)
            assertEquals(null, model.setRange(rose, "0", "pi/3"))
        }
        compose.onNodeWithText("0 ≤ t ≤ π/3").assertExists()
    }

    @Test
    fun sequences() {
        val model = start()
        compose.runOnUiThread { model.openScreen(Screen.Graphs) }
        compose.onNodeWithContentDescription("y =").performClick()
        compose.onNodeWithContentDescription("Sequences").performScrollTo().performClick()
        press("u(n)", "Fraction", "2", "Right", "Plus", "3")
        screenshot("sequence-keypad")
        press("Enter", "Hide keypad")
        val plot = model.document.plots.single()
        assertEquals("u(n+1)=u(n)/2+3", plot.expr)
        assertEquals(null, model.setFirst(plot.id, "0", listOf("-4")))
        assertEquals("u(0): the expression is incomplete", model.setFirst(plot.id, "0", listOf("1+")))
        compose.runOnUiThread { assertTrue(model.addPlot("u(n)=7-n/2")) }
        compose.runOnUiThread { model.changeView(model.view.copy(xmin = -1.5, xmax = 15.0)) }
        compose.onNodeWithText("u(0) = -4").assertExists()
        screenshot("sequences")

        compose.runOnUiThread { model.deletePlot(model.document.plots.last().id) }
        compose.onNodeWithText("Table").performClick()
        compose.onNodeWithText("4.75").assertExists()
        compose.onNodeWithText("Close").performClick()

        compose.onNodeWithText("Cobweb").performScrollTo().performClick()
        assertTrue(model.document.plots.single().sequence!!.web)
        val graph = compose.onNodeWithContentDescription("Graph of", substring = true)
        graph.performTouchInput {
            val at = model.graphSize.let {
                Offset(
                    ((-4 - model.view.xmin) / model.view.width * it.width).toFloat(),
                    ((model.view.ymax - 1) / model.view.height * it.height).toFloat(),
                )
            }
            click(at)
        }
        assertEquals("u(0) = -4  u(1) = 1", model.trace!!.label)
        screenshot("cobweb")

        compose.onNodeWithText("Exact formula").performScrollTo().performClick()
        waitFor { !model.running && model.document.history.isNotEmpty() }
        assertEquals("-10*(1/2)^n+6", model.lastValue())
    }

    /** Uses every screen in a wide frame, where things are beside each other. */
    private fun wideScreens(name: String) {
        val model = start()
        press("Page [ ]", "Matrix, 2 by 2", "Page 123", "1", "Right", "2", "Right", "3", "Right", "4", "Enter")
        waitFor { !model.running && model.document.history.isNotEmpty() }
        model.enter("a:=2")
        model.enter("diff(sqrt(x)/(x+1),x)")
        press("Page f(x)", "Integral")
        // The lowest key is on the screen.
        compose.onNodeWithContentDescription("Infinity").assertIsDisplayed()
        screenshot("$name-calculator")

        press("Graphs")
        compose.runOnUiThread {
            assertTrue(model.addPlot("a*sin(x)"))
            assertTrue(model.addPlot("x^2/9-3"))
            model.toggleFeatures(FeatureKind.Intersections)
        }
        screenshot("$name-graphs")
        compose.onNodeWithContentDescription("y =").performClick()
        press("x", "Power", "3")
        val view = model.view
        compose.onNodeWithContentDescription("Curves y = f(x)").assertIsDisplayed()
        screenshot("$name-graph-keypad")
        press("Enter", "Hide keypad")
        assertEquals("the graph keeps its size", view, model.view)

        press("Geometry")
        compose.onNodeWithContentDescription("Angle").assertExists()
        screenshot("$name-geometry")

        compose.runOnUiThread { model.openScreen(Screen.Data) }
        compose.runOnUiThread { model.paste("1\t2.1\n2\t3.9\n3\t6.2\n4\t8.1") }
        screenshot("$name-table")
        compose.onNodeWithContentDescription("Clear the table").assertIsDisplayed()
        compose.runOnUiThread { model.showStatistics = true }
        screenshot("$name-statistics")
        compose.runOnUiThread {
            model.showStatistics = false
            model.showFinance = true
        }
        screenshot("$name-finance")

        press("Python")
        screenshot("$name-python")
        press("Notes")
        model.write("Where do they meet?", title = true)
        model.note("solve(a*sin(x)=x^2/9-3,x)")
        model.note("sqrt(a+1/4)")
        screenshot("$name-notes")
        press("Settings")
        compose.onNodeWithText("Radians").assertIsDisplayed()
        screenshot("$name-settings")
    }

    @Test
    @Config(sdk = [36], qualifiers = "w891dp-h411dp-xhdpi")
    fun phoneOnItsSide() = wideScreens("landscape")

    @Test
    @Config(sdk = [36], qualifiers = "w1280dp-h800dp-mdpi")
    fun tablet() = wideScreens("tablet")

    @Test
    @Config(sdk = [36], qualifiers = "w640dp-h360dp-xhdpi")
    fun smallPhoneOnItsSide() = wideScreens("small")

    /** The app in a window that changes its size, as when a phone unfolds. */
    private fun startFolded(): Pair<AppViewModel, (Boolean) -> Unit> {
        val model = AppViewModel(ApplicationProvider.getApplicationContext<Application>(), DirectCas())
        var open by mutableStateOf(false)
        compose.setContent {
            Box(if (open) Modifier.requiredSize(840.dp, 840.dp) else Modifier.requiredSize(400.dp, 640.dp)) { App(model) }
        }
        return model to { value ->
            compose.runOnUiThread { open = value }
            compose.waitForIdle()
        }
    }

    @Test
    @Config(sdk = [36], qualifiers = "w840dp-h840dp-mdpi")
    fun foldingKeepsEverything() {
        val (model, unfold) = startFolded()
        for (n in 1..12) model.enter("$n+1/2")
        press("x", "Fraction", "2")
        compose.runOnUiThread { model.keypadOpen = false }
        compose.waitForIdle()
        // Scrolled up, with something half typed.
        compose.onNode(hasScrollToIndexAction() and hasAnyDescendant(hasContentDescription("12+1/2"))).performScrollToIndex(1)
        compose.onNodeWithContentDescription("1+1/2").assertIsDisplayed()
        for (open in listOf(true, false, true)) {
            unfold(open)
            compose.onNodeWithContentDescription("1+1/2").assertIsDisplayed()
            assertEquals("x/2", model.editor(Field.Calculator).text)
        }
        unfold(false)

        // A question stays open.
        compose.onNode(hasScrollToIndexAction() and hasAnyDescendant(hasContentDescription("1+1/2"))).performScrollToIndex(0)
        press("Clear history")
        unfold(true)
        compose.onNodeWithText("Clear the history?").assertExists()
        compose.onNodeWithText("Cancel").performClick()

        press("Data")
        press("Finance")
        val interest = compose.onNode(hasText("Interest % per year") and hasSetTextAction())
        interest.performClick()
        for (open in listOf(false, true)) {
            unfold(open)
            interest.assertIsFocused()
        }
        compose.onNodeWithText("Cash flows").performScrollTo().performClick()
        unfold(false)
        compose.onNodeWithText("Type some numbers in the table first.").assertExists()
        press("Back to the table")
        press("Column A")
        compose.onNode(hasText("Name") and hasSetTextAction()).performTextInput("weight")
        for (open in listOf(true, false)) {
            unfold(open)
            compose.onNode(hasText("weight") and hasSetTextAction()).assertExists()
        }

        press("Python")
        compose.runOnUiThread { model.changeCode(TextFieldValue((1..80).joinToString("\n") { "print($it)" })) }
        press("Script ${model.scriptName}")
        compose.onNodeWithText("Rename").performClick()
        compose.onNodeWithContentDescription("Name of the script").performTextReplacement("fold")
        unfold(true)
        compose.onNodeWithText("fold").assertExists()

        press("Settings")
        compose.onNodeWithText("Licences").performScrollTo().performClick()
        unfold(false)
        compose.onNodeWithText("Licences").assertIsDisplayed()
    }

    private fun foldable(name: String) {
        val model = start()
        model.enter("solve(x^2-2x-1=0,x)")
        model.enter("diff(sqrt(x)/(x+1),x)")
        model.enter("integrate(x*e^x,x)")
        screenshot("$name-calculator")
        compose.runOnUiThread { model.showSteps(model.document.history.last().id) }
        waitFor { model.steps != null }
        screenshot("$name-steps")
        press("Graphs")
        compose.runOnUiThread {
            model.keypadOpen = false
            model.setVariable("a", 3.0)
            model.addPlot("a*sin(x)")
            model.addPlot("x^2/9-3")
            model.toggleFeatures(FeatureKind.Intersections)
        }
        screenshot("$name-graphs")
        press("Geometry")
        screenshot("$name-geometry")
        press("Data")
        compose.runOnUiThread { model.paste("1\t2.1\n2\t3.9\n3\t6.2\n4\t8.1") }
        screenshot("$name-table")
        press("Finance")
        screenshot("$name-finance")
        press("Python")
        screenshot("$name-python")
    }

    @Test
    @Config(sdk = [36], qualifiers = "w840dp-h840dp-xhdpi")
    fun unfoldedSquare() = foldable("fold-square")

    @Test
    @Config(sdk = [36], qualifiers = "w880dp-h660dp-xhdpi")
    fun unfoldedWide() = foldable("fold-wide")

    @Test
    @Config(sdk = [36], qualifiers = "w400dp-h640dp-xxhdpi")
    fun folded() = foldable("fold-outer")

    /** What a screen reader or a large finger would stumble over, on one screen. */
    private fun audit(where: String): List<String> {
        compose.waitForIdle()
        val found = mutableListOf<String>()
        val least = 48 * compose.density.density - 1
        for (node in compose.onAllNodes(hasClickAction()).fetchSemanticsNodes(atLeastOneRootRequired = false)) {
            val names = node.config.getOrNull(SemanticsProperties.ContentDescription).orEmpty() +
                node.config.getOrNull(SemanticsProperties.Text).orEmpty().map { it.text } +
                listOfNotNull(node.config.getOrNull(SemanticsProperties.EditableText)?.let { "field" })
            val name = names.joinToString(" ").trim()
            val size = node.touchBoundsInRoot
            if (name.isEmpty()) found += "$where: no name at ${node.boundsInRoot}"
            if (node.boundsInRoot.width > 0 && (size.width < least || size.height < least)) {
                val d = compose.density.density
                found += "$where: small ${(size.width / d).toInt()}x${(size.height / d).toInt()} $name"
            }
        }
        return found
    }

    /** Opens every screen in turn. */
    private fun everyScreen(model: AppViewModel, visit: (String) -> Unit) {
        model.enter("a:=2")
        model.enter("solve(x^2-2x-1=0,x)")
        model.enter("diff(sqrt(x)/(x+1),x)")
        for ((page, name) in listOf("123" to "numbers", "f(x)" to "functions", "abc" to "letters", "km" to "units", "[ ]" to "matrices")) {
            press("Page $page")
            visit("calculator-$name")
        }
        press("Page 123")
        compose.runOnUiThread { model.showSteps(model.document.history[1].id) }
        waitFor { model.steps != null }
        visit("steps")
        press("Graphs")
        compose.runOnUiThread {
            model.keypadOpen = false
            model.addPlot("a*sin(x)")
            model.addPlot("x^2/9-3")
            model.toggleFeatures(FeatureKind.Intersections)
        }
        visit("graphs")
        press("Geometry")
        visit("geometry")
        press("Data")
        compose.runOnUiThread { model.paste("1\t2.1\n2\t3.9\n3\t6.2\n4\t8.1") }
        visit("table")
        press("Column B")
        visit("column")
        compose.runOnUiThread { model.editColumn(null) }
        press("Statistics")
        visit("statistics")
        press("Back to the table")
        press("Finance")
        visit("finance")
        press("Python")
        visit("python")
        press("Settings")
        visit("settings")
    }

    @Test
    fun everythingHasANameAndRoom() {
        val model = start()
        val found = mutableListOf<String>()
        everyScreen(model) { found += audit(it) }
        assertEquals(emptyList<String>(), found.distinct())
    }

    private fun largeText(name: String) {
        val model = start()
        everyScreen(model) { screenshot("$name-$it") }
    }

    @Test
    @Config(sdk = [36], qualifiers = "w360dp-h740dp-xhdpi", fontScale = 1.3f)
    fun largerText() = largeText("text130")

    @Test
    @Config(sdk = [36], qualifiers = "w360dp-h740dp-xhdpi", fontScale = 2f)
    fun largestText() = largeText("text200")

    @Test
    fun accentColours() {
        // Whatever is chosen: readable, and it stands out.
        val extremes = listOf(Color.Black, Color.White, Color.Gray, Color.Yellow, Color.Blue, Color.Red, Color.Green, Color.Cyan, Color.Magenta)
        val random = kotlin.random.Random(1)
        for (accent in extremes + List(3000) { Color(random.nextInt() or 0xFF000000.toInt()) }) {
            for (dark in listOf(false, true)) {
                val c = schemeFor(accent, dark)
                val what = "${hex(accent)} dark=$dark"
                assertTrue("$what button", contrast(c.primary, c.onPrimary) >= 4.5f)
                assertTrue("$what on paper", contrast(c.primary, c.surface) >= 4.5f)
                assertTrue("$what marked", contrast(c.primaryContainer, c.onPrimaryContainer) >= 4.5f)
                assertTrue("$what stands out", contrast(c.primaryContainer, c.surface) >= 1.19f)
            }
        }
        assertEquals(Color(0xFF1A2B3C), colorFrom(" #1a2B3c"))
        assertEquals(Color(0xFFAABBCC), colorFrom("abc"))
        for (bad in listOf("", "#", "12345", "ggg", "#1234567", "-12345")) assertEquals(bad, null, colorFrom(bad))

        val model = start()
        press("Settings")
        compose.onNodeWithContentDescription("Blue").performScrollTo()
        press("Blue")
        assertEquals(Color(0xFF3D7DD8), model.accent)
        screenshot("accent-settings")
        assertEquals("kept", model.accent, AppViewModel(ApplicationProvider.getApplicationContext<Application>(), DirectCas()).accent)
        press("Back")
        model.enter("solve(x^2=2,x)")
        compose.runOnUiThread { model.changeAccent(Color(0xFFD02020)) }
        screenshot("accent-red")
        compose.runOnUiThread { model.changeLook(Look.Dark) }
        screenshot("accent-red-dark")
        compose.runOnUiThread { model.changeAccent(Color(0xFF3D7DD8)) }
        screenshot("accent-blue-dark")
    }

    @Test
    @Config(sdk = [36], qualifiers = "w330dp-h620dp-xhdpi")
    fun anyColour() {
        var typed by mutableStateOf(hex(Gold))
        compose.setContent {
            MathelierTheme(false) { Surface { Box(Modifier.padding(16.dp)) { ColorPicker(Gold, typed) { typed = it } } } }
        }
        screenshot("wheel-gold")
        // The right edge of the wheel is red, as bright as before.
        val wheel = compose.onNodeWithContentDescription("Colour wheel")
        wheel.performTouchInput { click(Offset(width - 1f, height / 2f)) }
        val red = colorFrom(typed)!!
        assertTrue(typed, red.red > 0.9f && red.green < 0.03f && red.blue < 0.03f)
        // Green is a third of the way round, and the middle has no colour.
        wheel.performTouchInput { swipe(Offset(width - 1f, height / 2f), Offset(width * 0.25f + 1, height * 0.93f)) }
        val green = colorFrom(typed)!!
        assertTrue(typed, green.green > 0.9f && green.red < 0.1f && green.blue < 0.1f)
        screenshot("wheel-green")
        wheel.performTouchInput { click(Offset(width / 2f, height / 2f)) }
        val grey = colorFrom(typed)!!
        assertEquals(grey.red, grey.green, 0.02f)
    }

    @Test
    fun hugeResults() {
        val model = start()
        for (line in listOf("1000!", "expand((x+y+z)^30)", "2^20000", "seq(k^2,k,1,2000)", "randmat(60,60)")) {
            model.enter(line)
            screenshot("huge")
        }
        assertTrue(compose.onAllNodesWithText("Hold to copy all of it", substring = true).fetchSemanticsNodes().size > 1)
        // Using the longest one in a formula, and typing after it.
        compose.runOnUiThread { model.insertResult((model.document.history[1].outcome as Outcome.Value).exact) }
        press("Plus", "1")
        screenshot("huge-edited")
    }

    @Test
    fun introduction() {
        val model = start()
        assertEquals(false, model.showIntro)
        compose.runOnUiThread { model.welcome() }
        screenshot("intro")
        compose.onNodeWithContentDescription("1/3+1/4").performScrollTo().performClick()
        waitFor { !model.running }
        assertEquals("7/12", model.lastValue())
        compose.runOnUiThread { model.welcome() }
        assertEquals("only once", false, model.showIntro)
        press("Settings")
        compose.onNodeWithText("Introduction").performScrollTo().performClick()
        for (language in Language.entries) {
            compose.runOnUiThread { model.changeLanguage(language) }
            screenshot("intro-${language.code}")
        }
        compose.runOnUiThread { model.closeIntro() }
        compose.onNodeWithContentDescription("7/12").assertExists()
    }

    @Test
    @Config(sdk = [36], qualifiers = "w360dp-h740dp-xhdpi", fontScale = 2f)
    fun introductionInLargeText() {
        val model = start()
        compose.runOnUiThread { model.welcome() }
        screenshot("intro-large")
        compose.onNodeWithContentDescription("integrate(x*e^x,x)").performScrollTo()
        screenshot("intro-large-end")
        compose.onNodeWithText("Start").performClick()
        assertEquals(false, model.showIntro)
    }

    @Test
    fun copyAndPaste() {
        val model = start()
        val clipboard = compose.activity.getSystemService(android.content.ClipboardManager::class.java)
        fun copied() = clipboard.primaryClip?.getItemAt(0)?.text.toString()
        fun copyElsewhere(text: String) = clipboard.setPrimaryClip(android.content.ClipData.newPlainText(null, text))
        fun formula() = model.editor(Field.Calculator).text
        fun hold(): Unit = compose.onNodeWithContentDescription("Expression").performTouchInput { longClick() }.let {}

        // As other apps write it.
        copyElsewhere(" 2 × (x − 1)² ÷ 3\n")
        hold()
        compose.onNodeWithText("Copy").assertIsNotEnabled()
        screenshot("paste")
        compose.onNodeWithText("Paste").performClick()
        assertEquals("(2*(x-1)^2)/3", formula())
        // Where the cursor is, not instead of what is there.
        press("Plus", "1")
        hold()
        compose.onNodeWithText("Copy").performClick()
        assertEquals(formula(), copied())
        hold()
        compose.onNodeWithText("Cut").performClick()
        assertTrue(model.isEmpty(Field.Calculator) && copied().endsWith("+1"))

        model.enter("1/3+1/4")
        compose.onNodeWithContentDescription("7/12").performTouchInput { longClick() }
        assertEquals("7/12", copied())
        compose.onNodeWithContentDescription("1/3+1/4").performTouchInput { longClick() }
        assertEquals("1/3+1/4", copied())
        assertTrue("copying changes nothing", model.isEmpty(Field.Calculator))

        // Anything that isn't a formula.
        assertTrue(model.keypadOpen)
        compose.onNodeWithText("≈").performTouchInput { click(androidx.compose.ui.geometry.Offset(width + 400f, height / 2f)) }
        assertEquals("a tap beside the results folds the keypad", false, model.keypadOpen)
        screenshot("folded-calculator")
        compose.onNodeWithContentDescription("7/12").performClick()
        assertEquals("7/12", formula())
        assertTrue("to go on typing", model.keypadOpen)
    }

    /** Types characters like a real keyboard would send them. */
    private fun AppViewModel.typed(text: String): String {
        press(Field.Calculator, Edit.Clear)
        val keys = FormulaKeys({ editor(Field.Calculator) }, { press(Field.Calculator, it) }, object : FormulaKeys.Clipboard {
            override fun copy(text: String) = Unit
            override fun paste() = null
        })
        for (c in text) keys.type(c)
        return editor(Field.Calculator).text
    }

    @Test
    fun formulasFromAKeyboard() {
        val model = start()
        for ((keys, text) in listOf(
            "2*x+1" to "2*x+1",
            "x^2 +1" to "x^2+1",
            "1/2 +x" to "1/2+x",
            "sin(x)/x" to "sin(x)/x",
            "f(x):=x^2" to "f(x):=x^2",
            "a:3" to "a:=3",
            "x<=2" to "x<=2",
            "x>=2" to "x>=2",
            "solve(2x+3=7,x)" to "solve(2x+3=7,x)",
            "sqrt(x)-1.5" to "sqrt(x)-1.5",
            "x²" to "x^2",
            "é" to "",
        )) assertEquals(keys, text, compose.runOnUiThread<String> { model.typed(keys) })
    }

    @Test
    @Config(sdk = [36], qualifiers = "w800dp-h1280dp-mdpi")
    fun uprightTablet() {
        val model = start()
        model.enter("diff(sqrt(x)/(x+1),x)")
        screenshot("upright-calculator")
        compose.runOnUiThread {
            model.openScreen(Screen.Graphs)
            model.addPlot("x^2/9-3")
        }
        screenshot("upright-graphs")
        press("Geometry")
        screenshot("upright-geometry")
    }

    @Test
    fun turningThePhoneAndBack() {
        val upright = IntSize(1080, 1700)
        val onItsSide = IntSize(1300, 700)
        val first = resized(GraphView(-10.0, 10.0, -10.0, 10.0), IntSize.Zero, upright)
        fun unit(view: GraphView, size: IntSize) = (view.width / size.width) / (view.height / size.height)
        assertEquals(1.0, unit(first, upright), 1e-9)
        val moved = first.copy(xmin = first.xmin + 3, xmax = first.xmax + 3)
        val turned = resized(moved, upright, onItsSide)
        assertEquals("circles stay round", 1.0, unit(turned, onItsSide), 1e-9)
        val back = resized(turned, onItsSide, upright)
        assertEquals(moved.xmin, back.xmin, 1e-9)
        assertEquals(moved.ymax, back.ymax, 1e-9)
        // The keypad only changes the height.
        val shorter = resized(moved, upright, IntSize(1080, 900))
        assertEquals(moved.xmin, shorter.xmin, 0.0)
        assertEquals(1.0, unit(shorter, IntSize(1080, 900)), 1e-9)
    }

    @Test
    fun languages() {
        val model = start()
        press("Settings")
        compose.onNodeWithContentDescription("Language").performClick()
        screenshot("language-menu")
        compose.onNodeWithText("Français").performScrollTo().performClick()
        compose.onNodeWithText("Réglages").assertExists()
        screenshot("french-settings")
        press("Retour")
        model.enter("inv([[1,2],[2,4]])")
        assertEquals(Outcome.Error("Cette matrice n'a pas d'inverse"), model.document.history.last().outcome)
        model.enter("A:=[[1,2,3],[4,5,6]]")
        model.enter("det(A)")
        assertEquals(
            Outcome.Error("Il faut autant de lignes que de colonnes, pas une matrice 2×3"),
            model.document.history.last().outcome,
        )
        screenshot("french-calculator")
        press("Géométrie")
        compose.onNodeWithText("Déplacer\u00a0: Choisissez un outil pour commencer").assertExists()

        // Every language fits, also where there is little space.
        for (language in Language.entries) {
            compose.runOnUiThread {
                model.changeLanguage(language)
                model.openScreen(Screen.Graphs)
                if (model.document.plots.isEmpty()) model.addPlot("u(n+1)=u(n)/2+3")
            }
            screenshot("graphs-${language.code}")
            compose.runOnUiThread {
                model.openScreen(Screen.Data)
                model.paste("1\t2\n3\t4\n5\t7")
                model.showStatistics = true
            }
            assertEquals(10, model.statistics(0).value!!.lines.size)
            screenshot("statistics-${language.code}")
            compose.runOnUiThread {
                model.showStatistics = false
                model.showFinance = true
            }
            screenshot("finance-${language.code}")
            compose.runOnUiThread { model.showFinance = false }
        }
        compose.runOnUiThread { model.changeLanguage(null) }
        assertEquals(Language.English, model.language)
    }

    @Test
    @Config(sdk = [36], qualifiers = "sv-rSE-w360dp-h640dp-xhdpi")
    fun followsThePhonesLanguage() {
        val model = start()
        assertEquals(Language.Swedish, model.language)
        press("Data")
        compose.onNodeWithContentDescription("Statistik").assertExists()
        press("Python")
        screenshot("swedish-python")
        assertTrue(model.code.text.startsWith("# Tryck på triangeln"))
        for (language in listOf(Language.Dutch, Language.French, Language.German)) {
            compose.runOnUiThread { model.changeLanguage(language) }
            screenshot("narrow-${language.code}")
            compose.runOnUiThread { model.openScreen(Screen.Data) }
            screenshot("narrow-data-${language.code}")
            compose.runOnUiThread { model.openScreen(Screen.Python) }
        }
    }

    @Test
    fun units() {
        val model = start()
        press("5", "Page km", "Unit km", "Page 123", "Fraction", "2", "0", "Page km", "Unit min", "Page 123", "Enter")
        waitFor { !model.running && model.document.history.isNotEmpty() }
        assertEquals(Outcome.Value("25/6*_(m/s)", "4.16666666667_(m/s)"), model.document.history.last().outcome)
        model.enter("72_km/_h -> _m/_s")
        model.enter("20_degC -> _degF")
        model.enter("70_kg*_g_")
        model.enter("3_m+2_s")
        assertEquals(Outcome.Error("The units don't go together"), model.document.history.last().outcome)
        press("Page km")
        screenshot("units")
    }

    @Test
    fun matrices() {
        val model = start()
        press("Page [ ]", "det", "Matrix of any size")
        screenshot("matrix-size")
        press("2 by 2")
        press("Page 123", "1", "Right", "2", "Right", "3", "Right", "4", "Enter")
        waitFor { !model.running && model.document.history.isNotEmpty() }
        assertEquals("-2", model.lastValue())

        press("Page [ ]", "A", "Define", "Matrix, 2 by 2", "Page 123", "1", "Add a column", "5", "Add a row", "x")
        compose.onNodeWithText("3 × 3").assertExists()
        press("Remove the row", "Down")
        compose.onNodeWithText("2 × 3").assertExists()
        compose.runOnUiThread { model.press(Field.Calculator, Edit.Clear) }
        compose.onNodeWithContentDescription("Add a row").assertDoesNotExist()

        model.enter("A:=[[1,2,3],[4,5,6]]")
        model.enter("rref(A)")
        model.enter("eigenvals([[1,2],[3,4]])")
        model.enter("det(A)")
        assertEquals(
            Outcome.Error("This needs as many rows as columns, not a 2×3 matrix"),
            model.document.history.last().outcome,
        )
        press("Page [ ]", "Transpose", "A", "Right", "Times", "Matrix, 2 by 2", "A")
        screenshot("matrices")
    }

    @Test
    fun differentialEquations() {
        val model = start()
        compose.runOnUiThread { model.openScreen(Screen.Graphs) }
        compose.onNodeWithContentDescription("y =").performClick()
        compose.onNodeWithContentDescription("Differential equations").performScrollTo().performClick()
        press("x", "Minus", "y", "Enter", "Hide keypad")
        val plot = { model.document.plots.single() }
        assertEquals("y'=x-y", plot().expr)
        val graph = compose.onNodeWithContentDescription("Graph of y'=x-y")
        fun at(x: Double, y: Double) = model.graphSize.let {
            Offset(
                ((x - model.view.xmin) / model.view.width * it.width).toFloat(),
                ((model.view.ymax - y) / model.view.height * it.height).toFloat(),
            )
        }
        graph.performTouchInput { click(at(0.0, 2.0)) }
        compose.waitForIdle()
        assertEquals("(0, 2)", plot().starts.single().label)
        // Zooming doesn't leave a solution behind.
        val width = model.view.width
        graph.performTouchInput {
            advanceEventTime(1_000)
            doubleClick(at(-5.0, -5.0))
        }
        compose.waitForIdle()
        assertEquals(1, plot().starts.size)
        assertEquals(width / 2, model.view.width, 0.01)
        compose.onNodeWithContentDescription("Reset view").performClick()
        // The starting point follows the finger.
        graph.performTouchInput { swipe(at(0.0, 2.0), at(-3.0, 5.0), 300) }
        compose.waitForIdle()
        assertEquals(-3.0, plot().starts.single().x, 0.1)
        assertEquals(5.0, plot().starts.single().y, 0.1)
        assertEquals(20.0, model.view.width, 0.01)
        graph.performTouchInput {
            advanceEventTime(1_000)
            click(at(2.0, -6.0))
        }
        compose.waitForIdle()
        assertEquals(2, plot().starts.size)
        compose.runOnUiThread { assertEquals(null, model.typeStart(plot().id, 0, "0", "4/2")) }
        screenshot("slopes")
        compose.onNodeWithText("Solve exactly").performScrollTo().performClick()
        waitFor { !model.running && model.document.history.isNotEmpty() }
        assertEquals("3*exp(-x)+x-1", model.lastValue())
    }

    @Test
    @Config(qualifiers = "+night")
    fun darkGraphWithZeros() {
        val model = start()
        compose.runOnUiThread {
            model.openScreen(Screen.Graphs)
            model.addPlot("x^3/10-2x")
            model.addPlot("1/x")
            model.toggleFeatures(FeatureKind.Extrema)
        }
        screenshot("dark")
    }

    @Test
    fun gestures() {
        val model = start()
        compose.runOnUiThread {
            model.openScreen(Screen.Graphs)
            model.addPlot("x")
        }
        compose.waitForIdle()
        val graph = compose.onNodeWithContentDescription("Graph of x")
        val before = model.view
        graph.performTouchInput { swipe(center, center + Offset(width / 4f, 0f), 200) }
        compose.waitForIdle()
        val panned = model.view
        assertEquals("the graph moves with the finger", -5.0, panned.xmin - before.xmin, 0.05)
        assertEquals(before.width, panned.width, 1e-9)

        graph.performTouchInput {
            down(0, center - Offset(50f, 0f))
            down(1, center + Offset(50f, 0f))
            moveTo(0, center - Offset(100f, 0f))
            moveTo(1, center + Offset(100f, 0f))
            up(0)
            up(1)
        }
        compose.waitForIdle()
        assertEquals("twice the distance, half the range", 0.5, model.view.width / panned.width, 0.02)
        assertEquals(
            "the middle stays put",
            (panned.xmin + panned.xmax) / 2, (model.view.xmin + model.view.xmax) / 2, 0.3,
        )

        compose.runOnUiThread { model.changeView(GraphView(-10.0, 10.0, -10.0, 10.0)) }
        graph.performTouchInput { click(center) }
        compose.waitForIdle()
        assertEquals(0.0, model.trace!!.x, 0.1)

        // One finger: a double tap, then up and down after the second tap.
        compose.runOnUiThread { model.clearTrace() }
        compose.mainClock.advanceTimeBy(1_000)
        val corner = { model.view.xmin + model.view.width / 4 }
        val place = corner()
        graph.performTouchInput { doubleClick(Offset(width / 4f, height / 4f)) }
        compose.waitForIdle()
        assertEquals("a double tap zooms in", 10.0, model.view.width, 0.01)
        assertEquals("around the finger", place, corner(), 0.01)
        assertEquals("the first tap doesn't trace", null, model.trace)
        for (way in listOf(1f, -1f)) {
            val width = model.view.width
            graph.performTouchInput {
                advanceEventTime(1_000)
                click(center)
                advanceEventTime(100)
                down(center)
                moveBy(Offset(0f, way * (viewConfiguration.touchSlop + 1)))
                repeat(10) { moveBy(Offset(0f, way * 10.dp.toPx())) }
                up()
            }
            compose.waitForIdle()
            assertEquals("down zooms in, up zooms out", if (way > 0) 0.5 else 2.0, model.view.width / width, 0.01)
        }
        // Two slow taps are just taps.
        compose.runOnUiThread { model.changeView(GraphView(-10.0, 10.0, -10.0, 10.0)) }
        graph.performTouchInput {
            advanceEventTime(1_000)
            click(center)
            advanceEventTime(1_000)
            click(center)
        }
        compose.waitForIdle()
        assertEquals(20.0, model.view.width, 0.01)
        assertTrue(model.trace != null)
    }

    @Test
    fun formulas() {
        val model = start()
        // (1 + √2) / x² in a definite integral.
        press("Page f(x)", "Definite integral", "Page 123", "1", "Right", "2", "Right")
        press("1", "Plus", "Square root", "2", "Right")
        // The operand before the cursor becomes the numerator.
        press("Fraction", "x", "Power", "2")
        assertEquals("integrate(1+sqrt(2)/(x^2),x,1,2)", model.editor(Field.Calculator).text)
        screenshot("editor")

        press("Enter")
        waitFor { model.document.history.isNotEmpty() }
        for (line in listOf(
            "[[1,2],[3,4]]^-1", "sum(1/k^2,k,1,inf)", "limit((1+1/n)^n,n,inf)", "solve(x^2-x-1=0,x)",
            "diff(sqrt(x)/(x+1),x)",
        )) model.enter(line)
        compose.runOnUiThread { model.keypadOpen = false }
        screenshot("results")
        assertTrue(model.document.history.none { it.outcome is Outcome.Error })
    }

    @Test
    fun editingFormulas() {
        val model = start()
        val text = { model.editor(Field.Calculator).text }
        press("1", "Fraction", "Enter")
        compose.onNodeWithText("Fill in the empty box").assertExists()
        press("2", "Right", "Plus", "3")
        assertEquals("1/2+3", text())
        press("Delete", "Delete", "Undo")
        assertEquals("the plus is back", "1/2", text().removeSuffix("+"))

        // Touching the left edge puts the cursor before everything.
        compose.runOnUiThread { model.reuse("x^2") }
        compose.onNodeWithContentDescription("Expression")
            .performTouchInput { click(Offset(4f, height / 2f)) }
        press("5")
        assertEquals("5x^2", text())

        // A result goes into the formula.
        compose.runOnUiThread { model.insertResult("a+1") }
        assertEquals("5*(a+1)*x^2", text())

        // Text mode sends exactly what is typed.
        press("Type as text")
        compose.onNodeWithText("5*(a+1)*x^2").performTextInput("0+")
        compose.onNodeWithText("Use the maths keypad").performClick()
        assertTrue(text(), text() in listOf("0+5*(a+1)*x^2", "5*(a+1)*x^20+"))
        press("Hide keypad")
        compose.onNodeWithContentDescription("Page f(x)").assertDoesNotExist()
    }

    @Test
    fun dataAndStatistics() {
        val model = start()
        compose.runOnUiThread { model.openScreen(Screen.Data) }
        // Typing goes down the column.
        for (value in listOf("1", "2", "3")) {
            compose.onNode(hasSetTextAction()).performTextInput(value)
            compose.onNodeWithContentDescription("Next cell").performClick()
        }
        assertEquals(listOf("1", "2", "3"), model.table[0].cells.map { it.typed })
        assertEquals("A4", model.selected.name)

        val data = listOf(1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0).zip(listOf(2.1, 3.9, 6.2, 8.1, 9.7, 12.4, 13.8, 16.3))
        compose.runOnUiThread {
            model.select(At(0, 0))
            model.paste(data.joinToString("\n") { "${it.first}\t${it.second}" })
        }

        // A name from the heading, checked by Giac.
        compose.onNodeWithContentDescription("Column B").performClick()
        compose.onNodeWithText("Name").performTextInput("sin")
        compose.onNodeWithText("Save").performClick()
        compose.onNodeWithText("sin has another meaning", substring = true).assertExists()
        compose.onNodeWithText("Cancel").performClick()
        compose.runOnUiThread { model.setUpColumn(1, "weight", "") }
        waitFor { model.table[1].name == "weight" }
        compose.runOnUiThread { model.setUpColumn(2, "", "weight-2*A") }
        waitFor { model.table.size == 3 }
        assertEquals(8, model.table[2].numbers)
        screenshot("table")

        model.enter("mean(weight)")
        assertEquals("9.0625", model.lastValue())

        compose.onNodeWithContentDescription("Statistics").performClick()
        compose.onNodeWithText("Mean").assertExists()
        // Scrolling to it would only move the row that it is in.
        compose.onAllNodesWithText("weight").onLast().performSemanticsAction(SemanticsActions.OnClick)
        compose.onNodeWithText("Show on the graph").assertExists()
        screenshot("statistics")
        compose.onNodeWithText("Show on the graph").performScrollTo().performClick()
        assertEquals(Screen.Graphs, model.tab)
        assertTrue(model.document.plots.single().fit)
        assertEquals(8, model.document.scatters.single().points.size)
        screenshot("fit")
    }

    @Test
    fun chancesAndTests() {
        val model = start()
        compose.runOnUiThread {
            model.openScreen(Screen.Data)
            model.showStatistics = true
        }
        // Without data, distributions come first.
        compose.onNodeWithText("From").performTextInput("-1.96")
        compose.onNodeWithText("To").performTextReplacement("1,96")
        compose.onNodeWithText("P(-1.96 ≤ X ≤ 1.96) = 0.950004").assertExists()
        screenshot("chance")
        compose.onNodeWithText("Binomial").performScrollTo().performClick()
        compose.onNodeWithText("From").performTextReplacement("")
        compose.onNodeWithText("To").performTextReplacement("3")
        compose.onNodeWithText("P(X ≤ 3) = 0.171875").assertExists()
        screenshot("chance-bars")
        compose.onNodeWithText("Find an interval").performClick()
        compose.onNodeWithText("P(2 ≤ X ≤ 8) = 0.978516").assertExists()

        // Two groups from the table.
        compose.runOnUiThread { model.showStatistics = false }
        compose.runOnUiThread {
            model.paste("5.1\t4.8\n4.9\t5.0\n6.2\t5.1\n5.8\t5.6\n5.5\t5.2\n5.0\t4.7\n6.1\t5.3\n5.7\t5.9")
            model.showStatistics = true
        }
        compose.onNodeWithText("Tests").performClick()
        compose.onNodeWithText("Two means").performClick()
        compose.onNodeWithText("Not enough evidence against the hypothesis at the 5 % level.").assertExists()
        screenshot("test")
        compose.onNodeWithText("Proportion").performScrollTo().performClick()
        compose.onNodeWithText("Successes is missing").assertExists()
        compose.onNodeWithText("Successes").performTextInput("31")
        compose.onNodeWithText("Trials").performTextInput("80")
        compose.onNodeWithText("p = 0.04417").assertExists()
    }

    @Test
    fun stepsOfEquations() {
        val model = start()
        for (line in listOf("3(x-1)=5x+4", "solve(2x^2=8x+4,x)")) {
            model.enter(line)
        }
        model.enter("sqrt(8)")
        assertEquals(listOf(true, true, false), model.document.history.map { it.steps })
        screenshot("steps-buttons")

        compose.runOnUiThread { model.showSteps(model.document.history[0].id) }
        waitFor { model.steps != null }
        compose.onNodeWithText("Subtract 5x from both sides").assertExists()
        compose.onNodeWithText("Check: for x\u00a0=\u00a0−7/2, both sides are −27/2").assertExists()
        screenshot("steps-linear")
        press("Back")
        for (language in listOf(null, Language.French, Language.German)) {
            compose.runOnUiThread { model.changeLanguage(language) }
            compose.runOnUiThread { model.showSteps(model.document.history[1].id) }
            waitFor { model.steps != null }
            screenshot("steps-${language?.code ?: "quadratic"}")
        }
        // Another language closes them, because they were written in the old one.
        compose.runOnUiThread { model.changeLanguage(null) }
        assertEquals(null, model.steps)
        compose.onNodeWithContentDescription("Clear history").assertExists()
    }

    @Test
    fun stepsOfDerivatives() {
        val model = start()
        for (line in listOf("diff(x^2*sin(3x),x)", "diff(x/sqrt(1+x^2),x)", "diff(x^3-5x+2,x)", "diff((x+1)/(x-1),x)", "diff(abs(x),x)")) {
            model.enter(line)
        }
        val history = model.document.history
        assertEquals(listOf(true, true, true, true, false), history.map { it.steps })
        for ((i, name) in listOf("product", "quotient", "sum", "fraction").withIndex()) {
            compose.runOnUiThread { model.showSteps(history[i].id) }
            waitFor { model.steps != null }
            screenshot("derivative-$name")
            press("Back")
        }
        compose.runOnUiThread { model.changeLanguage(Language.French) }
        compose.runOnUiThread { model.showSteps(history[0].id) }
        waitFor { model.steps != null }
        compose.onNodeWithText("Dérivée").assertExists()
        screenshot("derivative-fr")
    }

    @Test
    fun stepsOfIntegrals() {
        val model = start()
        for (line in listOf("integrate(x*e^x,x)", "integrate(x*sqrt(x^2+1),x)", "integrate(x^2-x,x,-1,2)", "integrate(1/x,x,-1,1)")) {
            model.enter(line)
        }
        val history = model.document.history
        // The last one has no value, so it must not have steps either.
        assertEquals(listOf(true, true, true, false), history.map { it.steps })
        assertEquals(listOf(true, true, true, false), history.map { it.warning == null })
        compose.onNodeWithText("Careful: the function has a pole at x = 0", substring = true).assertExists()
        screenshot("integral-pole")
        for ((i, name) in listOf("parts", "substitution", "definite").withIndex()) {
            compose.runOnUiThread { model.showSteps(history[i].id) }
            waitFor { model.steps != null }
            screenshot("integral-$name")
            press("Back")
        }
        compose.runOnUiThread { model.changeLanguage(Language.French) }
        compose.runOnUiThread { model.showSteps(history[0].id) }
        waitFor { model.steps != null }
        screenshot("integral-fr")
    }

    @Test
    fun finance() {
        val model = start()
        press("Data")
        press("Finance")
        // The loan it starts with: 200 000 at 3.5 % for 20 years.
        compose.onNodeWithText("1\u00a0159.92").assertExists()
        screenshot("loan")
        compose.onNodeWithText("Show every payment").performScrollTo()
        screenshot("loan-result")
        compose.onNodeWithText("Show every payment").performClick()
        compose.waitForIdle()
        compose.onNodeWithText("By payment").performClick()
        compose.onNodeWithText("583.33").assertExists()
        screenshot("loan-table")
        press("Back")

        // Paying more, as 100 a month and then 5,000 once.
        compose.onNode(hasText("More with every payment") and hasSetTextAction()).performScrollTo().performTextInput("100")
        compose.onNodeWithText("214 instead of 240").assertExists()
        compose.onNodeWithText("Interest saved").performScrollTo()
        screenshot("loan-extra")
        compose.runOnUiThread { model.extra = Extra(once = "5,000", at = "300") }
        compose.onNodeWithText("The payment number has to be a whole number from 1 to 240").assertExists()
        compose.runOnUiThread { model.extra = Extra() }

        compose.onNodeWithText("Two loans").performSemanticsAction(SemanticsActions.OnClick)
        compose.onNodeWithText("Loan B costs", substring = true).performScrollTo()
        screenshot("two-loans")
        compose.onAllNodesWithText("Loan").onFirst().performSemanticsAction(SemanticsActions.OnClick)

        compose.runOnUiThread {
            val values = model.loan.values + (Unknown.Payment to "500")
            model.loan = model.loan.copy(unknown = Unknown.Count, values = values)
        }
        compose.onNodeWithText("With this payment the loan is never paid back").assertExists()
        compose.onNode(hasText("Payment") and hasSetTextAction()).performTextReplacement("1 500")
        compose.onNodeWithText("170 payments, of which the last is only", substring = true).assertExists()

        compose.onNodeWithText("Savings").performScrollTo().performClick()
        screenshot("savings")
        compose.onNodeWithText("Interest rates").performScrollTo().performClick()
        compose.onNodeWithText("5.11619 %").assertExists()
        screenshot("rates")
        compose.onNodeWithText("Cash flows").performScrollTo().performClick()
        compose.onNodeWithText("Type some numbers in the table first.").assertExists()
        compose.runOnUiThread { model.paste("-1000\n300\n420\n\n680") }
        compose.onNodeWithText("13.50459 %").assertExists()
        screenshot("cash-flows")
        press("Back to the table")
        compose.onNodeWithContentDescription("Undo").assertExists()
    }

    private fun name(model: AppViewModel, vararg names: String) = names.forEachIndexed { i, name ->
        compose.runOnUiThread { model.setUpColumn(i, name, "") }
        waitFor { model.table[i].name == name }
    }

    @Test
    fun columnsSideBySide() {
        val model = start()
        press("Data")
        compose.runOnUiThread {
            val rows = List(40) { k -> "${9 + (k * k) % 11}\t${if (k % 2 == 0) 5 + k % 7 else 15 + k % 5}\t${if (k < 8) "${8 + k}" else ""}" }
            model.paste(rows.joinToString("\n"))
        }
        name(model, "morning", "evening", "late")
        compose.runOnUiThread { model.showStatistics = true }
        compose.onNodeWithText("Compare").performClick()
        compose.onNodeWithContentDescription("morning: median", substring = true).assertExists()
        screenshot("boxes")
        compose.onNodeWithText("Violin").performClick()
        screenshot("violins")
        val boxes = model.boxes(listOf(0, 1, 2))
        assertEquals(listOf(true, true, false), boxes.map { it.violin != null })
        // One of them taken away. Its name is on the chip and in the list below.
        compose.onAllNodesWithText("late").onFirst().performClick()
        compose.onNodeWithContentDescription("late: median", substring = true).assertDoesNotExist()
    }

    @Test
    fun curvesPredict() {
        val model = start()
        press("Data")
        // Average temperatures of a year, by month.
        val year = listOf(-1.1, -0.9, 2.3, 7.1, 12.2, 15.6, 17.9, 17.0, 13.2, 8.4, 4.1, 0.8)
        compose.runOnUiThread { model.paste(year.withIndex().joinToString("\n") { "${it.index + 1}\t${it.value}" }) }
        name(model, "month", "temperature")
        compose.runOnUiThread { model.showStatistics = true }
        compose.onAllNodesWithText("temperature").onLast().performSemanticsAction(SemanticsActions.OnClick)
        compose.onNodeWithText("Sine").performSemanticsAction(SemanticsActions.OnClick)
        compose.onNode(hasText("x") and hasSetTextAction()).performScrollTo().performTextInput("14")
        compose.onNode(hasText("y") and hasSetTextAction()).performTextInput("10")
        compose.onNodeWithText("y at x = 14").assertExists()
        compose.onNodeWithText("This goes beyond the data", substring = true).assertExists()
        compose.onNodeWithText("How far each point", substring = true).performScrollTo()
        screenshot("residuals")
        assertTrue(model.compare(0, 1, Model.Sine).r2!!.toDouble() > 0.99)
        compose.runOnUiThread { model.showData(0, 1, Model.Sine) }
        screenshot("sine-fit")
    }

    @Test
    fun barsOfAnyWidth() {
        val model = start()
        press("Data")
        compose.runOnUiThread {
            model.paste(List(60) { k -> "${20 + (k * k * 7) % 61}" }.joinToString("\n"))
            model.showStatistics = true
        }
        compose.onNode(hasText("Bar width") and hasSetTextAction()).performTextInput("5")
        screenshot("bar-width")
        assertEquals(5.0, model.statistics(0, null, "5").value!!.histogram.width, 0.0)
        compose.onNode(hasText("Bar width") and hasSetTextAction()).performTextReplacement("0")
        compose.onNodeWithText("The bar width has to be above 0").assertExists()
    }

    @Test
    fun valuesWithCounts() {
        val model = start()
        press("Data")
        compose.runOnUiThread {
            model.paste("1\t2\n2\t5\n3\t9\n4\t4")
        }
        name(model, "mark", "pupils")
        compose.runOnUiThread { model.showStatistics = true }
        compose.onAllNodesWithText("pupils")[1].performClick()
        compose.onNodeWithText("2.75").assertExists()
        screenshot("counted")
        compose.runOnUiThread {
            model.showStatistics = false
            model.paste("1\t2\n2\t5.5")
        }
        assertTrue(model.statistics(0, 1).problem!!.startsWith("B2 has to be a whole number"))
    }

    @Test
    fun tableMistakesAreExplained() {
        val model = start()
        compose.runOnUiThread {
            model.openScreen(Screen.Data)
            model.cellText = "=A1+1"
            model.nextCell()
            model.select(At(0, 0))
        }
        compose.onNodeWithText("A1: Refers to itself").assertExists()
        compose.runOnUiThread {
            model.clearTable()
            model.undoTable()
        }
        assertEquals("=A1+1", model.table[0].cells[0].typed)
    }

    /** Lets the background drawing finish, and the pause before full quality. */
    private fun settleDrawing() = repeat(8) {
        compose.mainClock.advanceTimeBy(100)
        Thread.sleep(150)
        shadowOf(Looper.getMainLooper()).idle()
        compose.waitForIdle()
    }

    @Test
    fun surfaces() {
        val model = start()
        model.enter("a:=1")
        model.enter("h(x,y):=a*sin(x)*cos(y)")
        compose.onNodeWithContentDescription("Plot h(x,y)").performClick()
        assertTrue(model.solid)
        compose.onNodeWithContentDescription("3D graph of h(x,y)").assertExists()

        compose.onNodeWithContentDescription("z =").performClick()
        press("x", "Fraction", "5", "Right", "Minus", "y", "Fraction", "5")
        assertEquals("x/5-(y/5)", model.editor(Field.Surface).text)
        press("Enter", "Hide keypad")
        assertEquals(2, model.document.plots.count { it.surface })
        assertEquals("a", model.document.surfaceSliders.single().name)

        val graph = compose.onNodeWithContentDescription("3D graph of", substring = true)
        val before = model.view3
        graph.performTouchInput { swipe(center, center + Offset(width / 4f, 0f), 200) }
        compose.waitForIdle()
        assertEquals("a quarter of the width is an eighth of a turn", Math.PI / 4, model.view3.yaw - before.yaw, 0.02)
        graph.performTouchInput {
            down(0, center - Offset(100f, 0f))
            down(1, center + Offset(100f, 0f))
            moveTo(0, center - Offset(200f, 0f))
            moveTo(1, center + Offset(200f, 0f))
            up(0)
            up(1)
        }
        compose.waitForIdle()
        assertEquals("zooming in halves the region", 5.0, model.view3.xmax - model.view3.xmin, 0.3)

        compose.onNodeWithContentDescription("Reset view").performClick()
        graph.performTouchInput { click(center) }
        compose.waitForIdle()
        assertTrue(model.surfacePoint != null)
        settleDrawing()
        screenshot("surfaces")
        val wide = model.view3.xmax - model.view3.xmin
        graph.performTouchInput {
            advanceEventTime(1_000)
            doubleClick(center)
        }
        compose.waitForIdle()
        assertEquals("a double tap zooms in", wide / 2, model.view3.xmax - model.view3.xmin, 0.01)

        compose.onNodeWithContentDescription("Flat graphs").performClick()
        compose.onNodeWithContentDescription("Empty graph").assertExists()
    }

    /** Taps points of the plane on the drawing. */
    private fun tapPlane(model: AppViewModel, vararg at: Pair<Double, Double>) {
        for ((x, y) in at) {
            val v = model.geometry.view
            compose.onNodeWithContentDescription("rawing", substring = true).performTouchInput {
                click(
                    Offset(
                        ((x - v.xmin) / v.width * width).toFloat(),
                        ((v.ymax - y) / v.height * height).toFloat(),
                    ),
                )
            }
            compose.waitForIdle()
        }
    }

    private fun tool(name: String) = compose.onNodeWithContentDescription(name).performClick()

    @Test
    fun geometry() {
        val model = start()
        compose.runOnUiThread { model.openScreen(Screen.Geometry) }
        compose.onNodeWithContentDescription("Empty drawing").assertExists()
        // A right angle in a semicircle.
        tool("Segment")
        compose.onNodeWithText("Segment: Tap the first point").assertExists()
        tapPlane(model, -6.0 to 0.0, 6.0 to 0.0)
        tool("Midpoint")
        tapPlane(model, 3.0 to 0.0)
        tool("Circle")
        tapPlane(model, 0.0 to 0.0, 6.0 to 0.0)
        tool("Polygon")
        tapPlane(model, -6.0 to 0.0, 6.0 to 0.0, 2.0 to 5.6569, -6.0 to 0.0)
        tool("Angle")
        tapPlane(model, -6.0 to 0.0, 2.0 to 5.6569, 6.0 to 0.0)
        tool("Measure")
        tapPlane(model, 1.0 to 2.0, 0.0 to -6.0)
        val texts = { model.geometry.objects.map { it.text } }
        assertTrue("${texts()}", "90°" in texts())
        assertTrue("${texts()}", "r = 6\narea = 113.1" in texts())

        // The corner slides on the circle, and the angle stays right.
        val corner = { model.geometry.objects.first { it.name == "D" }.points[0] }
        val before = corner()
        val v = model.geometry.view
        compose.onNodeWithContentDescription("Drawing", substring = true).performTouchInput {
            val from = Offset(
                ((before.first - v.xmin) / v.width * width).toFloat(),
                ((v.ymax - before.second) / v.height * height).toFloat(),
            )
            swipe(from, from - Offset(width * 0.25f, 0f), 300)
        }
        compose.waitForIdle()
        assertTrue("${corner()}", corner().first < before.first - 3)
        val circle = model.geometry.objects.first { it.radius > 0 }
        val (x, y) = circle.points[0]
        assertEquals(circle.radius, kotlin.math.hypot(corner().first - x, corner().second - y), 1e-9)
        assertTrue("${texts()}", "90°" in texts())
        // A label can be moved out of the way.
        val label = { model.geometry.objects.first { it.text.startsWith("area") }.label!! }
        val (left, top) = label()
        compose.onNodeWithContentDescription("Drawing", substring = true).performTouchInput {
            val from = Offset(
                ((left - v.xmin) / v.width * width).toFloat(),
                ((v.ymax - top) / v.height * height).toFloat(),
            )
            swipe(from, from + Offset(width * 0.05f, height * 0.42f), 300)
        }
        compose.waitForIdle()
        assertTrue("${label()}", label().second < top - 8)
        tool("Move")
        screenshot("geometry")
        val wide = model.geometry.view.width
        val drawing = compose.onNodeWithContentDescription("Drawing", substring = true)
        drawing.performTouchInput { doubleClick(center) }
        compose.waitForIdle()
        assertEquals("a double tap zooms in", wide / 2, model.geometry.view.width, 0.01)
        tool("Point")
        drawing.performTouchInput { doubleClick(center) }
        compose.waitForIdle()
        assertEquals("but not while drawing", wide / 2, model.geometry.view.width, 0.01)

        compose.onNodeWithContentDescription("Clear all").performClick()
        assertTrue(model.geometry.objects.isEmpty())
        compose.onNodeWithContentDescription("Redo").assertIsNotEnabled()
        compose.onNodeWithContentDescription("Undo").performClick()
        assertTrue("90°" in texts())
        compose.onNodeWithContentDescription("Redo").performClick()
        assertTrue(model.geometry.objects.isEmpty())
        compose.onNodeWithContentDescription("Undo").performClick()
        screenshot("geometry-redo")
    }

    @Test
    fun transformations() {
        val model = start()
        compose.runOnUiThread { model.openScreen(Screen.Geometry) }
        val points = { model.geometry.objects.filter { it.kind == DrawnKind.Point }.associate { it.name to it.points[0] } }
        fun near(x: Double, y: Double, name: String) {
            val (a, b) = points().getValue(name)
            assertEquals("$name: ${points()}", x, a, 0.05)
            assertEquals("$name: ${points()}", y, b, 0.05)
        }
        tool("Polygon")
        tapPlane(model, 2.0 to 2.0, 7.0 to 2.0, 3.0 to 7.0, 2.0 to 2.0)
        tool("Line")
        tapPlane(model, 0.0 to 9.0, 0.0 to -9.0)
        tool("Reflect")
        compose.onNodeWithText("Reflect: Tap a point, a line, a circle or a polygon").assertExists()
        tapPlane(model, 4.0 to 4.0)
        compose.onNodeWithText("Reflect: Now tap the mirror line").assertExists()
        tapPlane(model, 0.0 to -4.0)
        near(-7.0, 2.0, "B′")

        // Turned around a new point. The dialog isn't opened by hand here:
        // the text field in it would keep the test waiting.
        compose.runOnUiThread {
            model.chooseTool(GeometryTool.Rotate)
            model.tapGeometry(Touch(4.0, 4.0, 0.5, 0.0))
            model.tapGeometry(Touch(4.0, 0.0, 0.5, 0.0))
            assertEquals("90", model.amount!!.label)
            assertTrue(model.amount!!.isAngle)
            model.setAmount("oops(")
            assertTrue(model.amountError != null)
            model.setAmount("360/2")
            assertEquals(null, model.amount)
        }
        compose.waitForIdle()
        near(1.0, -2.0, "B″")
        // A tap on the image asks again.
        compose.runOnUiThread {
            model.chooseTool(GeometryTool.Move)
            model.tapGeometry(Touch(4.0, -4.0, 0.2, 0.0))
            assertEquals("180", model.amount!!.label)
            model.closeAmount()
        }
        compose.waitForIdle()
        screenshot("transformations")

        // An ellipse: a point on a circle, brought closer to its diameter.
        compose.onNodeWithContentDescription("Clear all").performClick()
        tool("Circle")
        tapPlane(model, 0.0 to 0.0, 6.0 to 0.0)
        tool("Line")
        tapPlane(model, 0.0 to 0.0, 6.0 to 0.0)
        tool("Point")
        tapPlane(model, 3.6 to 4.8)
        tool("Perpendicular")
        tapPlane(model, 3.6 to 4.8, -3.0 to 0.0)
        tool("Point")
        tapPlane(model, 3.6 to 0.0)
        tool("Midpoint")
        tapPlane(model, 3.6 to 4.8, 3.6 to 0.0)
        tool("Path of a point")
        tapPlane(model, 3.6 to 2.4, 3.6 to 4.8)
        val path = model.geometry.objects.single { it.kind == DrawnKind.Path }
        assertTrue(path.pieces.isNotEmpty())
        for (piece in path.pieces) for (i in piece.indices step 2) {
            val r = model.geometry.objects.first { it.kind == DrawnKind.Circle }.radius
            assertEquals(1.0, (piece[i] * piece[i] + 4 * piece[i + 1] * piece[i + 1]) / (r * r), 0.02)
        }
        compose.onNodeWithContentDescription("Path of E while C moves", substring = true).assertExists()
        tool("Move")
        screenshot("locus")
    }

    @Test
    fun sliders_play() {
        val model = start()
        compose.runOnUiThread {
            model.setVariable("a", 2.0)
            model.openScreen(Screen.Graphs)
            model.addPlot("a*sin(x)")
        }
        compose.waitForIdle()
        val value = { model.document.sliders.single { it.name == "a" }.value }
        val first = value()
        compose.onNodeWithContentDescription("Play a").performScrollTo()
        compose.mainClock.autoAdvance = false
        // Frames don't come by themselves now, nor does anything else.
        fun wait(milliseconds: Long) = repeat((milliseconds / 50).toInt()) {
            compose.mainClock.advanceTimeBy(50)
            compose.waitForIdle()
        }
        compose.onNodeWithContentDescription("Play a").performClick()
        wait(100)
        compose.onNodeWithContentDescription("Stop a").assertExists()
        val seen = mutableListOf(first)
        repeat(12) {
            wait(500)
            seen += value()
        }
        assertTrue("$seen", seen.distinct().size > 6)
        assertTrue("both ways: $seen", seen.zipWithNext().any { (a, b) -> b > a } && seen.zipWithNext().any { (a, b) -> b < a })
        assertTrue("$seen", seen.all { it in -10.0..10.0 })
        compose.onNodeWithContentDescription("Stop a").performClick()
        wait(100)
        val last = value()
        wait(2000)
        assertEquals(last, value(), 0.0)
        compose.mainClock.autoAdvance = true
        compose.onNodeWithContentDescription("Play a").assertExists()
        screenshot("sliders-play")
    }

    /** What the notes say, from top to bottom. */
    private fun AppViewModel.noted() = notes.items.map { n ->
        when (val o = n.formula?.entry?.outcome) {
            null -> n.text
            is Outcome.Value -> o.exact
            is Outcome.Error -> "error"
            else -> "-"
        }
    }

    private fun AppViewModel.note(formula: String) {
        compose.runOnUiThread {
            press(Field.Notes, Edit.set(formula))
            enter(Field.Notes)
        }
        waitFor { notes.items.none { it.formula?.entry?.stale == true } }
    }

    private fun AppViewModel.write(text: String, title: Boolean = false) = compose.runOnUiThread {
        addText()
        val id = selectedNote!!
        writeNote(id, text)
        if (title) makeTitle(id, true)
        leaveNote()
    }

    @Test
    fun notes() {
        val model = start()
        press("Notes")
        screenshot("notes-empty")
        model.write("How long does a ball fall?", title = true)
        model.write("It is dropped from the height h. Without air, only gravity counts:\n- the speed grows evenly\n- the mass doesn't matter")
        model.note("h:=20")
        model.note("f(t):=h-5*t^2")
        model.write("It reaches the ground when the height is 0:")
        model.note("solve(f(t)=0,t)")
        model.note("t0:=sqrt(h/5)")
        model.write("The speed at that moment, in metres per second:")
        model.note("10*t0")
        assertEquals(listOf("20", "-", "[-2,2]", "2"), model.noted().filterIndexed { i, _ -> i in listOf(2, 3, 5, 6) })
        compose.runOnUiThread { model.keypadOpen = false }
        compose.onNodeWithText("How long does a ball fall?").assertExists()
        screenshot("notes")

        // Changed on the graph's slider, and everything follows.
        compose.runOnUiThread { model.setVariable("h", 45.0) }
        waitFor { model.noted()[5] == "[-3,3]" && model.noted()[6] == "3" }
        assertEquals("Now h = 45", model.notes.items[2].formula!!.changed)
        // A definition is made again also while nobody looks at the notes.
        compose.runOnUiThread {
            model.openScreen(Screen.Calculator)
            model.setVariable("h", 80.0)
        }
        waitFor { model.document.definitions.any { it.text == "t0:=4" } }
        press("Notes")
        waitFor { model.noted()[5] == "[-4,4]" }

        // Tap a formula to correct it.
        compose.onAllNodesWithContentDescription("h:=20").onLast().performClick()
        assertTrue(model.keypadOpen)
        assertEquals("h:=20", model.editor(Field.Notes).text)
        screenshot("notes-editing")
        press("Hide keypad", "Move down", "Move up", "Delete the note")
        assertEquals(8, model.notes.items.size)
        press("Undo")
        assertEquals(9, model.notes.items.size)

        // Steps unfold on the page, and follow as well.
        compose.onAllNodesWithContentDescription("Show the steps").onFirst().performScrollTo().performClick()
        val steps = { model.notes.items[5].formula!!.let { model.workedNotes[it.worked]?.getOrNull() } }
        waitFor { steps() != null }
        val first = steps()!!.steps
        compose.runOnUiThread { model.setVariable("h", 20.0) }
        waitFor { model.noted()[5] == "[-2,2]" && steps()?.steps.let { it != null && it != first } }
        compose.onNodeWithContentDescription("Hide the steps").performScrollTo().assertIsDisplayed()
        screenshot("notes-steps")

        val sheet = Sheet(compose.activity).apply { notesSheet(model) }
        val file = sheet.write(File("build/screenshots", "sheet-notes.png"), false, androidx.compose.ui.graphics.Color.White)
        assertTrue(file.length() > 5_000)
    }

    /** Words that need two lines make all buttons of a row higher, not only their own. */
    @Test
    @Config(sdk = [36], qualifiers = "w360dp-h740dp-xhdpi", fontScale = 1.3f)
    fun toggleButtonsHaveOneHeight() {
        val words = listOf("Comme le téléphone", "Clair", "Sombre")
        compose.activity.setContent {
            androidx.compose.foundation.layout.Column {
                Toggle(words, words[0], { it }, {})
                Toggle(listOf("A", "B"), "A", { it }, {})
            }
        }
        compose.waitForIdle()
        fun height(word: String) = compose.onNodeWithText(word).fetchSemanticsNode().size.height
        assertEquals(words.map { height(words[0]) }, words.map(::height))
        assertTrue("two lines: ${height("Clair")}, one: ${height("A")}", height("Clair") > height("A"))
        screenshot("toggle")
    }

    @Test
    fun fromTheCalculatorToNotes() {
        val model = start()
        model.enter("2/6+1/4")
        model.enter("x^2-5x+6=0")
        model.enter("solve(x^2-5x+6=0,x)")
        compose.onAllNodesWithContentDescription("Add to the notes").onFirst().performScrollTo().performClick()
        assertEquals(1, model.notes.items.size)
        compose.onNodeWithContentDescription("In the notes: open them").assertExists()
        screenshot("to-notes")
        // With its steps, from the page that shows them.
        val solved = model.document.history.last().id
        compose.runOnUiThread { model.showSteps(solved) }
        waitFor { model.steps != null }
        press("Add to the notes", "In the notes: open them")
        assertEquals(Screen.Notes, model.tab)
        waitFor { model.workedNotes.isNotEmpty() }
        assertEquals(listOf("7/12", "[2,3]"), model.noted())
        screenshot("notes-with-steps")
        press("Undo", "Undo", "Calculator")
        // Deleted there, so it can be added again.
        compose.runOnUiThread { model.steps = null }
        compose.onNodeWithContentDescription("In the notes: open them").assertDoesNotExist()
    }

    @Test
    fun documentsFromTheSettingsIcon() {
        val model = start()
        model.enter("1+1")
        val first = model.openDocument.name
        compose.onNodeWithContentDescription("Settings").performTouchInput { longClick() }
        compose.onNodeWithText("New document").performClick()
        compose.waitForIdle()
        assertEquals(2, model.documents.size)
        assertEquals(0, model.document.history.size)
        compose.onNodeWithContentDescription("Settings").performTouchInput { longClick() }
        screenshot("document-menu")
        compose.onNodeWithText(first).performClick()
        compose.waitForIdle()
        assertEquals(1, model.document.history.size)
        // A tap still opens the settings.
        press("Settings")
        assertTrue(model.showSettings)
    }

    @Test
    fun picturesInNotes() {
        val model = start()
        press("Notes", "Add the graph")
        compose.onNodeWithText("There is nothing to add yet: draw it in Graphs first").assertExists()
        press("Graphs")
        compose.runOnUiThread {
            model.setVariable("a", 1.0)
            listOf("a*x^2-4", "diff(x^2+x,x)").forEach { assertTrue(model.addPlot(it)) }
            model.toggleFeatures(FeatureKind.Intersections)
        }
        compose.waitForIdle()
        press("Geometry")
        tool("Polygon")
        tapPlane(model, -5.0 to -2.0, 5.0 to -2.0, 1.0 to 4.0, -5.0 to -2.0)
        tool("Angle")
        tapPlane(model, 5.0 to -2.0, -5.0 to -2.0, 1.0 to 4.0)

        press("Notes")
        model.write("Where do they meet?", title = true)
        press("Add the graph")
        val graph = { model.notes.items[1].graph!! }
        // The derivative comes from Giac.
        waitFor { graph().plots.none { it.needsCas } }
        assertEquals(0.8, graph().ratio, 1e-9)
        assertEquals(2, graph().features.size)
        screenshot("notes-graph-chosen")
        press("Lower")
        assertTrue(graph().ratio < 0.7)
        press("Done")
        model.write("The line crosses the parabola twice. Now a triangle:")
        press("Add the drawing", "Done")
        compose.onAllNodesWithContentDescription("Drawing: ", substring = true).onLast().performScrollTo().assertIsDisplayed()
        screenshot("notes-pictures")

        // The graph follows, and Graphs itself can show something else.
        val before = graph().features
        compose.runOnUiThread {
            model.document.plots.forEach { model.deletePlot(it.id) }
            model.setVariable("a", 0.5)
        }
        compose.waitForIdle()
        assertEquals(2, graph().plots.size)
        assertTrue(graph().features != before)
        compose.onNodeWithContentDescription("Graph of a*x^2-4", substring = true).performScrollTo().performClick()
        press("Open in Graphs")
        assertEquals(Screen.Graphs, model.tab)
        assertEquals(2, model.document.plots.count { it.visible })
        val equal = model.view.width / model.graphSize.width - model.view.height / model.graphSize.height
        assertEquals("circles are round", 0.0, equal, 1e-3)

        // An area and a tangent come along, and go back.
        compose.runOnUiThread {
            model.toggleFeatures(FeatureKind.Area)
            val (below, above) = model.curves.map { it.id }
            model.chooseArea(above, below)
        }
        press("Notes")
        press("Add the graph")
        waitFor { model.notes.items.last().graph?.area?.size != null }
        assertEquals(model.area!!.size, model.notes.items.last().graph!!.area!!.size)
        press("Done", "Graphs")
        compose.runOnUiThread { model.toggleFeatures(FeatureKind.Tangent) }
        press("Notes", "Add the graph")
        val last = model.notes.items.last()
        assertEquals(model.tangent!!.text, last.graph!!.tangent!!.line.text)
        assertEquals(null, last.graph!!.area)
        press("Done")
        screenshot("notes-area")
        compose.runOnUiThread {
            model.toggleFeatures(FeatureKind.Tangent)
            model.openPicture(model.notes.items[model.notes.items.size - 2])
            assertEquals(FeatureKind.Area, model.featureKind)
            assertTrue(model.area?.size != null)
            model.openPicture(last)
            assertEquals(last.graph!!.tangent!!.line.text, model.tangent?.text)
        }
        press("Notes")
        val sheet = Sheet(compose.activity).apply { notesSheet(model) }
        sheet.write(File("build/screenshots", "sheet-pictures.png"), false, androidx.compose.ui.graphics.Color.White)
        press("Undo", "Undo", "Undo", "Undo")
        assertEquals("the title and the graph", 2, model.notes.items.size)
    }

    @Test
    fun writingInNotes() {
        val model = start()
        press("Notes")
        compose.onNodeWithContentDescription("Add text").performClick()
        compose.onNodeWithContentDescription("Text").performTextInput("First")
        assertEquals(listOf("First"), model.noted())
        press("Add text below")
        // Nothing was written there, so nothing stays.
        press("Done")
        assertEquals(listOf("First"), model.noted())
        compose.onNodeWithText("First").performClick()
        press("Title")
        assertTrue(model.notes.items[0].title)
        press("Add a formula below")
        model.note("1+1")
        model.note("2+2")
        assertEquals(listOf("First", "2", "4"), model.noted())
        press("Hide keypad", "Undo", "Undo", "Undo")
        assertFalse(model.notes.items[0].title)
        press("Undo")
        assertEquals(emptyList<String>(), model.noted())
        press("Redo", "Redo", "Redo", "Redo")
        waitFor { model.noted() == listOf("First", "2", "4") }
    }

    private fun AppViewModel.printed() =
        console.output.joinToString("\n") { if (it is Output.Line) it.text else "[picture]" }

    private fun AppViewModel.runCode(source: String) {
        compose.runOnUiThread { changeCode(TextFieldValue(source)) }
        compose.onNodeWithContentDescription("Run").performClick()
        waitFor { !scriptRunning || scriptWaits }
    }

    @Test
    fun python() {
        val app = ApplicationProvider.getApplicationContext<Application>()
        val model = AppViewModel(app, DirectCas(), DirectPython())
        compose.setContent { App(model) }
        compose.runOnUiThread { model.openScreen(Screen.Python) }
        compose.onNodeWithContentDescription("Run").performClick()
        waitFor { !model.scriptRunning }
        assertEquals("1 squared is 1\n2 squared is 4\n3 squared is 9\n[picture]", model.printed())
        compose.onNodeWithContentDescription("Picture with 400 points").assertIsDisplayed()
        screenshot("python")

        // The calculator's variables, both ways, and a question.
        model.enter("a:=7")
        model.runCode("from mathelier import *\nn = int(input('How many? '))\nput('b', get('a') * n)\nprint('stored')")
        assertTrue(model.scriptWaits)
        compose.onNodeWithContentDescription("Answer").performTextInput("6")
        compose.onNodeWithContentDescription("Send").performClick()
        waitFor { !model.scriptRunning }
        assertEquals("How many? 6\nstored", model.printed())
        model.enter("b/2")
        assertEquals("21", model.lastValue())

        // Lines after the script know its variables.
        compose.runOnUiThread { model.consoleLine = "n + 1" }
        compose.onNodeWithContentDescription("Send").performClick()
        waitFor { !model.scriptRunning }
        assertEquals("How many? 6\nstored\n>>> n + 1\n7", model.printed())

        // Mistakes point to their line.
        model.runCode("def f(x):\n    return 1 / x\n\nprint(f(2))\nprint(f(0))")
        assertEquals("0.5\nZeroDivisionError: division by zero\n  line 2, in f\n  line 5", model.printed())
        assertEquals(2, model.failedLine)
        screenshot("python-error")

        // Only the end of a long output is kept.
        model.runCode("for i in range(20000): print(i)")
        assertEquals(1000, model.console.output.size)
        assertTrue(model.printed().endsWith("19998\n19999"))

        // Other scripts can be imported.
        compose.runOnUiThread {
            model.newScript()
            assertTrue(!model.renameScript("two words"))
            assertTrue(model.renameScript("tools"))
            model.changeCode(TextFieldValue("k = 5"))
            model.openScript("main")
        }
        model.runCode("import tools\nprint(tools.k)")
        assertEquals("5", model.printed())
    }

    @Test
    fun codeEditor() {
        fun typed(before: String, key: String): String {
            val old = TextFieldValue(before, TextRange(before.length))
            val text = if (key == "\b") before.dropLast(1) else before + key
            return afterTyping(old, TextFieldValue(text, TextRange(text.length))).text
        }
        assertEquals("if x:\n    ", typed("if x:", "\n"))
        assertEquals("if x:  # why\n    ", typed("if x:  # why", "\n"))
        assertEquals("  a = 1\n  ", typed("  a = 1", "\n"))
        assertEquals("    return x\n", typed("    return x", "\n"))
        assertEquals("    ", typed("        ", "\b"))
        assertEquals("a   ", typed("a    ", "\b"))
        assertEquals("ab", typed("a", "b"))

        val source = "def f(x): # if\n  return 'in' + \"\"\"a\nb\"\"\" + str(x1 + 2.5e3)"
        val found = pythonTokens(source).map { (range, token) -> source.substring(range) to token }
        assertEquals(
            listOf(
                "def" to Token.Keyword, "# if" to Token.Comment, "return" to Token.Keyword,
                "'in'" to Token.Text, "\"\"\"a\nb\"\"\"" to Token.Text, "2.5e3" to Token.Number,
            ),
            found,
        )

        val model = start()
        compose.runOnUiThread { model.openScreen(Screen.Python) }
        val first = model.code.text
        compose.runOnUiThread { for (c in "x = 1") model.changeCode(model.code.insert("$c")) }
        assertEquals("x = 1$first", model.code.text)
        repeat(8) { compose.runOnUiThread { model.undoCode() } }
        assertEquals(first, model.code.text)
    }

    /** Work from before there were several documents opens as it was. */
    @Test
    fun olderWorkStays() {
        val folder = ApplicationProvider.getApplicationContext<Application>().filesDir
        fun document(input: String): String = Core().run {
            commit(input, """{"Ok":{"exact":"${input.substringAfter(":=")}","approx":null}}""")
            save().also { close() }
        }
        val now = document("now:=1")
        val before = document("before:=2")
        File(folder, "document.json").writeText(now)
        File(folder, "previous.json").writeText(before)
        val model = start()
        assertEquals(listOf("Document 1", "Previous document"), model.documents.map { it.name })
        assertEquals("Document 1", model.openDocument.name)
        assertEquals(listOf("now"), model.document.definitions.map { it.name })
        compose.runOnUiThread { model.openDocument(model.documents[1].id) }
        assertEquals(listOf("before"), model.document.definitions.map { it.name })
        val kept = Core().run {
            load(File(folder, "document.json").readText())
            snapshot().definitions.also { close() }
        }
        assertEquals(listOf("now:=1"), kept.map { it.text })
    }

    @Test
    fun severalDocuments() {
        val folder = ApplicationProvider.getApplicationContext<Application>().filesDir
        val model = start()
        model.enter("a:=1")
        compose.runOnUiThread {
            model.renameDocument(model.openDocument.id, "  Physics\n")
            model.newDocument()
            model.renameDocument(model.openDocument.id, "Algebra, chapter 3")
        }
        model.enter("a:=2")
        compose.onNodeWithContentDescription("Settings").performClick()
        compose.onNodeWithText("Algebra, chapter 3").performClick()
        compose.onNodeWithContentDescription("Copy Physics").performClick()
        assertEquals(listOf("Physics", "Physics (copy)", "Algebra, chapter 3"), model.documents.map { it.name })
        screenshot("documents")

        // Opening one goes back to the calculator.
        compose.onNodeWithText("Physics (copy)").performClick()
        compose.onNodeWithContentDescription("Angles in radians").assertExists()
        fun a() = model.document.definitions.single().text
        assertEquals("a:=1", a())
        model.enter("a:=3")

        // Everything is as it was after a restart, even without the list.
        fun restarted() = Documents(folder).run { all.map { it.name } to open.name }
        compose.runOnUiThread { model.save() }
        assertEquals(listOf("Physics", "Physics (copy)", "Algebra, chapter 3") to "Physics (copy)", restarted())
        val list = File(folder, "documents.json")
        val good = list.readText()
        for (bad in listOf("", "{", "[]", "{\"items\":[1,{\"id\":\"../x\",\"name\":\"n\"}],\"open\":\"d9\"}")) {
            list.writeText(bad)
            assertEquals(bad, listOf("Document 1", "Document 2", "Document 3") to "Document 1", restarted())
        }
        list.writeText(good)

        // Deleting the open one opens the next. It can be brought back.
        compose.onNodeWithContentDescription("Settings").performClick()
        compose.onNodeWithText("Physics (copy)").performClick()
        compose.onNodeWithContentDescription("Delete Physics (copy)").performClick()
        assertEquals("Algebra, chapter 3", model.openDocument.name)
        assertEquals("a:=2", a())
        assertEquals(listOf("Physics", "Algebra, chapter 3"), restarted().first)
        compose.onNodeWithText("Bring back Physics (copy)").performClick()
        compose.onNodeWithText("Physics (copy)").performClick()
        assertEquals("a:=3", a())

        // A damaged file changes nothing.
        val physics = model.documents.first()
        File(folder, "document.json").writeText("{")
        compose.runOnUiThread { model.openDocument(physics.id) }
        assertTrue(model.fileMessage!!.failed)
        assertEquals("a:=3", a())

        // The damaged one isn't in the way, and there is always a document.
        compose.runOnUiThread {
            repeat(2) { model.deleteDocument(model.documents.last().id) }
            assertEquals(listOf("Physics", "Document 4"), model.documents.map { it.name })
            assertTrue(model.document.definitions.isEmpty())
            repeat(2) { model.deleteDocument(model.documents.first().id) }
        }
        assertEquals(1, model.documents.size)
    }

    @Test
    fun systemsAndCases() {
        val model = start()
        press("Page f(x)")
        screenshot("functions")
        press("System of equations", "Page 123", "x", "Plus", "Page abc", "y", "Page 123", "Equals", "3")
        press("Down", "x", "Minus", "Page abc", "y", "Page 123", "Equals", "1")
        compose.onNodeWithText("Rows: 2").assertExists()
        compose.onNodeWithContentDescription("Add a column").assertDoesNotExist()
        screenshot("system")
        press("Enter")
        waitFor { !model.running && model.document.history.isNotEmpty() }
        assertEquals("[[2,1]]", model.lastValue())

        press("Page abc", "f", "Brackets", "x", "Right", "Define", "Page f(x)", "Piecewise function")
        press("Page 123", "x", "Power", "2", "Right", "Right", "Page abc", "x", "Less than", "Page 123", "0", "Right", "x")
        screenshot("piecewise")
        press("Enter")
        waitFor { model.document.definitions.isNotEmpty() }
        assertEquals("f(x):=piecewise(x<0,x^2,x)", model.document.definitions.single().text)
        model.enter("f(-3)")
        assertEquals("9", model.lastValue())
        model.enter("diff(f(x),x)")
        compose.runOnUiThread { model.addPlot("f(x)") }
        screenshot("piecewise-history")
    }

    @Test
    fun complexNumbers() {
        val model = start()
        model.enter("solve(x^2+1=0,x)")
        assertEquals("[]", model.lastValue())
        press("Real numbers")
        model.enter("solve(x^2-2x+5=0,x)")
        assertEquals("[1+2*i,1-2*i]", model.lastValue())
        compose.runOnUiThread { model.showSteps(model.document.history.last().id) }
        waitFor { model.steps != null }
        screenshot("steps-complex")
        compose.onNodeWithContentDescription("Back").performClick()
        press("Complex numbers as a+bi")
        model.enter("(1+i)^3")
        assertEquals("2*√2*exp(3*pi/4*i)", model.lastValue())
        press("Page i", "e to the power of i times an angle", "Pi", "Fraction", "Page 123", "3")
        assertEquals("e^(i*(pi/3))", model.editor(Field.Calculator).text)
        press("Page i")
        screenshot("complex")
    }

    @Test
    fun stepsOfMoreKinds() {
        val model = start()
        for ((input, name) in listOf(
            "solve(2sin(3x)=1,x)" to "steps-sine", "factor(6x^3+x^2-2x)" to "steps-factor",
            "inv([[2,1],[7,4]])" to "steps-inverse", "det([[1,2,3],[0,4,5],[1,0,6]])" to "steps-determinant",
        )) {
            model.enter(input)
            compose.runOnUiThread { model.showSteps(model.document.history.last().id) }
            waitFor { model.steps != null }
            screenshot(name)
            compose.onNodeWithContentDescription("Back").performClick()
        }
    }

    @Test
    fun numberFormat() {
        val model = start()
        model.enter("sqrt(2)*1000")
        model.enter("299792458")
        compose.runOnUiThread { model.changeFormat(2, Notation.Normal) }
        val first = { model.document.history.first() }
        assertEquals(Shown("1000*√2", "1414.21"), first().shown)
        assertEquals(Outcome.Value("1000*√2", "1414.21356237"), first().outcome)
        compose.runOnUiThread {
            model.changeFormat(3, Notation.Scientific)
            model.changeDecimalFirst(true)
        }
        assertEquals("1.414e3", first().shown!!.approx)
        assertEquals("2.998e8", model.document.history.last().shown!!.approx)
        screenshot("scientific")
        compose.onNodeWithContentDescription("Settings").performClick()
        compose.onNodeWithContentDescription("Decimals").performScrollTo()
        compose.onNodeWithContentDescription("Engineering notation, in powers of a thousand").performScrollTo().performClick()
        screenshot("settings-numbers")
        assertEquals("1.414e3", first().shown!!.approx)
        // Remembered for the next start.
        val again = AppViewModel(ApplicationProvider.getApplicationContext<Application>(), DirectCas())
        assertEquals(Notation.Engineering to 3, again.notation to again.decimals)
        assertTrue(again.decimalFirst)
    }

    @Test
    fun measurementsInTheCalculator() {
        val model = start()
        compose.onNodeWithContentDescription("Geometry").performClick()
        compose.waitForIdle()
        fun touch(x: Double, y: Double) = Touch(x, y, 0.4, 0.0)
        compose.runOnUiThread {
            model.chooseTool(GeometryTool.Circle)
            model.tapGeometry(touch(0.0, 0.0))
            model.tapGeometry(touch(3.0, 0.0))
            model.chooseTool(GeometryTool.Measure)
            model.tapGeometry(touch(0.0, 3.0))
            model.chooseTool(GeometryTool.Move)
            val (x, y) = model.geometry.objects.firstNotNullOf { it.label }
            // Not drawn here: a dialog with a text field never comes to rest.
            model.tapGeometry(touch(x, y))
            assertEquals(listOf("Radius", "Area"), model.measured!!.quantities.map { it.what })
            model.linkMeasured(listOf("sin", ""))
            assertEquals("sin can't be the name of a variable", model.linkError)
            model.linkMeasured(listOf("r", " circle "))
            assertEquals(null, model.measured)
        }
        screenshot("measured")
        compose.onNodeWithContentDescription("Calculator").performClick()
        model.enter("2r")
        assertEquals("6", model.lastValue())
        compose.runOnUiThread { model.setLive(model.document.history.last().id, true) }
        compose.onNodeWithContentDescription("Geometry").performClick()
        compose.runOnUiThread {
            val id = model.grabGeometry(touch(3.0, 0.0))!!
            model.dragGeometry(id, touch(5.0, 0.0), 2.0, 0.0)
        }
        compose.onNodeWithContentDescription("Calculator").performClick()
        // Live results follow the drawing, too.
        waitFor { model.lastValue() == "10" }
    }

    @Test
    fun degreesAndFiles() {
        val model = start()
        compose.onNodeWithContentDescription("Angles in radians").performClick()
        model.enter("sin(30)")
        assertEquals("1/2", model.lastValue())
        compose.onNodeWithText("in degrees").assertExists()
        // The view becomes wide enough for angles in degrees, and usual again.
        compose.runOnUiThread { model.addPlot("sin(x)") }
        assertEquals(360.0, model.view.xmax, 0.0)
        assertTrue("${model.view}", model.view.ymax in 1.0..1.5)
        compose.runOnUiThread { model.changeDegrees(false) }
        assertEquals(10.0, model.view.xmax, 0.0)
        model.enter("k:=5")

        compose.onNodeWithContentDescription("Settings").performClick()
        compose.onNodeWithText("Degrees").performClick()
        screenshot("settings")
        val file = File(ApplicationProvider.getApplicationContext<Application>().cacheDir, "copy.json")
        compose.runOnUiThread { model.saveCopy(Uri.fromFile(file)) }
        waitFor { model.fileMessage?.text == "Saved." }

        // A new document, and everything back from the file.
        val before = model.document
        compose.runOnUiThread { model.newDocument() }
        assertTrue(model.document.history.isEmpty() && model.document.definitions.isEmpty())
        assertTrue(!model.document.degrees)
        compose.runOnUiThread { model.openFile(Uri.fromFile(file)) }
        waitFor { model.fileMessage?.text == "Opened." }
        assertEquals(before, model.document)

        // Something else is refused and changes nothing.
        file.writeText("{\"version\":1,\"oops\":true}")
        compose.runOnUiThread { model.openFile(Uri.fromFile(file)) }
        waitFor { model.fileMessage?.failed == true }
        assertEquals(before, model.document)
        file.delete()
        compose.runOnUiThread { model.openFile(Uri.fromFile(file)) }
        waitFor { model.fileMessage?.text == "The file could not be read." }

        // The new document is still there, and so is the first.
        assertEquals(listOf("Document 1", "Document 2", "copy"), model.documents.map { it.name })
        compose.runOnUiThread { model.openDocument(model.documents[1].id) }
        assertTrue(model.document.definitions.isEmpty())
        compose.runOnUiThread { model.openDocument(model.documents[0].id) }
        assertEquals(before, model.document)

        compose.runOnUiThread { model.changeLook(Look.Dark) }
        screenshot("settings-dark")
        compose.runOnUiThread { model.changeLook(Look.System) }
        compose.onNodeWithText("Licences").performScrollTo().performClick()
        waitFor { compose.onAllNodesWithText("Giac", substring = true).fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithContentDescription("Back").performClick()
        compose.onNodeWithContentDescription("Back").performClick()
        compose.onNodeWithContentDescription("Angles in degrees").assertExists()
    }

    @Test
    fun workIsSavedAndRestored() {
        val model = start()
        model.enter("a:=7")
        compose.runOnUiThread {
            model.addPlot("a*x")
            model.changeCode(TextFieldValue("print(3)"))
            model.chooseTool(GeometryTool.Point)
            model.tapGeometry(Touch(1.0, 2.0, 0.5, 0.0))
            model.save()
        }
        val again = AppViewModel(ApplicationProvider.getApplicationContext<Application>(), DirectCas())
        assertEquals(model.document, again.document)
        assertEquals(model.view, again.view)
        assertEquals(model.view3, again.view3)
        assertEquals(1, model.geometry.objects.size)
        assertEquals("print(3)", again.code.text)
        // What could be undone is not kept.
        fun kept(m: AppViewModel) = m.geometry.copy(hint = "", canUndo = false, canRedo = false)
        assertEquals(kept(model), kept(again))
    }
}
