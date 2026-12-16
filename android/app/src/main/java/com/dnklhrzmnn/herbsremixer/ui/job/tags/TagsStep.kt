package com.dnklhrzmnn.herbsremixer.ui.job.tags

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import com.dnklhrzmnn.herbsremixer.core.Change
import com.dnklhrzmnn.herbsremixer.core.WriteOutcome
import com.dnklhrzmnn.herbsremixer.ui.job.release.WebCovers
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink
import kotlinx.coroutines.Dispatchers

/**
 * A job's Tags step (§10.4): [TagPreview] on the app's backend for job [jobId], reading the preview again whenever
 * the backend reports a change to the job. [onCheckSplitPoint] (the question's Check Split Point) should show the
 * Split step; after a write the job is done and its frame closes ([TagsWritten] keeps what was written).
 */
@Composable
fun TagsStep(jobId: String, onCheckSplitPoint: () -> Unit = {}, onWritten: (WriteOutcome) -> Unit = {}) {
    val id = jobId.toULongOrNull() ?: return
    var reads by remember { mutableIntStateOf(0) }
    DisposableEffect(id) {
        val watch = CoreLink.watch { c -> if (c is Change.Job && c.id == id) reads++ }
        onDispose { watch.close() }
    }
    val source = remember(id) { BackendTags(CoreLink.backend, id) }
    TagPreview(
        source, WebCovers, reads = reads, work = Dispatchers.IO,
        onCheckSplitPoint = onCheckSplitPoint, onWritten = onWritten,
    )
}
