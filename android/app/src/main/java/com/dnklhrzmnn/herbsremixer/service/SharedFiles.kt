package com.dnklhrzmnn.herbsremixer.service

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.core.content.IntentCompat
import com.dnklhrzmnn.herbsremixer.core.AddWay
import com.dnklhrzmnn.herbsremixer.ui.OffMain
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink

/**
 * The Storage Access Framework's side of the app: files the Share sheet (or Open with) sends, keeping access to the
 * files and folders Files gave across restarts.
 */
object SharedFiles {
    /** The files an intent carries: one (Share, Open with) or many (Share of several). */
    fun uris(intent: Intent): List<Uri> = when (intent.action) {
        Intent.ACTION_SEND -> listOfNotNull(IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri::class.java))
        Intent.ACTION_SEND_MULTIPLE ->
            IntentCompat.getParcelableArrayListExtra(intent, Intent.EXTRA_STREAM, Uri::class.java).orEmpty().filterNotNull()
        Intent.ACTION_VIEW -> listOfNotNull(intent.data)
        else -> emptyList()
    }

    /**
     * Adds what the Share sheet sent to Import, as Tag Tracks (each file's kind is still read from the file itself,
     * SPECIFICATION.md §10.1), and opens Import. Returns whether there was anything. A window reopened from Recents
     * gets the Share's intent again: those files were added the first time.
     */
    fun accept(context: Context, intent: Intent): Boolean {
        if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return false
        val uris = uris(intent)
        if (uris.isEmpty()) return false
        uris.forEach { keep(context, it, write = false) }
        // Off the main thread: a file the app can't read by path is copied now, while the Share's grant lasts.
        val strings = uris.map { it.toString() }
        OffMain.run({ runCatching { CoreLink.backend.add(strings, AddWay.TAG_TRACKS) } }) {}
        AppLinks.open.value = AppLinks.IMPORT
        return true
    }

    /**
     * Keeps access to a file or folder Files gave beyond this run (jobs survive a restart). The Share sheet's files
     * usually come without a lasting grant: those stay readable while the app runs. Returns whether it was kept.
     */
    fun keep(context: Context, uri: Uri, write: Boolean): Boolean {
        val flags = Intent.FLAG_GRANT_READ_URI_PERMISSION or (if (write) Intent.FLAG_GRANT_WRITE_URI_PERMISSION else 0)
        return runCatching { context.contentResolver.takePersistableUriPermission(uri, flags) }.isSuccess
    }

    /** Whether the app still holds a lasting grant for [uri] (the output folder, say, before writing to it). */
    fun held(context: Context, uri: Uri, write: Boolean): Boolean =
        context.contentResolver.persistedUriPermissions.any { it.uri == uri && it.isReadPermission && (!write || it.isWritePermission) }

    /**
     * Gives back the grants no job, History entry or setting uses any more: Android keeps at most 512 per app
     * (128 before Android 11), and past that new picks fail.
     */
    fun release(context: Context, inUse: Set<Uri>) {
        context.contentResolver.persistedUriPermissions.filter { it.uri !in inUse }.forEach {
            val flags = (if (it.isReadPermission) Intent.FLAG_GRANT_READ_URI_PERMISSION else 0) or
                (if (it.isWritePermission) Intent.FLAG_GRANT_WRITE_URI_PERMISSION else 0)
            runCatching { context.contentResolver.releasePersistableUriPermission(it.uri, flags) }
        }
    }
}
