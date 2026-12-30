package io.github.g42l.mathelier.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.g42l.mathelier.core.tr
import io.github.g42l.mathelier.math.MathText

/** To touch in the introduction, so that the first result is one tap away. */
private val EXAMPLES = listOf("1/3+1/4", "solve(x^2-5*x+6=0,x)", "integrate(x*e^x,x)")

/** One page about what isn't obvious, before the very first use. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun IntroScreen(model: AppViewModel) {
    BackHandler(onBack = model::closeIntro)
    Column(Modifier.fillMaxSize()) {
        Column(
            Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(horizontal = 24.dp, vertical = 20.dp),
            verticalArrangement = Arrangement.spacedBy(18.dp),
        ) {
            Text(
                tr("Welcome to Mathelier"),
                Modifier.semantics { heading() },
                style = MaterialTheme.typography.headlineSmall,
                color = MaterialTheme.colorScheme.primary,
            )
            Hint(MathelierIcons.Calculator, tr("Write formulas as in a textbook"), tr("The answer is exact, with its decimal value below."))
            Hint(MathelierIcons.Steps, tr("See how it is done"), tr("Tap the stairs beside a result to see every step."))
            Hint(MathelierIcons.Copy, tr("Go on with a result"), tr("Tap it to use it in the next formula. Hold it to copy it."))
            Hint(MathelierIcons.Plot, tr("Draw it"), tr("Zoom with two fingers. Variables in a graph get a slider."))
            Hint(MathelierIcons.Shield, tr("It stays with you"), tr("The app has no access to the internet and collects nothing."))
            Text(tr("Try one:"), fontWeight = FontWeight.Medium)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                for (example in EXAMPLES) {
                    val shape = RoundedCornerShape(12.dp)
                    Box(
                        Modifier
                            .clip(shape)
                            .border(1.dp, MaterialTheme.colorScheme.outline, shape)
                            .clickable(onClickLabel = tr("Calculate")) { model.tryOut(example) }
                            .heightIn(min = 56.dp)
                            // For large text on narrow screens.
                            .horizontalScroll(rememberScrollState())
                            .padding(horizontal = 14.dp, vertical = 8.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        MathText(model.formula(example), example, fontSize = 18.sp)
                    }
                }
            }
        }
        Button(model::closeIntro, Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 12.dp).heightIn(min = 52.dp)) {
            Text(tr("Start"))
        }
    }
}

@Composable
private fun Hint(icon: ImageVector, title: String, text: String) {
    Row(Modifier.semantics(mergeDescendants = true) {}, horizontalArrangement = Arrangement.spacedBy(18.dp)) {
        SmallIcon(icon, null)
        Column {
            Text(title, fontWeight = FontWeight.Medium)
            Text(text, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}
