package com.dnklhrzmnn.herbsremixer.ui.queue

import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.dnklhrzmnn.herbsremixer.R

/** Match Cancel Job’s position, leaving room for the list when the phone is sideways. */
@Composable
internal fun QueueQuestion(onDismiss: () -> Unit, content: @Composable () -> Unit) {
    val dismiss by rememberUpdatedState(onDismiss)
    Dialog(onDismissRequest = onDismiss, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        BoxWithConstraints(Modifier.fillMaxSize(), contentAlignment = Alignment.TopCenter) {
            Box(Modifier.matchParentSize().pointerInput(Unit) { detectTapGestures { dismiss() } })
            val top = if (maxHeight >= 640.dp) 120.dp else 12.dp
            Surface(
                modifier = Modifier.padding(start = 24.dp, end = 24.dp, top = top, bottom = 12.dp)
                    .widthIn(max = 480.dp).fillMaxWidth(),
                shape = MaterialTheme.shapes.extraLarge,
                color = MaterialTheme.colorScheme.surfaceContainerHigh,
                content = content,
            )
        }
    }
}

/** A fixed list for both steps. New arrivals can never join a pending confirmation. */
@Composable
internal fun <K> BulkChoice(
    labels: Map<K, String>,
    originals: Boolean,
    busy: Boolean,
    onKeep: () -> Unit,
    onConfirm: (Set<K>) -> Unit,
    initiallySelected: Set<K> = emptySet(),
    initiallyConfirming: Boolean = false,
) {
    val singleOriginal = originals && labels.size == 1
    var selected by remember(labels) { mutableStateOf(initiallySelected) }
    var confirming by remember(labels) { mutableStateOf(initiallyConfirming) }
    // A rapid second tap on Review must never confirm the next dialog.
    var ready by remember(labels, confirming) { mutableStateOf(initiallyConfirming) }
    LaunchedEffect(labels, confirming) {
        if (confirming && !ready) {
            kotlinx.coroutines.delay(650)
            ready = true
        }
    }
    val rows = remember(labels, confirming) {
        labels.entries.filter { !confirming || it.key in selected }
    }
    QueueQuestion(onDismiss = { if (!busy) onKeep() }) {
        val scheme = MaterialTheme.colorScheme
        Column(Modifier.fillMaxWidth().padding(20.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            key(confirming) {
                LazyColumn(Modifier.weight(1f, fill = false), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    item {
                        val title = when {
                            singleOriginal && confirming -> R.string.original_title
                            singleOriginal -> R.string.bulk_single_title
                            originals && confirming -> R.string.bulk_original_confirm
                            originals -> R.string.bulk_original_title
                            confirming -> R.string.bulk_queue_confirm
                            else -> R.string.bulk_queue_title
                        }
                        Text(stringResource(title), style = MaterialTheme.typography.titleLarge)
                        Text(
                            stringResource(when {
                                singleOriginal -> R.string.original_body
                                originals -> R.string.bulk_original_body
                                else -> R.string.bulk_queue_body
                            }),
                            modifier = Modifier.padding(vertical = 8.dp),
                        )
                        if (!confirming && labels.size > 1) {
                            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                val size = Modifier.heightIn(min = 48.dp)
                                if (selected.size < labels.size) {
                                    TextButton(onClick = { selected = labels.keys.toSet() }, modifier = size) {
                                        Text(stringResource(R.string.bulk_select_all))
                                    }
                                }
                                if (selected.isNotEmpty()) {
                                    TextButton(onClick = { selected = emptySet() }, modifier = size) {
                                        Text(stringResource(R.string.bulk_deselect_all))
                                    }
                                }
                            }
                        }
                    }
                    items(rows) { (id, name) ->
                        val checked = id in selected
                        val toggle = if (confirming) Modifier else Modifier.toggleable(checked, role = Role.Checkbox) {
                            selected = if (it) selected + id else selected - id
                        }
                        Row(
                            Modifier.fillMaxWidth().then(toggle).heightIn(min = 48.dp).padding(vertical = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            if (!confirming) Checkbox(checked, null, Modifier.size(48.dp))
                            Text(name, style = MaterialTheme.typography.bodyMedium)
                        }
                    }
                }
            }
            val button = Modifier.fillMaxWidth().heightIn(min = 48.dp)
            Button(
                onClick = onKeep, enabled = !busy, modifier = button,
                colors = ButtonDefaults.buttonColors(
                    disabledContainerColor = scheme.surfaceVariant, disabledContentColor = scheme.onSurface,
                ),
            ) {
                Text(stringResource(when {
                    singleOriginal -> R.string.original_keep
                    originals -> R.string.bulk_original_keep
                    else -> R.string.queue_cancel_no
                }))
            }
            OutlinedButton(
                onClick = {
                    if (!confirming) confirming = true
                    else if (ready && !busy) onConfirm(selected)
                },
                enabled = selected.isNotEmpty() && !busy && (!confirming || ready),
                modifier = button,
                colors = ButtonDefaults.outlinedButtonColors(
                    contentColor = scheme.error, disabledContentColor = scheme.onSurfaceVariant,
                ),
            ) {
                val action = when {
                    busy -> R.string.original_checking
                    !confirming -> R.string.bulk_review
                    singleOriginal -> R.string.original_delete
                    originals -> R.string.bulk_original_delete
                    else -> R.string.queue_menu_remove
                }
                Text(stringResource(action, selected.size))
            }
        }
    }
}
