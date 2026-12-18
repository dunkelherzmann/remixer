package com.dnklhrzmnn.herbsremixer

import android.os.ParcelFileDescriptor
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.hasScrollToIndexAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.activity.ComponentActivity
import androidx.activity.enableEdgeToEdge
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToKey
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.unit.Density
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.UiDevice
import com.dnklhrzmnn.herbsremixer.core.AddWay
import com.dnklhrzmnn.herbsremixer.core.CoverEdit
import com.dnklhrzmnn.herbsremixer.core.CoverSize
import com.dnklhrzmnn.herbsremixer.core.EditionView
import com.dnklhrzmnn.herbsremixer.core.ImportFields
import com.dnklhrzmnn.herbsremixer.core.Imported
import com.dnklhrzmnn.herbsremixer.core.Page
import com.dnklhrzmnn.herbsremixer.core.Query
import com.dnklhrzmnn.herbsremixer.core.TrackPairing
import com.dnklhrzmnn.herbsremixer.core.TrackRef
import com.dnklhrzmnn.herbsremixer.core.fakeBackend
import com.dnklhrzmnn.herbsremixer.ui.job.manual.BackendManual
import com.dnklhrzmnn.herbsremixer.ui.job.manual.ManualView
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import org.json.JSONArray
import org.json.JSONObject
import com.dnklhrzmnn.herbsremixer.core.CoverFacts
import com.dnklhrzmnn.herbsremixer.core.CurrentTags
import com.dnklhrzmnn.herbsremixer.core.FieldEdit
import com.dnklhrzmnn.herbsremixer.core.ManualDraft
import com.dnklhrzmnn.herbsremixer.core.ManualSong
import com.dnklhrzmnn.herbsremixer.core.ManualValues
import com.dnklhrzmnn.herbsremixer.core.RowSource
import com.dnklhrzmnn.herbsremixer.theme.RemixerTheme
import com.dnklhrzmnn.herbsremixer.ui.job.manual.ManualEditor
import com.dnklhrzmnn.herbsremixer.ui.job.manual.ManualSource
import com.dnklhrzmnn.herbsremixer.ui.job.manual.Shared
import com.dnklhrzmnn.herbsremixer.ui.job.manual.emptyDraft
import com.dnklhrzmnn.herbsremixer.ui.job.manual.of
import com.dnklhrzmnn.herbsremixer.ui.job.manual.with
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink
import java.io.File
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Edit Tags on the device (MT5): a rotation or the process being stopped keeps Cancel's starting point, large text in
 * landscape keeps the form, the bars and the rows usable, and the job's draft outlives its backend.
 */
@RunWith(AndroidJUnit4::class)
class ManualEditorDeviceTest {
    /**
     * The keyboard follows the system's night mode, not the app's theme: a test named …Dark runs with it on. Set
     * before the activity starts, since changing it later recreates the activity and its content.
     */
    private class Night : org.junit.rules.TestRule {
        override fun apply(base: org.junit.runners.model.Statement, d: org.junit.runner.Description) =
            object : org.junit.runners.model.Statement() {
                override fun evaluate() {
                    if (!d.methodName.endsWith("Dark")) return base.evaluate()
                    val device = UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
                    val was = device.executeShellCommand("cmd uimode night").trim().substringAfterLast(' ').ifEmpty { "no" }
                    device.executeShellCommand("cmd uimode night yes")
                    try { base.evaluate() } finally { device.executeShellCommand("cmd uimode night $was") }
                }
            }
    }
    private val compose = createAndroidComposeRule<ComponentActivity>()
    @get:Rule val rules: org.junit.rules.RuleChain = org.junit.rules.RuleChain.outerRule(Night()).around(compose)
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val device = UiDevice.getInstance(instrumentation)
    private val context = instrumentation.targetContext
    private val work = File(context.cacheDir, "manual-device")

    @After fun tidy() {
        // The keyboard goes before the activity: one left up while it ends made Back miss the app's next dialog (AF1).
        runCatching { compose.runOnUiThread {
            androidx.core.view.WindowCompat.getInsetsController(compose.activity.window, compose.activity.window.decorView)
                .hide(androidx.core.view.WindowInsetsCompat.Type.ime())
        } }
        device.waitForIdle(); android.os.SystemClock.sleep(500)
        device.setOrientationNatural()
        device.unfreezeRotation()
        work.deleteRecursively()
    }

    /** Three songs, No. 2 twice, the third without a title; Album typed as the editor opens. */
    private class Songs : ManualSource {
        val opened: ManualDraft = emptyDraft().let { it.copy(shared = it.shared.with(Shared.ALBUM, FieldEdit.Set("Kestrel Songs"))) }
        var draft = opened
        val saves = mutableListOf<ManualDraft>()
        private val songs = listOf("Salt Road" to 2u, "Kestrel" to 2u, null to 3u).mapIndexed { i, (title, no) ->
            ManualSong(
                RowSource.File(i.toULong() + 1u), i.toULong() + 1u, "0${i + 1} song.flac", 200_000uL,
                CurrentTags(title = title, artist = "Mara Lind", album = "Kestrel", albumArtist = "Mara Lind", date = "2019",
                    genre = "Folk", track = no, trackTotal = 3u, disc = 1u, discTotal = 1u),
                if (title == null) "03 song" else null, CoverFacts("JPEG", 600u, 600u, 48_213uL),
            )
        }
        override fun open() = draft to values()
        override fun values() = ManualValues(songs, null)
        @Synchronized override fun save(draft: ManualDraft) { saves += draft; this.draft = draft }
        override fun cover(file: ULong?): ByteArray? = null
        override fun pick(picture: ByteArray) = Unit
        override fun longFile() = false
        override fun search(query: Query, offset: UInt): Page? = null
        override fun edition(releaseId: String): EditionView? = null
        override fun pair(row: RowSource, track: TrackRef?): TrackPairing = error("no edition")
        override fun import(fields: ImportFields): Imported = error("no edition")
        override fun coverThumbnail(releaseId: String): ByteArray? = null
        override fun takeCover(releaseId: String) = false
        override fun coverSize() = CoverSize.PX500
        override fun setCoverSize(size: CoverSize) = Unit
    }

    @Test fun aRestartKeepsTheChangesAndCancelsStartingPoint() {
        val songs = Songs()
        var done = 0
        val restore = StateRestorationTester(compose)
        restore.setContent { RemixerTheme { ManualEditor(songs, onDone = { done++ }) } }
        compose.onNode(hasSetTextAction() and hasText("Kestrel Songs")).performTextReplacement("Shelf Songs")
        compose.waitUntil(5_000) { synchronized(songs) { songs.saves.isNotEmpty() } }
        // As after a rotation or the process being stopped: the screen comes back from saved state and the draft.
        restore.emulateSavedInstanceStateRestore()
        compose.onNode(hasSetTextAction() and hasText("Shelf Songs")).assertExists()
        compose.onNodeWithText("Cancel").performClick()
        compose.waitUntil(5_000) { done == 1 }
        assertEquals(songs.opened, songs.draft)
    }

    @Test fun largeTextInLandscapeKeepsEverythingReachable() {
        device.setOrientationLeft()
        device.waitForIdle()
        compose.setContent {
            val d = LocalDensity.current
            CompositionLocalProvider(LocalDensity provides Density(d.density, 1.3f)) {
                RemixerTheme { ManualEditor(Songs(), openRow = 2) }
            }
        }
        compose.onNodeWithText("Apply").assertIsDisplayed()
        compose.onNodeWithText("Cancel").assertIsDisplayed()
        compose.onNode(hasScrollToIndexAction()).performScrollToKey("ALBUM")
        compose.onNode(hasSetTextAction() and hasText("Kestrel Songs")).assertIsDisplayed()
        compose.onNode(hasScrollToIndexAction()).performScrollToKey("warn")
        compose.onNodeWithText("No. 2 is used twice", substring = true).assertIsDisplayed()
        compose.onNodeWithText("Title missing", substring = true).assertExists()
        compose.onNodeWithText("Apply").assertIsDisplayed()
    }

    /** Frame 5 as the phone draws it: track 3's Title focused, the row above the keyboard, at font 1 then 1.3. */
    private fun keyboard(dark: Boolean) {
        var font by androidx.compose.runtime.mutableFloatStateOf(1f)
        // The window as MainActivity sets it up: edge to edge, resized by the keyboard.
        compose.runOnUiThread {
            compose.activity.enableEdgeToEdge()
            compose.activity.window.setSoftInputMode(android.view.WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)
        }
        compose.setContent {
            val d = LocalDensity.current
            CompositionLocalProvider(LocalDensity provides Density(d.density, font)) {
                RemixerTheme(dark = dark) { ManualEditor(Songs(), openRow = 2) }
            }
        }
        val suffix = if (dark) "-dark" else ""
        for ((name, size) in listOf("manual-keyboard$suffix" to 1f, "manual-keyboard-font130$suffix" to 1.3f)) {
            font = size
            // Tapped once, as a person would; the larger text keeps the keyboard up and the row must follow.
            if (size == 1f) {
                compose.onNode(hasScrollToIndexAction()).performScrollToKey("warn")
                compose.onNode(hasSetTextAction() and hasText("Title", substring = true)).performClick()
            }
            device.waitForIdle(); android.os.SystemClock.sleep(1_500)
            compose.onNodeWithText("Title missing", substring = true).assertIsDisplayed()
            // The whole open row, down to Artist, sits above the keyboard.
            var keyboardTop = 0f
            compose.runOnUiThread {
                val decor = compose.activity.window.decorView
                val ime = androidx.core.view.ViewCompat.getRootWindowInsets(decor)
                    ?.getInsets(androidx.core.view.WindowInsetsCompat.Type.ime())?.bottom ?: 0
                keyboardTop = (decor.height - ime).toFloat()
            }
            // Unclipped: boundsInWindow stops at the list's edge, which the keyboard has already moved up.
            val node = compose.onNode(hasSetTextAction() and hasText("Artist")).fetchSemanticsNode()
            val artistBottom = node.positionInWindow.y + node.size.height
            val listBox = compose.onNode(hasScrollToIndexAction()).fetchSemanticsNode().boundsInWindow
            val title = compose.onNode(hasSetTextAction() and hasText("Title", substring = true)).fetchSemanticsNode()
            org.junit.Assert.assertTrue("$name: Artist ends at $artistBottom, the keyboard starts at $keyboardTop " +
                "(list ${listBox.top}..${listBox.bottom}, title at ${title.positionInWindow.y})", artistBottom <= keyboardTop + 1)
            val dir = (InstrumentationRegistry.getArguments().getString("additionalTestOutputDir")?.let(::File)
                ?: context.getExternalFilesDir(null))!!.also { it.mkdirs() }
            device.takeScreenshot(File(dir, "$name.png"))
            File(dir, "$name.controls.json").writeText(controls())
        }
    }

    @Test fun theOpenRowSitsAboveTheKeyboard() = keyboard(dark = false)
    @Test fun theOpenRowSitsAboveTheKeyboardDark() = keyboard(dark = true)

    /** As the unit tests' pictures: every control and text on screen with its place and size in dp. */
    private fun controls(): String {
        val density = context.resources.displayMetrics.density
        val out = JSONArray()
        fun walk(n: SemanticsNode) {
            val c = n.config
            val label = c.getOrNull(SemanticsProperties.ContentDescription)?.joinToString(" ")
            val text = c.getOrNull(SemanticsProperties.Text)?.joinToString(" ") { it.text }?.ifEmpty { null }
            val role = c.getOrNull(SemanticsProperties.Role)?.toString()
            val acts = c.contains(SemanticsActions.OnClick)
            if (label != null || text != null || role != null || acts) {
                val at = n.positionOnScreen
                out.put(JSONObject().apply {
                    put("role", role ?: if (acts) "Clickable" else "Text")
                    label?.let { put("label", it) }
                    text?.let { put("text", it) }
                    put("x", Math.round(at.x / density)); put("y", Math.round(at.y / density))
                    put("w", Math.round(n.size.width / density)); put("h", Math.round(n.size.height / density))
                })
            }
            n.children.forEach { walk(it) }
        }
        compose.onAllNodes(isRoot()).fetchSemanticsNodes().forEach { walk(it) }
        return out.toString(1) + "\n"
    }

    /**
     * Search MusicBrainz on the fake backend (MT8): search, open an edition, unpair a song, Import with the cover,
     * and the job's draft holds the album and the picked cover.
     */
    @Test fun searchOpenPairImportAndTakeTheCover() {
        val backend = fakeBackend()
        val job = 2uL
        compose.setContent { RemixerTheme { ManualEditor(BackendManual(backend, job), startView = ManualView.SEARCH) } }
        compose.waitUntil(10_000) { compose.onAllNodes(hasSetTextAction() and hasText("Album")).fetchSemanticsNodes().isNotEmpty() }
        compose.onNode(hasSetTextAction() and hasText("Artist")).performTextReplacement("")
        compose.onNode(hasSetTextAction() and hasText("Album")).performTextReplacement("Rumours")
        compose.onNode(hasClickAction() and hasText("Search")).performClick()
        compose.waitUntil(10_000) { compose.onAllNodesWithText("Fleetwood Mac · 1977 · GB", substring = true).fetchSemanticsNodes().isNotEmpty() }
        compose.onAllNodesWithText("Fleetwood Mac · 1977 · GB", substring = true).onFirst().performClick()
        compose.waitUntil(10_000) { compose.onAllNodesWithText("Tracks and your songs", substring = true).fetchSemanticsNodes().isNotEmpty() }
        val before = compose.onAllNodesWithText("Tracks and your songs", substring = true).fetchSemanticsNodes().single()
            .config[SemanticsProperties.Text].joinToString { it.text }
        compose.onAllNodes(hasClickAction() and hasText("↳", substring = true)).onFirst().performClick()
        compose.onNodeWithText("No track").performClick()
        compose.waitUntil(10_000) {
            compose.onAllNodesWithText("Tracks and your songs", substring = true).fetchSemanticsNodes().singleOrNull()
                ?.config?.get(SemanticsProperties.Text)?.joinToString { it.text } != before
        }
        compose.onNode(hasScrollToIndexAction()).performScrollToKey("import")
        compose.onNodeWithText("Cover").performClick()
        compose.waitForIdle()
        compose.onNodeWithText("Apply").performClick()
        compose.waitUntil(10_000) { compose.onAllNodesWithText("New picture").fetchSemanticsNodes().isNotEmpty() }
        val kept = backend.startManual(job, emptyList())
        assertEquals(FieldEdit.Set("Rumours"), kept.shared.of(Shared.ALBUM))
        assertEquals(CoverEdit.PICKED, kept.cover)
    }

    /** With a row open, a field above it keeps the keyboard's attention: the list doesn't jump back to the row. */
    @Test fun anAlbumFieldStaysInViewWhileARowIsOpen() {
        compose.runOnUiThread {
            compose.activity.enableEdgeToEdge()
            compose.activity.window.setSoftInputMode(android.view.WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)
        }
        compose.setContent { RemixerTheme { ManualEditor(Songs(), openRow = 2) } }
        compose.onNode(hasSetTextAction() and hasText("Kestrel Songs")).performClick()
        device.waitForIdle(); android.os.SystemClock.sleep(1_500)
        compose.onNode(hasSetTextAction() and hasText("Kestrel Songs")).assertIsDisplayed()
    }

    @Test fun theDraftOutlivesItsBackend() {
        val pushed = "${EndToEndTest.PUSHED}/brad-${EndToEndTest.BRAD.first()}.mp3"
        val track = File(work, "in/bad sign.mp3").apply { parentFile!!.mkdirs() }
        ParcelFileDescriptor.AutoCloseInputStream(instrumentation.uiAutomation.executeShellCommand("cat $pushed")).use { input ->
            track.outputStream().use { input.copyTo(it) }
        }
        assumeTrue("the test audio isn't on the device", track.length() > 10_000)
        val data = File(work, "core")
        val first = CoreLink.real(context, data)
        val file = first.add(listOf("file://" + track.path.replace(" ", "%20")), AddWay.TAG_TRACKS).single().files.single().id
        val job = first.startTogether(listOf(file))
        val opened = first.startManual(job, emptyList())
        first.setManual(job, opened.copy(shared = opened.shared.with(Shared.ALBUM, FieldEdit.Set("Out Of It (hand-tagged)"))))
        // A new backend on the same data, as after the process is stopped: Edit Tags opens with the draft as left.
        val again = CoreLink.real(context, data).startManual(job, emptyList())
        assertEquals(FieldEdit.Set("Out Of It (hand-tagged)"), again.shared.of(Shared.ALBUM))
    }
}
