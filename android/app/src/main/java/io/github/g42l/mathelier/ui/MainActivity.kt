package io.github.g42l.mathelier.ui

import android.os.Bundle
import android.view.KeyEvent
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.PrimaryTabRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.g42l.mathelier.core.tr

class MainActivity : ComponentActivity() {
    private val model: AppViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        model.followLanguage()
        if (savedInstanceState == null) model.welcome()
        setContent {
            val dark = model.look.isDark()
            // Readable icons in the system bars, also if the app's colours
            // differ from the phone's.
            DisposableEffect(dark) {
                val clear = android.graphics.Color.TRANSPARENT
                val style = if (dark) SystemBarStyle.dark(clear) else SystemBarStyle.light(clear, clear)
                enableEdgeToEdge(style, style)
                onDispose { }
            }
            App(model)
        }
    }

    override fun onKeyDown(keyCode: Int, event: KeyEvent): Boolean =
        model.strayKey(event) || super.onKeyDown(keyCode, event)

    override fun onStop() {
        super.onStop()
        model.save()
    }
}

private val Screen.icon: ImageVector
    get() = when (this) {
        Screen.Calculator -> MathelierIcons.Calculator
        Screen.Graphs -> MathelierIcons.Plot
        Screen.Geometry -> MathelierIcons.Polygon
        Screen.Data -> MathelierIcons.Table
        Screen.Python -> MathelierIcons.Code
        Screen.Notes -> MathelierIcons.Text
    }

@Composable
fun App(model: AppViewModel) {
    MathelierTheme(model.look.isDark(), model.accent) {
        Surface(Modifier.fillMaxSize()) {
            BoxWithConstraints {
                CompositionLocalProvider(LocalSpace provides Space(maxWidth, maxHeight)) {
                    Column(Modifier.safeDrawingPadding().imePadding()) {
                        // Before Android 9, the first place that can have the
                        // focus gets it whenever a field loses it. That must
                        // not be a text, which would open the keyboard.
                        Spacer(Modifier.focusable())
                        // Another language builds everything again.
                        key(model.language) {
                            if (model.showIntro) {
                                Centered { IntroScreen(model) }
                            } else if (model.showDocuments) {
                                Centered { DocumentsScreen(model) }
                            } else if (model.showSettings) {
                                Centered { SettingsScreen(model) }
                            } else {
                                Screens(model)
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun Screens(model: AppViewModel) {
    val wide = LocalSpace.current.wide
    val names: @Composable () -> Unit = {
        if (wide) Row {
            Rail(model)
            VerticalDivider()
        } else Tabs(model)
    }
    // One layout for both, so that the screen stays when a phone unfolds.
    Layout(listOf(names, { CurrentScreen(model) }), Modifier.fillMaxSize()) { (bar, screen), space ->
        val (width, height) = space.maxWidth to space.maxHeight
        val b = bar.first().measure(if (wide) Constraints.fixedHeight(height) else Constraints(width, width, 0, height))
        val (x, y) = if (wide) b.width to 0 else 0 to b.height
        val s = screen.map { it.measure(Constraints.fixed((width - x).coerceAtLeast(0), (height - y).coerceAtLeast(0))) }
        layout(width, height) {
            b.place(0, 0)
            s.forEach { it.place(x, y) }
        }
    }
}

/** The screens' names at the left, where a low screen has room for them. */
@Composable
private fun Rail(model: AppViewModel) {
    Column(
        Modifier.width(80.dp).fillMaxHeight().verticalScroll(rememberScrollState()).padding(vertical = 4.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        for (tab in Screen.entries) {
            val chosen = model.tab == tab
            Column(
                Modifier
                    .width(72.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(if (chosen) MaterialTheme.colorScheme.primaryContainer else Color.Transparent)
                    .selectable(chosen, role = Role.Tab) { model.openScreen(tab) }
                    .semantics(mergeDescendants = true) { contentDescription = tab.label }
                    .padding(vertical = 6.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                SmallIcon(tab.icon, null)
                TabName(tab.label)
            }
        }
        IconAction(MathelierIcons.Settings, tr("Settings"), onClick = { model.showSettings = true })
    }
}

/** Six names side by side can't grow much, but then all of them alike. */
@Composable
private fun TabName(name: String) {
    val density = LocalDensity.current
    CompositionLocalProvider(LocalDensity provides Density(density.density, density.fontScale.coerceAtMost(1.05f))) {
        FittingText(name, 11.sp, LocalContentColor.current, Modifier.fillMaxWidth().padding(horizontal = 1.dp), FontWeight.Medium)
    }
}

@Composable
private fun Tabs(model: AppViewModel) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        PrimaryTabRow(selectedTabIndex = model.tab.ordinal, Modifier.weight(1f)) {
            for (tab in Screen.entries) {
                Tab(
                    selected = model.tab == tab,
                    onClick = { model.openScreen(tab) },
                    modifier = Modifier.semantics(mergeDescendants = true) { contentDescription = tab.label },
                ) {
                    // Six names side by side only fit in small print.
                    Column(Modifier.padding(vertical = 6.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                        SmallIcon(tab.icon, null)
                        TabName(tab.label)
                    }
                }
            }
        }
        IconAction(MathelierIcons.Settings, tr("Settings"), onClick = { model.showSettings = true })
    }
}

@Composable
private fun CurrentScreen(model: AppViewModel) {
    when (model.tab) {
        Screen.Calculator -> CalculatorScreen(model)
        Screen.Graphs -> GraphScreen(model)
        Screen.Geometry -> GeometryScreen(model)
        Screen.Data -> DataScreen(model)
        Screen.Python -> PythonScreen(model)
        Screen.Notes -> NotesScreen(model)
    }
}
