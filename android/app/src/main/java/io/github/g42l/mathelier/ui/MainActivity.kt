package io.github.g42l.mathelier.ui

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.PrimaryTabRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.dp

class MainActivity : ComponentActivity() {
    private val model: AppViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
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
    }

@Composable
fun App(model: AppViewModel) {
    MathelierTheme(model.look.isDark()) {
        Surface(Modifier.fillMaxSize()) {
            Column(Modifier.safeDrawingPadding().imePadding()) {
                if (model.showSettings) {
                    SettingsScreen(model)
                } else {
                    Screens(model)
                }
            }
        }
    }
}

@Composable
private fun Screens(model: AppViewModel) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        PrimaryTabRow(selectedTabIndex = model.tab.ordinal, Modifier.weight(1f)) {
            for (tab in Screen.entries) {
                Tab(selected = model.tab == tab, onClick = { model.openScreen(tab) }) {
                    // Five names side by side only fit in small print.
                    Column(Modifier.padding(vertical = 6.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                        SmallIcon(tab.icon, null)
                        Text(tab.name, style = MaterialTheme.typography.labelSmall, maxLines = 1)
                    }
                }
            }
        }
        IconAction(MathelierIcons.Settings, "Settings", onClick = { model.showSettings = true })
    }
    when (model.tab) {
        Screen.Calculator -> CalculatorScreen(model)
        Screen.Graphs -> GraphScreen(model)
        Screen.Geometry -> GeometryScreen(model)
        Screen.Data -> DataScreen(model)
        Screen.Python -> PythonScreen(model)
    }
}
