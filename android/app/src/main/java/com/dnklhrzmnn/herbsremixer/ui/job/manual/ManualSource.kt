package com.dnklhrzmnn.herbsremixer.ui.job.manual

import com.dnklhrzmnn.herbsremixer.core.BackendInterface
import com.dnklhrzmnn.herbsremixer.core.CoverSize
import com.dnklhrzmnn.herbsremixer.core.EditionView
import com.dnklhrzmnn.herbsremixer.core.ImportFields
import com.dnklhrzmnn.herbsremixer.core.Imported
import com.dnklhrzmnn.herbsremixer.core.JobKind
import com.dnklhrzmnn.herbsremixer.core.ManualDraft
import com.dnklhrzmnn.herbsremixer.core.ManualValues
import com.dnklhrzmnn.herbsremixer.core.Page
import com.dnklhrzmnn.herbsremixer.core.Query
import com.dnklhrzmnn.herbsremixer.core.RowSource
import com.dnklhrzmnn.herbsremixer.core.TrackPairing
import com.dnklhrzmnn.herbsremixer.core.TrackRef

/**
 * The backend's Edit Tags calls for one job (§7). A refusal throws (BackendException); its reason is what the editor
 * says. Blocking: called off the main thread.
 */
interface ManualSource {
    /** The job's draft (started if it had none) and what each row starts from. */
    fun open(): Pair<ManualDraft, ManualValues>
    fun values(): ManualValues
    fun save(draft: ManualDraft)
    /** The picture of a cover: the file's, or the picked one (null). */
    fun cover(file: ULong?): ByteArray?
    /** A JPEG or PNG from the photo picker, staged with the draft (its cover becomes Picked). */
    fun pick(picture: ByteArray)
    /** A long file's parts are tagged together: no Applies to, no moving rows. */
    fun longFile(): Boolean

    // Search MusicBrainz and Search Cover (layout.md, Android 11-19). Only what is submitted is sent; Wi-Fi only is
    // the core's: a refused lookup throws. null (or false) is a late answer: a newer search replaced it.
    /** A page of up to 25 matches from [offset]. */
    fun search(query: Query, offset: UInt): Page?
    /** The edition's tracks and how the job's songs pair with them. */
    fun edition(releaseId: String): EditionView?
    /** Pairs [row] with [track] (null: none); the row that had the track loses it. */
    fun pair(row: RowSource, track: TrackRef?): TrackPairing
    /** The draft with the chosen edition's [fields] put in (not saved), and the typed values they replace. */
    fun import(fields: ImportFields): Imported
    /** The edition's front cover, 250 px; null when it has none. */
    fun coverThumbnail(releaseId: String): ByteArray?
    /** Takes the edition's front cover at [coverSize] as the draft's picked cover; false when nothing was taken. */
    fun takeCover(releaseId: String): Boolean
    /** Settings' cover art size, which every job not yet written uses. */
    fun coverSize(): CoverSize
    fun setCoverSize(size: CoverSize)
}

/** [ManualSource] on the app's backend. */
class BackendManual(private val backend: BackendInterface, private val job: ULong) : ManualSource {
    override fun open() = backend.startManual(job, emptyList()) to backend.manualValues(job)
    override fun values() = backend.manualValues(job)
    override fun save(draft: ManualDraft) = backend.setManual(job, draft)
    override fun cover(file: ULong?) = backend.manualCover(job, file)
    override fun pick(picture: ByteArray) = backend.setManualCover(job, picture)
    override fun longFile() = backend.job(job).kind == JobKind.SPLIT_LONG_FILE
    override fun search(query: Query, offset: UInt) = backend.manualSearch(job, query, offset)
    override fun edition(releaseId: String) = backend.manualEdition(job, releaseId)
    override fun pair(row: RowSource, track: TrackRef?) = backend.manualPair(job, row, track)
    override fun import(fields: ImportFields) = backend.manualImport(job, fields)
    override fun coverThumbnail(releaseId: String) = backend.manualCoverThumbnail(job, releaseId, null)
    override fun takeCover(releaseId: String) = backend.takeManualCover(job, releaseId, null)
    override fun coverSize() = backend.settings().coverSize
    override fun setCoverSize(size: CoverSize) { backend.setSettings(backend.settings().copy(coverSize = size)) }
}
