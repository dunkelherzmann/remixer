package com.dnklhrzmnn.herbsremixer.ui.job.shell

import android.widget.Toast
import androidx.compose.ui.platform.LocalContext
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.core.CandidatesView
import com.dnklhrzmnn.herbsremixer.ui.job.release.holding
import com.dnklhrzmnn.herbsremixer.core.BackendInterface
import com.dnklhrzmnn.herbsremixer.core.Change
import com.dnklhrzmnn.herbsremixer.core.JobKind
import com.dnklhrzmnn.herbsremixer.core.JobState
import com.dnklhrzmnn.herbsremixer.nav.Dest
import com.dnklhrzmnn.herbsremixer.nav.Navigator
import com.dnklhrzmnn.herbsremixer.ui.job.release.ReleaseStep
import com.dnklhrzmnn.herbsremixer.ui.job.split.SplitStep
import com.dnklhrzmnn.herbsremixer.ui.job.tags.LyricsCount
import com.dnklhrzmnn.herbsremixer.ui.job.tags.TagsStep
import com.dnklhrzmnn.herbsremixer.ui.job.tags.lyricsCount

/** After a restart a saved edition can outlive its lookup results. Check again at the moment of navigation. */
internal fun tagsBlocker(state: JobState, paused: Boolean, tracklist: Boolean, releases: CandidatesView): Int? {
    if (state is JobState.Waiting || state is JobState.Fingerprinting || state is JobState.LookingUp) {
        return if (paused) R.string.tags_resume_lookup else R.string.tags_wait_lookup
    }
    if (tracklist || holding(releases.candidates, releases.pickedReleaseId) != null) return null
    return R.string.tags_no_release
}

/** The frame's facts from the backend, or null once the job is gone or written (its screen then closes). */
internal fun frameOf(backend: BackendInterface, id: ULong): JobFrame? {
    val job = runCatching { backend.job(id) }.getOrNull() ?: return null
    if (job.state is JobState.Done) return null
    val long = job.kind == JobKind.SPLIT_LONG_FILE
    val split = if (long) runCatching { backend.split(id) }.getOrNull() else null
    val failed = (job.state as? JobState.Failed)?.let { f ->
        if (f.nextStep.isBlank()) f.cause else "${f.cause}: ${f.nextStep}"
    }
    return JobFrame(
        title = job.title,
        subtitle = job.subtitle,
        longFile = long,
        toCheck = (split?.points ?: job.splitPoints).count { it.check },
        paused = job.paused,
        failed = failed,
        canUndo = split?.canUndo ?: false,
        canRedo = split?.canRedo ?: false,
        tracklistOnly = job.tracklistOnly,
        hasRelease = job.releaseId != null,
        lyrics = lyricsOf(backend, id),
    )
}

/** The tracks whose lyrics are still unsettled, while Look up lyrics on LRCLIB is on; none before there are tags. */
private fun lyricsOf(backend: BackendInterface, id: ULong): LyricsCount {
    if (!runCatching { backend.settings().lyricsLookup }.getOrDefault(false)) return LyricsCount(0, 0)
    return runCatching { lyricsCount(backend.tagPreview(id).tracks) }.getOrDefault(LyricsCount(0, 0))
}

/**
 * A job as its own full screen (§10), opened from its Queue card: the frame (JobShell) around the step pieces'
 * screens, R24's SplitStep, R25's ReleaseStep and R26's TagsStep. It reads the job again after every change the
 * backend reports for it, and closes (back to the Queue) once the job is cancelled or written.
 */
@Composable
fun JobScreen(jobId: String, nav: Navigator) {
    val id = jobId.toULongOrNull()
    val backend = CoreLink.backend
    var reads by remember { mutableIntStateOf(0) }
    DisposableEffect(id) {
        val watch = CoreLink.watch { c ->
            if ((c is Change.Job && c.id == id) || c is Change.Queue) reads++
        }
        onDispose { watch.close() }
    }
    val frame = remember(id, reads) { id?.let { frameOf(backend, it) } }
    if (frame == null || id == null) {
        LaunchedEffect(Unit) { nav.back() }
        return
    }
    var step by rememberSaveable(jobId) {
        val cue = frame.longFile && runCatching { backend.job(id).cueTitles != null }.getOrDefault(false)
        mutableStateOf(frame.initialStep(cue))
    }
    androidx.activity.compose.BackHandler(step != frame.steps().first()) {
        frame.steps().getOrNull(frame.steps().indexOf(step) - 1)?.let { step = it }
    }
    val export = rememberExportActions(frame.title)
    val actions = remember(id) {
        object : JobActions, ExportActions by export {
            fun again(call: () -> Unit) { runCatching(call); reads++ }
            override fun back() = nav.back()
            override fun editTags() = nav.open(Dest.EditTags(jobId))
            override fun searchMusicBrainz() = nav.open(Dest.EditTags(jobId, search = true))
            override fun undo() = again { backend.undoSplit(id) }
            override fun redo() = again { backend.redoSplit(id) }
            override fun pause() = again { backend.pauseJob(id) }
            override fun resume() = again { backend.resumeJob(id) }
            override fun cancel() = again { backend.cancelJob(id) }
            override fun tracklist(): String = backend.exportTracklist(id)
            override fun cue(): String = backend.exportCue(id)
            override fun setTracklistOnly(on: Boolean) = again { backend.setTracklistOnly(id, on) }
        }
    }
    val context = LocalContext.current
    fun navigate(target: JobStep) {
        if (target == JobStep.Tags) {
            val reason = runCatching {
                val job = backend.job(id)
                tagsBlocker(job.state, job.paused, frame.longFile && job.tracklistOnly, backend.candidates(id))
            }.getOrDefault(R.string.tags_wait_lookup)
            if (reason != null) {
                Toast.makeText(context, reason, Toast.LENGTH_LONG).show()
                return
            }
        }
        step = target
    }
    JobShell(frame, step, ::navigate, actions) { s ->
        when (s) {
            JobStep.Split -> SplitStep(jobId)
            JobStep.Release -> ReleaseStep(jobId, onUsed = { reads++ }, onEditTags = { nav.open(Dest.EditTags(jobId)) },
                onSearch = { nav.open(Dest.EditTags(jobId, search = true)) })
            JobStep.Tags -> TagsStep(jobId, onCheckSplitPoint = { if (frame.longFile) step = JobStep.Split })
        }
    }
}
