package com.dnklhrzmnn.herbsremixer.ui.queue

import com.dnklhrzmnn.herbsremixer.core.AudioFile
import com.dnklhrzmnn.herbsremixer.core.BackendInterface
import com.dnklhrzmnn.herbsremixer.core.JobKind
import com.dnklhrzmnn.herbsremixer.core.QueueSection
import com.dnklhrzmnn.herbsremixer.core.QueueView
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink
import com.dnklhrzmnn.herbsremixer.ui.job.shell.OnPaths

/**
 * The Queue's work on the backend, apart from the screen so it can be tested on the JVM. Every failure comes back as
 * the call's Throwable for the screen to say.
 */
class QueueWork(private val backend: BackendInterface) {
    /** The jobs that were paused one by one when Pause All was tapped: its Undo leaves them paused. */
    @Volatile private var pausedBefore: List<ULong> = emptyList()

    // A successful write can briefly need its verification data while the originals prompt is open.
    fun view(): QueueView = backend.queue().let { view ->
        view.copy(groups = view.groups.mapNotNull { group ->
            val remaining = group.jobs.filterNot { it.state is com.dnklhrzmnn.herbsremixer.core.JobState.Done }
            if (remaining.isEmpty()) null else group.copy(jobs = remaining)
        })
    }

    /** The file of each job that is one lone track: its card shows the file's name and length. A job gone since
     *  [view] was read is left out. */
    fun lone(view: QueueView): Map<ULong, AudioFile> = view.groups.flatMap { it.jobs }
        .filter { it.kind == JobKind.TAG_TRACKS }
        .mapNotNull { card -> runCatching { backend.job(card.id) }.getOrNull()?.files?.singleOrNull()?.let { card.id to it } }
        .toMap()

    fun pauseAll(): Result<Unit> = runCatching {
        val v = backend.queue()
        // While the queue is paused every card reads paused: only before it can the ones paused alone be told apart.
        if (!v.paused) {
            pausedBefore = v.groups.filter { it.section != QueueSection.DONE }.flatMap { it.jobs }.filter { it.paused }.map { it.id }
        }
        backend.pauseAll()
    }

    /** Undo after Pause All: the queue goes on, but a job paused on its own before stays paused. */
    fun undoPauseAll(): Result<Unit> = runCatching {
        backend.resumeAll()
        pausedBefore.forEach { id -> runCatching { backend.pauseJob(id) } }
        pausedBefore = emptyList()
    }

    fun resumeAll(): Result<Unit> = runCatching { backend.resumeAll(); pausedBefore = emptyList() }
    fun pause(id: ULong): Result<Unit> = runCatching { backend.pauseJob(id) }
    fun resume(id: ULong): Result<Unit> = runCatching { backend.resumeJob(id) }
    fun cancel(id: ULong): Result<Unit> = runCatching { backend.cancelJob(id) }

    fun remove(id: ULong): Result<Unit> = runCatching { backend.removeJob(id, false) }

    fun removeSelected(ids: List<ULong>): Result<Unit> =
        if (backend is OnPaths) backend.removeSelected(ids)
        else ids.map { remove(it) }.firstOrNull { it.isFailure } ?: Result.success(Unit)

    /** Moves a lone track's file into the job [toJob], or into a job of its own (null); returns the job it is in. */
    fun moveToAlbum(fileId: ULong, toJob: ULong?): Result<ULong> = runCatching { backend.moveToAlbum(fileId, toJob) }

    companion object {
        /** The app's one, on CoreLink's backend; null without the core's library (the JVM tests of the frame). */
        val app: QueueWork? by lazy { runCatching { QueueWork(CoreLink.backend) }.getOrNull() }
    }
}
