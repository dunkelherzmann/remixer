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
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.assertIsNotEnabled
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
import androidx.compose.ui.test.onAllNodesWithContentDescription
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
        work: kotlin.coroutines.CoroutineContext = kotlin.coroutines.EmptyCoroutineContext,
    ): Tidewater.Source {
        compose.setContent {
            val d = LocalDensity.current
            CompositionLocalProvider(LocalDensity provides Density(d.density, font)) {
                RemixerTheme(dark = dark) { ManualEditor(source, work, onDone = { done++ }, openRow = openRow, menuFor = menuFor, startView = startView) }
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
                    // Where a touch counts, when it reaches past the drawn control (minimumInteractiveComponentSize).
                    val t = n.touchBoundsInRoot
                    if (Math.round(t.width) != n.size.width || Math.round(t.height) != n.size.height) {
                        put("touchW", Math.round(t.width / density)); put("touchH", Math.round(t.height / density))
                    }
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
        compose.onNode(hasClickAction() and hasText(text(com.dnklhrzmnn.herbsremixer.R.string.manual_search_button))).performClick()
        compose.waitForIdle()
        return source
    }

    private fun edition(dark: Boolean = false, font: Float = 1f, source: Tidewater.Source = Tidewater.Source()): Tidewater.Source {
        searched(dark, font, source)
        compose.onAllNodesWithText("FJ-112", substring = true).onFirst().performClick()
        compose.waitForIdle()
        return source
    }

    private fun covers(dark: Boolean = false, font: Float = 1f, failing: Set<String> = setOf("tw-de-vinyl")): Tidewater.Source {
        val source = Tidewater.Source().apply { failThumbs = failing; failTake = true }
        open(source, dark = dark, font = font)
        compose.onNode(hasClickAction() and hasText(text(com.dnklhrzmnn.herbsremixer.R.string.manual_search_cover))).performClick()
        compose.waitForIdle()
        compose.onAllNodesWithText("NO 2019 CD").onFirst().performClick()
        compose.onNodeWithText(text(com.dnklhrzmnn.herbsremixer.R.string.manual_use_cover)).performClick()
        compose.waitForIdle()
        return source
    }

    @Test fun searchSendsTheDraftsAlbumAndPagesByTen() {
        val source = searched()
        assertEquals("Tidewater Songs", source.queries.single().first.album)
        compose.onNodeWithText("23 releases · page 1\u00A0of\u00A03").assertExists()
        compose.onNodeWithText("Next page").performClick()
        compose.onNodeWithText("Next page").performClick()
        compose.waitForIdle()
        compose.onNode(hasScrollToIndexAction()).performScrollToIndex(1)
        compose.onNodeWithText("23 releases · page 3\u00A0of\u00A03").assertExists()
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

    // --- Busy, empty and failed states ---------------------------------------------------------------------------

    private fun searchState(dark: Boolean, font: Float, code: String? = null, setUp: (Tidewater.Source, Gate) -> Unit) {
        val gate = Gate()
        val source = Tidewater.Source()
        open(source, dark = dark, font = font, startView = ManualView.SEARCH, work = gate)
        code?.let { compose.onNode(hasSetTextAction() and hasText("Barcode or link")).performTextReplacement(it) }
        setUp(source, gate)
        val search = androidx.test.core.app.ApplicationProvider.getApplicationContext<android.content.Context>()
            .getString(com.dnklhrzmnn.herbsremixer.R.string.manual_search_button)
        compose.onNode(hasClickAction() and hasText(search)).performClick()
        compose.waitForIdle()
    }
    private fun busy(dark: Boolean = false, font: Float = 1f) = searchState(dark, font) { _, g -> g.hold = true }
    private fun nothing(dark: Boolean = false, font: Float = 1f) = searchState(dark, font) { s, _ -> s.nothing = true }
    private fun offline(dark: Boolean = false, font: Float = 1f) =
        searchState(dark, font) { s, _ -> s.searchError = com.dnklhrzmnn.herbsremixer.core.BackendException.Io("No network: waiting to retry") }
    private fun mbBusy(dark: Boolean = false, font: Float = 1f) =
        searchState(dark, font) { s, _ -> s.searchError = com.dnklhrzmnn.herbsremixer.core.BackendException.Io("musicbrainz.org isn't answering: waiting to retry") }
    private fun badLink(dark: Boolean = false, font: Float = 1f) =
        searchState(dark, font, code = "https://musicbrainz.org/recording/0f1e2d3c-0000-4000-8000-000000000000") { _, _ -> }
    private fun loading(dark: Boolean = false, font: Float = 1f) {
        val gate = Gate()
        open(Tidewater.Source(), dark = dark, font = font, startView = ManualView.SEARCH, work = gate)
        compose.onNode(hasClickAction() and hasText("Search")).performClick()
        compose.waitForIdle()
        gate.hold = true
        compose.onAllNodesWithText("FJ-112", substring = true).onFirst().performClick()
        compose.waitForIdle()
    }
    private fun coverSize(dark: Boolean = false, font: Float = 1f) {
        covers(dark, font)
        compose.onNode(hasScrollToIndexAction()).performScrollToKey("size")
    }

    @Test fun busySearchSaysSoAndHoldsSearch() {
        busy()
        compose.onNodeWithText("Searching MusicBrainz…").assertExists()
        compose.onNode(hasClickAction() and hasText("Search")).assertIsNotEnabled()
    }
    @Test fun aLinkThatIsNotAReleaseSaysSo() {
        badLink()
        compose.onNodeWithText("That link isn't a MusicBrainz release.").assertExists()
        // The link stays in its field only; the message doesn't repeat it.
        compose.onAllNodesWithText("recording/", substring = true, useUnmergedTree = true).assertCountEquals(1)
    }
    @Test fun aReleaseLinkMusicBrainzLacksSaysSo() {
        searchState(false, 1f, code = "https://musicbrainz.org/release/0f1e2d3c-0000-4000-8000-000000000000") { _, _ -> }
        compose.onNodeWithText("MusicBrainz has no release at that link.").assertExists()
    }
    @Test fun offlineAndBusySayWhatHappensNext() {
        offline()
        compose.onNodeWithText("Offline. Your draft is kept; search again when connected.").assertExists()
    }
    @Test fun aBusyMusicBrainzIsAskedAgainAfterTenSeconds() {
        var source: Tidewater.Source? = null
        searchState(false, 1f) { s, _ -> source = s; s.searchError = com.dnklhrzmnn.herbsremixer.core.BackendException.Io("musicbrainz.org isn't answering: waiting to retry") }
        compose.onNodeWithText("MusicBrainz is busy. Trying again in 10 s.").assertExists()
        val before = source!!.queries.size
        source!!.searchError = null
        compose.mainClock.advanceTimeBy(RETRY_MS + 100)
        compose.waitForIdle()
        org.junit.Assert.assertEquals(before + 1, source!!.queries.size)
        compose.onNodeWithText("23 releases", substring = true).assertExists()
    }

    private fun wifiOnly(dark: Boolean = false, font: Float = 1f) =
        searchState(dark, font) { s, _ -> s.searchError = com.dnklhrzmnn.herbsremixer.core.BackendException.Io("No Wi-Fi: lookups are set to Wi-Fi only, waiting to retry") }
    private fun noRelease(dark: Boolean = false, font: Float = 1f) =
        searchState(dark, font, code = "https://musicbrainz.org/release/0f1e2d3c-0000-4000-8000-000000000000") { _, _ -> }
    /** The digital edition, which the Cover Art Archive has no front cover for, opened by its link. */
    private fun noCover(dark: Boolean = false, font: Float = 1f) =
        searchState(dark, font, code = "https://musicbrainz.org/release/tw-xe-dig") { _, _ -> }

    @Test fun wifiOnlySaysSo() {
        wifiOnly()
        compose.onNodeWithText("Lookups are set to Wi-Fi only. Your draft is kept; search again on Wi-Fi.").assertExists()
    }
    @Test fun anEditionWithoutAFrontCoverSaysSo() {
        noCover()
        compose.onNodeWithText("Cover Art Archive has no front cover for this edition.").assertExists()
    }
    @Test fun pictureSearchWifiOnly() { wifiOnly(); shot("manual-search-wifi-only") }
    @Test fun pictureSearchWifiOnlyDark() { wifiOnly(dark = true); shot("manual-search-wifi-only-dark") }
    @Test fun pictureSearchWifiOnlyLargeText() { wifiOnly(font = 1.3f); shot("manual-search-wifi-only-font130") }
    @Config(qualifiers = "es-w411dp-h914dp-xxhdpi")
    @Test fun pictureSearchWifiOnlySpanishLargeText() { wifiOnly(font = 1.3f); shot("manual-search-wifi-only-es-font130") }
    @Test fun pictureSearchNoRelease() { noRelease(); shot("manual-search-no-release") }
    @Test fun pictureSearchNoReleaseDark() { noRelease(dark = true); shot("manual-search-no-release-dark") }
    @Test fun pictureSearchNoReleaseLargeText() { noRelease(font = 1.3f); shot("manual-search-no-release-font130") }
    @Test fun pictureEditionNoCover() { noCover(); shot("manual-edition-no-cover") }
    @Test fun pictureEditionNoCoverDark() { noCover(dark = true); shot("manual-edition-no-cover-dark") }
    @Test fun pictureEditionNoCoverLargeText() { noCover(font = 1.3f); shot("manual-edition-no-cover-font130") }

    // --- Reviewer round 4: leaving, rotating, late answers, a failed page ----------------------------------------

    @Test fun leavingABusySearchStopsItsRetry() {
        var source: Tidewater.Source? = null
        searchState(false, 1f) { s, _ -> source = s; s.searchError = com.dnklhrzmnn.herbsremixer.core.BackendException.Io("musicbrainz.org isn't answering: waiting to retry") }
        val asked = source!!.queries.size
        source!!.searchError = null
        compose.onNodeWithContentDescription("Back").performClick()
        compose.waitForIdle()
        repeat(3) { compose.mainClock.advanceTimeBy(RETRY_MS + 100); compose.waitForIdle() }
        assertEquals(asked, source!!.queries.size)
        compose.onNode(hasClickAction() and hasText("Search Cover")).assertExists()
    }

    @Test fun aRotationOnTheEditionScreenComesBackToSearch() {
        val restore = androidx.compose.ui.test.junit4.StateRestorationTester(compose)
        val source = Tidewater.Source()
        restore.setContent { RemixerTheme { ManualEditor(source, onDone = { done++ }, startView = ManualView.SEARCH) } }
        compose.onNode(hasClickAction() and hasText("Search")).performClick()
        compose.waitForIdle()
        compose.onAllNodesWithText("FJ-112", substring = true).onFirst().performClick()
        compose.waitForIdle()
        restore.emulateSavedInstanceStateRestore()
        compose.waitForIdle()
        compose.onNodeWithText("Loading tracklist…").assertDoesNotExist()
        compose.onNode(hasClickAction() and hasText("Search")).assertExists()
    }

    @Test fun aLateSearchAnswerIsAskedForAgainOnce() {
        val source = Tidewater.Source().apply { lateSearches = 1 }
        searched(source = source)
        compose.onNodeWithText("23 releases · page 1\u00A0of\u00A03").assertExists()
    }
    @Test fun twoLateSearchAnswersOfferTryAgain() {
        val source = Tidewater.Source().apply { lateSearches = 2 }
        searched(source = source)
        compose.onNodeWithText("No releases", substring = true).assertDoesNotExist()
        compose.onNode(hasClickAction() and hasText("Try Again")).performClick()
        compose.waitForIdle()
        compose.onNodeWithText("23 releases · page 1\u00A0of\u00A03").assertExists()
    }
    @Test fun aLateEditionAnswerIsAskedForAgainOnce() {
        edition(source = Tidewater.Source().apply { lateEditions = 1 })
        compose.onNodeWithText("Loading tracklist…").assertDoesNotExist()
        compose.onNode(hasScrollToIndexAction()).performScrollToKey("import")
    }
    @Test fun twoLateEditionAnswersOfferTryAgain() {
        edition(source = Tidewater.Source().apply { lateEditions = 2 })
        compose.onNodeWithText("Loading tracklist…").assertDoesNotExist()
        compose.onNode(hasClickAction() and hasText("Try Again")).performClick()
        compose.waitForIdle()
        compose.onNode(hasScrollToIndexAction()).performScrollToKey("import")
    }

    @Test fun aFailedPageLeavesTheLastLoadedPageShown() {
        val source = Tidewater.Source().apply { pageSize = 10 }
        searched(source = source)
        source.searchError = com.dnklhrzmnn.herbsremixer.core.BackendException.Io("No network: waiting to retry")
        compose.onNode(hasClickAction() and hasText("Next page")).performClick()
        compose.waitForIdle()
        compose.onAllNodesWithText("Offline. Your draft is kept; search again when connected.").onFirst().assertExists()
        source.searchError = null
        compose.onNode(hasClickAction() and hasText("Next page")).performClick()
        compose.waitForIdle()
        compose.onAllNodesWithText("23 releases · page 2\u00A0of\u00A03").onFirst().assertExists()
        assertEquals(listOf(0u, 10u, 10u), source.queries.map { it.second })
    }

    /** Search Cover while the editions' covers are still being asked for: the results already drew a few. */
    private fun checking(dark: Boolean = false, font: Float = 1f, frozen: Boolean = false) {
        val gate = Gate()
        open(Tidewater.Source(), dark = dark, font = font, work = gate)
        // From the form: the search, the cover size, then the editions' covers in page order; the first three answer.
        gate.allow = 2 + 3
        val searchCover = androidx.test.core.app.ApplicationProvider.getApplicationContext<android.content.Context>()
            .getString(com.dnklhrzmnn.herbsremixer.R.string.manual_search_cover)
        // For pictures the clock stops before the spinners start, then runs to where their arcs are longest.
        if (frozen) compose.mainClock.autoAdvance = false
        compose.onNode(hasClickAction() and hasText(searchCover)).performClick()
        if (frozen) compose.mainClock.advanceTimeBy(SPINNER_FRAME_MS) else compose.waitForIdle()
    }
    /** The spinners held at a frame where their arcs are long, so each pending tile shows its ring. */
    private fun checkingShot(dark: Boolean = false, font: Float = 1f, name: String) {
        checking(dark, font, frozen = true)
        shot(name)
    }
    @Test fun aPendingCoverSaysItIsLoading() {
        checking()
        compose.onAllNodesWithContentDescription("Loading cover").onFirst().assertExists()
        compose.onNodeWithText("10 editions · Checking covers: 3\u00A0of\u00A010").assertExists()
    }
    @Test fun searchCoverSaysHowManyCoversHaveAnswered() {
        checking()
        compose.onNodeWithText("Checking covers:", substring = true).assertExists()
    }
    @Test fun pictureCoverChecking() { checkingShot(name = "manual-cover-checking") }
    @Test fun pictureCoverCheckingDark() { checkingShot(dark = true, name = "manual-cover-checking-dark") }
    @Test fun pictureCoverCheckingLargeText() { checkingShot(font = 1.3f, name = "manual-cover-checking-font130") }
    @Config(qualifiers = "es-w411dp-h914dp-xxhdpi")
    @Test fun pictureCoverSizeSpanishLargeText() { coverSize(font = 1.3f); shot("manual-cover-size-es-font130") }
    @Config(qualifiers = "es-w411dp-h914dp-xxhdpi")
    @Test fun pictureEditionSpanishLargeText() { edition(font = 1.3f); shot("manual-edition-es-font130") }
    /** No bar button cuts its label: every button's text is drawn whole (Spanish, larger text). */
    @Config(qualifiers = "es-w411dp-h914dp-xxhdpi")
    @Test fun barLabelsAreNeverCutInSpanishAtLargeText() {
        fun whole(label: String) {
            val layouts = mutableListOf<androidx.compose.ui.text.TextLayoutResult>()
            compose.onAllNodesWithText(label).onFirst().fetchSemanticsNode()
                .config[androidx.compose.ui.semantics.SemanticsActions.GetTextLayoutResult].action!!.invoke(layouts)
            val t = layouts[0]
            org.junit.Assert.assertFalse("$label is cut (lines ${t.lineCount}, size ${t.size}, width ${t.layoutInput.constraints}, " +
                "overflow w ${t.didOverflowWidth} h ${t.didOverflowHeight}, ellipsized ${(0 until t.lineCount).map { t.isLineEllipsized(it) }})",
                // Centred text spans its whole constraint, so width overflow is judged by each line's own width.
                (0 until t.lineCount).any { t.isLineEllipsized(it) || t.getLineRight(it) - t.getLineLeft(it) > t.layoutInput.constraints.maxWidth } ||
                    t.didOverflowHeight)
        }
        checking(font = 1.3f)
        whole(text(com.dnklhrzmnn.herbsremixer.R.string.manual_use_cover)); whole(text(com.dnklhrzmnn.herbsremixer.R.string.manual_cancel))
    }
    @Config(qualifiers = "es-w411dp-h914dp-xxhdpi")
    @Test fun theSpanishCheckingLineFitsAtLargeText() {
        checking(font = 1.3f)
        val node = compose.onNodeWithText("10 ediciones · Comprobando portadas: 3\u00A0de\u00A010").fetchSemanticsNode()
        val layouts = mutableListOf<androidx.compose.ui.text.TextLayoutResult>()
        node.config[androidx.compose.ui.semantics.SemanticsActions.GetTextLayoutResult].action!!.invoke(layouts)
        org.junit.Assert.assertFalse("the subtitle is cut short", layouts[0].isLineEllipsized(0) || layouts[0].hasVisualOverflow)
    }
    @Config(qualifiers = "es-w411dp-h914dp-xxhdpi")
    @Test fun pictureCoverCheckingSpanishLargeText() { checkingShot(font = 1.3f, name = "manual-cover-checking-es-font130") }

    @Test fun aLateAnswerForALaterPageLeavesTheLastLoadedPageShown() {
        val source = Tidewater.Source().apply { pageSize = 10 }
        searched(source = source)
        source.lateSearches = 1
        compose.onNode(hasClickAction() and hasText("Next page")).performClick()
        compose.waitForIdle()
        compose.onAllNodesWithText("23 releases · page 1\u00A0of\u00A03").onFirst().assertExists()
    }

    @Test fun aBusyEditionPromisesNoRetryAndOffersTryAgain() {
        val source = Tidewater.Source().apply {
            editionError = com.dnklhrzmnn.herbsremixer.core.BackendException.Io("musicbrainz.org isn't answering: waiting to retry")
        }
        edition(source = source)
        compose.onNodeWithText("MusicBrainz is busy. Search again in a moment.").assertExists()
        compose.onNodeWithText("Trying again", substring = true).assertDoesNotExist()
        source.editionError = null
        compose.onNode(hasClickAction() and hasText("Try Again")).performClick()
        compose.waitForIdle()
        compose.onNode(hasScrollToIndexAction()).performScrollToKey("import")
    }

    @Test fun searchCoverCountsTheEditionsThatHaveAFrontCover() {
        // Ten editions on the page: tw-xe-dig has none, tw-de-vinyl's download fails (not a front cover, but named).
        covers()
        compose.onNodeWithText("10 editions · 8 with a front cover · 1 failed").assertExists()
    }

    @Test fun searchCoverNamesNoFailedCountWhenEveryDownloadAnswered() {
        covers(failing = emptySet())
        compose.onNodeWithText("10 editions · 9 with a front cover").assertExists()
    }

    @Test fun searchCoverCountsEveryFailedDownload() {
        covers(failing = setOf("tw-de-vinyl", "tw-live"))
        compose.onNodeWithText("10 editions · 7 with a front cover · 2 failed").assertExists()
    }

    @Config(qualifiers = "es-w411dp-h914dp-xxhdpi")
    @Test fun pictureCoverSpanishLargeText() { covers(font = 1.3f); shot("manual-cover-es-font130") }

    @Test fun pictureSearchBusy() { busy(); shot("manual-search-busy") }
    @Test fun pictureSearchBusyDark() { busy(dark = true); shot("manual-search-busy-dark") }
    @Test fun pictureSearchBusyLargeText() { busy(font = 1.3f); shot("manual-search-busy-font130") }
    @Test fun pictureSearchNone() { nothing(); shot("manual-search-none") }
    @Test fun pictureSearchNoneDark() { nothing(dark = true); shot("manual-search-none-dark") }
    @Test fun pictureSearchNoneLargeText() { nothing(font = 1.3f); shot("manual-search-none-font130") }
    @Test fun pictureSearchOffline() { offline(); shot("manual-search-offline") }
    @Test fun pictureSearchOfflineDark() { offline(dark = true); shot("manual-search-offline-dark") }
    @Test fun pictureSearchOfflineLargeText() { offline(font = 1.3f); shot("manual-search-offline-font130") }
    @Test fun pictureSearchMusicBrainzBusy() { mbBusy(); shot("manual-search-mb-busy") }
    @Test fun pictureSearchMusicBrainzBusyDark() { mbBusy(dark = true); shot("manual-search-mb-busy-dark") }
    @Test fun pictureSearchMusicBrainzBusyLargeText() { mbBusy(font = 1.3f); shot("manual-search-mb-busy-font130") }
    @Test fun pictureSearchBadLink() { badLink(); shot("manual-search-bad-link") }
    @Test fun pictureSearchBadLinkDark() { badLink(dark = true); shot("manual-search-bad-link-dark") }
    @Test fun pictureSearchBadLinkLargeText() { badLink(font = 1.3f); shot("manual-search-bad-link-font130") }
    @Test fun pictureEditionLoading() { loading(); shot("manual-edition-loading") }
    @Test fun pictureEditionLoadingDark() { loading(dark = true); shot("manual-edition-loading-dark") }
    @Test fun pictureEditionLoadingLargeText() { loading(font = 1.3f); shot("manual-edition-loading-font130") }
    @Test fun pictureCoverSize() { coverSize(); shot("manual-cover-size") }
    @Test fun pictureCoverSizeDark() { coverSize(dark = true); shot("manual-cover-size-dark") }
    @Test fun pictureCoverSizeLargeText() { coverSize(font = 1.3f); shot("manual-cover-size-font130") }
}

/** Material's indeterminate arc is longest about 2.4 s after it starts (measured in Robolectric). */
private const val SPINNER_FRAME_MS = 2_400L

private fun text(id: Int): String =
    androidx.test.core.app.ApplicationProvider.getApplicationContext<android.content.Context>().getString(id)
