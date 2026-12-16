package com.dnklhrzmnn.herbsremixer.ui.job.split

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import com.dnklhrzmnn.herbsremixer.core.Change
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink
import kotlinx.coroutines.Dispatchers

/**
 * A job's Split step, the waveform editor (§4): [SplitEditor] on the app's backend for job [jobId], reading the job
 * again whenever the backend reports a change to it (the frame's Undo and Redo among them), and playing Preview
 * from the job's long file.
 */
@Composable
fun SplitStep(jobId: String) {
    val id = jobId.toULongOrNull() ?: return
    val backend = CoreLink.backend
    val context = LocalContext.current
    var reads by remember { mutableIntStateOf(0) }
    DisposableEffect(id) {
        val watch = CoreLink.watch { c -> if (c is Change.Job && c.id == id) reads++ }
        onDispose { watch.close() }
    }
    val source = remember(id) { BackendSource(backend, id) }
    val uri = remember(id) { runCatching { backend.job(id).files.firstOrNull()?.uri }.getOrNull().orEmpty() }
    val previewer = remember(id, uri) { MediaPreviewer(context.applicationContext, uri) }
    DisposableEffect(previewer) { onDispose { previewer.stop() } }
    SplitEditor(source, previewer, reads = reads, work = Dispatchers.Default)
}
