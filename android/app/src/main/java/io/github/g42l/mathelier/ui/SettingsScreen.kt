package io.github.g42l.mathelier.ui

import android.content.pm.PackageManager
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.g42l.mathelier.R
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.time.LocalDate

const val SOURCE_CODE = "https://github.com/G42L/mathelier"
private const val PRIVACY = "$SOURCE_CODE/blob/main/PRIVACY.md"
private const val JSON = "application/json"

@Composable
fun SettingsScreen(model: AppViewModel) {
    var licences by remember { mutableStateOf(false) }
    BackHandler { if (licences) licences = false else model.showSettings = false }
    Column(Modifier.fillMaxSize()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            IconAction(
                MathelierIcons.Back,
                "Back",
                onClick = { if (licences) licences = false else model.showSettings = false },
            )
            Text(if (licences) "Licences" else "Settings", style = MaterialTheme.typography.titleLarge)
        }
        if (licences) Licences() else Settings(model, onLicences = { licences = true })
    }
}

@Composable
private fun Settings(model: AppViewModel, onLicences: () -> Unit) {
    var question by remember { mutableStateOf<Question?>(null) }
    // Some apps don't give JSON files their proper type.
    val open = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) model.openFile(uri)
    }
    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument(JSON)) { uri ->
        if (uri != null) model.saveCopy(uri)
    }
    question?.let { q ->
        AlertDialog(
            onDismissRequest = { question = null },
            title = { Text(q.title) },
            text = { Text("It replaces what is open now. You can go back to that once, here in the settings.") },
            confirmButton = {
                TextButton(onClick = {
                    question = null
                    q.action()
                }) { Text(q.button) }
            },
            dismissButton = { TextButton(onClick = { question = null }) { Text("Cancel") } },
        )
    }

    Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = 32.dp)) {
        Heading("Angles")
        Row(Modifier.padding(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Choice("Radians", !model.document.degrees) { model.changeDegrees(false) }
            Choice("Degrees", model.document.degrees) { model.changeDegrees(true) }
        }
        Note("For the calculator, graphs and table. Variables keep their values. Python always uses radians, and geometry shows degrees.")

        Heading("Colours")
        Row(Modifier.padding(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for (look in Look.entries) Choice(look.label, model.look == look) { model.changeLook(look) }
        }

        Heading("Document")
        Note("Everything in the app is one document. It is saved automatically.")
        Line(MathelierIcons.Save, "Save a copy") { save.launch("calculator-${LocalDate.now()}.json") }
        Line(MathelierIcons.Open, "Open a file") {
            question = Question("Open a file?", "Choose a file") { open.launch(arrayOf(JSON, "text/*", "application/octet-stream")) }
        }
        Line(MathelierIcons.Add, "New document") { question = Question("Start a new document?", "Start", model::newDocument) }
        if (model.hasPrevious) Line(MathelierIcons.Undo, "Go back to the previous document", model::openPrevious)
        model.fileMessage?.let {
            Text(
                it.text,
                Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
                color = if (it.failed) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurface,
            )
        }

        Heading("About")
        val context = LocalContext.current
        val version = remember {
            val packages = context.packageManager
            val data = packages.getApplicationInfo(context.packageName, PackageManager.GET_META_DATA).metaData
            // `commit 1a2b3c4`, if the build knew it.
            val commit = data?.getString("commit")?.trim()?.takeIf { ' ' in it }
            listOfNotNull(packages.getPackageInfo(context.packageName, 0).versionName, commit).joinToString(", ")
        }
        Note("${stringResource(R.string.app_name)} $version. Free software under the GNU GPL, version 3 or later, without any warranty.")
        Note("The app has no access to the internet and collects nothing.")
        val links = LocalUriHandler.current
        Line(MathelierIcons.Code, "Source code") { links.openUri(SOURCE_CODE) }
        Line(MathelierIcons.Shield, "Privacy policy") { links.openUri(PRIVACY) }
        Line(MathelierIcons.Text, "Licences", onLicences)
    }
}

private class Question(val title: String, val button: String, val action: () -> Unit)

@Composable
private fun Heading(text: String) = Text(
    text,
    Modifier.padding(start = 16.dp, end = 16.dp, top = 24.dp, bottom = 4.dp),
    style = MaterialTheme.typography.titleMedium,
    color = MaterialTheme.colorScheme.primary,
)

@Composable
private fun Note(text: String) = Text(
    text,
    Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
    style = MaterialTheme.typography.bodyMedium,
    color = MaterialTheme.colorScheme.onSurfaceVariant,
)

@Composable
private fun Choice(text: String, chosen: Boolean, onClick: () -> Unit) =
    FilterChip(selected = chosen, onClick = onClick, label = { Text(text) })

@Composable
private fun Line(icon: ImageVector, text: String, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().clickable(onClick = onClick).padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        SmallIcon(icon, null)
        Spacer(Modifier.width(16.dp))
        Text(text)
    }
}

@Composable
private fun Licences() {
    val assets = LocalContext.current.assets
    // The text is long: read it in pieces, and only show those in sight.
    val pieces by produceState(emptyList<String>()) {
        value = withContext(Dispatchers.IO) {
            assets.open("licences.txt").bufferedReader().use { it.readText() }.split("\n\n")
        }
    }
    LazyColumn(Modifier.padding(horizontal = 16.dp)) {
        items(pieces) {
            if (it.startsWith("=====")) HorizontalDivider(Modifier.padding(vertical = 8.dp))
            else Text(it, Modifier.padding(bottom = 8.dp), style = MaterialTheme.typography.bodySmall)
        }
    }
}
