package com.dnklhrzmnn.herbsremixer.ui.importscreen

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.core.AddWay
import com.dnklhrzmnn.herbsremixer.core.AddedItem
import com.dnklhrzmnn.herbsremixer.core.BackendInterface
import com.dnklhrzmnn.herbsremixer.core.Change
import com.dnklhrzmnn.herbsremixer.nav.Dest
import com.dnklhrzmnn.herbsremixer.nav.Navigator
import com.dnklhrzmnn.herbsremixer.ui.OffMain
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink
import com.dnklhrzmnn.herbsremixer.ui.job.shell.OnPaths
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicReference
import com.dnklhrzmnn.herbsremixer.ui.Worded
import com.dnklhrzmnn.herbsremixer.ui.failureText

/**
 * Import's work on the backend, apart from the screen so it can be tested on the JVM. It keeps what was picked for
 * each row (a batch's folder, not the files found in it), so Undo adds back exactly what was picked, and it keeps
 * what Remove, Clear All and Start took. Every failure comes back as the call's Throwable for the screen to say.
 * One per process (Import leaves the composition whenever another tab shows).
 */
class ImportWork(private val backend: BackendInterface) {
    /** One pick from a picker: what was picked and the rows it made. Compared by identity: two picks of the same
     *  file are two picks. */
    private class Pick(val uris: List<String>, val way: AddWay, val rows: Set<ULong>, val documents: Map<ULong, String>)

    private val picked = ConcurrentHashMap<ULong, Pick>()
    // Import leaves composition when switching tabs, including while a provider restores a folder.
    val exclusions = mutableStateOf(longArrayOf())
    class UndoToken
    private class Removal(val items: List<AddedItem>, val omitted: Set<Long>, val claimed: Boolean = false) {
        val token = UndoToken()
    }
    private val taken = AtomicReference<Removal?>()
    private val started = AtomicReference<Pair<List<ULong>, List<AddedItem>>?>()

    fun added(): List<AddedItem> = backend.added()

    /** Adds what a picker returned; remembers the picked URIs for every row it made (a folder may make several). */
    fun add(uris: List<String>, way: AddWay): Result<List<AddedItem>> = runCatching {
        backend.add(uris, way).also { made ->
            val pick = Pick(uris, way, made.map { it.id }.toSet(), made.flatMap { it.files }.associate {
                it.id to ((backend as? OnPaths)?.originals?.documentUri(it.id) ?: it.uri)
            })
            made.forEach { picked[it.id] = pick }
        }
    }

    /**
     * What to add to put [items] back: a pick whose rows are all among them comes back as picked (a batch's folder),
     * once; a row whose pick still has rows on the list comes back from its own files, so those aren't made twice.
     */
    private fun toAdd(items: List<AddedItem>): List<Pair<List<String>, AddWay>> {
        val ids = items.map { it.id }.toSet()
        val whole = mutableListOf<Pick>()
        val out = mutableListOf<Pair<List<String>, AddWay>>()
        for (item in items) {
            val pick = picked[item.id]
            when {
                pick != null && ids.containsAll(pick.rows) &&
                    items.filter { it.id in pick.rows }.flatMap { it.files }.map { it.id }.toSet() == pick.documents.keys -> if (whole.none { it === pick }) {
                    whole += pick; out += pick.uris to pick.way
                }
                else -> out += item.files.map { pick?.documents?.get(it.id) ?: it.uri } to item.way
            }
        }
        return out
    }

    private fun identities(items: List<AddedItem>) = items.flatMap { row ->
        val documents = picked[row.id]?.documents
        row.files.map { (row.way to (documents?.get(it.id) ?: it.uri)) to it.id.toLong() }
    }.groupBy({ it.first }, { it.second })

    /**
     * Adds [items] back as they were picked. All or nothing: if one fails, the ones already back are removed again
     * and the failure is returned, so Undo never leaves half a list.
     */
    private fun addBack(items: List<AddedItem>, omitted: Set<Long> = emptySet()): Result<Unit> {
        val back = mutableListOf<AddedItem>()
        val restored = runCatching {
            for ((uris, way) in toAdd(items)) back += add(uris, way).getOrThrow()
            // A successful folder scan can omit unreadable files or include new songs.
            // Compare source documents (including repetitions), not transient staging paths.
            val before = identities(items)
            val after = identities(back)
            if (before.mapValues { it.value.size } != after.mapValues { it.value.size }) {
                throw Worded(R.string.error_selection_changed, "The files in this selection changed. Undo could not restore the original selection.")
            }
            // Pair repeated occurrences separately. A folder scan may return its songs in a different order.
            if (omitted.isNotEmpty()) {
                val restoredOmissions = before.flatMap { (source, oldIds) ->
                    val newIds = after.getValue(source)
                    oldIds.mapIndexedNotNull { index, id -> newIds[index].takeIf { id in omitted } }
                }
                exclusions.value = (exclusions.value.toSet() + restoredOmissions).toLongArray()
            }
        }
        restored.exceptionOrNull()?.let { error ->
            back.forEach { row ->
                runCatching { backend.removeAdded(row.id) }.onSuccess { picked.remove(row.id) }
            }
            return Result.failure(error)
        }
        // A partly started row remains in Import with its original ID.
        val remaining = runCatching { backend.added().map { it.id }.toSet() }.getOrNull()
        if (remaining != null) items.filterNot { it.id in remaining }.forEach { picked.remove(it.id) }
        return Result.success(Unit)
    }

    private fun selectionChanged() = Worded(R.string.error_selection_changed, "The files in this selection changed.")

    private fun rememberRemoval(items: List<AddedItem>): UndoToken {
        val excluded = exclusions.value.toSet()
        val removed = items.flatMap { it.files }.map { it.id.toLong() }.toSet()
        val removal = Removal(items, excluded intersect removed)
        taken.set(removal)
        exclusions.value = (excluded - removed).toLongArray()
        return removal.token
    }

    // A queued action may refer to a row that Start has split while retaining its row ID.
    @Synchronized
    fun remove(item: AddedItem): Result<UndoToken> = runCatching {
        val current = backend.added().find { it.id == item.id } ?: throw Worded(R.string.error_row_gone, "File not found")
        if (current.files.map { it.id } != item.files.map { it.id }) throw selectionChanged()
        backend.removeAdded(item.id)
        rememberRemoval(listOf(current))
    }

    @Synchronized
    fun clearAll(expected: List<AddedItem>? = null): Result<UndoToken> = runCatching {
        val items = backend.added()
        fun ids(rows: List<AddedItem>) = rows.associate { row -> row.id to row.files.map { it.id } }
        if (expected != null && ids(items) != ids(expected)) throw selectionChanged()
        backend.clearAdded()
        rememberRemoval(items)
    }

    /** A dismissed snackbar must never claim a newer removal. */
    fun claimUndoRemove(token: UndoToken? = null): (() -> Result<Unit>)? {
        val snapshot = taken.get() ?: return null
        if (token != null && snapshot.token !== token) return null
        val claim = Removal(snapshot.items, snapshot.omitted, claimed = true)
        if (snapshot.claimed || !taken.compareAndSet(snapshot, claim)) return null
        return {
            // A newer removal may already have its own snackbar, even its own pending Undo.
            addBack(snapshot.items, snapshot.omitted).also { result ->
                taken.compareAndSet(claim, if (result.isFailure) snapshot else null)
            }
        }
    }

    fun undoRemove(): Result<Unit> = claimUndoRemove()?.invoke() ?: Result.success(Unit)

    fun warnings() = runCatching { backend.takeImportWarnings() }.getOrDefault(emptyList())

    /** Keep exactly the started files for Undo. Unchecked files stay in Import. */
    @Synchronized
    fun start(selected: List<ULong>? = null): Result<List<ULong>> = runCatching {
        // Start may have been queued while a provider was still returning the restored rows.
        val omitted = exclusions.value.toSet()
        val requested = selected?.filterNot { it.toLong() in omitted }
        val chosen = requested?.toSet()
        val items = backend.added().mapNotNull { item ->
            if (chosen == null) item else {
                val files = item.files.filter { it.id in chosen }
                if (files.isEmpty()) null else item.copy(files = files)
            }
        }
        val ids = if (requested == null) backend.start() else backend.startSelected(requested)
        if (ids.isNotEmpty()) started.set(ids to items)
        ids
    }

    /** Edit Tags on Import: the checked songs become one job with its draft started; nothing is looked up. */
    @Synchronized
    fun startTogether(selected: List<ULong>): Result<ULong> = runCatching { backend.startTogether(selected) }

    /** How many jobs Start just made, while its note may still offer Undo; null when there is no note to show. */
    val startedCount: Int? get() = started.get()?.first?.size

    /** The note is gone (its time is up or it was swiped away): Undo is no longer offered. */
    fun forgetStart() { started.set(null) }

    /** Claim the specific snackbar action before dispatching its slow work to OffMain. */
    fun claimUndoStart(): (() -> Result<Unit>)? {
        val batch = started.getAndSet(null) ?: return null
        return {
            val restored = addBack(batch.second)
            if (restored.isFailure) {
                started.compareAndSet(null, batch)
                restored
            } else cancelRestored(batch.second)
        }
    }

    fun undoStart(): Result<Unit> = claimUndoStart()?.invoke() ?: Result.success(Unit)

    /**
     * Undo after Start: the files go back on Import first; only once they all are are the jobs cancelled, so a
     * failure leaves the jobs in the Queue rather than losing the files. A job that can't be cancelled is said (its
     * files are then both on Import and in the Queue).
     */
    private fun cancelRestored(items: List<AddedItem>): Result<Unit> {
        val fileIds = items.flatMap { it.files }.map { it.id }.toSet()
        // Identification can turn one pick into several album jobs, even while
        // Import is restoring the files. Follow immutable file IDs across splits.
        return runCatching {
            val attempted = mutableSetOf<ULong>()
            var failure: Throwable? = null
            while (true) {
                val previous = attempted.size
                for (card in backend.queue().groups.flatMap { it.jobs }) {
                    if (card.id in attempted) continue
                    val files = backend.job(card.id).files
                    if (files.none { it.id in fileIds }) continue
                    attempted += card.id
                    val result = runCatching {
                        if (!files.all { it.id in fileIds }) throw Worded(R.string.error_job_has_other_files, "This job now contains other files.")
                        backend.cancelJob(card.id)
                    }
                    if (failure == null) failure = result.exceptionOrNull()
                }
                // A split between reading the card and cancelling it may have
                // created a sibling after the queue snapshot.
                if (attempted.size == previous) break
            }
            failure?.let { throw it }
            Unit
        }
    }

    companion object {
        /** The app's one, on CoreLink's backend; null without the core's library (the JVM tests of the frame). */
        val app: ImportWork? by lazy { runCatching { ImportWork(CoreLink.backend) }.getOrNull() }
    }
}

/**
 * Import on the backend: reads the added items again on every change, opens Files' pickers for the three ways to
 * add, and says when a call fails. Without the core's library it shows the empty screen.
 */
@Composable
fun ImportScreen(nav: Navigator, work: ImportWork? = ImportWork.app) {
    var reads by remember { mutableIntStateOf(0) }
    DisposableEffect(work) {
        val watch = work?.let { runCatching { CoreLink.watch { c -> if (c is Change.Added) reads++ } }.getOrNull() }
        onDispose { watch?.close() }
    }
    val items = remember(work, reads) { work?.let { runCatching { it.added() }.getOrNull() }.orEmpty() }
    val context = LocalContext.current

    fun <T> said(r: Result<T>, words: Int): Result<T> {
        r.exceptionOrNull()?.let { e ->
            Toast.makeText(context, context.getString(words, failureText(e, context.resources)), Toast.LENGTH_LONG).show()
        }
        reads++
        return r
    }
    fun add(uris: List<Uri>, way: AddWay) {
        if (uris.isEmpty() || work == null) return
        uris.forEach { keep(context, it) }
        val strings = uris.map { it.toString() }
        OffMain.run({ work.add(strings, way) to work.warnings() }) { (result, warnings) ->
            said(result, R.string.import_failed)
            if (warnings.isNotEmpty()) {
                Toast.makeText(context, context.getString(R.string.import_skipped, warnings.size, warnings.first()), Toast.LENGTH_LONG).show()
            }
        }
    }
    // A grant for one document doesn't grant its siblings. Accept a pair in one pick,
    // or ask for the recording after a lone sheet, keeping the sheet across rotation.
    var pendingSheet by rememberSaveable { mutableStateOf<Uri?>(null) }
    val pickRecording = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { audio ->
        val sheet = pendingSheet
        pendingSheet = null
        if (audio != null && sheet != null) add(listOf(sheet, audio), AddWay.SPLIT_LONG_FILE)
    }
    val pickOne = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        val single = uris.singleOrNull()
        if (single == null) {
            add(uris, AddWay.SPLIT_LONG_FILE)
        } else {
            keep(context, single)
            OffMain.run({ isSheet(context, single) }) { sheet ->
                if (sheet) {
                    pendingSheet = single
                    Toast.makeText(context, R.string.import_cue_audio, Toast.LENGTH_LONG).show()
                    pickRecording.launch(arrayOf("audio/*"))
                } else add(uris, AddWay.SPLIT_LONG_FILE)
            }
        }
    }
    val pickMany = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        add(uris, AddWay.TAG_TRACKS)
    }
    val pickFolder = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        uri?.let { add(listOf(it), AddWay.BATCH) }
    }
    val pickTagFolder = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        uri?.let { add(listOf(it), AddWay.TAG_TRACKS) }
    }
    val pickMixed = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        add(uris, AddWay.BATCH)
    }
    val actions = object : ImportActions {
        override fun pick(way: AddWay, folder: Boolean) {
            when (way) {
                AddWay.SPLIT_LONG_FILE -> pickOne.launch(LONG_FILE_TYPES)
                AddWay.TAG_TRACKS -> if (folder) pickTagFolder.launch(null) else pickMany.launch(arrayOf("audio/*"))
                AddWay.BATCH -> if (folder) pickFolder.launch(null) else pickMixed.launch(arrayOf("audio/*"))
            }
        }
        private fun dispatchRemoval(error: Int, onRemoved: (() -> Unit) -> Unit, call: () -> Result<ImportWork.UndoToken>) {
            if (work == null) return
            OffMain.run(call) { result ->
                said(result, error).onSuccess { token ->
                    onRemoved {
                        work.claimUndoRemove(token)?.let { undo ->
                            OffMain.run(undo) { said(it, R.string.import_undo_failed) }
                        }
                    }
                }
            }
        }
        override fun remove(item: AddedItem, onRemoved: (() -> Unit) -> Unit) {
            if (work != null) dispatchRemoval(R.string.import_remove_failed, onRemoved) { work.remove(item) }
        }
        override fun clearAll(onRemoved: (() -> Unit) -> Unit) {
            if (work != null) dispatchRemoval(R.string.import_clear_failed, onRemoved) { work.clearAll(items) }
        }
        override fun start(selected: List<ULong>) {
            if (work == null) return
            // After any Add still copying: the single worker keeps the order.
            OffMain.run({ work.start(selected) }) { if (said(it, R.string.import_start_failed).isSuccess) nav.open(Dest.Queue) }
        }
        override fun editTags(selected: List<ULong>) = together(selected, search = false)
        override fun searchTags(selected: List<ULong>) = together(selected, search = true)
        fun together(selected: List<ULong>, search: Boolean) {
            if (work == null) return
            OffMain.run({ work.startTogether(selected) }) { r ->
                said(r, R.string.manual_start_failed).onSuccess { id ->
                    // The job under the editor, so Apply and Cancel land on it.
                    nav.open(Dest.Queue); nav.open(Dest.Job(id.toString())); nav.open(Dest.EditTags(id.toString(), search))
                }
            }
        }
    }
    ImportShell(items, actions, exclusions = work?.exclusions)
}

/** Split One Long File's picker: audio, or a CUE sheet (which Files may call any of these). */
private val LONG_FILE_TYPES = arrayOf("audio/*", "application/x-cue", "text/x-cue", "text/plain", "application/octet-stream")

private fun isSheet(context: Context, uri: Uri): Boolean {
    val name = runCatching {
        context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
            if (it.moveToFirst()) it.getString(0) else null
        }
    }.getOrNull() ?: uri.lastPathSegment
    return name?.endsWith(".cue", ignoreCase = true) == true
}

/** Keeps the right to read what was picked after a restart: the jobs outlive the app's process (§8). */
private fun keep(context: Context, uri: Uri) {
    val read = Intent.FLAG_GRANT_READ_URI_PERMISSION
    runCatching { context.contentResolver.takePersistableUriPermission(uri, read or Intent.FLAG_GRANT_WRITE_URI_PERMISSION) }
        .onFailure { runCatching { context.contentResolver.takePersistableUriPermission(uri, read) } }
}
