package com.dnklhrzmnn.herbsremixer.ui.job.release

import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.unit.Density
import com.dropbox.differ.SimpleImageComparator
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureScreenRoboImage
import com.dnklhrzmnn.herbsremixer.core.BackendException
import com.dnklhrzmnn.herbsremixer.core.InvalidCode
import com.dnklhrzmnn.herbsremixer.core.CandidatesView
import com.dnklhrzmnn.herbsremixer.core.Guess
import com.dnklhrzmnn.herbsremixer.core.LengthPair
import com.dnklhrzmnn.herbsremixer.theme.RemixerTheme
import com.dnklhrzmnn.herbsremixer.ui.job.shell.JobActions
import com.dnklhrzmnn.herbsremixer.ui.job.shell.JobFrame
import com.dnklhrzmnn.herbsremixer.ui.job.shell.JobShell
import com.dnklhrzmnn.herbsremixer.ui.job.shell.JobStep
import com.dnklhrzmnn.herbsremixer.ui.job.tags.RumoursTags
import com.dnklhrzmnn.herbsremixer.ui.job.tags.TagPreview
import com.dnklhrzmnn.herbsremixer.ui.job.tags.TagPreviewTest
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File
import kotlinx.coroutines.asCoroutineDispatcher

/**
 * The Release step (R25) inside the job's frame, on design/candidates.png's Rumours. A Kotlin double stands in for
 * the backend (the native library doesn't load on the JVM). Pictures as AppShotsTest takes them, light and dark,
 * NAME.controls.json beside each.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "w411dp-h914dp-xxhdpi")
class ReleasePickerTest {
    @get:Rule val compose = createComposeRule()

    private companion object {
        val SAME = RoborazziOptions(
            compareOptions = RoborazziOptions.CompareOptions(
                changeThreshold = 0f,
                imageComparator = SimpleImageComparator(maxDistance = 0.007f),
            ),
        )
    }

    /** The backend's Release calls for Rumours, recording each. */
    private class Rumours(var view: CandidatesView = RumoursReleases.view()) : ReleaseSource {
        val log = mutableListOf<String>()
        var refuseUse: String? = null
        var failRead = false
        var failSearch = false
        /** Holds the search for this artist until it is released: an answer that comes back late. */
        var slow: Pair<String, java.util.concurrent.CountDownLatch>? = null
        /** The candidates each artist's search finds. */
        var found: (String) -> List<com.dnklhrzmnn.herbsremixer.core.Candidate> = { view.candidates.drop(1) }
        override fun candidates(): CandidatesView {
            if (failRead) throw BackendException.Io("the job's file can't be read")
            return view
        }
        override fun search(artist: String, album: String): CandidatesView {
            synchronized(this) { log += "search $artist / $album" }
            slow?.let { (who, gate) -> if (who == artist) gate.await(10, java.util.concurrent.TimeUnit.SECONDS) }
            if (failSearch) throw BackendException.Io("no network")
            return synchronized(this) {
                view.copy(
                    hints = view.hints.copy(artist = Guess(artist, 100u), album = Guess(album, 100u)),
                    candidates = found(artist), pickedReleaseId = null, autoPicked = false,
                ).also { view = it }
            }
        }
        override fun compare(releaseId: String): List<LengthPair> {
            log += "compare $releaseId"
            return RumoursReleases.LENGTHS
        }
        override fun use(releaseId: String) {
            log += "use $releaseId"
            refuseUse?.let { throw BackendException.Invalid(InvalidCode.Other, it) }
            view = view.copy(pickedReleaseId = releaseId, autoPicked = false)
        }
        override fun bestMatchLevel() = 85
    }

    private object NoActions : JobActions {
        override fun back() = Unit
        override fun undo() = Unit
        override fun redo() = Unit
        override fun pause() = Unit
        override fun resume() = Unit
        override fun cancel() = Unit
        override fun tracklist() = ""
        override fun cue() = ""
        override fun setTracklistOnly(on: Boolean) = Unit
        override fun saveToFiles(name: String, text: String) = Unit
        override fun share(name: String, text: String) = Unit
        override fun copy(text: String) = Unit
    }

    private val source = Rumours()
    private var used = 0

    private fun open(
        dark: Boolean = false, font: Float = 1f, browseFor: Int? = null, compare: Boolean = false,
        searching: Boolean = false, useTip: Boolean = false, reads: () -> Int = { 0 },
        work: kotlin.coroutines.CoroutineContext = kotlin.coroutines.EmptyCoroutineContext,
        onEditTags: (() -> Unit)? = null,
        onSearch: (() -> Unit)? = null,
    ) {
        compose.setContent {
            val base = LocalDensity.current
            CompositionLocalProvider(LocalDensity provides Density(base.density, font)) {
                RemixerTheme(dark = dark) {
                    val frame = JobFrame(
                        title = "Rumours", subtitle = "Fleetwood Mac · long file", longFile = true,
                        toCheck = 1, paused = false, failed = null, canUndo = false, canRedo = false,
                        tracklistOnly = false,
                    )
                    JobShell(frame, JobStep.Release, {}, NoActions) {
                        ReleasePicker(
                            source, reads = reads(), onUsed = { used++ }, browseFor = browseFor, compareOpen = compare,
                            searchingNow = searching, useTipOpen = useTip, work = work,
                            onEditTags = onEditTags, onSearch = onSearch,
                        )
                    }
                }
            }
        }
        compose.waitForIdle()
    }

    private fun openWizard(long: Boolean = false, pick: Boolean = true, cue: Boolean = false, tracklist: Boolean = false) {
        val tags = object : TagPreviewTest.Tags(RumoursTags.abbeyRoad(), RumoursTags.abbeyRoadRelease()) {
            override fun preview() = super.preview().also { check(tracklist || source.view.pickedReleaseId != null) }
        }
        compose.setContent {
            RemixerTheme(dark = false) {
                var step by androidx.compose.runtime.remember {
                    val initial = JobFrame("Rumours", "Fleetwood Mac", long, 0, false, null, false, false, tracklist)
                    androidx.compose.runtime.mutableStateOf(initial.initialStep(cue))
                }
                val frame = JobFrame("Rumours", "Fleetwood Mac", long, 0, false, null, false, false, tracklist,
                    hasRelease = source.view.pickedReleaseId != null)
                JobShell(frame, step, { step = it }, NoActions) {
                    if (it == JobStep.Release) ReleasePicker(source)
                    if (it == JobStep.Tags) TagPreview(tags)
                }
            }
        }
        if (cue || tracklist) return
        if (pick) compose.onNodeWithText("United\u00a0States\u00a0· 1987\u00a0· Warner\u00a0Bros.\u00a03010-2").performClick()
        compose.onNodeWithText(if (long) "Next: Split" else "Next: Tags").performClick()
    }

    @Test fun changingVersionSurvivesNextAndBack() {
        source.view = RumoursReleases.view(auto = false)
        openWizard()
        compose.onNodeWithText("Use and continue").performClick()
        compose.onNodeWithText("Back").performClick()
        compose.onNodeWithText("United\u00a0States\u00a0· 1987\u00a0· Warner\u00a0Bros.\u00a03010-2").assertIsSelected()
        compose.onNodeWithText("Next: Tags").performClick()
        compose.onNodeWithText("Back").assertExists()
        assertEquals(listOf("use rumours-us-1987"), source.log)
    }

    @Test fun canKeepExistingVersion() {
        source.view = RumoursReleases.view(auto = false)
        openWizard()
        compose.onNodeWithText("Keep current version").performClick()
        compose.onNodeWithText("Back").assertExists()
        assertEquals("rumours-gb-1977", source.view.pickedReleaseId)
        assertEquals(emptyList<String>(), source.log)
    }

    // B487: at 130% the current version stays first (above Use) and the question opens near the top.
    @Config(fontScale = 1.3f)
    @Test fun largeTextKeepsTheCurrentVersionFirstAndTheQuestionHigh() {
        source.view = RumoursReleases.view(auto = false)
        openWizard()
        fun top(text: String) = compose.onNodeWithText(text).fetchSemanticsNode().positionOnScreen.y
        val dp = RuntimeEnvironment.getApplication().resources.displayMetrics.density
        org.junit.Assert.assertTrue("Keep must come before Use", top("Keep current version") < top("Use and continue"))
        org.junit.Assert.assertTrue("the question opens at ${top("Use this version?") / dp} dp", top("Use this version?") / dp < 200f)
    }

    @Test fun songsRequireAnAcceptedReleaseBeforeTags() {
        source.view = RumoursReleases.view(picked = null, auto = false)
        openWizard()
        compose.onNodeWithText("Cancel").performClick()
        compose.onNodeWithText("Back").assertDoesNotExist()
        compose.onNodeWithText("Next: Tags").performClick()
        compose.onNodeWithText("Use and continue").performClick()
        compose.onNodeWithContentDescription("Write Tags:", substring = true).assertExists()
    }

    @Test fun missingCandidatesKeepSongsOnRelease() {
        source.view = RumoursReleases.view(picked = null, auto = false).copy(candidates = emptyList())
        openWizard(pick = false)
        compose.onNodeWithText("Back").assertDoesNotExist()
        compose.onNodeWithText("Next: Tags").assertExists()
    }

    @Test fun canContinueWithoutAnyVersion() {
        source.view = RumoursReleases.view(picked = null, auto = false)
        openWizard(long = true)
        compose.onNodeWithText("Continue without a release").performClick()
        compose.onNodeWithText("Next: Tags").performClick()
        compose.onNodeWithText("Next: Tags").assertExists()
        compose.onNodeWithText("Pick a release on the Release step first").performClick()
        assertEquals(emptyList<String>(), source.log)
        compose.onNodeWithText("Next: Split").performClick()
        compose.onNodeWithText("Use and continue").performClick()
        compose.onNodeWithText("Next: Tags").performClick()
        compose.onNodeWithContentDescription("Write Tags:", substring = true).assertExists()
    }

    @Test fun cueStartsOnSplitButCannotSkipTheReleaseForAudio() {
        source.view = RumoursReleases.view(picked = null, auto = false)
        openWizard(long = true, cue = true)
        compose.onNodeWithText("Tags").performClick()
        compose.onNodeWithText("Pick a release on the Release step first").assertExists()
        compose.onNodeWithText("Next: Tags").assertExists()
    }

    @Test fun tracklistCanAdvanceFromSplitWithoutARelease() {
        source.view = RumoursReleases.view(picked = null, auto = false)
        openWizard(long = true, tracklist = true)
        compose.onNodeWithText("Next: Tags").performClick()
        compose.onNodeWithContentDescription("Write Tags:", substring = true).assertExists()
    }

    private fun helpPicture(dark: Boolean, name: String) {
        open(dark, font = RuntimeEnvironment.getApplication().resources.configuration.fontScale)
        compose.onNodeWithContentDescription("This job", substring = true).performClick()
        compose.onNodeWithText("Help").performClick()
        compose.onNodeWithText("A job, step by step").assertExists()
        shot(name)
    }

    @Test fun helpLight() = helpPicture(false, "job-help")
    @Test fun helpDark() = helpPicture(true, "job-help-dark")

    @Config(qualifiers = "w411dp-h914dp-xxhdpi", fontScale = 1.3f)
    @Test fun helpLargeText() = helpPicture(false, "job-help-font130")

    @Config(qualifiers = "w411dp-h914dp-xxhdpi", fontScale = 1.3f)
    @Test fun helpDarkLargeText() = helpPicture(true, "job-help-dark-font130")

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
                    c.getOrNull(SemanticsActions.OnLongClick)?.let { put("longPress", true) }
                    put("x", Math.round(at.x / density)); put("y", Math.round(at.y / density))
                    put("w", Math.round(n.size.width / density)); put("h", Math.round(n.size.height / density))
                    if (acts) n.touchBoundsInRoot.let { tb ->
                        put("touchW", Math.round(tb.width / density)); put("touchH", Math.round(tb.height / density))
                    }
                })
            }
            n.children.forEach(::walk)
        }
        compose.onAllNodes(androidx.compose.ui.test.isRoot()).fetchSemanticsNodes().forEach { walk(it) }
        return out.toString(1)
    }

    private fun button(name: String) = compose.onNodeWithContentDescription("$name:", substring = true)

    // ---- behaviour

    @Test fun theBestMatchIsOneBigAnswer() {
        open()
        compose.onNodeWithText("Best match · score\u00a096, ahead by\u00a025").assertExists()
        compose.onNodeWithText("United\u00a0Kingdom\u00a0· Warner\u00a0Bros.\u00a0K\u00a056344\u00a0· 12″\u00a0Vinyl\u00a0· 11\u00a0tracks").assertExists()
        compose.onNodeWithText("Other releases · 3").assertExists()
        compose.onNodeWithText("2013\u00a0· 3\u00a0CD\u00a0+\u00a0DVD\u00a0+\u00a012″\u00a0· 38\u00a0tracks").assertExists()
        button("Compare Lengths").assertExists()
        button("Use This Release").assertDoesNotExist()
    }

    @Test fun aTapOnAnotherReleaseOpensItInTheListAndUsesIt() {
        open()
        compose.onNodeWithText("Greatest Hits").performClick()
        compose.onNodeWithText("Tags from the file name").assertExists()
        compose.onNodeWithText("4 releases, best first · tap one to pick it").assertExists()
        button("Use This Release").performClick()
        compose.waitForIdle()
        assertEquals(listOf("use greatest-hits-1988"), source.log)
        assertEquals(1, used)
        compose.onNodeWithText("Using Greatest Hits\u00a0· 1988\u00a0· CD").assertExists()
    }

    @Test fun withNoneFarEnoughAheadTheBestIsOpenWithItsVersions() {
        source.view = RumoursReleases.view(picked = null, auto = false)
        open()
        compose.onNodeWithText("Pick one: no release is far enough ahead").assertExists()
        compose.onNodeWithText("Pick the version · 4 versions").assertExists()
        compose.onNodeWithText("United\u00a0Kingdom\u00a0· 1977\u00a0· Warner\u00a0Bros.\u00a0K\u00a056344").assertIsSelected()
        compose.onNodeWithText("United\u00a0States\u00a0· 1987\u00a0· Warner\u00a0Bros.\u00a03010-2").performClick()
        compose.onNodeWithText("United\u00a0States\u00a0· 1987\u00a0· Warner\u00a0Bros.\u00a03010-2").assertIsSelected()
        button("Use This Release").performClick()
        compose.waitForIdle()
        assertEquals(listOf("use rumours-us-1987"), source.log)
    }

    @Test fun openingAnotherReleaseClosesTheFirstsVersions() {
        source.view = RumoursReleases.view(picked = null, auto = false)
        open()
        compose.onNodeWithText("Rumours (Super Deluxe)").performClick()
        compose.onNodeWithText("Pick the version · 4 versions").assertDoesNotExist()
        button("Use This Release").performClick()
        compose.waitForIdle()
        assertEquals(listOf("use rumours-deluxe-2013"), source.log)
    }

    @Test fun changingTheArtistSearchesAgainOnceTypingPauses() {
        source.view = RumoursReleases.view(picked = null, auto = false)
        open()
        compose.mainClock.autoAdvance = false
        compose.onNode(androidx.compose.ui.test.hasSetTextAction() and androidx.compose.ui.test.hasText("Fleetwood Mac"))
            .performTextReplacement("Fleetwood")
        compose.mainClock.advanceTimeBy(500)
        assertEquals(emptyList<String>(), source.log)
        compose.mainClock.advanceTimeBy(SEARCH_PAUSE_MS)
        compose.mainClock.autoAdvance = true
        compose.waitForIdle()
        assertEquals(listOf("search Fleetwood / Rumours"), source.log)
        // The new search's releases, none of them picked.
        compose.onNodeWithText("Pick one: no release is far enough ahead").assertExists()
        compose.onNodeWithText("Rumours (Super Deluxe)").assertExists()
    }

    @Test fun theSearchKeySearchesAtOnce() {
        source.view = RumoursReleases.view(picked = null, auto = false)
        open()
        val album = compose.onNode(androidx.compose.ui.test.hasSetTextAction() and androidx.compose.ui.test.hasText("Rumours"))
        compose.mainClock.autoAdvance = false
        album.performTextReplacement("Rumors")
        album.performImeAction()
        compose.mainClock.advanceTimeBy(100)
        assertEquals(listOf("search Fleetwood Mac / Rumors"), source.log)
        compose.mainClock.advanceTimeBy(2 * SEARCH_PAUSE_MS)
        compose.mainClock.autoAdvance = true
        compose.waitForIdle()
        assertEquals(1, source.log.size)
    }

    @Test fun compareLengthsShowsWhatIsOff() {
        source.view = RumoursReleases.view(auto = false)
        open()
        button("Compare Lengths").performClick()
        compose.waitForIdle()
        compose.onNodeWithText("Rumours\u00a0· United Kingdom 1977\u00a0· 12″ Vinyl").assertExists()
        compose.onNodeWithText("Score 96 · lengths 10 of 11 within 10 s").assertExists()
        compose.onNodeWithText("Side B").assertExists()
        compose.onNodeWithContentDescription("A6 Songbird: the release says 3:20, this file 3:44").assertExists()
        // The sheet's own Use This Release, beside the action bar's.
        assertEquals(2, compose.onAllNodes(androidx.compose.ui.test.hasText("Use This Release")).fetchSemanticsNodes().size)
        assertEquals(listOf("compare rumours-gb-1977"), source.log)
    }

    @Test fun theSheetUsesTheVersionPicked() {
        source.view = RumoursReleases.view(picked = null, auto = false)
        open()
        compose.onNodeWithText("Germany\u00a0· 1977\u00a0· Warner\u00a0Bros.\u00a0WB\u00a056\u00a0344").performClick()
        button("Compare Lengths").performClick()
        compose.waitForIdle()
        compose.onNodeWithText("Rumours\u00a0· Germany 1977\u00a0· 12″ Vinyl").assertExists()
        compose.onAllNodes(androidx.compose.ui.test.hasText("Use This Release")).let { it[it.fetchSemanticsNodes().size - 1] }
            .performClick()
        compose.waitForIdle()
        assertEquals(listOf("compare rumours-de-1977", "use rumours-de-1977"), source.log)
        compose.onNodeWithText("Rumours\u00a0· Germany 1977\u00a0· 12″ Vinyl").assertDoesNotExist()
    }

    @Test fun aRefusalIsSaid() {
        source.view = RumoursReleases.view(auto = false)
        source.refuseUse = "Wait until it has finished writing"
        open()
        button("Use This Release").performClick()
        compose.waitForIdle()
        compose.onNodeWithText("Wait until it has finished writing").assertExists()
        assertEquals(0, used)
    }

    @Test fun aReadThatFailsIsSaid() {
        source.failRead = true
        open()
        compose.onNodeWithText("Can't show the releases: the job's file can't be read").assertExists()
    }

    @Test fun aChangeFromElsewhereKeepsTheOpenRelease() {
        source.view = RumoursReleases.view(picked = null, auto = false)
        var reads by androidx.compose.runtime.mutableIntStateOf(0)
        open(reads = { reads })
        compose.onNodeWithText("Greatest Hits").performClick()
        source.view = source.view.copy(candidates = RumoursReleases.CANDIDATES.reversed())
        reads++
        compose.waitForIdle()
        button("Use This Release").performClick()
        compose.waitForIdle()
        assertEquals(listOf("use greatest-hits-1988"), source.log)
    }

    @Test fun talkBackSaysEachReleaseAndVersionWhole() {
        source.view = RumoursReleases.view(picked = null, auto = false)
        open()
        compose.onNodeWithContentDescription("Rumours, Fleetwood Mac, 1977, 12-inch vinyl, 11\u00a0tracks, score 96 of 100").assertExists()
        compose.onNodeWithContentDescription("United Kingdom, 1977, Warner Bros. K 56344, 12-inch vinyl").assertIsSelected()
        compose.onNodeWithContentDescription("Artist, from the file name: Fleetwood Mac; a change searches again").assertExists()
    }

    @Test fun whileSearchingAgainTheOldListCantBeUsed() {
        source.view = RumoursReleases.view(auto = false)
        open(searching = true)
        compose.onNodeWithText("Searching again…").assertExists()
        button("Use This Release").assertIsNotEnabled()
        button("Compare Lengths").assertIsNotEnabled()
    }

    private fun field(text: String) =
        compose.onNode(androidx.compose.ui.test.hasSetTextAction() and androidx.compose.ui.test.hasText(text))

    @Test fun anOlderSearchThatAnswersLateIsDropped() {
        source.view = RumoursReleases.view(picked = null, auto = false)
        val gate = java.util.concurrent.CountDownLatch(1)
        source.slow = "Fl" to gate
        source.found = { a -> if (a == "Fl") RumoursReleases.CANDIDATES.takeLast(1) else RumoursReleases.CANDIDATES.take(2) }
        val pool = java.util.concurrent.Executors.newCachedThreadPool()
        open(work = pool.asCoroutineDispatcher())
        field("Fleetwood Mac").performTextReplacement("Fl")
        field("Fl").performImeAction()
        compose.waitUntil(5_000) { source.log.size == 1 }
        field("Fl").performTextReplacement("Fleetwood")
        field("Fleetwood").performImeAction()
        compose.waitUntil(5_000) { compose.onAllNodes(androidx.compose.ui.test.hasText("Searching again…")).fetchSemanticsNodes().isEmpty() }
        compose.onNodeWithText("Rumours (Super Deluxe)").assertExists()
        gate.countDown()
        Thread.sleep(300)
        compose.waitForIdle()
        // The late answer for "Fl" (only Dreams) doesn't replace the newest one.
        compose.onNodeWithText("Rumours (Super Deluxe)").assertExists()
        pool.shutdown()
    }

    @Test fun aSearchThatFailsCanBeTriedAgain() {
        source.view = RumoursReleases.view(picked = null, auto = false)
        source.failSearch = true
        open()
        field("Rumours").performTextReplacement("Rumors")
        field("Rumors").performImeAction()
        compose.waitForIdle()
        compose.onNodeWithText("no network").assertExists()
        source.failSearch = false
        field("Rumors").performImeAction()
        compose.waitForIdle()
        assertEquals(listOf("search Fleetwood Mac / Rumors", "search Fleetwood Mac / Rumors"), source.log.toList())
    }

    @Test fun useActsOnceWhileItRuns() {
        source.view = RumoursReleases.view(auto = false)
        val pool = java.util.concurrent.Executors.newCachedThreadPool()
        val gate = java.util.concurrent.CountDownLatch(1)
        val held = object : ReleaseSource by source {
            override fun use(releaseId: String) { gate.await(10, java.util.concurrent.TimeUnit.SECONDS); source.use(releaseId) }
        }
        compose.setContent {
            RemixerTheme { ReleasePicker(held, work = pool.asCoroutineDispatcher(), onUsed = { used++ }) }
        }
        button("Use This Release").performClick()
        compose.waitForIdle()
        button("Use This Release").assertIsNotEnabled()
        gate.countDown()
        compose.waitUntil(5_000) { used == 1 }
        assertEquals(listOf("use rumours-gb-1977"), source.log.toList())
        pool.shutdown()
    }

    @Test fun withNoReleasesItSaysToCorrectTheNames() {
        source.view = RumoursReleases.view(picked = null, auto = false, list = emptyList())
        open()
        compose.onNodeWithText("No release found: correct the artist or album above").assertExists()
        button("Use This Release").assertIsNotEnabled()
    }

    @Test fun withNoReleasesItOffersEditTags() {
        none()
        var edits = 0
        var searches = 0
        open(onEditTags = { edits++ }, onSearch = { searches++ })
        compose.onNodeWithText("Type the album once, then each title").performClick()
        compose.onNodeWithText("Artist, album, song, barcode or link").performClick()
        assertEquals(1, edits)
        assertEquals(1, searches)
    }

    @Test fun editTagsIsOfferedOnlyWhenNoReleaseIsFound() {
        list()
        open(browseFor = 0, onEditTags = {})
        compose.onNodeWithText("Type the album once, then each title").assertDoesNotExist()
    }

    // ---- pictures (design/candidates.png)

    @Test fun pictureBestMatch() { open(); shot("release") }
    @Test fun pictureBestMatchDark() { open(dark = true); shot("release-dark") }

    private fun list() { source.view = RumoursReleases.view(auto = false) }
    @Test fun pictureList() { list(); open(browseFor = 0); shot("release-list") }
    @Test fun pictureListDark() { list(); open(dark = true, browseFor = 0); shot("release-list-dark") }
    @Test fun pictureListFont130() { list(); open(font = 1.3f, browseFor = 0); shot("release-list-font130") }
    @Test fun pictureCompare() { list(); open(browseFor = 0, compare = true); shot("release-compare") }
    @Test fun pictureCompareDark() { list(); open(dark = true, browseFor = 0, compare = true); shot("release-compare-dark") }

    private fun pickOne() { source.view = RumoursReleases.view(picked = null, auto = false) }
    @Test fun picturePickOne() { pickOne(); open(); shot("release-pick-one") }
    @Test fun picturePickOneDark() { pickOne(); open(dark = true); shot("release-pick-one-dark") }
    private fun none() { source.view = RumoursReleases.view(picked = null, auto = false, list = emptyList()) }
    @Test fun pictureNone() { none(); open(); shot("release-none") }
    @Test fun pictureNoneDark() { none(); open(dark = true); shot("release-none-dark") }
    @Test fun pictureNoneEditTags() { none(); open(onEditTags = {}, onSearch = {}); shot("release-none-edit-tags") }
    @Test fun pictureNoneEditTagsLargeText() { none(); open(font = 1.3f, onEditTags = {}, onSearch = {}); shot("release-none-edit-tags-font130") }
    @Test fun pictureNoneEditTagsDark() { none(); open(dark = true, onEditTags = {}, onSearch = {}); shot("release-none-edit-tags-dark") }
    @Test fun pictureSearching() { list(); open(browseFor = 0, searching = true); shot("release-searching") }
    @Test fun pictureSearchingDark() { list(); open(dark = true, browseFor = 0, searching = true); shot("release-searching-dark") }
    @Test fun pictureUseTip() { list(); open(browseFor = 0, useTip = true); shot("release-use-tip") }
    @Test fun pictureUseTipDark() { list(); open(dark = true, browseFor = 0, useTip = true); shot("release-use-tip-dark") }

    @Test fun pictureBestMatchFont130() {
        open(font = 1.3f); shot("release-font130")
    }
}
