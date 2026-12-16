package com.dnklhrzmnn.herbsremixer.ui.job.shell

import android.content.Context
import android.net.Uri
import android.provider.DocumentsContract
import android.widget.Toast
import androidx.compose.runtime.*
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.core.AudioFile
import com.dnklhrzmnn.herbsremixer.core.BackendInterface
import com.dnklhrzmnn.herbsremixer.core.Done
import com.dnklhrzmnn.herbsremixer.ui.OffMain
import com.dnklhrzmnn.herbsremixer.ui.queue.BulkChoice
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.io.InputStream
import java.security.MessageDigest

internal fun fingerprint(input: InputStream): String {
    val digest = MessageDigest.getInstance("SHA-256")
    val buffer = ByteArray(128 * 1024)
    input.use {
        while (true) {
            val count = it.read(buffer)
            if (count < 0) break
            digest.update(buffer, 0, count)
        }
    }
    return digest.digest().joinToString("") { "%02x".format(it) }
}

internal fun offersOriginals(done: Done) = done is Done.Split || done is Done.TaggedAsCopies

/** The picked document and the private copy have distinct identities. Never delete a parent tree. */
internal class Originals(private val context: Context, private val backend: BackendInterface, private val onFinished: () -> Unit = {}) {
    private val prefs = context.getSharedPreferences("original-documents", Context.MODE_PRIVATE)
    private val pending = mutableStateListOf<String>().apply {
        addAll(prefs.all.keys.filter { it.startsWith("ask:") }.sorted())
    }

    fun keepAfterRestart() {
        val edit = prefs.edit()
        pending.forEach { edit.remove(it) }
        edit.apply()
        pending.clear()
    }

    fun awaitingChoice() = prefs.all.keys.any { it.startsWith("ask:") }

    fun bind(file: AudioFile, uri: Uri) {
        if (uri.scheme != "content" || !DocumentsContract.isDocumentUri(context, uri)) return
        val sum = fingerprint(File(file.uri).inputStream())
        prefs.edit().putString("source:${file.id}", "$sum $uri").apply()
    }

    fun forget(used: Set<ULong>) {
        val edit = prefs.edit()
        prefs.all.keys.filter { it.startsWith("source:") && it.removePrefix("source:").toULongOrNull() !in used }
            .forEach { edit.remove(it) }
        edit.apply()
    }

    private fun source(id: ULong) = prefs.getString("source:$id", null)

    fun documentUri(id: ULong): String? = source(id)?.substringAfter(' ')

    fun snapshot(id: ULong): Map<ULong, String> = backend.job(id).files.mapNotNull { file ->
        val record = source(file.id) ?: return@mapNotNull null
        if (fingerprint(File(file.uri).inputStream()) == record.substringBefore(' ')) file.id to record else null
    }.toMap()

    private fun identity(uri: Uri) = uri.authority to DocumentsContract.getDocumentId(uri)

    fun completed(id: ULong, sources: Map<ULong, String>) {
        val history = backend.history().firstOrNull { it.id == id && it.undoneMs == null } ?: return
        if (!offersOriginals(history.what)) return
        val files = backend.job(id).files
        val seen = mutableSetOf<Pair<String?, String>>()
        val edit = prefs.edit()
        val keys = files.mapNotNull { file ->
            val record = sources[file.id] ?: return@mapNotNull null
            if (source(file.id) != record) return@mapNotNull null
            if (!seen.add(identity(Uri.parse(record.substringAfter(' '))))) return@mapNotNull null
            val key = "ask:$id:${file.id}"
            edit.putString(key, record)
            key
        }
        edit.apply()
        android.os.Handler(context.mainLooper).post { pending.addAll(keys) }
    }

    /** Recheck after the user answers. A changed document, lost grant or stale job always retains the source. */
    internal fun delete(key: String) {
        val id = key.split(':')[1].toULong()
        val record = checkNotNull(prefs.getString(key, null))
        val uri = Uri.parse(record.substringAfter(' '))
        val file = backend.job(id).files.single { it.id.toString() == key.substringAfterLast(':') }
        fun checkJob() {
            check(source(file.id) == record)
            check(backend.history().any { it.id == id && it.undoneMs == null && offersOriginals(it.what) })
            val others = backend.queue().groups.flatMap { it.jobs }.filter { it.id != id }
                .flatMap { backend.job(it.id).files } + backend.added().flatMap { it.files }
            check(others.none { other ->
                other.uri == file.uri || source(other.id)?.let { identity(Uri.parse(it.substringAfter(' '))) == identity(uri) } == true
            })
        }
        checkJob()
        // Checking a whole album can take seconds. Read the selected document
        // after that check, then make sure the provider still opens the same file.
        check(backend.outputsIntact(id))
        val resolver = context.contentResolver
        checkNotNull(resolver.openFileDescriptor(uri, "r")).use { sourceFd ->
            val initial = android.system.Os.fstat(sourceFd.fileDescriptor)
            val bytes = android.os.ParcelFileDescriptor.AutoCloseInputStream(sourceFd.dup())
            check(fingerprint(bytes) == record.substringBefore(' '))
            // The provider may have spent minutes streaming the recording.
            check(backend.outputsIntact(id))
            checkJob()
            checkNotNull(resolver.openFileDescriptor(uri, "r")).use { current ->
                val latest = android.system.Os.fstat(current.fileDescriptor)
                check(initial.st_dev == latest.st_dev && initial.st_ino == latest.st_ino &&
                    initial.st_size == latest.st_size && initial.st_ctime == latest.st_ctime &&
                    initial.st_mtime == latest.st_mtime)
                check(DocumentsContract.deleteDocument(resolver, uri))
            }
        }
    }

    internal fun promptLabel(key: String): String {
        val id = key.split(':')[1].toULong()
        val job = backend.job(id)
        return promptLabel(key, job.title, job.files.single { it.id.toString() == key.substringAfterLast(':') })
    }

    private fun promptLabel(key: String, title: String, file: AudioFile): String {
        val record = checkNotNull(prefs.getString(key, null))
        check(record == source(file.id))
        val uri = Uri.parse(record.substringAfter(' '))
        val document = DocumentsContract.getDocumentId(uri)
        val location = when (uri.authority) {
            "com.android.externalstorage.documents" -> document
            else -> "${title}\n${uri.authority} / $document"
        }
        return "${file.name}\n$location"
    }

    @Composable
    fun Prompt() {
        val first = pending.firstOrNull() ?: return
        key(first) { PromptForJob(first) }
    }

    @Composable
    private fun PromptForJob(first: String) {
        val keys = remember { pending.filter { it.substringBeforeLast(':') == first.substringBeforeLast(':') } }
        var busy by remember { mutableStateOf(false) }
        fun finish() {
            val edit = prefs.edit()
            keys.forEach { edit.remove(it) }
            edit.apply()
            pending.removeAll(keys.toSet())
            OffMain.run({ onFinished() }) {}
        }
        val names by produceState<Map<String, String>?>(null) {
            value = withContext(Dispatchers.IO) {
                runCatching {
                    val job = backend.job(first.split(':')[1].toULong())
                    val files = job.files.associateBy { it.id.toString() }
                    keys.associateWith { key -> promptLabel(key, job.title, files.getValue(key.substringAfterLast(':'))) }
                }.getOrDefault(emptyMap())
            }
        }
        val labels = names ?: return
        if (labels.isEmpty()) {
            LaunchedEffect(Unit) { finish() }
            return
        }
        fun remove(chosen: Set<String>) {
            if (busy) return
            busy = true
            OffMain.run({ chosen.count { runCatching { delete(it) }.isFailure } }) { failed ->
                if (failed > 0) {
                    val message = if (keys.size == 1) context.getString(R.string.original_kept)
                        else context.getString(R.string.bulk_original_kept, failed)
                    Toast.makeText(context, message, Toast.LENGTH_LONG).show()
                }
                finish()
            }
        }
        BulkChoice(labels, originals = true, busy = busy,
            onKeep = { if (!busy) finish() }, onConfirm = { chosen -> remove(chosen) })
    }
}

@Composable
fun OriginalPrompts() {
    (CoreLink.backend as? OnPaths)?.originals?.Prompt()
}
