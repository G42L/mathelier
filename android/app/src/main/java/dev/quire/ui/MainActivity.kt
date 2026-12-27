package dev.quire.ui

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.PrimaryTabRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

class MainActivity : ComponentActivity() {
    private val model: AppViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent { App(model) }
    }

    override fun onStop() {
        super.onStop()
        model.save()
    }
}

@Composable
fun App(model: AppViewModel) {
    QuireTheme {
        Surface(Modifier.fillMaxSize()) {
            Column(Modifier.safeDrawingPadding().imePadding()) {
                PrimaryTabRow(selectedTabIndex = model.tab.ordinal) {
                    for (tab in Screen.entries) {
                        Tab(
                            selected = model.tab == tab,
                            onClick = { model.openScreen(tab) },
                            text = { Text(tab.name) },
                        )
                    }
                }
                when (model.tab) {
                    Screen.Calculator -> CalculatorScreen(model)
                    Screen.Graphs -> GraphScreen(model)
                    Screen.Geometry -> GeometryScreen(model)
                    Screen.Data -> DataScreen(model)
                }
            }
        }
    }
}
