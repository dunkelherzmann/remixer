package com.dnklhrzmnn.herbsremixer

import android.media.MediaMetadataRetriever
import android.os.Environment
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.dnklhrzmnn.herbsremixer.core.AddWay
import com.dnklhrzmnn.herbsremixer.core.JobState
import com.dnklhrzmnn.herbsremixer.core.PickReason
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The real backend end to end on the phone (R20): one of the proof's tracks (Brad Sucks, "Bad Sign", CC BY-SA 3.0,
 * fetched from archive.org as proof/fetch.sh does) is added, fingerprinted, identified on AcoustID and MusicBrainz,
 * and written as a tagged copy into the phone's Music folder. The source and copy survive.
 * Needs the network and the app's AcoustID key (a build without it can't look anything up).
 */
@RunWith(AndroidJUnit4::class)
class RealBackendTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val work = File(context.cacheDir, "r20-smoke")
    private var written: File? = null

    @After fun tidy() {
        work.deleteRecursively()
        // The fixture album’s output folders.
        written?.let { dir ->
            dir.deleteRecursively()
            dir.parentFile?.takeIf { it.list().isNullOrEmpty() }?.delete()
        }
    }

    @Test fun aTrackIsIdentifiedAndWrittenAsATaggedCopy() {
        assertTrue("built without the AcoustID key", BuildConfig.ACOUSTID_CLIENT_KEY.isNotBlank())
        work.deleteRecursively()
        val track = File(work, "in/Brad Sucks - Out Of It/04 - Bad Sign.mp3")
        fetch("https://archive.org/download/Out_Of_It-3406/Brad_Sucks_-_04_-_Bad_Sign.mp3", track)
        val backend = CoreLink.real(context, File(work, "core"))

        val added = backend.add(listOf("file://" + track.path.replace(" ", "%20")), AddWay.TAG_TRACKS)
        assertEquals(1, added.single().files.size)
        val id = backend.start().single()

        var job = waitFor(backend, id) { it is JobState.ReadyToWrite || it is JobState.NeedsYourPick || it is JobState.Failed }
        val state = job.state
        assertTrue("lookup failed: $state", state !is JobState.Failed)
        val picks = backend.candidates(id)
        val best = picks.candidates.first().release
        assertEquals("Brad Sucks", best.artist)
        assertTrue(best.title, best.title.contains("Out of It", ignoreCase = true))
        if (state is JobState.NeedsYourPick && state.reason is PickReason.Release) {
            backend.useRelease(id, best.id)
            job = waitFor(backend, id) { it !is JobState.LookingUp && !(it is JobState.NeedsYourPick && it.reason is PickReason.Release) }
        }

        val out = backend.write(id, false)
        assertEquals(1u, out.files)
        @Suppress("DEPRECATION")
        val folder = File(Environment.getExternalStorageDirectory(), out.folder)
        written = folder
        val copy = folder.listFiles()?.singleOrNull { it.extension == "mp3" }
        assertTrue("no copy in $folder", copy != null)
        val tags = MediaMetadataRetriever().apply { setDataSource(copy!!.path) }
        assertEquals("Bad Sign", tags.extractMetadata(MediaMetadataRetriever.METADATA_KEY_TITLE))
        assertEquals("Brad Sucks", tags.extractMetadata(MediaMetadataRetriever.METADATA_KEY_ARTIST))
        tags.release()
        assertTrue("the source is never changed", track.exists())

        assertTrue(copy!!.exists())
        assertTrue(backend.history().isEmpty())
        assertTrue(backend.queue().groups.isEmpty())
    }

    private fun waitFor(
        backend: com.dnklhrzmnn.herbsremixer.core.BackendInterface,
        id: ULong,
        done: (JobState) -> Boolean,
    ): com.dnklhrzmnn.herbsremixer.core.Job {
        val until = System.currentTimeMillis() + 180_000
        while (true) {
            val job = backend.job(id)
            if (done(job.state)) return job
            check(System.currentTimeMillis() < until) { "still ${job.state}" }
            Thread.sleep(200)
        }
    }

    private fun fetch(url: String, to: File) {
        to.parentFile!!.mkdirs()
        var at = URL(url)
        repeat(5) {
            val c = at.openConnection() as HttpURLConnection
            c.instanceFollowRedirects = false
            c.connectTimeout = 30_000
            c.readTimeout = 60_000
            c.setRequestProperty("User-Agent", "HerbsRemixerTest/0.1")
            when (c.responseCode) {
                in 300..399 -> at = URL(at, c.getHeaderField("Location"))
                200 -> {
                    c.inputStream.use { i -> to.outputStream().use { i.copyTo(it) } }
                    return
                }
                else -> error("archive.org answered ${c.responseCode}")
            }
        }
        error("too many redirects")
    }
}
