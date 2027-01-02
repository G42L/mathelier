package io.github.g42l.mathelier.ui

import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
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
import io.github.g42l.mathelier.core.Notation
import io.github.g42l.mathelier.core.Numbers
import io.github.g42l.mathelier.core.tr
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

const val SOURCE_CODE = "https://github.com/G42L/mathelier"
private const val PRIVACY = "$SOURCE_CODE/blob/main/PRIVACY.md"
private const val MAIL = "g42l.dev@gmail.com"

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

    Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = 32.dp)) {
        Heading(tr("Document"))
        Line(MathelierIcons.Open, model.openDocument.name) { model.showDocuments = true }
        Note(tr("Everything in the app belongs to the open document. Here you can switch to another one. Or hold the settings icon."))

        Heading(tr("Angles"))
        Toggle(listOf(false, true), model.document.degrees, { if (it) tr("Degrees") else tr("Radians") }, model::changeDegrees)
        Note(tr("For the calculator, graphs and table. Variables keep their values. Python always uses radians, and geometry shows degrees."))

        Heading(tr("Numbers"))
        Toggle(Numbers.entries, model.document.numbers, { it.label }, model::changeNumbers, { it.spoken })
        Note(tr("With complex numbers, solve and factor also find complex answers. They are shown as a+bi or as r·e^(iθ)."))

        Heading(tr("Results"))
        Note(tr("Decimals"))
        DecimalsMenu(model)
        Spacer(Modifier.height(8.dp))
        Toggle(Notation.entries, model.notation, { it.example }, { model.changeFormat(model.decimals, it) }, { it.spoken })
        Spacer(Modifier.height(8.dp))
        Toggle(
            listOf(false, true), model.decimalFirst, { if (it) "1.414" else "√2" }, model::changeDecimalFirst,
            { if (it) tr("Decimal form first") else tr("Exact form first") },
        )
        Note(tr("This is only how results of the calculator look. The app calculates and copies with all digits."))

        Heading(tr("Language"))
        LanguageMenu(model)
        Heading(tr("Colours"))
        Toggle(Look.entries, model.look, { it.label }, model::changeLook)
        Note(tr("Accent colour"))
        AccentChoice(model.accent, model::changeAccent)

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

@Composable
internal fun Heading(text: String) = Text(
    text,
    Modifier.padding(start = 16.dp, end = 16.dp, top = 24.dp, bottom = 4.dp).semantics { heading() },
    style = MaterialTheme.typography.titleMedium,
    color = MaterialTheme.colorScheme.primary,
)

@Composable
internal fun Note(text: String) = Text(
    text,
    Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
    style = MaterialTheme.typography.bodyMedium,
    color = MaterialTheme.colorScheme.onSurfaceVariant,
)

/** One of a few, all in sight. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun <T> Toggle(
    choices: List<T>,
    chosen: T,
    label: (T) -> String,
    onChoose: (T) -> Unit,
    spoken: ((T) -> String)? = null,
    modifier: Modifier = Modifier.padding(horizontal = 16.dp),
) {
    fun named(choice: T) = if (spoken == null) Modifier else Modifier.semantics { contentDescription = spoken(choice) }
    if (LocalDensity.current.fontScale > 1.5f) {
        // Words this large need a line of their own.
        FlowRow(modifier, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for (choice in choices) FilterChip(choice == chosen, { onChoose(choice) }, { Text(label(choice)) }, named(choice))
        }
        return
    }
    SingleChoiceSegmentedButtonRow(modifier.widthIn(max = 480.dp).fillMaxWidth().height(IntrinsicSize.Min)) {
        choices.forEachIndexed { i, choice ->
            SegmentedButton(
                selected = choice == chosen,
                onClick = { onChoose(choice) },
                // As high as the one with the longest words.
                modifier = named(choice).fillMaxHeight(),
                shape = SegmentedButtonDefaults.itemShape(i, choices.size),
                // The colour says it, and long words need the room.
                icon = {},
            ) { Text(label(choice), textAlign = TextAlign.Center) }
        }
    }
}

@Composable
private fun LanguageMenu(model: AppViewModel) {
    val like = "${tr("System")} (${model.phoneLanguage().title})"
    Menu(tr("Language"), listOf(null) + Language.entries, model.chosenLanguage, { it?.title ?: like }, model::changeLanguage)
}

@Composable
private fun DecimalsMenu(model: AppViewModel) {
    val all = tr("As many as there are")
    Menu(tr("Decimals"), listOf(null) + (0..MAX_DECIMALS), model.decimals, { it?.toString() ?: all }) { model.changeFormat(it, model.notation) }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun <T> Menu(name: String, choices: List<T>, chosen: T, label: (T) -> String, onChoose: (T) -> Unit) {
    var open by rememberSaveable { mutableStateOf(false) }
    ExposedDropdownMenuBox(open, { open = it }, Modifier.padding(horizontal = 16.dp).widthIn(max = 480.dp).fillMaxWidth()) {
        OutlinedTextField(
            value = label(chosen),
            onValueChange = {},
            readOnly = true,
            maxLines = 2,
            modifier = Modifier.menuAnchor(ExposedDropdownMenuAnchorType.PrimaryNotEditable).fillMaxWidth()
                .semantics { contentDescription = name },
            trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(open) },
        )
        ExposedDropdownMenu(open, { open = false }) {
            for (choice in choices) {
                DropdownMenuItem(
                    text = { Text(label(choice), fontWeight = if (choice == chosen) FontWeight.Bold else null) },
                    onClick = {
                        open = false
                        onChoose(choice)
                    },
                )
            }
        }
    }
}

@Composable
internal fun Line(icon: ImageVector, text: String, onClick: () -> Unit) {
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
