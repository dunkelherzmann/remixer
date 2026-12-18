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
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val device = UiDevice.getInstance(instrumentation)
    private val context = instrumentation.targetContext
    private val work = File(context.cacheDir, "manual-device")

    @After fun tidy() {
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

    /** Frame 5 as the phone draws it: track 3's Title focused, the row above the keyboard (light, dark, 1.3). */
    @Test fun theOpenRowSitsAboveTheKeyboard() {
        var dark by androidx.compose.runtime.mutableStateOf(false)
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
        for ((name, look) in listOf("manual-keyboard" to (false to 1f), "manual-keyboard-dark" to (true to 1f), "manual-keyboard-font130" to (false to 1.3f), "manual-keyboard-font130-dark" to (true to 1.3f))) {
            dark = look.first; font = look.second
            // Tapped once, as a person would; each later look keeps the keyboard up and the row must follow.
            if (name == "manual-keyboard") {
                compose.onNode(hasScrollToIndexAction()).performScrollToKey("warn")
                compose.onNode(hasSetTextAction() and hasText("Title", substring = true)).performClick()
            }
            device.waitForIdle(); android.os.SystemClock.sleep(1_500)
            compose.onNodeWithText("Title missing", substring = true).assertIsDisplayed()
            val dir = (InstrumentationRegistry.getArguments().getString("additionalTestOutputDir")?.let(::File)
                ?: context.getExternalFilesDir(null))!!.also { it.mkdirs() }
            device.takeScreenshot(File(dir, "$name.png"))
        }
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
