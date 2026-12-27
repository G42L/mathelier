package dev.quire.ui

import android.app.Application
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.quire.cas.CasClient
import dev.quire.cas.CasReply
import kotlinx.coroutines.launch

data class Entry(val input: String, val reply: CasReply)

class CalculatorViewModel(app: Application) : AndroidViewModel(app) {
    private val cas = CasClient(app)
    val history = mutableStateListOf<Entry>()
    var running by mutableStateOf(false)
        private set

    fun evaluate(expression: String) {
        if (running || expression.isBlank()) return
        running = true
        viewModelScope.launch {
            try {
                history += Entry(expression, cas.evaluate(expression))
            } finally {
                running = false
            }
        }
    }

    fun stop() = cas.stop()

    override fun onCleared() = cas.close()
}

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            MaterialTheme {
                Surface(Modifier.fillMaxSize()) { Calculator(viewModel()) }
            }
        }
    }
}

@Composable
private fun Calculator(model: CalculatorViewModel) {
    var input by rememberSaveable { mutableStateOf("integrate(x*sin(x),x)") }
    val list = rememberLazyListState()
    LaunchedEffect(model.history.size) {
        if (model.history.isNotEmpty()) list.animateScrollToItem(model.history.lastIndex)
    }
    val submit = {
        if (!model.running) {
            model.evaluate(input)
            input = ""
        }
    }

    Column(Modifier.fillMaxSize().safeDrawingPadding().imePadding().padding(16.dp)) {
        LazyColumn(
            Modifier.weight(1f).fillMaxWidth(),
            state = list,
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            items(model.history) { HistoryItem(it) }
        }
        Row(
            Modifier.fillMaxWidth().padding(top = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            OutlinedTextField(
                value = input,
                onValueChange = { input = it },
                modifier = Modifier.weight(1f),
                label = { Text("Expression") },
                singleLine = true,
                keyboardOptions = KeyboardOptions(
                    capitalization = KeyboardCapitalization.None,
                    autoCorrectEnabled = false,
                    imeAction = ImeAction.Done,
                ),
                keyboardActions = KeyboardActions(onDone = { submit() }),
            )
            if (model.running) {
                Button(onClick = model::stop) { Text("Stop") }
            } else {
                Button(onClick = submit) { Text("Enter") }
            }
        }
    }
}

@Composable
private fun HistoryItem(entry: Entry) {
    SelectionContainer {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(entry.input, color = MaterialTheme.colorScheme.onSurfaceVariant)
            when (val reply = entry.reply) {
                is CasReply.Value -> {
                    Text(
                        reply.exact,
                        fontFamily = FontFamily.Monospace,
                        style = MaterialTheme.typography.titleMedium,
                    )
                    reply.approx?.let { Text("≈ $it", fontFamily = FontFamily.Monospace) }
                }
                is CasReply.Failure -> Text(
                    if (reply.engineRestarted) "${reply.message}. Stored variables were cleared."
                    else reply.message,
                    color = MaterialTheme.colorScheme.error,
                )
            }
        }
    }
}
