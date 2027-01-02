package io.github.g42l.mathelier

import android.graphics.Bitmap
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import android.util.Log
import android.view.KeyEvent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipe
import androidx.compose.ui.text.input.TextFieldValue
import androidx.lifecycle.ViewModelProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.g42l.mathelier.cas.CasClient
import io.github.g42l.mathelier.core.At
import io.github.g42l.mathelier.core.Edit
import io.github.g42l.mathelier.core.Field
import io.github.g42l.mathelier.core.Model
import io.github.g42l.mathelier.core.Outcome
import io.github.g42l.mathelier.ui.AppViewModel
import io.github.g42l.mathelier.ui.MainActivity
import io.github.g42l.mathelier.ui.Output
import io.github.g42l.mathelier.ui.Screen
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import kotlin.math.abs

/**
 * The installed app on real Android, with Giac in its isolated process. The
 * tests in `src/test` can't cover that.
 */
@RunWith(AndroidJUnit4::class)
class DeviceTest {
    @get:Rule
    val compose = createAndroidComposeRule<MainActivity>()

    private val model get() = ViewModelProvider(compose.activity)[AppViewModel::class.java]

    @Before
    fun startEmpty() = onMain {
        model.closeIntro()
        model.clearHistory()
        model.document.definitions.forEach { model.deleteDefinition(it.name) }
        model.document.plots.forEach { model.deletePlot(it.id) }
        model.document.scatters.forEach { model.deleteScatter(it.id) }
        model.clearTable()
        model.openScreen(Screen.Calculator)
    }

    private fun <T> onMain(action: () -> T): T {
        var result: Result<T>? = null
        InstrumentationRegistry.getInstrumentation().runOnMainSync { result = runCatching(action) }
        return result!!.getOrThrow()
    }

    private fun press(vararg keys: String) {
        for (key in keys) compose.onNode(hasContentDescription(key) and hasClickAction()).performClick()
    }

    /** Runs a line and returns how long it took. */
    private fun calculate(line: String): Long {
        val start = SystemClock.elapsedRealtime()
        onMain { model.submit(line) }
        compose.waitUntil(30_000) { !onMain { model.running } }
        return (SystemClock.elapsedRealtime() - start).also { Log.i(TAG, "$line took $it ms") }
    }

    private fun last(): Outcome = onMain { model.document.history.last().outcome }

    private fun assertResult(expected: String) = assertEquals(expected, (last() as? Outcome.Value)?.exact ?: last())

    private fun screenshot(name: String) {
        compose.waitForIdle()
        // The screen shows a frame a little after the app has drawn it.
        SystemClock.sleep(1_000)
        val folder = InstrumentationRegistry.getArguments().getString("additionalTestOutputDir") ?: return
        val picture = InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot() ?: return
        File(folder, "$name.png").outputStream().use { picture.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    @Test
    fun keypadToGiacAndBack() {
        press("1", "Plus", "1", "Enter")
        compose.waitUntil(30_000) { onMain { model.document.history.isNotEmpty() && !model.running } }
        assertResult("2")
        calculate("integrate(x*sin(x),x)")
        assertResult("-x*cos(x)+sin(x)")
        calculate("2^100")
        assertResult("1267650600228229401496703205376")
        calculate("evalf(pi,30)")
        assertTrue("${last()}", (last() as Outcome.Value).exact.startsWith("3.14159265358979323846"))
        screenshot("device-calculator")
    }

    /** Only killing Giac's process ends this; the app must not go with it. */
    @Test
    fun anEndlessCalculationIsStopped() {
        calculate("a:=5")
        calculate("f(x):=f(x+1)")
        val time = calculate("f(1)")
        assertTrue("${last()}", (last() as Outcome.Error).message.contains("time limit"))
        assertTrue("took $time ms", time in 9_000..16_000)
        calculate("a+1")
        assertResult("6")
        screenshot("device-stopped")
    }

    @Test
    fun stopWorksAtOnce() {
        calculate("f(x):=f(x+1)")
        onMain { model.submit("f(1)") }
        compose.waitForIdle()
        SystemClock.sleep(1_500)
        assertTrue(onMain { model.running })
        val start = SystemClock.elapsedRealtime()
        onMain { model.stop() }
        compose.waitUntil(5_000) { !onMain { model.running } }
        assertTrue(SystemClock.elapsedRealtime() - start < 2_000)
        calculate("1+1")
        assertResult("2")
    }

    /** Several kills in a row: Android must not refuse to start the service. */
    @Test
    fun giacSurvivesRepeatedKills() = runBlocking {
        withContext(Dispatchers.Main) {
            val cas = CasClient(compose.activity)
            repeat(5) {
                val stuck = async { cas.evaluate(listOf("f(x):=f(x+1)"), "f(1)") }
                delay(700)
                cas.stop()
                assertTrue(stuck.await().contains("Stopped"))
                assertTrue(cas.evaluate(emptyList(), "2*3").contains("\"6\""))
            }
            cas.close()
        }
    }

    /** The sandbox: Giac may not read the app's files or any others. */
    @Test
    fun giacCannotReadFiles() {
        val secret = File(compose.activity.filesDir, "secret.txt").apply { writeText("12345") }
        calculate("read(\"${secret.path}\")")
        assertFalse("${last()}", last().toString().contains("12345"))
        secret.delete()
    }

    /** Another app gets a file that isn't empty, as a picture or a PDF. */
    @Test
    fun sharing() {
        val folder = java.io.File(compose.activity.cacheDir, "shared")
        fun shared(name: String, choice: String): java.io.File {
            waitForFront()
            folder.deleteRecursively()
            compose.onNodeWithContentDescription("Share").performClick()
            compose.onNodeWithText(choice).performClick()
            val file = java.io.File(folder, name)
            compose.waitUntil(20_000) { file.length() > 2_000 }
            // Android's list of apps lies on top now.
            Thread.sleep(2_000)
            InstrumentationRegistry.getInstrumentation().uiAutomation.performGlobalAction(android.accessibilityservice.AccessibilityService.GLOBAL_ACTION_BACK)
            waitForFront()
            return file
        }
        fun colors(bitmap: android.graphics.Bitmap): Int {
            val pixels = IntArray(bitmap.width * bitmap.height)
            bitmap.getPixels(pixels, 0, bitmap.width, 0, 0, bitmap.width, bitmap.height)
            return pixels.toSet().size
        }
        onMain {
            model.openScreen(Screen.Graphs)
            model.addPlot("x^2-4")
        }
        compose.waitForIdle()
        val picture = android.graphics.BitmapFactory.decodeFile(shared("Mathelier.png", "As a picture").path)
        assertTrue("a curve, axes and a formula", colors(picture) > 20)
        shared("Mathelier.pdf", "As a PDF").let { file ->
            android.graphics.pdf.PdfRenderer(ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)).use { pdf ->
                assertEquals(1, pdf.pageCount)
                val page = android.graphics.Bitmap.createBitmap(595, 842, android.graphics.Bitmap.Config.ARGB_8888)
                pdf.openPage(0).use { it.render(page, null, null, android.graphics.pdf.PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY) }
                assertTrue(colors(page) > 20)
            }
        }

        // Notes with a graph and a drawing, long enough for a second page.
        onMain { model.openScreen(Screen.Geometry) }
        compose.waitForIdle()
        tool("Circle")
        tapPlane(model, 0.0 to 0.0, 4.0 to 0.0)
        onMain {
            model.openScreen(Screen.Notes)
            model.addPicture(drawing = false)
            model.addPicture(drawing = true)
            repeat(12) { model.addText().also { model.writeNote(model.selectedNote!!, "A line of text\n\n\n") } }
            model.leaveNote()
        }
        compose.waitForIdle()
        shared("Mathelier.pdf", "As a PDF").let { file ->
            android.graphics.pdf.PdfRenderer(ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)).use { pdf ->
                assertEquals(2, pdf.pageCount)
                val page = android.graphics.Bitmap.createBitmap(595, 842, android.graphics.Bitmap.Config.ARGB_8888)
                pdf.openPage(0).use { it.render(page, null, null, android.graphics.pdf.PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY) }
                val pixels = IntArray(595 * 842).also { page.getPixels(it, 0, 595, 0, 0, 595, 842) }
                fun near(color: Int) = pixels.count { p ->
                    p ushr 24 > 200 && listOf(16, 8, 0).all { abs((p shr it and 255) - (color shr it and 255)) < 24 }
                }
                assertTrue("the curve and the circle: ${near(0x1F5FAE)}", near(0x1F5FAE) > 500)
                assertTrue("points: ${near(0xD8402F)}", near(0xD8402F) in 50..2_000)
            }
        }
    }

    /** Dialogs with text fields only work on a device. */
    /** Dialogs with text fields, which the tests without a device can't show. */
    @Test
    fun namesForDocumentsAndMeasurements() {
        onMain { model.openScreen(Screen.Calculator) }
        compose.onNodeWithContentDescription("Settings").performClick()
        val first = onMain { model.openDocument.name }
        compose.onNodeWithText(first).performClick()
        compose.onNodeWithText("New document").performClick()
        val second = onMain { model.openDocument.name }
        assertTrue("$first, $second", first != second)
        compose.onNodeWithContentDescription("Settings").performClick()
        compose.onNodeWithText(second).performClick()
        compose.onNodeWithContentDescription("Rename $second").performClick()
        compose.onNode(hasSetTextAction()).performTextReplacement("Triangles")
        compose.onNodeWithText("Done").performClick()
        compose.onNodeWithContentDescription("Rename Triangles").assertExists()
        compose.onNodeWithText("Triangles").performClick()

        onMain { model.openScreen(Screen.Geometry) }
        compose.waitForIdle()
        tool("Segment")
        tapPlane(model, 0.0 to 0.0, 4.0 to 0.0)
        tool("Measure")
        tapPlane(model, 2.0 to 0.0)
        tool("Move")
        val label = onMain { model.geometry.objects.firstNotNullOf { it.label } }
        tapPlane(model, label)
        compose.onNode(hasSetTextAction()).performTextReplacement("side")
        compose.onNodeWithText("Done").performClick()
        val side = onMain { model.document.definitions.map { it.text } }.single()
        // As near as a finger gets.
        assertEquals(side, 4.0, side.removePrefix("side:=").toDouble(), 0.1)

        // Back to the first one, which has nothing of this.
        onMain { model.openDocument(model.documents.first { it.name == first }.id) }
        assertTrue(onMain { model.document.definitions.none { it.name == "side" } })
        onMain { model.deleteDocument(model.documents.first { it.name == "Triangles" }.id) }
    }

    @Test
    fun tableOfFunctions() {
        onMain {
            model.openScreen(Screen.Graphs)
            model.addPlot("x^2")
            model.addPlot("1/x")
        }
        compose.onNodeWithText("Table").performScrollTo().performClick()
        compose.onNodeWithText("Table of values").assertExists()
        compose.onNodeWithText("From").performTextReplacement("-1")
        compose.onNodeWithText("Step").performTextReplacement("0.5")
        fun count(text: String) = compose.onAllNodes(hasText(text)).fetchSemanticsNodes().size
        assertTrue("the squares of -0.5 and 0.5", count("0.25") >= 2)
        assertEquals("1/0", 1, count("–"))
        compose.onNodeWithText("Step").performTextReplacement("0")
        compose.onNodeWithText("The step can't be 0").assertExists()
        compose.onNodeWithText("Close").performClick()
    }

    private fun shell(command: String): String = InstrumentationRegistry.getInstrumentation().uiAutomation
        .executeShellCommand(command).use { ParcelFileDescriptor.AutoCloseInputStream(it).readBytes().decodeToString() }

    /**
     * Keys and taps go to the window in front. That may be a message that the
     * emulator's own home screen doesn't respond, which stopping it closes.
     */
    private fun waitForFront() {
        var front = ""
        repeat(20) {
            compose.waitForIdle()
            if (compose.activity.hasWindowFocus()) return
            front = shell("dumpsys window").lines().filter { "mCurrentFocus" in it }.joinToString(" ") { it.trim() }
            val hanging = Regex("Application Not Responding: ([\\w.]+)").find(front)?.groupValues?.get(1)
            if (hanging != null && hanging != compose.activity.packageName) shell("am force-stop $hanging")
            Thread.sleep(1_000)
        }
        fail("in front: $front")
    }

    /** Real key events, as from a connected keyboard. */
    @Test
    fun aRealKeyboardTypesFormulas() {
        val device = InstrumentationRegistry.getInstrumentation()
        waitForFront()
        onMain { model.press(Field.Calculator, Edit.Clear) }
        compose.onNodeWithContentDescription("Expression").performClick()
        device.sendStringSync("1/2")
        device.sendKeyDownUpSync(KeyEvent.KEYCODE_DPAD_RIGHT)
        device.sendStringSync("+x^2")
        compose.waitForIdle()
        assertEquals("1/2+x^2", onMain { model.editor(Field.Calculator).text })
        device.sendKeyDownUpSync(KeyEvent.KEYCODE_DEL)
        device.sendStringSync("3")
        device.sendKeyDownUpSync(KeyEvent.KEYCODE_MOVE_HOME)
        device.sendStringSync("5+")
        device.sendKeyDownUpSync(KeyEvent.KEYCODE_ENTER)
        compose.waitUntil(30_000) { onMain { !model.running && model.document.history.isNotEmpty() } }
        assertEquals("5+1/2+x^3", onMain { model.document.history.last().input })

        // In the table, arrows and Enter go to other cells.
        onMain { model.openScreen(Screen.Data) }
        compose.onNodeWithContentDescription("A1 ").performClick()
        compose.onNode(hasSetTextAction()).performClick()
        // The screen follows between two keys, as it does for a person.
        fun key(code: Int) {
            device.sendKeyDownUpSync(code)
            compose.waitForIdle()
        }
        device.sendStringSync("12")
        key(KeyEvent.KEYCODE_ENTER)
        device.sendStringSync("7")
        key(KeyEvent.KEYCODE_TAB)
        device.sendStringSync("3")
        key(KeyEvent.KEYCODE_DPAD_UP)
        assertEquals(listOf(listOf("12", "7"), listOf("", "3")), onMain { model.table.map { c -> c.cells.map { it.typed } } })
        assertEquals("B1", onMain { model.selected.name })
    }

    /** Before Android 9, a lost focus went to the next text. */
    @Test
    fun theFocusDoesNotWander() {
        compose.onNodeWithContentDescription("Expression").performClick()
        onMain { model.openScreen(Screen.Python) }
        compose.onNodeWithContentDescription("Code").assertIsNotFocused()
        compose.onNodeWithContentDescription("Code").performClick()
        press("Run")
        compose.waitUntil(30_000) { onMain { !model.scriptRunning && model.console.output.isNotEmpty() } }
        // The output stays, where the next line can be typed.
        compose.waitForIdle()
        compose.onNodeWithContentDescription("Python line").assertIsDisplayed()
        compose.onNodeWithContentDescription("Code").assertIsNotFocused()
    }

    /** A new size as when a phone unfolds, without starting again. */
    @Test
    fun unfoldingKeepsTheApp() {
        fun shell(command: String) = InstrumentationRegistry.getInstrumentation().uiAutomation
            .executeShellCommand(command).use { ParcelFileDescriptor.AutoCloseInputStream(it).readBytes() }
        val before = compose.activity
        calculate("1+1/2")
        onMain { model.keypadOpen = false }
        compose.onNodeWithContentDescription("Clear history").performClick()
        compose.onNodeWithText("Clear the history?").assertExists()
        try {
            for (size in listOf("1800x1800", "1080x1800", "1800x1350")) {
                shell("wm size $size")
                compose.waitUntil(20_000) {
                    onMain { before.window.decorView.run { size == "${width}x$height" } }
                }
                compose.waitForIdle()
                compose.onNodeWithText("Clear the history?").assertExists()
                assertTrue("the same activity", !before.isDestroyed)
            }
            compose.onNodeWithText("Cancel").performClick()
            screenshot("device-unfolded")
        } finally {
            shell("wm size reset")
            Thread.sleep(2_000)
        }
    }

    @Test
    fun stepsAndFinance() {
        calculate("solve(x^2-x=6,x)")
        onMain { model.showSteps(model.document.history.last().id) }
        compose.waitUntil(30_000) { onMain { model.steps != null } }
        assertEquals(listOf("x=-2", "x=3"), onMain { model.steps!!.answers.map { it.first } })
        screenshot("device-steps")
        onMain { model.steps = null }
        calculate("diff(x*ln(x),x)")
        onMain { model.showSteps(model.document.history.last().id) }
        compose.waitUntil(30_000) { onMain { model.steps != null } }
        assertEquals("ln(x)+1", onMain { model.steps!!.answers.single().first })
        onMain { model.steps = null }
        calculate("integrate(x*cos(x),x)")
        onMain { model.showSteps(model.document.history.last().id) }
        compose.waitUntil(30_000) { onMain { model.steps != null } }
        assertEquals("x*sin(x)+cos(x)+C", onMain { model.steps!!.answers.single().first })
        onMain {
            model.steps = null
            model.openScreen(Screen.Data)
            model.showFinance = true
        }
        assertEquals("1\u00a0159.92", onMain { model.finance(model.loan).value!!.result })
        assertEquals(listOf(240.0 / 12, 180.0 / 12), onMain { model.compareLoans().value!!.run { listOf(first.last().first, second.last().first) } })
        screenshot("device-finance")
        // A wave through 12 points, found on the device itself.
        val wave = onMain {
            model.clearTable()
            model.select(At(0, 0))
            model.paste(List(12) { "$it\t${3 * kotlin.math.sin(0.5 * it) + 10}" }.joinToString("\n"))
            model.compare(0, 1, Model.Sine).r2 to model.predict(0, 1, Model.Sine, "3", false).value!!.values.single().toDouble()
        }
        assertEquals("1", wave.first)
        assertEquals(3 * kotlin.math.sin(1.5) + 10, wave.second, 1e-5)
        onMain { model.showFinance = false }
    }

    @Test
    fun graphsAndData() {
        calculate("a:=2")
        calculate("f(x):=a*sin(x)")
        onMain {
            model.plotFromCalculator("f(x)")
            model.addPlot("diff(f(x),x)")
        }
        compose.waitUntil(30_000) { onMain { model.document.plots.none { it.needsCas } } }
        assertTrue(onMain { model.document.plots.all { it.error == null } })
        screenshot("device-graphs")

        onMain {
            model.openScreen(Screen.Data)
            model.paste("1\t2.1\n2\t3.9\n3\t6.2\n4\t8.1")
            model.setUpColumn(1, "weight", "")
        }
        compose.waitUntil(30_000) { onMain { model.table[1].name == "weight" } }
        screenshot("device-table")
        calculate("mean(weight)")
        assertResult("5.075")
        onMain { model.showData(0, 1, Model.Linear) }
        screenshot("device-fit")
    }

    @Test
    fun curvesOfAllKinds() {
        onMain {
            model.openScreen(Screen.Graphs)
            for (text in listOf("r=4*cos(3*t)", "(diff(t^2,t),sin(t))", "x^2+y^2<diff(9*x,x)")) assertTrue(model.addPlot(text))
        }
        compose.waitUntil(30_000) { onMain { model.document.plots.none { it.needsCas } } }
        onMain { assertEquals(listOf(null, null, null), model.document.plots.map { it.error }) }
        compose.onAllNodesWithText("0 ≤ t ≤ 2π")[0].performScrollTo().performClick()
        compose.onNodeWithText("2*pi").performTextReplacement("pi/3")
        compose.onNodeWithText("OK").performClick()
        compose.onNodeWithText("0 ≤ t ≤ π/3").assertExists()
        onMain { assertEquals("0" to "pi/3", model.document.plots[0].range) }
    }

    @Test
    fun surfacesAreDrawn() {
        onMain {
            model.openScreen(Screen.Graphs)
            model.addPlot("x^2/5-y^2/5", surface = true)
            model.addPlot("1-x/3", surface = true)
        }
        // Tests run on their own clock, which has to pass the pause before the
        // full quality.
        repeat(5) {
            SystemClock.sleep(300)
            compose.mainClock.advanceTimeBy(200)
        }
        screenshot("device-surfaces")
        onMain { model.showSolid(false) }

        val colors = IntArray(9) { -0x1000000 or it * 0x1c1c1c }
        for ((width, height, smooth) in listOf(Triple(540, 700, 1), Triple(1080, 1400, 2))) {
            val buffer = java.nio.ByteBuffer.allocateDirect(width * height * 4)
            val start = SystemClock.elapsedRealtimeNanos()
            repeat(5) { assertTrue(model.drawSurfaces(colors, width, height, smooth, 2f, buffer) != null) }
            Log.i(TAG, "surfaces $width x $height, quality $smooth: ${(SystemClock.elapsedRealtimeNanos() - start) / 5e6} ms")
        }
    }

    /** Taps points of the plane on the drawing. */
    private fun tapPlane(model: AppViewModel, vararg at: Pair<Double, Double>) {
        for ((x, y) in at) {
            val v = onMain { model.geometry.view }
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
    fun aSliderPlays() {
        onMain {
            model.openScreen(Screen.Graphs)
            model.document.plots.forEach { model.deletePlot(it.id) }
            model.setVariable("a", 2.0)
            model.addPlot("a*sin(x)")
        }
        fun value() = onMain { model.document.sliders.single { it.name == "a" }.value }
        compose.onNodeWithContentDescription("Play a").performScrollTo()
        // The animation never ends, so nothing waits for it.
        compose.mainClock.autoAdvance = false
        try {
            compose.onNodeWithContentDescription("Play a").performClick()
            val seen = List(20) {
                compose.mainClock.advanceTimeBy(100)
                compose.waitForIdle()
                value()
            }
            assertTrue("$seen", seen.distinct().size > 10)
            compose.onNodeWithContentDescription("Stop a").performClick()
            compose.mainClock.advanceTimeBy(100)
            compose.waitForIdle()
        } finally {
            compose.mainClock.autoAdvance = true
        }
        val last = value()
        compose.waitForIdle()
        assertEquals(last, value(), 0.0)
    }

    /** Text with the phone's keyboard, formulas with the keypad. */
    @Test
    fun notesByTouch() {
        // Another document without the settings: hold their icon.
        val before = onMain { model.openDocument.id }
        compose.onNodeWithContentDescription("Settings").performTouchInput { longClick() }
        compose.onNodeWithText("New document").performClick()
        compose.waitForIdle()
        onMain { assertTrue(model.openDocument.id != before && !model.showSettings) }
        tool("Notes")
        tool("Add text")
        compose.onNode(hasSetTextAction()).performTextReplacement("Half of a third")
        tool("Done")
        compose.onNodeWithText("Half of a third").assertExists()
        compose.onNodeWithContentDescription("Formula").performClick()
        for (key in listOf("Fraction", "1", "Down", "3", "Right", "Times", "Fraction", "1", "Down", "2", "Enter")) tool(key)
        fun result() = onMain { (model.notes.items.last().formula?.entry?.outcome as? Outcome.Value)?.exact }
        compose.waitUntil(20_000) { result() == "1/6" }
        tool("Hide keypad")
        compose.waitForIdle()
        screenshot("device-notes")
        // A line of the calculator, with its steps.
        onMain {
            model.openScreen(Screen.Calculator)
            model.submit("solve(x^2=9,x)")
        }
        compose.waitUntil(20_000) { onMain { model.document.history.any { it.steps } } }
        tool("Show the steps")
        compose.waitUntil(20_000) { onMain { model.steps != null } }
        tool("Add to the notes")
        tool("In the notes: open them")
        compose.waitUntil(20_000) { onMain { model.workedNotes.values.any { it.isSuccess } } }
        onMain { model.steps = null }
        // Everything is still there in the file.
        onMain {
            model.save()
            assertEquals(3, model.notes.items.size)
            model.deleteDocument(model.openDocument.id)
        }
    }

    /** Asks for the angle, and an image can be turned further later. */
    @Test
    fun rotationByTouch() {
        onMain {
            model.clearGeometry()
            model.openScreen(Screen.Geometry)
        }
        compose.waitForIdle()
        tool("Segment")
        tapPlane(model, 0.0 to 0.0, 6.0 to 0.0)
        tool("Rotate")
        tapPlane(model, 3.0 to 0.0, 0.0 to 0.0)
        compose.onNodeWithText("Angle in degrees").assertExists()
        compose.onNode(hasSetTextAction()).performTextReplacement("180/2")
        compose.onNodeWithText("Done").performClick()
        fun end() = onMain { model.geometry.objects.first { it.name == "B′" }.points[0] }
        end().let { (x, y) -> assertTrue("$x $y", abs(x) < 0.3 && abs(y - 6) < 0.3) }
        tool("Move")
        tapPlane(model, 0.0 to 3.0)
        compose.onNode(hasSetTextAction()).performTextReplacement("0/0")
        compose.onNodeWithText("Done").performClick()
        compose.onNodeWithText("Angle in degrees").assertExists()
        compose.onNode(hasSetTextAction()).performTextReplacement("-90")
        compose.onNodeWithText("Done").performClick()
        end().let { (x, y) -> assertTrue("$x $y", abs(x) < 0.3 && abs(y + 6) < 0.3) }
    }

    @Test
    fun geometryByTouch() {
        onMain {
            model.clearGeometry()
            model.openScreen(Screen.Geometry)
        }
        compose.waitForIdle()
        tool("Polygon")
        tapPlane(model, -4.0 to -3.0, 5.0 to -3.0, 1.0 to 5.0, -4.0 to -3.0)
        tool("Perpendicular bisector")
        tapPlane(model, -4.0 to -3.0, 5.0 to -3.0, 5.0 to -3.0, 1.0 to 5.0)
        tool("Angle")
        tapPlane(model, 5.0 to -3.0, -4.0 to -3.0, 1.0 to 5.0)
        tool("Measure")
        tapPlane(model, 2.0 to -1.5)
        val texts = onMain { model.geometry.objects.map { it.text } }
        assertTrue("$texts", texts.any { it.startsWith("area = 36") } && texts.any { it.startsWith("57.99") })
        // Where the bisectors cross is the centre of the circle.
        val before = onMain { model.geometry.objects.size }
        tool("Circle")
        tapPlane(model, 0.5 to -0.25, 1.0 to 5.0)
        assertEquals(before + 2, onMain { model.geometry.objects.size })
        tool("Move")
        // Move the label with the area out of the way.
        val v = onMain { model.geometry.view }
        val (left, top) = onMain { model.geometry.objects.first { it.text.startsWith("area") }.label!! }
        compose.onNodeWithContentDescription("Drawing", substring = true).performTouchInput {
            val from = Offset(
                ((left - v.xmin) / v.width * width).toFloat(),
                ((v.ymax - top) / v.height * height).toFloat(),
            )
            swipe(from, from + Offset(width * 0.2f, height * 0.25f), 300)
        }
        compose.waitForIdle()
        assertTrue(onMain { model.geometry.objects.first { it.text.startsWith("area") }.label!!.second } < top - 5)
        screenshot("device-geometry")
    }

    private fun printed(): String = onMain {
        model.console.output.joinToString("\n") { if (it is Output.Line) it.text else "[picture]" }
    }

    /** Runs a script to its end and returns what it printed. */
    private fun python(source: String): String {
        onMain {
            model.openScreen(Screen.Python)
            model.changeCode(TextFieldValue(source))
            model.runScript()
        }
        val start = SystemClock.elapsedRealtime()
        compose.waitUntil(60_000) { !onMain { model.scriptRunning } }
        Log.i(TAG, "script took ${SystemClock.elapsedRealtime() - start} ms: ${source.take(40)}")
        return printed()
    }

    @Test
    fun pythonRunsScripts() {
        assertEquals("1.4142135623730951", python("import math\nprint(math.sqrt(2))"))
        python("print(1)")
        val timed = python(
            """
            import time
            def fib(n): return n if n < 2 else fib(n - 1) + fib(n - 2)
            start = time.time()
            fib(22)
            print(round((time.time() - start) * 1000))
            """.trimIndent(),
        )
        Log.i(TAG, "fib(22) took $timed ms")
        assertEquals("deep enough", python("def f(n): return n and f(n - 1)\nf(900)\nprint('deep enough')"))
        assertTrue(python("def f(): return f()\nf()").startsWith("RecursionError"))
        python("from math import sin\nfrom mathelier import *\n\nfor n in range(1, 4):\n    print(n, n ** 2)\n\ngraph(sin, -6, 6)")
        screenshot("device-python")
    }

    @Test
    fun pythonIsLockedIn() {
        val files = InstrumentationRegistry.getInstrumentation().targetContext.filesDir
        for (attempt in listOf(
            "open('$files/document.json')",
            "__import__('_io').FileIO('$files/document.json')",
            "__import__('os').listdir('$files')",
            "__import__('socket').socket()",
            "__import__('subprocess').run('ls')",
        )) {
            val result = python("try:\n    $attempt\n    print('GOT OUT')\nexcept Exception:\n    print('no')")
            assertEquals(attempt, "no", result)
        }
    }

    @Test
    fun pythonCanAlwaysBeStopped() {
        // Loops, floods of output, sleep, and one huge calculation.
        for (source in listOf(
            "while True: pass",
            "i = 0\nwhile True:\n    print(i)\n    i += 1",
            "import time\ntime.sleep(1000)",
            "print('go')\nwhile True: str(3 ** (3 ** 16))",
        )) {
            onMain {
                model.openScreen(Screen.Python)
                model.changeCode(TextFieldValue(source))
                model.runScript()
            }
            SystemClock.sleep(3_000)
            assertTrue(source, onMain { model.scriptRunning })
            val start = SystemClock.elapsedRealtime()
            compose.onNodeWithContentDescription("Stop").performClick()
            assertFalse(onMain { model.scriptRunning })
            val took = SystemClock.elapsedRealtime() - start
            Log.i(TAG, "stopping took $took ms")
            assertTrue("$source took $took ms to stop", took < 3_000)
            assertTrue(printed().endsWith("Stopped"))
            assertEquals("fine", python("print('fine')"))
        }
    }

    @Test
    fun pythonRunsOutOfMemory() {
        for (greedy in listOf("x = []\nwhile True: x.append('a' * 1000000)", "x = [1]\nwhile True: x += x", "x = 'ab'\nwhile True: x += x", "x = {}\nwhile True: x[len(x)] = str(len(x))")) {
            val result = python(greedy)
            assertTrue(result, "memory" in result.lowercase())
            assertEquals("fine", python("print('fine')"))
        }
        // The app itself and the calculator are not affected.
        calculate("2+2")
        assertResult("4")
    }

    @Test
    fun pythonAsksAndStores() {
        onMain {
            model.openScreen(Screen.Python)
            model.changeCode(TextFieldValue("from mathelier import *\nput('answer', [int(input('? ')), 1])\nprint(get('answer'))"))
            model.runScript()
        }
        compose.waitUntil(30_000) { onMain { model.scriptWaits } }
        onMain {
            model.consoleLine = "42"
            model.sendLine()
        }
        compose.waitUntil(30_000) { !onMain { model.scriptRunning } }
        assertEquals("? 42\n[42, 1]", printed())
        calculate("sum(answer)")
        assertResult("43")
    }

    @Test
    fun workSurvivesARestart() {
        calculate("k:=42")
        val before = onMain { model.document }
        compose.activityRule.scenario.recreate()
        assertEquals(before, onMain { model.document })
        onMain { model.save() }
        val again = onMain { AppViewModel(compose.activity.application) }
        assertEquals(before, again.document)
    }

    @Test
    fun anyAccentColour() {
        val before = onMain { model.accent }
        onMain { model.showSettings = true }
        try {
            compose.onNodeWithContentDescription("Any colour").performScrollTo().performClick()
            compose.onNode(hasSetTextAction() and hasText("Hex code")).performTextReplacement("#12")
            compose.onNodeWithText("OK").assertIsNotEnabled()
            compose.onNode(hasSetTextAction() and hasText("Hex code")).performTextReplacement("0a7f3c")
            compose.onNodeWithText("OK").performClick()
            compose.waitForIdle()
            assertEquals(0xFF0A7F3C.toInt(), onMain { model.accent.toArgb() })
        } finally {
            onMain {
                model.changeAccent(before)
                model.showSettings = false
            }
        }
    }

    /** Three hundred calculations, the most the history keeps. */
    @Test
    fun aFullHistoryIsQuick() {
        calculate("a:=1")
        val lines = listOf("integrate(x^N*e^x,x)", "diff(x^N*sin(3x)/(x+1),x)", "solve(x^2-Nx+6=0,x)", "a*N/7+2/3", "sqrt(N)*a")
        for (n in 1..300) calculate(lines[n % lines.size].replace("N", "${n % 9 + 1}"))
        fun time(what: String, times: Int, action: (Int) -> Unit): Long {
            val start = SystemClock.elapsedRealtimeNanos()
            repeat(times) { n -> onMain { action(n) } }
            return ((SystemClock.elapsedRealtimeNanos() - start) / 1_000_000 / times).also { Log.i(TAG, "$what took $it ms") }
        }
        // Only the app's part: emulators draw without a graphics chip, which
        // takes them several times longer than everything else.
        var spent = 0L
        repeat(40) { n ->
            onMain {
                spent -= SystemClock.elapsedRealtimeNanos()
                model.setVariable("a", n / 10.0)
                spent += SystemClock.elapsedRealtimeNanos()
            }
        }
        val slider = spent / 40_000_000
        Log.i(TAG, "a slider with a full history took $slider ms")
        val key = time("a key with a full history", 40) { model.press(Field.Calculator, Edit.type("1")) }
        val saving = time("saving a full history", 5) { model.save() }
        val start = SystemClock.elapsedRealtime()
        compose.activityRule.scenario.recreate()
        compose.waitForIdle()
        Log.i(TAG, "showing a full history took ${SystemClock.elapsedRealtime() - start} ms")
        assertTrue("slider $slider ms, key $key ms, saving $saving ms", slider < 50 && key < 50 && saving < 200)
    }

    /** Android can't show a line as wide as this one, not even after a restart. */
    @Test
    fun hugeResultsAreShortened() {
        calculate("expand((x+y+z)^30)")
        compose.waitForIdle()
        compose.onNodeWithText("Hold to copy all of it", substring = true).assertIsDisplayed()
        screenshot("device-huge")
        onMain { model.save() }
        compose.activityRule.scenario.recreate()
        compose.waitForIdle()
        compose.onNodeWithText("Hold to copy all of it", substring = true).assertIsDisplayed()
    }

    /** Emulators are slower than phones, so this only catches big mistakes. */
    @Test
    fun curvesAreQuick() {
        onMain {
            model.addPlot("sin(x)")
            model.addPlot("tan(x)")
            model.addPlot("exp(-x^2)*sin(20*x)")
        }
        for (plot in onMain { model.document.plots }) {
            val start = SystemClock.elapsedRealtimeNanos()
            repeat(20) { model.curve(plot.id, 1080, 1400) }
            val ms = (SystemClock.elapsedRealtimeNanos() - start) / 20e6
            Log.i(TAG, "curve ${plot.expr}: $ms ms")
            assertTrue("${plot.expr}: $ms ms", ms < 40)
        }
    }

    private companion object {
        const val TAG = "MathelierTest"
    }
}
