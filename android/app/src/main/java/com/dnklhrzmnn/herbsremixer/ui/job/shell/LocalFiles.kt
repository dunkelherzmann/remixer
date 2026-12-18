package com.dnklhrzmnn.herbsremixer.ui.job.shell

import android.content.Context
import android.net.Uri
import android.os.Environment
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import java.io.File

/**
 * Turns what Android's pickers and the Share sheet give (content URIs) into paths the core can open (R20): a file or
 * folder on the phone's own storage by its path when the app may read it there, anything else (another app's
 * provider, a cloud drive, a file the app may not read by path) copied into the app's storage under `imports/`.
 * Paths and `file://` URIs pass through.
 */
class LocalFiles(private val context: Context, private val bind: (String, Uri) -> Unit = { _, _ -> }) {
    private val imports = File(context.filesDir, "imports")

    internal val skipped = mutableListOf<String>()

    /** A path for [uri]: a file, or a folder for a folder picker's tree URI. */
    fun path(uri: String): String {
        if (!uri.startsWith("content://")) return uri
        val u = Uri.parse(uri)
        // A child restored by Undo also has a /tree/ prefix, but grants one document.
        val tree = DocumentsContract.isTreeUri(u) && !DocumentsContract.isDocumentUri(context, u)
        onStorage(u, tree)?.let {
            if (!tree) runCatching { bind(it.path, u) }
            return it.path
        }
        val into = fresh()
        return if (tree) copyTree(u, into).path else copyFile(u, into).path
    }

    /** A directly readable external-storage tree still needs its document grant to delete a child. */
    fun bindTreeChild(path: String, paths: List<String>, uris: List<String>) {
        if (path.startsWith(imports.path + "/")) return
        val index = paths.indexOfFirst { path.startsWith(it.trimEnd('/') + "/") }
        if (index < 0) return
        val tree = Uri.parse(uris[index])
        if (tree.authority != EXTERNAL_STORAGE || !DocumentsContract.isTreeUri(tree)) return
        val rel = File(path).relativeTo(File(paths[index])).path
        if (rel.split('/').any { it == ".." }) return
        val root = DocumentsContract.getTreeDocumentId(tree)
        val id = root + (if (root.endsWith(':')) "" else "/") + rel
        runCatching { bind(path, DocumentsContract.buildDocumentUriUsingTree(tree, id)) }
    }

    /** A folder of its own for one copy, even for two made in the same millisecond. */
    private fun fresh(): File {
        imports.mkdirs()
        var n = 0
        while (true) {
            val dir = File(imports, "${System.currentTimeMillis()}-${n++}")
            if (dir.mkdir()) return dir
            if (!dir.exists()) throw java.io.IOException("Cannot create the import folder")
        }
    }

    /** The file itself, when it is on the phone's storage and readable by path. */
    private fun onStorage(u: Uri, tree: Boolean): File? {
        if (u.authority != EXTERNAL_STORAGE) return null
        val id = if (tree) DocumentsContract.getTreeDocumentId(u) else DocumentsContract.getDocumentId(u)
        val (volume, rel) = id.split(':', limit = 2).let { it[0] to it.getOrElse(1) { "" } }
        if (rel.split('/').any { it == ".." } || !isVolume(volume)) return null
        val top = if (volume == "primary") Environment.getExternalStorageDirectory() else File("/storage", volume)
        val f = File(top, rel)
        val readable = if (tree) f.isDirectory && f.list() != null && pathShowsAll(u, id, f)
            else runCatching { f.inputStream().close() }.isSuccess
        return f.takeIf { readable }
    }

    /**
     * Without a media permission Android lists only the app's own files in a shared folder, so a folder of songs
     * another app put there looks empty by path. The path serves only when it shows every song (and folder) the provider does.
     */
    private fun pathShowsAll(tree: Uri, docId: String, dir: File): Boolean {
        val onDisk = dir.list()?.toSet() ?: return false
        val cols = arrayOf(DocumentsContract.Document.COLUMN_DOCUMENT_ID, DocumentsContract.Document.COLUMN_DISPLAY_NAME,
            DocumentsContract.Document.COLUMN_MIME_TYPE)
        val children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, docId)
        return runCatching {
            context.contentResolver.query(children, cols, null, null, null)?.use { c ->
                var all = true
                while (all && c.moveToNext()) {
                    val name = c.getString(1) ?: continue
                    val folder = c.getString(2) == DocumentsContract.Document.MIME_TYPE_DIR
                    // Only songs and the folders that may hold them count: a cover another app left is hidden too.
                    if (!folder && name.substringAfterLast('.', "").lowercase() !in AUDIO) continue
                    all = name in onDisk && (!folder || pathShowsAll(tree, c.getString(0), File(dir, name)))
                }
                all
            } ?: true
        }.getOrDefault(true)
    }

    private fun copyFile(u: Uri, into: File, name: String? = null): File {
        val out = File(into, safe(name ?: displayName(u) ?: "audio"))
        // The scanner must never see a partially copied recording, even if cleanup fails.
        val temp = File.createTempFile("staging", ".part", into)
        try {
            val input = context.contentResolver.openInputStream(u) ?: throw java.io.IOException("Cannot open the recording")
            input.use { i -> temp.outputStream().use { i.copyTo(it) } }
            if (out.exists() || !temp.renameTo(out)) throw java.io.IOException("Cannot save the recording")
        } finally {
            temp.delete()
        }
        runCatching { bind(out.path, u) }
        return out
    }

    /** A folder picked from another provider: its audio files (subfolders too) copied, keeping their names. */
    private fun copyTree(tree: Uri, into: File): File {
        val top = DocumentsContract.getTreeDocumentId(tree)
        val root = File(into, safe(displayName(DocumentsContract.buildDocumentUriUsingTree(tree, top)) ?: "Folder"))
        fun walk(docId: String, dir: File) {
            if (!dir.mkdir()) throw java.io.IOException("Cannot create the folder")
            val children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, docId)
            val cols = arrayOf(DocumentsContract.Document.COLUMN_DOCUMENT_ID, DocumentsContract.Document.COLUMN_DISPLAY_NAME,
                DocumentsContract.Document.COLUMN_MIME_TYPE)
            context.contentResolver.query(children, cols, null, null, null)?.use { c ->
                while (c.moveToNext()) {
                    val id = c.getString(0)
                    val name = c.getString(1) ?: continue
                    try {
                        if (c.getString(2) == DocumentsContract.Document.MIME_TYPE_DIR) {
                            walk(id, File(dir, safe(name)))
                        } else if (name.substringAfterLast('.', "").lowercase() in AUDIO) {
                            copyFile(DocumentsContract.buildDocumentUriUsingTree(tree, id), dir, name)
                        }
                    } catch (e: Exception) {
                        // A grant can be revoked for one document or subfolder while its siblings remain readable.
                        skipped += name
                    }
                }
            } ?: throw java.io.IOException("Cannot read the folder")
        }
        walk(top, root)
        return root
    }

    private fun displayName(u: Uri): String? = runCatching {
        context.contentResolver.query(u, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) c.getString(0) else null
        }
    }.getOrNull()

    /** Copies no job uses any more (cancelled, written, cleared) leave the app's storage. */
    fun forget(inUse: Set<String>) {
        imports.listFiles()?.forEach { stamp ->
            val used = inUse.any { it.startsWith(stamp.path + "/") }
            if (!used) stamp.deleteRecursively()
        }
    }

    companion object {
        private const val EXTERNAL_STORAGE = "com.android.externalstorage.documents"
        /** A storage volume's name: "primary" or a card's ID such as 1A2B-3C4D, never a path. */
        private val VOLUME = Regex("[A-Za-z0-9-]+")
        internal fun isVolume(name: String) = name.matches(VOLUME)
        private val AUDIO = setOf("mp3", "flac", "m4a", "mp4", "aac", "ogg", "oga", "opus", "wav")
        /** The folder of its own each copy gets under `files/imports/` (see [fresh]). */
        private val COPY = Regex("/files/imports/\\d+-\\d+/")

        /** How Import names a song: its folder and name, never the app's own copy folder. */
        fun shown(path: String): String =
            (COPY.find(path)?.let { path.substring(it.range.last + 1) } ?: path).split('/').takeLast(2).joinToString("/")

        /** Picked songs in the order of their names (case aside): Import's list and the job's files. */
        val BY_NAME: Comparator<String> = compareBy(String.CASE_INSENSITIVE_ORDER) { shown(it) }

        private fun safe(name: String) =
            name.replace('/', '_').takeUnless { it.isBlank() || it == "." || it == ".." } ?: "audio"
    }
}
