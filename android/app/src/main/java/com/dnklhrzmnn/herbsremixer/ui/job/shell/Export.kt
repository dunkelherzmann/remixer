package com.dnklhrzmnn.herbsremixer.ui.job.shell

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.ui.failureText

/** What an export sheet's buttons do: the job's ⋮ ▸ Export… and History's Export Cue Sheet…. */
interface ExportActions {
    fun saveToFiles(name: String, text: String)
    fun share(name: String, text: String)
    fun copy(text: String)
}

/** Save to Files… through Files' picker, Share… through the Share sheet, Copy to the clipboard under [label]. */
@Composable
fun rememberExportActions(label: String): ExportActions {
    val context = LocalContext.current
    // Saveable: the activity can be recreated (rotation) while Files' picker is up, and the text must outlive it.
    var pending by rememberSaveable { mutableStateOf("") }
    fun saver(mime: String) = ActivityResultContracts.CreateDocument(mime)
    val saveTxt = rememberLauncherForActivityResult(saver("text/plain")) { uri -> uri?.let { write(context, it, pending) } }
    val saveCue = rememberLauncherForActivityResult(saver("application/x-cue")) { uri -> uri?.let { write(context, it, pending) } }
    return remember(label) {
        object : ExportActions {
            override fun saveToFiles(name: String, text: String) {
                pending = text
                if (name.endsWith(".cue")) saveCue.launch(name) else saveTxt.launch(name)
            }
            override fun share(name: String, text: String) {
                val send = Intent(Intent.ACTION_SEND).setType("text/plain")
                    .putExtra(Intent.EXTRA_TEXT, text).putExtra(Intent.EXTRA_SUBJECT, name)
                context.startActivity(Intent.createChooser(send, name))
            }
            override fun copy(text: String) {
                val clip = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                clip.setPrimaryClip(ClipData.newPlainText(label, text))
            }
        }
    }
}

/** Writes the export where Files' picker said; a write that fails says so (a toast: the sheet may be gone). */
private fun write(context: Context, uri: android.net.Uri, text: String) {
    val done = runCatching {
        val out = context.contentResolver.openOutputStream(uri, "wt") ?: error("the folder gave no file to write")
        out.use { it.write(text.toByteArray()) }
    }
    done.exceptionOrNull()?.let { e ->
        Toast.makeText(context, context.getString(R.string.job_save_failed, failureText(e, context.resources)), Toast.LENGTH_LONG).show()
    }
}
