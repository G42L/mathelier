package dev.quire.ui

import android.app.Application
import android.util.AtomicFile
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.quire.cas.Cas
import dev.quire.cas.CasClient
import dev.quire.core.Core
import dev.quire.core.CoreException
import dev.quire.core.Feature
import dev.quire.core.GraphView
import dev.quire.core.Outcome
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.io.File
import java.io.IOException

enum class Screen { Calculator, Graphs }

enum class FeatureKind(val label: String, val key: String) {
    Zeros("Zeros", "zeros"),
    Extrema("Min/max", "extrema"),
    Intersections("Intersections", "intersections"),
}

data class TracePoint(val plot: Long, val x: Double, val y: Double?, val label: String)

class AppViewModel @JvmOverloads constructor(
    app: Application,
    private val cas: Cas = CasClient(app),
) : AndroidViewModel(app) {
    private val core = Core()
    private val file = AtomicFile(File(app.filesDir, "document.json"))

    var tab by mutableStateOf(Screen.Calculator)
    var document by mutableStateOf(core.snapshot())
        private set
    var view by mutableStateOf(core.view())
        private set
    var running by mutableStateOf(false)
        private set
    var graphError by mutableStateOf<String?>(null)
        private set
    var featureKind by mutableStateOf<FeatureKind?>(null)
        private set
    var features by mutableStateOf<List<Feature>>(emptyList())
        private set
    var trace by mutableStateOf<TracePoint?>(null)
        private set

    private var settling = false
    private var saving: Job? = null

    init {
        restore()
        settle()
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
    fun addPlot(text: String): Boolean {
        graphError = null
        if (":=" in text) {
            submitThenPlot(text)
            return true
        }
        return try {
            core.addPlot(text)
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
                    is Outcome.Defined -> outcome.call?.let(::addPlot)
                    is Outcome.Error -> graphError = outcome.message
                    is Outcome.Value -> Unit
                }
            } finally {
                running = false
            }
        }
    }

    fun plotFromCalculator(call: String) {
        if (addPlot(call)) tab = Screen.Graphs
    }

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

    fun solveExactly(expr: String) {
        tab = Screen.Calculator
        submit("solve($expr=0,x)")
    }

    // Keeping everything consistent

    private inline fun change(action: () -> Unit) {
        action()
        changed()
    }

    private fun changed() {
        document = core.snapshot()
        refreshFeatures()
        trace?.let { old ->
            val shown = document.plots.any { it.id == old.plot && it.visible }
            if (shown) traceAt(old.plot, old.x) else clearTrace()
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
        view = core.view()
    }

    override fun onCleared() {
        save()
        cas.close()
        core.close()
    }
}
