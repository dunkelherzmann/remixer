package com.dnklhrzmnn.herbsremixer

import android.media.MediaMetadataRetriever
import android.os.Environment
import android.os.ParcelFileDescriptor
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.dnklhrzmnn.herbsremixer.core.AddWay
import com.dnklhrzmnn.herbsremixer.core.BackendInterface
import com.dnklhrzmnn.herbsremixer.core.Job
import com.dnklhrzmnn.herbsremixer.core.JobKind
import com.dnklhrzmnn.herbsremixer.core.JobState
import com.dnklhrzmnn.herbsremixer.core.PickReason
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink
import java.io.File
import java.security.MessageDigest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The app's work end to end on the device (R40), on the real backend with live AcoustID and MusicBrainz lookups and
 * the proof's free test audio (docs/proof.md): Nine Inch Nails' "The Slip" (CC BY-NC-SA 3.0 US) as archive.org's ten
 * MP3s and as one long file made from them by ffmpeg (core/tests/split.rs's test-slip-album.mp3), and two tracks of
 * Brad Sucks' "Out Of It" (CC BY-SA 3.0). The files are pushed to /data/local/tmp/hrx-e2e first (docs/test-results.md
 * gives the command) and copied in through the shell; nothing is made up. Each test writes into the device's Music
 * folder as the app does, checks the files and their tags there, and undoes its work, leaving the folder as it found it.
 * Needs the network and the app's AcoustID key.
 */
@RunWith(AndroidJUnit4::class)
class EndToEndTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context = instrumentation.targetContext
    private val work = File(context.cacheDir, "e2e")

    @Suppress("DEPRECATION")
    private val shared = Environment.getExternalStorageDirectory()
    private val slipFolder = File(shared, "Music/Nine Inch Nails/The Slip (2008)")

    @Before fun setUp() {
        assertTrue("built without the AcoustID key", BuildConfig.ACOUSTID_CLIENT_KEY.isNotBlank())
        assumeTrue("the test audio isn't on the device: push it as docs/test-results.md says", shell("ls $PUSHED").contains("album.mp3"))
        ran = true
        tidy()
    }

    /** Set once the test audio is there: a skipped run (another device, dunkelherzmann's phone) touches nothing. */
    private var ran = false

    @After fun tearDown() {
        if (!ran) return
        shell("svc wifi enable")
        shell("svc data enable")
        tidy()
    }

    /** What an earlier run cut off may have left in the shared folders, and this run's own files. */
    private fun tidy() {
        work.deleteRecursively()
        // Not through the shell: its commands are split at spaces, quotes or not. The app's own files go by path.
        for (dir in OUTPUTS) File(shared, dir).deleteRecursively()
    }

    /** The Slip as one long file: split into its ten tracks, identified, tagged, written with cover.jpg. */
    @Test fun aLongAlbumIsSplitIdentifiedTaggedAndWritten() {
        val album = input("album.mp3", "in/The Slip.mp3")
        val before = sha(album)
        val backend = backend("long")
        backend.setSettings(backend.settings().copy(saveCoverJpg = true, trimSilence = false))
        backend.add(listOf(uri(album)), AddWay.SPLIT_LONG_FILE)
        val id = backend.start().single()
        val job = settle(backend, id, LONG_WAIT)
        assertEquals(JobKind.SPLIT_LONG_FILE, job.kind)
        assertEquals("ten tracks, nine split points", 9, job.splitPoints.size)
        val preview = backend.tagPreview(id)
        assertEquals("The Slip", preview.album)

        val out = backend.write(id, true)
        assertEquals(10u, out.files)
        assertEquals("Music/Nine Inch Nails/The Slip (2008)", out.folder)
        val tracks = mp3s(slipFolder)
        assertEquals(10, tracks.size)
        tracks.forEachIndexed { i, t ->
            val tags = tags(t)
            assertEquals(t.name, SLIP_TITLES[i], tags.title)
            assertEquals("Nine Inch Nails", tags.artist)
            assertEquals("The Slip", tags.album)
            assertEquals((i + 1).toString(), tags.track?.substringBefore('/'))
        }
        assertEquals("01 999,999.mp3", tracks[0].name)
        // Android refuses a picture in Music: cover.jpg goes to the same place under Documents (bugs.md, R40).
        val cover = File(shared, "Documents/Nine Inch Nails/The Slip (2008)/cover.jpg")
        assertTrue("no cover.jpg in ${cover.parent}", cover.isFile && cover.length() > 1000)
        assertEquals("the source is never changed", before, sha(album))
        assertTrue(backend.history().isEmpty())
        assertTrue(backend.queue().groups.isEmpty())
    }

    /** Six of The Slip's own MP3s (their ID3v2.3 tags unsynchronised) tagged as copies, as one album. */
    @Test fun sixSingleTracksAreTaggedAsCopies() {
        val inputs = SLIP.take(6).map { input("slip-$it.mp3", "in/six/$it.mp3") }
        val before = inputs.map(::sha)
        val backend = backend("six")
        backend.add(inputs.map(::uri), AddWay.TAG_TRACKS)
        val id = backend.start().single()
        settle(backend, id, LONG_WAIT)

        val out = backend.write(id, false)
        assertEquals(6u, out.files)
        val copies = mp3s(slipFolder)
        assertEquals(6, copies.size)
        copies.forEachIndexed { i, c ->
            val tags = tags(c)
            assertEquals(c.name, SLIP_TITLES[i], tags.title)
            assertEquals("The Slip", tags.album)
        }
        assertEquals("the sources are never changed", before, inputs.map(::sha))
        assertTrue(backend.history().isEmpty())
        assertTrue(backend.queue().groups.isEmpty())
    }

    /** A folder holding The Slip as one long file and two Brad Sucks tracks: one job per album, both written. */
    @Test fun aMixedFolderIsGroupedByAlbum() {
        input("album.mp3", "in/mixed/The Slip.mp3")
        BRAD.forEach { input("brad-$it.mp3", "in/mixed/$it.mp3") }
        val backend = backend("mixed")
        backend.add(listOf(uri(File(work, "in/mixed"))), AddWay.BATCH)
        val ids = backend.start()
        assertEquals("two albums, two jobs", 2, ids.size)
        val jobs = ids.map { settle(backend, it, LONG_WAIT) }
        val long = jobs.single { it.kind == JobKind.SPLIT_LONG_FILE }
        val tracks = jobs.single { it.kind == JobKind.TAG_TRACKS }
        assertEquals(2, tracks.files.size)

        val a = backend.write(long.id, true)
        assertEquals(listOf(tracks.id), backend.queue().groups.flatMap { it.jobs }.map { it.id })
        val b = backend.write(tracks.id, false)
        assertEquals(10u, a.files)
        assertEquals(2u, b.files)
        assertEquals(10, mp3s(slipFolder).size)
        val brads = File(shared, "Music/Brad Sucks").walk().filter { it.extension == "mp3" }.sortedBy { it.name }.toList()
        assertEquals(listOf("Bad Sign", "Total Breakdown"), brads.map { tags(it).title })
        assertEquals(listOf("Out of It", "Out of It"), brads.map { tags(it).album })

        assertEquals(2, brads.count { it.exists() })
        assertTrue(backend.history().isEmpty())
        assertTrue(backend.queue().groups.isEmpty())
    }

    /** The long file as a DJ mix: Tracklist only writes "MM:SS Artist – Title" lines (in Documents) and no tracks. */
    @Test fun aMixGetsATracklist() {
        val mix = input("album.mp3", "in/The Slip mix.mp3")
        val backend = backend("mix")
        backend.add(listOf(uri(mix)), AddWay.SPLIT_LONG_FILE)
        val id = backend.start().single()
        backend.setTracklistOnly(id, true)
        settle(backend, id, LONG_WAIT)
        val text = backend.exportTracklist(id)
        val lines = text.lines().filter { it.isNotBlank() }
        assertEquals(text, 10, lines.size)
        assertEquals("00:00 Nine Inch Nails – 999,999", lines[0])
        assertTrue(text, lines.all { Regex("""^\d\d:\d\d Nine Inch Nails – .+""").matches(it) })

        val out = backend.write(id, false)
        assertEquals(1u, out.files)
        assertTrue("no tracks are written", mp3s(slipFolder).isEmpty())
        // Android refuses a .txt in Music: the tracklist goes to Documents (bugs.md, R40).
        val txt = File(shared, "Documents/The Slip mix tracklist.txt")
        assertEquals(text, txt.readText())
        assertEquals("Documents", out.folder)
        assertTrue(backend.history().isEmpty())
        assertTrue(backend.queue().groups.isEmpty())
    }

    /**
     * The queue survives the app being killed: the data folder as a kill leaves it right after Start (copied while
     * the first backend runs on), opened by a new backend, still holds the job, which then runs to its end.
     */
    @Test fun theQueueSurvivesAnAppKill() {
        val track = input("brad-${BRAD[0]}.mp3", "in/kill/${BRAD[0]}.mp3")
        val first = backend("before-kill")
        first.add(listOf(uri(track)), AddWay.TAG_TRACKS)
        val id = first.start().single()
        val left = File(work, "core-after-kill")
        File(work, "core-before-kill").copyRecursively(left)
        first.pauseAll()

        val after = CoreLink.real(context, left)
        assertEquals(listOf(id), after.queue().groups.flatMap { g -> g.jobs.map { it.id } })
        val job = settle(after, id, SHORT_WAIT)
        assertEquals("Out of It", after.candidates(id).candidates.first().release.title)
        assertTrue(job.state is JobState.ReadyToWrite)

        after.write(id, false)
        val song = File(shared, "Music/Brad Sucks").walk().single { it.extension == "mp3" }
        val digest = sha(song)
        assertTrue(after.history().isEmpty())
        val reopened = File(work, "core-after-clear")
        left.copyRecursively(reopened)
        val restored = CoreLink.real(context, reopened)
        assertTrue(restored.history().isEmpty())
        assertTrue(restored.queue().groups.isEmpty())
        assertEquals(digest, sha(song))
        assertTrue(track.exists())
    }

    /** Without a network a job waits to retry (it isn't failed for good) and goes on by itself once it's back. */
    @Test fun aJobWaitsOfflineAndGoesOnOnline() {
        val track = input("brad-${BRAD[1]}.mp3", "in/offline/${BRAD[1]}.mp3")
        shell("svc wifi disable")
        shell("svc data disable")
        val backend = backend("offline")
        backend.add(listOf(uri(track)), AddWay.TAG_TRACKS)
        val id = backend.start().single()
        val waiting = waitFor(backend, id, SHORT_WAIT) { it is JobState.Failed }
        val state = waiting.state as JobState.Failed
        assertTrue("offline must retry: $state", state.retries)

        shell("svc wifi enable")
        shell("svc data enable")
        val job = settle(backend, id, LONG_WAIT)
        assertTrue("${job.state}", job.state is JobState.ReadyToWrite)
        assertEquals("Total Breakdown", backend.tagPreview(id).tracks.single().title)
    }

    // ---------- helpers ----------

    private fun backend(name: String): BackendInterface = CoreLink.real(context, File(work, "core-$name"))

    /** Waits for the job's lookups to end, takes the best release when asked to pick one, and gives the job. */
    private fun settle(backend: BackendInterface, id: ULong, ms: Long): Job {
        var job = waitFor(backend, id, ms) { it.settled() }
        val state = job.state
        if (state is JobState.NeedsYourPick && state.reason is PickReason.Release) {
            backend.useRelease(id, backend.candidates(id).candidates.first().release.id)
            job = waitFor(backend, id, ms) { it.settled() && !(it is JobState.NeedsYourPick && it.reason is PickReason.Release) }
        }
        assertTrue("lookup failed: ${job.state}", job.state !is JobState.Failed)
        return job
    }

    private fun JobState.settled() =
        this is JobState.ReadyToWrite || this is JobState.NeedsYourPick || (this is JobState.Failed && !retries)

    private fun waitFor(backend: BackendInterface, id: ULong, ms: Long, done: (JobState) -> Boolean): Job {
        val until = System.currentTimeMillis() + ms
        while (true) {
            val job = backend.job(id)
            if (done(job.state)) return job
            check(System.currentTimeMillis() < until) { "after ${ms / 1000} s still ${job.state}" }
            Thread.sleep(250)
        }
    }

    /** A pushed test file copied in through the shell (the app can't read /data/local/tmp itself). */
    private fun input(pushed: String, to: String): File {
        val out = File(work, to)
        out.parentFile!!.mkdirs()
        val pfd = instrumentation.uiAutomation.executeShellCommand("cat $PUSHED/$pushed")
        ParcelFileDescriptor.AutoCloseInputStream(pfd).use { i -> out.outputStream().use { i.copyTo(it) } }
        assertTrue("$pushed wasn't pushed", out.length() > 100_000)
        return out
    }

    private fun shell(cmd: String): String {
        val pfd = instrumentation.uiAutomation.executeShellCommand(cmd)
        return ParcelFileDescriptor.AutoCloseInputStream(pfd).use { it.readBytes().decodeToString() }
    }

    private fun uri(f: File) = "file://" + f.path.replace(" ", "%20")

    private fun sha(f: File): String =
        MessageDigest.getInstance("SHA-256").digest(f.readBytes()).joinToString("") { "%02x".format(it) }

    private fun mp3s(dir: File): List<File> =
        dir.listFiles()?.filter { it.extension == "mp3" }?.sortedBy { it.name }.orEmpty()

    private data class Tags(val title: String?, val artist: String?, val album: String?, val track: String?)

    /** The tags as Android's own reader sees them (ground truth beside the core's reader). */
    private fun tags(f: File): Tags {
        val r = MediaMetadataRetriever()
        try {
            r.setDataSource(f.path)
            return Tags(
                r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_TITLE),
                r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_ARTIST),
                r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_ALBUM),
                r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_CD_TRACK_NUMBER),
            )
        } finally {
            r.release()
        }
    }

    companion object {
        const val PUSHED = "/data/local/tmp/hrx-e2e"
        const val LONG_WAIT = 600_000L
        const val SHORT_WAIT = 180_000L
        val OUTPUTS = listOf("Music/Nine Inch Nails", "Music/Brad Sucks", "Documents/Nine Inch Nails", "Documents/The Slip mix tracklist.txt")
        val SLIP = listOf(
            "01_999999", "02_1000000", "03_letting_you", "04_discipline", "05_echoplex", "06_head_down",
            "07_lights_in_the_sky", "08_corona_radiata", "09_the_four_of_us_are_dying", "10_demon_seed",
        )
        val SLIP_TITLES = listOf(
            "999,999", "1,000,000", "Letting You", "Discipline", "Echoplex", "Head Down", "Lights in the Sky",
            "Corona Radiata", "The Four of Us Are Dying", "Demon Seed",
        )
        val BRAD = listOf("Brad_Sucks_-_04_-_Bad_Sign", "Brad_Sucks_-_07_-_Total_Breakdown")
    }
}
