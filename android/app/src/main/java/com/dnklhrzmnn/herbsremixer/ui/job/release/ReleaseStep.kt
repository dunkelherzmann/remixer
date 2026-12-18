package com.dnklhrzmnn.herbsremixer.ui.job.release

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import com.dnklhrzmnn.herbsremixer.core.Change
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink
import kotlinx.coroutines.Dispatchers

/**
 * A job's Release step (§10.3): [ReleasePicker] on the app's backend for job [jobId], reading the releases again
 * whenever the backend reports a change to the job. [onUsed] runs after Use This Release (the frame can then show
 * the Split step if a split point is flagged, else Tags).
 */
@Composable
fun ReleaseStep(jobId: String, onUsed: () -> Unit = {}, onEditTags: (() -> Unit)? = null, onSearch: (() -> Unit)? = null) {
    val id = jobId.toULongOrNull() ?: return
    var reads by remember { mutableIntStateOf(0) }
    DisposableEffect(id) {
        val watch = CoreLink.watch { c -> if (c is Change.Job && c.id == id) reads++ }
        onDispose { watch.close() }
    }
    val source = remember(id) { BackendRelease(CoreLink.backend, id) }
    ReleasePicker(source, WebCovers, reads = reads, work = Dispatchers.IO, onUsed = onUsed, onEditTags = onEditTags, onSearch = onSearch)
}
