package dev.quire

import android.app.Application
import android.graphics.Bitmap
import android.graphics.Canvas
import android.os.Looper
import androidx.activity.ComponentActivity
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.click
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipe
import androidx.test.core.app.ApplicationProvider
import dev.quire.cas.Cas
import dev.quire.cas.NativeCas
import dev.quire.core.GraphView
import dev.quire.core.Outcome
import dev.quire.ui.App
import dev.quire.ui.AppViewModel
import dev.quire.ui.FeatureKind
import dev.quire.ui.Screen
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/** Giac in this process: the tests don't cover Android's process isolation. */
private class DirectCas : Cas {
    private val native = NativeCas()
    override suspend fun evaluate(setup: List<String>, expression: String) =
        withContext(Dispatchers.IO) { native.evaluate(setup.toTypedArray(), expression, 10_000) }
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
        compose.onNodeWithText("Expression").performTextInput("integrate(x*sin(x),x)")
        compose.onNodeWithText("Enter").performClick()
        waitFor { model.document.history.isNotEmpty() }
        compose.onNodeWithText("-x*cos(x)+sin(x)").assertIsDisplayed()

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
    }

    @Test
    fun graphs() {
        val model = start()
        model.enter("a:=2")
        model.enter("f(x):=a*sin(x)")
        compose.onNodeWithText("Plot").performClick()
        assertEquals(Screen.Graphs, model.tab)
        compose.runOnUiThread {
            model.addPlot("diff(f(x),x)")
            model.addPlot("tan(x)")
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

        compose.runOnUiThread { model.addPlot("k*x") }
        compose.onNodeWithText("Add a slider for k").assertExists()
    }

    @Test
    @Config(qualifiers = "+night")
    fun darkGraphWithZeros() {
        val model = start()
        compose.runOnUiThread {
            model.tab = Screen.Graphs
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
            model.tab = Screen.Graphs
            model.addPlot("x")
        }
        compose.waitForIdle()
        val graph = compose.onNodeWithContentDescription("Graph of x")
        val before = model.view
        graph.performTouchInput { swipe(center, center + Offset(width / 4f, 0f), 200) }
        compose.waitForIdle()
        val panned = model.view
        assertEquals("the graph moves with the finger", -5.0, panned.xmin - before.xmin, 0.6)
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
    }

    @Test
    fun workIsSavedAndRestored() {
        val model = start()
        model.enter("a:=7")
        compose.runOnUiThread {
            model.addPlot("a*x")
            model.save()
        }
        val again = AppViewModel(ApplicationProvider.getApplicationContext<Application>(), DirectCas())
        assertEquals(model.document, again.document)
        assertEquals(model.view, again.view)
    }
}
