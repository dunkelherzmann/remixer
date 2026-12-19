package com.dnklhrzmnn.herbsremixer

import android.graphics.Bitmap
import android.media.MediaMetadataRetriever
import android.os.ParcelFileDescriptor
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextReplacement
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.dnklhrzmnn.herbsremixer.core.AddWay
import com.dnklhrzmnn.herbsremixer.core.BackendException
import com.dnklhrzmnn.herbsremixer.core.BackendInterface
import com.dnklhrzmnn.herbsremixer.core.CoverEdit
import com.dnklhrzmnn.herbsremixer.core.CoverImage
import com.dnklhrzmnn.herbsremixer.core.EditionView
import com.dnklhrzmnn.herbsremixer.core.FieldEdit
import com.dnklhrzmnn.herbsremixer.core.ManualRow
import com.dnklhrzmnn.herbsremixer.core.NetworkKind
import com.dnklhrzmnn.herbsremixer.core.NetworkWatch
import com.dnklhrzmnn.herbsremixer.core.Page
import com.dnklhrzmnn.herbsremixer.core.Query
import com.dnklhrzmnn.herbsremixer.core.RowSource
import com.dnklhrzmnn.herbsremixer.core.realBackend
import com.dnklhrzmnn.herbsremixer.theme.RemixerTheme
import com.dnklhrzmnn.herbsremixer.ui.job.manual.BackendManual
import com.dnklhrzmnn.herbsremixer.ui.job.manual.ManualEditor
import com.dnklhrzmnn.herbsremixer.ui.job.manual.ManualView
import java.io.ByteArrayOutputStream
import java.io.File
import java.security.MessageDigest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The manual tagging proof on the device (MT9, docs/proof/manual-tagging.md), as the desktop's proof.rs runs it: five
 * real archive.org songs (The Slip 01, 02, 03 and Brad Sucks 04, 07, pushed as EndToEndTest's are) finished by hand
 * as one two-disc album, disc 2 missing its track 2, on the real backend with MusicBrainz offline, throttled, lost
 * before the write, and a source moved away. Android's own reader checks the files. Everything stays in the test's
 * cache folder: the core writes under it, not in the shared Music folder.
 */
@RunWith(AndroidJUnit4::class)
class ManualProofTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context = instrumentation.targetContext
    private val work = File(context.cacheDir, "manual-proof")

    @Volatile private var online = true
    @Volatile private var throttled = false
    private val report = mutableListOf<String>()

    private class Song(val pushed: String, val folder: String, val title: String, val artist: String, val disc: Int, val track: Int)

    /** MusicBrainz as the real backend ends once each retry got a 503: musicbrainz.org isn't answering. */
    private inner class Throttle(private val inner: BackendInterface) : BackendInterface by inner {
        private fun refuse() {
            if (throttled) throw BackendException.Io("musicbrainz.org isn't answering. Try again in a minute.")
        }
        override fun manualSearch(jobId: ULong, query: Query, offset: UInt): Page? { refuse(); return inner.manualSearch(jobId, query, offset) }
        override fun manualEdition(jobId: ULong, releaseId: String): EditionView? { refuse(); return inner.manualEdition(jobId, releaseId) }
        override fun manualCoverImages(jobId: ULong, releaseId: String): List<CoverImage>? { refuse(); return inner.manualCoverImages(jobId, releaseId) }
        override fun manualCoverThumbnail(jobId: ULong, releaseId: String, image: CoverImage?): ByteArray? { refuse(); return inner.manualCoverThumbnail(jobId, releaseId, image) }
        override fun takeManualCover(jobId: ULong, releaseId: String, image: CoverImage?): Boolean { refuse(); return inner.takeManualCover(jobId, releaseId, image) }
    }

    @Before fun setUp() {
        assumeTrue("the test audio isn't on the device: push it as docs/test-results.md says",
            shell("ls ${EndToEndTest.PUSHED}").contains("brad-"))
        work.deleteRecursively()
    }

    @After fun tidy() {
        work.deleteRecursively()
    }

    private lateinit var sources: List<File>
    private lateinit var before: List<String>

    private fun backend(): BackendInterface {
        val watch = object : NetworkWatch {
            override fun network() = if (online) NetworkKind.OTHER else NetworkKind.NONE
        }
        val core = realBackend(File(work, "core").path, work.path, BuildConfig.ACOUSTID_CLIENT_KEY, watch)
        return Throttle(core)
    }

    /** The five songs added under Tag Tracks and kept together as one album, as Edit Tags… starts it. */
    private fun startByHand(backend: BackendInterface): ULong {
        sources = SONGS.map { input(it.pushed, "in/${it.folder}/${it.pushed}") }
        before = sources.map(::sha)
        val added = backend.add(sources.map(::uri), AddWay.TAG_TRACKS)
        val ids = added.flatMap { item -> item.files.map { it.id } }
        assertEquals(5, ids.size)
        val job = backend.startTogether(ids)
        backend.startManual(job, emptyList())
        return job
    }

    /** Search MusicBrainz in Edit Tags…'s search, as a person would, and the text it answers with. */
    private fun searchOnScreen(backend: BackendInterface, job: ULong, answer: String): String {
        compose.setContent { RemixerTheme { ManualEditor(BackendManual(backend, job), startView = ManualView.SEARCH) } }
        compose.waitUntil(10_000) { compose.onAllNodes(hasSetTextAction() and hasText("Album")).fetchSemanticsNodes().isNotEmpty() }
        compose.onNode(hasSetTextAction() and hasText("Artist")).performTextReplacement("Brad Sucks")
        compose.onNode(hasSetTextAction() and hasText("Album")).performTextReplacement("Out of It")
        compose.onNode(hasClickAction() and hasText("Search")).performClick()
        compose.waitUntil(30_000) { compose.onAllNodesWithText(answer, substring = true).fetchSemanticsNodes().isNotEmpty() }
        return compose.onAllNodesWithText(answer, substring = true).fetchSemanticsNodes().first()
            .config[androidx.compose.ui.semantics.SemanticsProperties.Text].joinToString { it.text }
    }

    /** The album details once, each song's title, number, artist and disc, and a picked front cover. */
    private fun typeAlbum(backend: BackendInterface, job: ULong) {
        val draft = backend.startManual(job, emptyList())
        val set = { v: String -> FieldEdit.Set(v) }
        val rows = backend.job(job).files.map { f ->
            val song = SONGS.single { f.name.endsWith(it.pushed) }
            ManualRow(source = RowSource.File(f.id), title = set(song.title), track = set(song.track.toString()),
                artist = set(song.artist), disc = set(song.disc.toString()))
        }
        backend.setManual(job, draft.copy(
            shared = draft.shared.copy(album = set(ALBUM), albumArtist = set("Various Artists"), date = set("2008"),
                genre = set("TEST"), discTotal = set("2"), trackTotal = set("3")),
            rows = rows,
        ))
        val png = ByteArrayOutputStream().also {
            Bitmap.createBitmap(300, 300, Bitmap.Config.ARGB_8888).apply { eraseColor(0xFFC82828.toInt()) }
                .compress(Bitmap.CompressFormat.PNG, 100, it)
        }.toByteArray()
        backend.setManualCover(job, png)
        val kept = backend.startManual(job, emptyList())
        assertEquals(FieldEdit.Set(ALBUM), kept.shared.album)
        assertEquals(CoverEdit.PICKED, kept.cover)
        val preview = backend.tagPreview(job)
        assertEquals(ALBUM, preview.album)
        assertEquals(SONGS.map { it.title }.sorted(), preview.tracks.map { it.title }.sorted())
    }

    private fun write(backend: BackendInterface, job: ULong): String = try {
        val out = backend.write(job, false)
        "Wrote ${out.files} files to ${out.folder}"
    } catch (e: BackendException) {
        e.message ?: e.toString()
    }

    /** Every written song as Android's own reader sees it, and the sources untouched. */
    private fun checkAlbum() {
        val written = work.walk().filter { it.extension == "mp3" && !it.path.startsWith(File(work, "in").path) }.toList()
        assertEquals(written.toString(), 5, written.size)
        for (song in SONGS) {
            val r = MediaMetadataRetriever()
            try {
                val out = written.firstOrNull { f ->
                    r.setDataSource(f.path); r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_TITLE) == song.title
                } ?: error("no file titled ${song.title}: $written")
                r.setDataSource(out.path)
                fun tag(k: Int) = r.extractMetadata(k)
                assertEquals(ALBUM, tag(MediaMetadataRetriever.METADATA_KEY_ALBUM))
                assertEquals("Various Artists", tag(MediaMetadataRetriever.METADATA_KEY_ALBUMARTIST))
                assertEquals(song.artist, tag(MediaMetadataRetriever.METADATA_KEY_ARTIST))
                assertEquals("${song.disc}/2", tag(MediaMetadataRetriever.METADATA_KEY_DISC_NUMBER))
                assertEquals("${song.track}/3", tag(MediaMetadataRetriever.METADATA_KEY_CD_TRACK_NUMBER))
                assertNotNull("the cover: $out", r.embeddedPicture)
                report += "${out.relativeTo(work)} · ${song.artist} · disc ${song.disc}/2 · track ${song.track}/3 · ${song.title} · cover"
            } finally {
                r.release()
            }
        }
        assertEquals("the originals are untouched", before, sources.map(::sha))
    }

    @Test fun noServiceFinishesTheAlbumByHand() {
        online = false
        val backend = backend()
        val job = startByHand(backend)
        report += "search: " + searchOnScreen(backend, job, "Offline. Your draft is kept")
        typeAlbum(backend, job)
        val said = write(backend, job)
        assertTrue(said, said.startsWith("Wrote 5"))
        report += "write: $said"
        checkAlbum()
        say("no service")
    }

    @Test fun throttledMusicBrainzStillLetsTheAlbumBeFinished() {
        throttled = true
        val backend = backend()
        val job = startByHand(backend)
        report += "search: " + searchOnScreen(backend, job, "MusicBrainz is busy")
        typeAlbum(backend, job)
        val said = write(backend, job)
        assertTrue(said, said.startsWith("Wrote 5"))
        report += "write: $said"
        checkAlbum()
        say("throttled")
    }

    @Test fun theNetworkLostBeforeTheWriteDoesntStopIt() {
        val backend = backend()
        val job = startByHand(backend)
        val page = backend.manualSearch(job, Query(artist = "Brad Sucks", album = "Out of It", song = "", barcode = "", link = ""), 0u)
        report += "online search: ${page?.editions?.size ?: 0} editions"
        typeAlbum(backend, job)
        online = false
        val started = System.currentTimeMillis()
        val said = write(backend, job)
        val took = System.currentTimeMillis() - started
        assertTrue(said, said.startsWith("Wrote 5"))
        assertTrue("the write waited for the network: $took ms", took < 20_000)
        report += "network lost, write: $said (${took / 100 / 10.0} s)"
        checkAlbum()
        say("network lost")
    }

    @Test fun aSourceMovedAwayStopsTheWriteAndTheDraftSurvives() {
        online = false
        val backend = backend()
        val job = startByHand(backend)
        typeAlbum(backend, job)
        val gone = sources[4]
        val away = File(gone.path + ".moved")
        assertTrue(gone.renameTo(away))
        val refused = write(backend, job)
        assertTrue(refused, !refused.startsWith("Wrote"))
        assertEquals("the draft survives", FieldEdit.Set(ALBUM), backend.startManual(job, emptyList()).shared.album)
        assertTrue(away.renameTo(gone))
        val said = write(backend, job)
        assertTrue(said, said.startsWith("Wrote 5"))
        report += "moved away, write: $refused"
        report += "put back, write: $said"
        checkAlbum()
        say("lost file access")
    }

    // ---------- helpers ----------

    /** What each run found, for docs/proof/manual-tagging.md: in the run's additional test output and logcat. */
    private fun say(run: String) {
        val lines = listOf("PROOF $run (android ${android.os.Build.MODEL})") + report.map { "PROOF   $it" }
        lines.forEach { android.util.Log.i("ManualProof", it) }
        val dir = (InstrumentationRegistry.getArguments().getString("additionalTestOutputDir")?.let(::File)
            ?: context.getExternalFilesDir(null))!!.also { it.mkdirs() }
        File(dir, "manual-proof-${run.replace(' ', '-')}.txt").writeText(lines.joinToString("\n") + "\n")
    }

    private fun input(pushed: String, to: String): File {
        val out = File(work, to)
        out.parentFile!!.mkdirs()
        val pfd = instrumentation.uiAutomation.executeShellCommand("cat ${EndToEndTest.PUSHED}/$pushed")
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

    companion object {
        const val ALBUM = "TEST Two Discs"
        private val SONGS = listOf(
            Song("slip-01_999999.mp3", "CD1", "TEST 999,999", "Nine Inch Nails", 1, 1),
            Song("slip-02_1000000.mp3", "CD1", "TEST 1,000,000", "Nine Inch Nails", 1, 2),
            Song("brad-Brad_Sucks_-_04_-_Bad_Sign.mp3", "CD1", "TEST Bad Sign", "Brad Sucks", 1, 3),
            Song("slip-03_letting_you.mp3", "CD2", "TEST Letting You", "Nine Inch Nails", 2, 1),
            // Track 2 of disc 2 is the song we don't have.
            Song("brad-Brad_Sucks_-_07_-_Total_Breakdown.mp3", "CD2", "TEST Total Breakdown", "Brad Sucks", 2, 3),
        )
    }
}
