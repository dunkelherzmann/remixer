package com.dnklhrzmnn.herbsremixer.ui.job.manual

import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.hasScrollToIndexAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performScrollToKey
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.unit.Density
import com.dnklhrzmnn.herbsremixer.core.CoverEdit
import com.dnklhrzmnn.herbsremixer.core.FieldEdit
import com.dnklhrzmnn.herbsremixer.theme.RemixerTheme
import com.dropbox.differ.SimpleImageComparator
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureScreenRoboImage
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/**
 * Edit Tags (design/manual-tagging/android.png frames 3-5) on Tidewater: what it saves, Cancel, Next, the warning
 * line, and its pictures light, dark and at font 1.3 with NAME.controls.json beside each for the Designer.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "w411dp-h914dp-xxhdpi")
class ManualEditorTest {
    @get:Rule val compose = createComposeRule()

    private companion object {
        /** As AppShotsTest's SAME: each pixel may be off by under two colour levels, no more. */
        val SAME = RoborazziOptions(
            compareOptions = RoborazziOptions.CompareOptions(
                changeThreshold = 0f,
                imageComparator = SimpleImageComparator(maxDistance = 0.007f),
            ),
        )
    }

    private var done = 0

    private fun open(
        source: Tidewater.Source = Tidewater.Source(), dark: Boolean = false, font: Float = 1f,
        openRow: Int? = null, menuFor: Shared? = null, startView: ManualView = ManualView.FORM,
    ): Tidewater.Source {
        compose.setContent {
            val d = LocalDensity.current
            CompositionLocalProvider(LocalDensity provides Density(d.density, font)) {
                RemixerTheme(dark = dark) { ManualEditor(source, onDone = { done++ }, openRow = openRow, menuFor = menuFor, startView = startView) }
            }
        }
        compose.waitForIdle()
        return source
    }

    @OptIn(ExperimentalRoborazziApi::class)
    private fun shot(name: String) {
        compose.waitForIdle()
        captureScreenRoboImage("src/test/screenshots/$name.png", roborazziOptions = SAME)
        File("src/test/screenshots/$name.controls.json").writeText(controls())
    }

    /** As AppShotsTest's: every control and text on screen with its place and size in dp. */
    private fun controls(): String {
        val density = RuntimeEnvironment.getApplication().resources.displayMetrics.density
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

    // --- What it does -------------------------------------------------------------------------------------------

    @Test fun typingIsSavedAfterThePause() {
        val source = open()
        compose.mainClock.autoAdvance = false
        compose.onNode(hasSetTextAction() and hasText("Tidewater Songs")).performTextReplacement("Tidewater Live")
        compose.mainClock.advanceTimeBy(SAVE_PAUSE_MS / 2)
        assertTrue("saved before the pause", source.saves.isEmpty())
        compose.mainClock.advanceTimeBy(SAVE_PAUSE_MS)
        compose.mainClock.autoAdvance = true
        compose.waitForIdle()
        assertEquals(FieldEdit.Set("Tidewater Live"), source.saves.last().shared.of(Shared.ALBUM))
    }

    @Test fun cancelSavesTheDraftAsOpenedAndLeaves() {
        val source = open()
        compose.onNode(hasSetTextAction() and hasText("Tidewater Songs")).performTextReplacement("Something Else")
        compose.waitForIdle()
        compose.onNodeWithText("Cancel").performClick()
        compose.waitForIdle()
        assertEquals(Tidewater.draft, source.saves.last())
        assertEquals(1, done)
    }

    @Test fun applyKeepsTheChangesAndLeaves() {
        val source = open()
        compose.onNode(hasSetTextAction() and hasText("Tidewater Songs")).performTextReplacement("Tide")
        compose.onNodeWithText("Apply").performClick()
        compose.waitForIdle()
        assertEquals(FieldEdit.Set("Tide"), source.saves.last().shared.of(Shared.ALBUM))
        assertEquals(1, done)
    }

    @Test fun nextOnTheLastFieldOfARowOpensTheNextRow() {
        open(openRow = 0)
        compose.onNode(hasScrollToIndexAction()).performScrollToKey("warn")
        compose.onNode(hasSetTextAction() and hasText("Salt Road")).performImeAction()
        compose.waitForIdle()
        compose.onNode(hasSetTextAction() and hasText("Harbour Lights")).assertExists()
        compose.onNode(hasSetTextAction() and hasText("Salt Road")).assertDoesNotExist()
    }

    @Test fun theWarningLineNamesTheTwiceUsedNumberAndTheUntitledTrack() {
        open()
        compose.onNode(hasScrollToIndexAction()).performScrollToKey("warn")
        compose.onNodeWithText("No. 5 is used twice · track 9 has no title", substring = true).assertExists()
    }

    // --- Pictures -----------------------------------------------------------------------------------------------

    @Test fun pictureForm() { open(); shot("manual-form") }
    @Test fun pictureFormDark() { open(dark = true); shot("manual-form-dark") }
    @Test fun pictureFormLargeText() { open(font = 1.3f); shot("manual-form-font130") }
    @Test fun pictureArtistMenu() { open(menuFor = Shared.ARTIST); shot("manual-artist-menu") }
    @Test fun pictureArtistMenuLargeText() { open(font = 1.3f, menuFor = Shared.ARTIST); shot("manual-artist-menu-font130") }
    /** The top of the track list: its header, the warning line and the first rows. */
    private fun tracksTop(dark: Boolean = false, font: Float = 1f) {
        open(dark = dark, font = font)
        compose.onNode(hasScrollToIndexAction()).performScrollToKey("tracks")
    }
    @Test fun pictureTracksTop() { tracksTop(); shot("manual-tracks-top") }
    @Test fun pictureTracksTopDark() { tracksTop(dark = true); shot("manual-tracks-top-dark") }
    @Test fun pictureTracksTopLargeText() { tracksTop(font = 1.3f); shot("manual-tracks-top-font130") }
    @Test fun pictureArtistMenuDark() { open(dark = true, menuFor = Shared.ARTIST); shot("manual-artist-menu-dark") }
    /** Track 9 open, scrolled to: the form's 8 items, the warning line, then rows 0-7. */
    private fun openRowNine(dark: Boolean = false, font: Float = 1f) {
        open(dark = dark, font = font, openRow = 8)
        compose.onNode(hasScrollToIndexAction()).performScrollToIndex(8 + 1 + 8)
    }
    @Test fun pictureOpenRow() { openRowNine(); shot("manual-open-row") }
    @Test fun pictureOpenRowDark() { openRowNine(dark = true); shot("manual-open-row-dark") }
    @Test fun pictureOpenRowLargeText() { openRowNine(font = 1.3f); shot("manual-open-row-font130") }

    // --- Search MusicBrainz and Search Cover (android.png frames 6-10) ------------------------------------------

    private fun searched(dark: Boolean = false, font: Float = 1f, source: Tidewater.Source = Tidewater.Source()): Tidewater.Source {
        open(source, dark = dark, font = font, startView = ManualView.SEARCH)
        compose.onNode(hasClickAction() and hasText("Search")).performClick()
        compose.waitForIdle()
        return source
    }

    private fun edition(dark: Boolean = false, font: Float = 1f, source: Tidewater.Source = Tidewater.Source()): Tidewater.Source {
        searched(dark, font, source)
        compose.onAllNodesWithText("FJ-112", substring = true).onFirst().performClick()
        compose.waitForIdle()
        return source
    }

    private fun covers(dark: Boolean = false, font: Float = 1f): Tidewater.Source {
        val source = Tidewater.Source().apply { failThumbs = setOf("tw-de-vinyl"); failTake = true }
        open(source, dark = dark, font = font)
        compose.onNode(hasClickAction() and hasText("Search Cover")).performClick()
        compose.waitForIdle()
        compose.onAllNodesWithText("NO 2019 CD").onFirst().performClick()
        compose.onNodeWithText("Use Cover").performClick()
        compose.waitForIdle()
        return source
    }

    @Test fun searchSendsTheDraftsAlbumAndPagesByTen() {
        val source = searched()
        assertEquals("Tidewater Songs", source.queries.single().first.album)
        compose.onNodeWithText("23 releases · page 1 of 3").assertExists()
        compose.onNodeWithText("Next page").performClick()
        compose.onNodeWithText("Next page").performClick()
        compose.waitForIdle()
        compose.onNode(hasScrollToIndexAction()).performScrollToIndex(1)
        compose.onNodeWithText("23 releases · page 3 of 3").assertExists()
        assertEquals("the first answer held 25", 1, source.queries.size)
    }

    @Test fun aReleaseLinkOpensThatEdition() {
        val source = Tidewater.Source()
        open(source, startView = ManualView.SEARCH)
        compose.onNode(hasSetTextAction() and hasText("Barcode or link")).performTextReplacement("https://musicbrainz.org/release/tw-live")
        compose.onNode(hasClickAction() and hasText("Search")).performClick()
        compose.waitForIdle()
        compose.onNodeWithText("Tidewater (Live)").assertExists()
        compose.onNodeWithText("Tracks and your songs", substring = true).assertExists()
    }

    @Test fun pairSongGivesTheTrackASong() {
        val source = edition()
        compose.onNodeWithText("Pair Song…").performClick()
        compose.onNode(hasClickAction() and hasText("track09.flac · 2:58")).performClick()
        compose.waitForIdle()
        assertEquals(Tidewater.ref(8), source.pairing.pairs[8].track)
        compose.onNodeWithText("Tracks and your songs · 12 of 12 paired").assertExists()
    }

    @Test fun applyImportsTheTickedFieldsAndReturnsToTheEditor() {
        val source = edition()
        compose.onNodeWithText("Apply").performClick()
        compose.waitForIdle()
        val kept = source.saves.last()
        assertEquals(FieldEdit.Set("Mara Lind"), kept.shared.of(Shared.ALBUM_ARTIST))
        assertEquals("Ebb", title(kept, Tidewater.values.songs[9]))
        compose.onNodeWithText("Edit Tags").assertExists()
        assertEquals(0, done)
    }

    @Test fun cancelInTheEditionLeavesTheDraftAsItWas() {
        val source = edition()
        compose.onNodeWithText("Cancel").performClick()
        compose.waitForIdle()
        assertTrue(source.saves.isEmpty())
        compose.onNodeWithText("Edit Tags").assertExists()
    }

    @Test fun aFailedCoverDownloadKeepsTheCover() {
        val source = covers()
        compose.onNodeWithText("Download failed. Cover kept.").assertExists()
        assertTrue(source.draft.cover != CoverEdit.PICKED)
        source.failTake = false
        compose.onAllNodesWithText("Try Again").onLast().performClick()
        compose.waitForIdle()
        assertEquals(listOf("tw-no-cd"), source.taken)
        compose.onNodeWithText("New picture").assertExists()
    }

    @Test fun pictureSearch() { searched(); shot("manual-search") }
    @Test fun pictureSearchDark() { searched(dark = true); shot("manual-search-dark") }
    @Test fun pictureSearchLargeText() { searched(font = 1.3f); shot("manual-search-font130") }
    /** Scrolled: the terms fold into one line. */
    private fun results(dark: Boolean = false, font: Float = 1f) {
        searched(dark, font)
        compose.onNode(hasScrollToIndexAction()).performScrollToIndex(2)
    }
    @Test fun pictureResults() { results(); shot("manual-results") }
    @Test fun pictureResultsDark() { results(dark = true); shot("manual-results-dark") }
    @Test fun pictureResultsLargeText() { results(font = 1.3f); shot("manual-results-font130") }
    @Test fun pictureEdition() { edition(); shot("manual-edition") }
    @Test fun pictureEditionDark() { edition(dark = true); shot("manual-edition-dark") }
    @Test fun pictureEditionLargeText() { edition(font = 1.3f); shot("manual-edition-font130") }
    /** Scrolled to the unpaired track and song, then Import. */
    private fun editionEnd(dark: Boolean = false, font: Float = 1f) {
        edition(dark, font)
        compose.onNode(hasScrollToIndexAction()).performScrollToKey("import")
    }
    @Test fun pictureEditionImport() { editionEnd(); shot("manual-edition-import") }
    @Test fun pictureEditionImportDark() { editionEnd(dark = true); shot("manual-edition-import-dark") }
    @Test fun pictureEditionImportLargeText() { editionEnd(font = 1.3f); shot("manual-edition-import-font130") }
    @Test fun pictureCover() { covers(); shot("manual-cover") }
    @Test fun pictureCoverDark() { covers(dark = true); shot("manual-cover-dark") }
    @Test fun pictureCoverLargeText() { covers(font = 1.3f); shot("manual-cover-font130") }
}
