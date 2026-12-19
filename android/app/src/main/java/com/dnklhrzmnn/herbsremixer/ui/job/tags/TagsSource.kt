package com.dnklhrzmnn.herbsremixer.ui.job.tags

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.dnklhrzmnn.herbsremixer.core.BackendInterface
import com.dnklhrzmnn.herbsremixer.core.CoverSize
import com.dnklhrzmnn.herbsremixer.core.TagPreview
import com.dnklhrzmnn.herbsremixer.core.Track
import com.dnklhrzmnn.herbsremixer.core.WriteOutcome

/**
 * The backend's Tags calls for one job (§7, §10.4). A refusal throws (BackendException); its reason is what the step
 * says. Blocking: called off the main thread.
 */
interface TagsSource {
    fun preview(): TagPreview
    /** The tracks of the release in use, in order: Match to Track…'s list. Empty when none is picked. */
    fun releaseTracks(): List<Track>
    /** Match to Track…: the release's track [number] for the file at [index], or null for Leave Unmatched. */
    fun matchTo(index: Int, number: String?): TagPreview
    /** The split points still to check, by their number on the Split step (1 = the first). */
    fun flagged(): List<Int>
    /** Write Tags, or Split and Write Tags; refuses with SplitPointsToCheck unless [splitAnyway]. */
    fun write(splitAnyway: Boolean): WriteOutcome
    fun coverSize(): CoverSize
    /** The cover art size (Settings' own: the backend keeps one for every job not yet written). */
    fun setCoverSize(size: CoverSize): TagPreview
    /** The lyrics chooser's Use: LRCLIB's song [songId] for the track at [index], or No lyrics (null). */
    fun chooseLyrics(index: Int, songId: ULong?): TagPreview = preview()
}

/** [TagsSource] on the app's backend. */
class BackendTags(private val backend: BackendInterface, private val job: ULong) : TagsSource {
    override fun preview() = backend.tagPreview(job)
    override fun releaseTracks(): List<Track> {
        val v = backend.candidates(job)
        val id = v.pickedReleaseId ?: return emptyList()
        return v.candidates.firstOrNull { c -> c.release.id == id || c.versions.any { it.releaseId == id } }
            ?.release?.tracks.orEmpty()
    }
    override fun matchTo(index: Int, number: String?) = backend.matchToTrack(job, index.toUInt(), number)
    override fun flagged(): List<Int> = runCatching { backend.split(job).points }.getOrDefault(emptyList())
        .sortedBy { it.atMs }.mapIndexedNotNull { i, p -> if (p.check) i + 1 else null }
    override fun write(splitAnyway: Boolean) = backend.write(job, splitAnyway)
    override fun coverSize() = backend.settings().coverSize
    override fun setCoverSize(size: CoverSize): TagPreview {
        backend.setSettings(backend.settings().copy(coverSize = size))
        return backend.tagPreview(job)
    }
    override fun chooseLyrics(index: Int, songId: ULong?): TagPreview {
        backend.chooseLyrics(job, index.toUInt(), songId)
        return backend.tagPreview(job)
    }
}

/** The result shown once after a successful write. */
object TagsWritten {
    var last by mutableStateOf<WriteOutcome?>(null)
}
