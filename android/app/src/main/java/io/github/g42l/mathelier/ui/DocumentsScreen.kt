package io.github.g42l.mathelier.ui

import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.g42l.mathelier.core.Documents
import io.github.g42l.mathelier.core.tr

private const val JSON = "application/json"

/** Every document, to open, name, copy and delete, and files from elsewhere. */
@Composable
fun DocumentsScreen(model: AppViewModel) {
    fun close() {
        model.showDocuments = false
        model.showSettings = false
    }
    var naming by remember { mutableStateOf<Documents.Item?>(null) }
    // Some apps don't give JSON files their proper type.
    val open = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) model.openFile(uri)
    }
    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument(JSON)) { uri ->
        if (uri != null) model.saveCopy(uri)
    }
    BackHandler { model.showDocuments = false }
    naming?.let { item ->
        NameDialog(item, onDismiss = { naming = null }) {
            model.renameDocument(item.id, it)
            naming = null
        }
    }

    Column(Modifier.fillMaxSize()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            IconAction(MathelierIcons.Back, tr("Back"), onClick = { model.showDocuments = false })
            Title(tr("Documents"))
        }
        Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = 32.dp)) {
            for (item in model.documents) {
                val chosen = item.id == model.openDocument.id
                Row(
                    Modifier
                        .fillMaxWidth()
                        .background(if (chosen) MaterialTheme.colorScheme.primaryContainer else Color.Transparent)
                        .padding(start = 16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        item.name,
                        Modifier
                            .weight(1f)
                            .clickable {
                                model.openDocument(item.id)
                                if (model.openDocument.id == item.id) close()
                            }
                            .semantics { selected = chosen }
                            .padding(vertical = 14.dp),
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    IconAction(MathelierIcons.Edit, tr("Rename {0}", item.name), onClick = { naming = item })
                    IconAction(MathelierIcons.Copy, tr("Copy {0}", item.name), onClick = { model.copyDocument(item.id) })
                    IconAction(MathelierIcons.Delete, tr("Delete {0}", item.name), onClick = { model.deleteDocument(item.id) })
                }
                HorizontalDivider()
            }
            model.deletedDocument?.let {
                Line(MathelierIcons.Undo, tr("Bring back {0}", it.name), model::bringDocumentBack)
            }
            Line(MathelierIcons.Add, tr("New document")) {
                model.newDocument()
                if (model.fileMessage?.failed != true) close()
            }
            Line(MathelierIcons.Text, tr("Open a file")) { open.launch(arrayOf(JSON, "text/*", "application/octet-stream")) }
            Line(MathelierIcons.Save, tr("Save a copy of {0}", model.openDocument.name)) {
                save.launch(fileName(model.openDocument.name))
            }
            model.fileMessage?.let {
                Text(
                    it.text,
                    Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
                    color = if (it.failed) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurface,
                )
            }
            Note(tr("Documents are saved automatically on this device. A copy as a file is for other devices, or to keep safe."))
        }
    }
}

/** Without what some file systems don't allow. */
private fun fileName(name: String) = name.map { if (it in "/\\:*?\"<>|") '-' else it }.joinToString("") + ".json"

@Composable
private fun NameDialog(item: Documents.Item, onDismiss: () -> Unit, onDone: (String) -> Unit) {
    var name by remember(item) { mutableStateOf(item.name) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(tr("Name of the document")) },
        text = {
            OutlinedTextField(
                value = name,
                onValueChange = { name = it.take(Documents.MAX_NAME) },
                label = { Text(tr("Name")) },
                singleLine = true,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                keyboardActions = KeyboardActions(onDone = { if (name.isNotBlank()) onDone(name) }),
            )
        },
        confirmButton = { TextButton(onClick = { onDone(name) }, enabled = name.isNotBlank()) { Text(tr("Done")) } },
        dismissButton = { TextButton(onClick = onDismiss) { Text(tr("Cancel")) } },
    )
}
