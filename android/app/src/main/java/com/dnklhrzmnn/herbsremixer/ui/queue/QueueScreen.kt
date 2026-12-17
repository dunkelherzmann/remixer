package com.dnklhrzmnn.herbsremixer.ui.queue

import android.widget.Toast
import androidx.compose.runtime.LaunchedEffect
import com.dnklhrzmnn.herbsremixer.ui.job.tags.TagsWritten
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.core.Change
import com.dnklhrzmnn.herbsremixer.core.QueueView
import com.dnklhrzmnn.herbsremixer.nav.Dest
import com.dnklhrzmnn.herbsremixer.nav.Navigator
import com.dnklhrzmnn.herbsremixer.ui.importscreen.ImportWork
import com.dnklhrzmnn.herbsremixer.ui.job.release.WebCovers
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink
import com.dnklhrzmnn.herbsremixer.ui.failureText

/** The changes that alter what the Queue shows. */
private fun Change.touchesQueue() = this is Change.Queue || this is Change.Job || this is Change.History

/** A count that goes up on every change to the queue, so what reads the queue reads it again. */
@Composable
private fun rememberQueueReads(work: QueueWork?): Int {
    var reads by remember { mutableIntStateOf(0) }
    DisposableEffect(work) {
        val watch = work?.let { runCatching { CoreLink.watch { c -> if (c.touchesQueue()) reads++ } }.getOrNull() }
        onDispose { watch?.close() }
    }
    return reads
}

/** The queue's jobs and how many of them wait for the user. */
data class QueueCount(val jobs: Int, val waiting: Int)

/** The navigation bar's count on Queue [2]: its badge and its tooltip. Nothing without the core's library. */
@Composable
fun rememberQueueCount(): QueueCount {
    val work = QueueWork.app
    val reads = rememberQueueReads(work)
    return remember(work, reads) {
        work?.let { w -> runCatching { w.view().let { v -> QueueCount(v.groups.sumOf { it.jobs.size }, v.waitingForYou.toInt()) } }.getOrNull() }
            ?: QueueCount(0, 0)
    }
}

/**
 * Queue on the backend: reads the queue again on every change, opens a job's screen, and says when a call fails.
 * Start's note ("4 jobs started" with Undo) shows here, as Start opens the Queue. Without the core's library it shows
 * the empty Queue.
 */
@Composable
fun QueueScreen(nav: Navigator, work: QueueWork? = QueueWork.app, start: ImportWork? = ImportWork.app) {
    var reads by remember { mutableIntStateOf(0) }
    val changes = rememberQueueReads(work)
    val view = remember(work, reads, changes) { work?.let { runCatching { it.view() }.getOrNull() } ?: QueueView(emptyList(), 0u, false) }
    val lone = remember(view) { work?.lone(view).orEmpty() }
    val context = LocalContext.current
    val written = TagsWritten.last
    LaunchedEffect(written) {
        if (written != null && TagsWritten.last === written) {
            TagsWritten.last = null
            val n = written.files.toInt()
            Toast.makeText(context, context.resources.getQuantityString(R.plurals.tags_written, n, n, written.folder),
                Toast.LENGTH_LONG).show()
        }
    }

    fun <T> said(r: Result<T>): Result<T> {
        r.exceptionOrNull()?.let { e ->
            Toast.makeText(context, context.getString(R.string.queue_failed_call, failureText(e, context.resources)), Toast.LENGTH_LONG).show()
        }
        reads++
        return r
    }
    val actions = object : QueueActions {
        override fun open(id: ULong) = nav.open(Dest.Job(id.toString()))
        override fun pauseAll(): Boolean = work != null && said(work.pauseAll()).isSuccess
        override fun undoPauseAll() { work?.let { said(it.undoPauseAll()) } }
        override fun resumeAll() { work?.let { said(it.resumeAll()) } }
        override fun pause(id: ULong) { work?.let { said(it.pause(id)) } }
        override fun resume(id: ULong) { work?.let { said(it.resume(id)) } }
        override fun cancel(id: ULong) { work?.let { said(it.cancel(id)) } }
        override fun remove(id: ULong) {
            work?.let { w ->
                com.dnklhrzmnn.herbsremixer.ui.OffMain.run({ w.remove(id) }) { said(it) }
            }
        }
        override fun removeSelected(ids: List<ULong>) {
            work?.let { w ->
                com.dnklhrzmnn.herbsremixer.ui.OffMain.run({ w.removeSelected(ids) }) { said(it) }
            }
        }
        override fun moveToAlbum(fileId: ULong, toJob: ULong?): Boolean =
            work != null && said(work.moveToAlbum(fileId, toJob)).isSuccess
        override fun undoStart() {
            start?.claimUndoStart()?.let { undo ->
                com.dnklhrzmnn.herbsremixer.ui.OffMain.run(undo) { said(it) }
            }
        }
        override fun forgetStart() { start?.forgetStart() }
    }
    QueueShell(view, lone, actions, startedCount = start?.startedCount, covers = WebCovers)
}
