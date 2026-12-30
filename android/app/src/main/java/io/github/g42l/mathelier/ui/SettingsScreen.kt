package io.github.g42l.mathelier.ui

import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExposedDropdownMenuAnchorType
import androidx.compose.material3.ExposedDropdownMenuBox
import androidx.compose.material3.ExposedDropdownMenuDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import io.github.g42l.mathelier.R
import io.github.g42l.mathelier.core.Language
import io.github.g42l.mathelier.core.tr
import java.time.LocalDate
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

const val SOURCE_CODE = "https://github.com/G42L/mathelier"
private const val PRIVACY = "$SOURCE_CODE/blob/main/PRIVACY.md"
private const val MAIL = "g42l.dev@gmail.com"
private const val JSON = "application/json"

@Composable
fun SettingsScreen(model: AppViewModel) {
    var licences by rememberSaveable { mutableStateOf(false) }
    BackHandler { if (licences) licences = false else model.showSettings = false }
    Column(Modifier.fillMaxSize()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            IconAction(
                MathelierIcons.Back,
                tr("Back"),
                onClick = { if (licences) licences = false else model.showSettings = false },
            )
            Title(if (licences) tr("Licences") else tr("Settings"))
        }
        if (licences) Licences() else Settings(model, onLicences = { licences = true })
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Settings(model: AppViewModel, onLicences: () -> Unit) {
    var noMail by remember { mutableStateOf(false) }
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
            text = { Text(tr("It replaces what is open now. You can go back to that once, here in the settings.")) },
            confirmButton = {
                TextButton(onClick = {
                    question = null
                    q.action()
                }) { Text(q.button) }
            },
            dismissButton = { TextButton(onClick = { question = null }) { Text(tr("Cancel")) } },
        )
    }

    Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = 32.dp)) {
        Heading(tr("Angles"))
        Toggle(listOf(false, true), model.document.degrees, { if (it) tr("Degrees") else tr("Radians") }, model::changeDegrees)
        Note(tr("For the calculator, graphs and table. Variables keep their values. Python always uses radians, and geometry shows degrees."))

        Heading(tr("Language"))
        LanguageMenu(model)
        Heading(tr("Colours"))
        Toggle(Look.entries, model.look, { it.label }, model::changeLook)
        Note(tr("Accent colour"))
        AccentChoice(model.accent, model::changeAccent)

        Heading(tr("Document"))
        Note(tr("Everything in the app is one document. It is saved automatically."))
        Line(MathelierIcons.Save, tr("Save a copy")) { save.launch("mathelier-${LocalDate.now()}.json") }
        Line(MathelierIcons.Open, tr("Open a file")) {
            question = Question(tr("Open a file?"), tr("Choose a file")) { open.launch(arrayOf(JSON, "text/*", "application/octet-stream")) }
        }
        Line(MathelierIcons.Add, tr("New document")) { question = Question(tr("Start a new document?"), tr("Start"), model::newDocument) }
        if (model.hasPrevious) Line(MathelierIcons.Undo, tr("Go back to the previous document"), model::openPrevious)
        model.fileMessage?.let {
            Text(
                it.text,
                Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
                color = if (it.failed) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurface,
            )
        }

        Heading(tr("About"))
        val context = LocalContext.current
        val version = remember {
            val packages = context.packageManager
            val data = packages.getApplicationInfo(context.packageName, PackageManager.GET_META_DATA).metaData
            // `commit 1a2b3c4`, if the build knew it.
            val commit = data?.getString("commit")?.trim()?.takeIf { ' ' in it }
            listOfNotNull(packages.getPackageInfo(context.packageName, 0).versionName, commit).joinToString(", ")
        }
        Note(tr("{0} {1}. Free software under the GNU GPL, version 3 or later, without any warranty.", stringResource(R.string.app_name), version))
        Note(tr("The app has no access to the internet and collects nothing."))
        val links = LocalUriHandler.current
        val phone = "${Build.MANUFACTURER} ${Build.MODEL}, Android ${Build.VERSION.RELEASE}"
        Line(MathelierIcons.Next, tr("Introduction")) { model.showIntro = true }
        Line(MathelierIcons.Mail, tr("Send feedback")) {
            // Without an app for mail there is nobody to open it.
            runCatching {
                links.openUri("mailto:$MAIL?subject=" + Uri.encode("Mathelier $version") + "&body=" + Uri.encode("\n\n$phone"))
            }.onFailure { noMail = true }
        }
        if (noMail) Note(tr("There is no app for mail here. The address is {0}", MAIL))
        Line(MathelierIcons.Code, tr("Source code")) { links.openUri(SOURCE_CODE) }
        Line(MathelierIcons.Shield, tr("Privacy policy")) { links.openUri(PRIVACY) }
        Line(MathelierIcons.Text, tr("Licences"), onLicences)
    }
}

private class Question(val title: String, val button: String, val action: () -> Unit)

@Composable
private fun Heading(text: String) = Text(
    text,
    Modifier.padding(start = 16.dp, end = 16.dp, top = 24.dp, bottom = 4.dp).semantics { heading() },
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

/** One of a few, all in sight. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun <T> Toggle(choices: List<T>, chosen: T, label: (T) -> String, onChoose: (T) -> Unit) {
    if (LocalDensity.current.fontScale > 1.5f) {
        // Words this large need a line of their own.
        FlowRow(Modifier.padding(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for (choice in choices) FilterChip(choice == chosen, { onChoose(choice) }, { Text(label(choice)) })
        }
        return
    }
    SingleChoiceSegmentedButtonRow(Modifier.padding(horizontal = 16.dp).widthIn(max = 480.dp).fillMaxWidth()) {
        choices.forEachIndexed { i, choice ->
            SegmentedButton(
                selected = choice == chosen,
                onClick = { onChoose(choice) },
                shape = SegmentedButtonDefaults.itemShape(i, choices.size),
                // The colour says it, and long words need the room.
                icon = {},
            ) { Text(label(choice), textAlign = TextAlign.Center) }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun LanguageMenu(model: AppViewModel) {
    var open by rememberSaveable { mutableStateOf(false) }
    val like = "${tr("Like the phone")} (${model.phoneLanguage().title})"
    ExposedDropdownMenuBox(open, { open = it }, Modifier.padding(horizontal = 16.dp).widthIn(max = 480.dp).fillMaxWidth()) {
        OutlinedTextField(
            value = model.chosenLanguage?.title ?: like,
            onValueChange = {},
            readOnly = true,
            maxLines = 2,
            modifier = Modifier.menuAnchor(ExposedDropdownMenuAnchorType.PrimaryNotEditable).fillMaxWidth()
                .semantics { contentDescription = tr("Language") },
            trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(open) },
        )
        ExposedDropdownMenu(open, { open = false }) {
            for (language in listOf(null) + Language.entries) {
                DropdownMenuItem(
                    text = {
                        Text(language?.title ?: like, fontWeight = if (language == model.chosenLanguage) FontWeight.Bold else null)
                    },
                    onClick = {
                        open = false
                        model.changeLanguage(language)
                    },
                )
            }
        }
    }
}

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
