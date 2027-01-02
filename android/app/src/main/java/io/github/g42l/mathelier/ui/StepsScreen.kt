package io.github.g42l.mathelier.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.g42l.mathelier.core.Step
import io.github.g42l.mathelier.core.Worked
import io.github.g42l.mathelier.core.tr
import io.github.g42l.mathelier.math.MathText

/** An equation solved as on paper. */
@Composable
fun StepsScreen(model: AppViewModel, worked: Worked) {
    BackHandler { model.steps = null }
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 16.dp),
        verticalArrangement = Arrangement.spacedBy(18.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            IconAction(MathelierIcons.Back, tr("Back"), onClick = { model.steps = null })
            Title(tr("Step by step"), Modifier.weight(1f))
            AddToNotes(model, model.stepsOf, withSteps = true)
            ShareButton { asPdf -> model.share(asPdf, Color.White) { stepsSheet(model, worked) } }
        }
        Line(model, worked.equation, 24.sp)
        worked.steps.forEachIndexed { i, step -> StepItem(model, i + 1, step) }
        Conclusion(model, worked)
    }
}

@Composable
internal fun StepItem(model: AppViewModel, number: Int, step: Step, size: TextUnit = 21.sp) {
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Box(
            // Grows with the text.
            Modifier.size(with(LocalDensity.current) { 28.sp.toDp() }).background(MaterialTheme.colorScheme.secondaryContainer, CircleShape),
            Alignment.Center,
        ) {
            Text("$number", style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSecondaryContainer)
        }
        Column(Modifier.weight(1f).padding(top = 3.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Text(unbroken(step.text), color = MaterialTheme.colorScheme.onSurfaceVariant)
            for (line in step.lines) Line(model, line, size)
        }
    }
}

@Composable
private fun Conclusion(model: AppViewModel, worked: Worked) {
    Surface(
        Modifier.fillMaxWidth(),
        shape = MaterialTheme.shapes.medium,
        color = MaterialTheme.colorScheme.secondaryContainer,
    ) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Text(worked.conclusion, style = MaterialTheme.typography.titleMedium)
            for ((exact, approx) in worked.answers) {
                Row(
                    Modifier.horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    MathText(model.formula(exact), exact, fontSize = 24.sp)
                    approx?.let { Text("≈ ${it.replace('-', '−').replace("*", "")}") }
                }
            }
        }
    }
}

/** A button that adds a line of the calculator to the notes, and then leads there. */
@Composable
internal fun AddToNotes(model: AppViewModel, entry: Long, withSteps: Boolean) {
    if (model.isInNotes(entry, withSteps)) {
        IconAction(
            MathelierIcons.Check, tr("In the notes: open them"), onClick = { model.addToNotes(entry, withSteps) },
            tint = MaterialTheme.colorScheme.primary,
        )
    } else {
        IconAction(MathelierIcons.AddNote, tr("Add to the notes"), onClick = { model.addToNotes(entry, withSteps) })
    }
}

/** Formulas within a sentence stay in one piece. */
private fun unbroken(text: String): String {
    val integral = text.indexOf('∫')
    if (integral >= 0) {
        // These are long, so they may continue at the equals sign.
        val rule = text.drop(integral).replace(' ', '\u00a0').replace("′", "\u2060′").replace("\u00a0=", " =")
        return text.take(integral) + rule
    }
    val rule = if ('′' in text) text.indexOf('(') else -1
    if (rule < 0) return text.replace(Regex(" ([=−+±/]) "), "\u00a0$1\u00a0")
    // No break before a prime either, which is what the joiner is for.
    return text.take(rule) + text.drop(rule).replace(' ', '\u00a0').replace("′", "\u2060′")
}

/** Long formulas scroll on their own. */
@Composable
internal fun Line(model: AppViewModel, text: String, size: TextUnit) {
    MathText(model.formula(text), text, Modifier.horizontalScroll(rememberScrollState()), fontSize = size)
}
