package com.dnklhrzmnn.herbsremixer.ui.job.manual

import com.dnklhrzmnn.herbsremixer.core.BackendInterface
import com.dnklhrzmnn.herbsremixer.core.JobKind
import com.dnklhrzmnn.herbsremixer.core.ManualDraft
import com.dnklhrzmnn.herbsremixer.core.ManualValues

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
}

/** [ManualSource] on the app's backend. */
class BackendManual(private val backend: BackendInterface, private val job: ULong) : ManualSource {
    override fun open() = backend.startManual(job, emptyList()) to backend.manualValues(job)
    override fun values() = backend.manualValues(job)
    override fun save(draft: ManualDraft) = backend.setManual(job, draft)
    override fun cover(file: ULong?) = backend.manualCover(job, file)
    override fun pick(picture: ByteArray) = backend.setManualCover(job, picture)
    override fun longFile() = backend.job(job).kind == JobKind.SPLIT_LONG_FILE
}
