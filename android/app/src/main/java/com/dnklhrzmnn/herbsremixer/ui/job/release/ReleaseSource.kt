package com.dnklhrzmnn.herbsremixer.ui.job.release

import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import com.dnklhrzmnn.herbsremixer.BuildConfig
import com.dnklhrzmnn.herbsremixer.core.BackendInterface
import com.dnklhrzmnn.herbsremixer.core.CandidatesView
import com.dnklhrzmnn.herbsremixer.core.LengthPair
import java.net.HttpURLConnection
import java.net.URL

/**
 * The backend's Release calls for one job (§5.3, §10.3). A refusal throws (BackendException); its reason is what the
 * step says.
 */
interface ReleaseSource {
    fun candidates(): CandidatesView
    /** Corrects the tags from the file name (blank: none) and searches again. */
    fun search(artist: String, album: String): CandidatesView
    fun compare(releaseId: String): List<LengthPair>
    /** Use This Release: a candidate's release or one of its versions. */
    fun use(releaseId: String)
    /** Settings' best-match level: a score at or above it is tinted. */
    fun bestMatchLevel(): Int
}

/** [ReleaseSource] on the app's backend. */
class BackendRelease(private val backend: BackendInterface, private val job: ULong) : ReleaseSource {
    override fun candidates() = backend.candidates(job)
    override fun search(artist: String, album: String) =
        backend.setHints(job, artist.trim().ifEmpty { null }, album.trim().ifEmpty { null })
    override fun compare(releaseId: String) = backend.compareLengths(job, releaseId)
    override fun use(releaseId: String) = backend.useRelease(job, releaseId)
    override fun bestMatchLevel() = backend.settings().bestMatchLevel.toInt()
}

/** Fetches a release's cover for its row: null while there is none or it can't be had (the disc glyph shows). */
fun interface Covers {
    /** Blocking: called off the main thread. */
    fun load(url: String): ImageBitmap?
}

/** The covers by HTTPS (the Cover Art Archive's small thumbnails), kept in memory for the app's run. */
object WebCovers : Covers {
    private val kept = LruCache<String, ImageBitmap>(64)
    private val failed = java.util.Collections.newSetFromMap(java.util.concurrent.ConcurrentHashMap<String, Boolean>())

    override fun load(url: String): ImageBitmap? {
        kept.get(url)?.let { return it }
        if (url in failed || !url.startsWith("https://")) return null
        var missing = false
        val image = runCatching {
            val c = URL(url).openConnection() as HttpURLConnection
            c.connectTimeout = 10_000
            c.readTimeout = 10_000
            c.setRequestProperty("User-Agent", "HerbsRemixer/${BuildConfig.VERSION_NAME}")
            try {
                val code = c.responseCode
                if (code != 200) { missing = code in 400..499; null }
                else c.inputStream.use { s ->
                    // At most 4 MB: a thumbnail is far smaller; anything bigger isn't one.
                    val bytes = s.readNBytesCompat(4 shl 20)
                    BitmapFactory.decodeByteArray(bytes, 0, bytes.size)?.asImageBitmap()
                }
            } finally {
                c.disconnect()
            }
        }.getOrNull()
        // Only a cover the server says isn't there is given up on; a timeout or a server error is tried again next time.
        if (image != null) kept.put(url, image) else if (missing) failed += url
        return image
    }

    private fun java.io.InputStream.readNBytesCompat(max: Int): ByteArray {
        val out = java.io.ByteArrayOutputStream()
        val buf = ByteArray(16 shl 10)
        while (out.size() < max) {
            val n = read(buf, 0, minOf(buf.size, max - out.size()))
            if (n < 0) break
            out.write(buf, 0, n)
        }
        return out.toByteArray()
    }
}
