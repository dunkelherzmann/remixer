package com.dnklhrzmnn.herbsremixer.ui.job.tags

import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.hasText
import androidx.compose.ui.unit.Density
import com.dropbox.differ.SimpleImageComparator
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureScreenRoboImage
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.core.JobState
import com.dnklhrzmnn.herbsremixer.ui.job.release.RumoursReleases
import com.dnklhrzmnn.herbsremixer.ui.job.shell.tagsBlocker
import com.dnklhrzmnn.herbsremixer.core.BackendException
import com.dnklhrzmnn.herbsremixer.core.InvalidCode
import com.dnklhrzmnn.herbsremixer.core.LyricsKind
import com.dnklhrzmnn.herbsremixer.core.CoverSize
import com.dnklhrzmnn.herbsremixer.core.TagPreview
import com.dnklhrzmnn.herbsremixer.core.Track
import com.dnklhrzmnn.herbsremixer.core.WriteOutcome
import com.dnklhrzmnn.herbsremixer.theme.RemixerTheme
import com.dnklhrzmnn.herbsremixer.ui.job.shell.JobActions
import com.dnklhrzmnn.herbsremixer.ui.job.shell.JobFrame
import com.dnklhrzmnn.herbsremixer.ui.job.shell.JobShell
import com.dnklhrzmnn.herbsremixer.ui.job.shell.JobStep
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
 * The Tags step (R26) inside the job's frame, on design/tag-preview.png's Rumours and Abbey Road. A Kotlin double
 * stands in for the backend (the native library doesn't load on the JVM). Pictures as AppShotsTest takes them, light
 * and dark, NAME.controls.json beside each.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "w411dp-h914dp-xxhdpi")
class TagPreviewTest {
    @get:Rule val compose = createComposeRule()

    private companion object {
        val SAME = RoborazziOptions(
            compareOptions = RoborazziOptions.CompareOptions(
                changeThreshold = 0f,
                imageComparator = SimpleImageComparator(maxDistance = 0.007f),
            ),
        )
    }

    /** The backend's Tags calls, recording each. */
    internal open class Tags(var view: TagPreview, val tracks: List<Track>, var flaggedPoints: List<Int> = listOf(3)) : TagsSource {
        val log = mutableListOf<String>()
        var refuseWrite: Throwable? = null
        var cover = CoverSize.PX500
        override fun preview() = view
        override fun releaseTracks() = tracks
        override fun matchTo(index: Int, number: String?): TagPreview {
            log += "match $index $number"
            view = view.copy(tracks = view.tracks.mapIndexed { i, t ->
                if (i != index) t
                else if (number == null) t.copy(unmatched = true)
                else t.copy(number = number, unmatched = false, title = tracks.first { it.number == number }.title)
            })
            return view
        }
        override fun flagged() = flaggedPoints
        override fun write(splitAnyway: Boolean): WriteOutcome {
            log += "write $splitAnyway"
            refuseWrite?.let { throw it }
            if (!splitAnyway && view.splitPointsToCheck > 0u) throw BackendException.SplitPointsToCheck(view.splitPointsToCheck)
            return WriteOutcome(9uL, view.tracks.size.toUInt(), view.folder.trimEnd('/'))
        }
        override fun coverSize() = cover
        override fun setCoverSize(size: CoverSize): TagPreview {
            log += "cover $size"
            cover = size
            view = view.copy(coverPx = when (size) { CoverSize.PX250 -> 250u; CoverSize.PX500 -> 500u; CoverSize.PX1200 -> 1200u; CoverSize.ORIGINAL -> null })
            return view
        }
        override fun chooseLyrics(index: Int, songId: ULong?): TagPreview {
            log += "lyrics $index $songId"
            view = view.copy(tracks = view.tracks.mapIndexed { i, t ->
                val l = t.lyrics
                if (i != index || l == null) t
                else t.copy(lyrics = l.copy(kind = if (songId == null) LyricsKind.NO_LYRICS else LyricsKind.CHOSEN, chosen = songId))
            })
            return view
        }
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

    private var source = Tags(RumoursTags.preview(), RumoursTags.release())
    private var checks = 0
    private var written: WriteOutcome? = null

    private fun abbeyRoad() { source = Tags(RumoursTags.abbeyRoad(), RumoursTags.abbeyRoadRelease(), emptyList()) }
    private fun lyrics() { source = Tags(RumoursTags.abbeyRoadLyrics(), RumoursTags.abbeyRoadRelease(), emptyList()) }

    private fun open(
        dark: Boolean = false, font: Float = 1f, openRow: Int? = null, more: Boolean = false, matchFor: Int? = null,
        ask: Boolean = false, tip: Boolean = false, lyricsFor: Int? = null,
    ) {
        val long = source.view.splits
        compose.setContent {
            val base = LocalDensity.current
            CompositionLocalProvider(LocalDensity provides Density(base.density, font)) {
                RemixerTheme(dark = dark) {
                    val frame = if (long) JobFrame(
                        title = "Rumours", subtitle = "Fleetwood Mac · long file", longFile = true,
                        toCheck = source.view.splitPointsToCheck.toInt(), paused = false, failed = null,
                        canUndo = false, canRedo = false, tracklistOnly = false,
                    ) else JobFrame(
                        title = "Abbey Road", subtitle = "The Beatles · 6 tracks", longFile = false,
                        toCheck = 0, paused = false, failed = null, canUndo = false, canRedo = false, tracklistOnly = false,
                        lyrics = lyricsCount(source.view.tracks),
                    )
                    JobShell(frame, JobStep.Tags, {}, NoActions) {
                        TagPreview(
                            source, onCheckSplitPoint = { checks++ }, onWritten = { written = it },
                            openRow = openRow, moreOpen = more, matchFor = matchFor, askOpen = ask, tipOpen = tip,
                            lyricsFor = lyricsFor,
                        )
                    }
                }
            }
        }
        compose.waitForIdle()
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

    @Test fun theHeaderCountsTheTracksAndTheUnmatched() {
        open()
        compose.onNodeWithText("Fleetwood\u00a0Mac ·\u00a01977 ·\u00a0GB ·\u00a012″\u00a0Vinyl").assertExists()
        compose.onNodeWithText("11\u00a0tracks ·\u00a01\u00a0unmatched").assertExists()
        compose.onNodeWithText("Music/Fleetwood Mac/Rumours (1977)/").assertExists()
        compose.onNodeWithText("Cover 500 px").assertExists()
        compose.onNodeWithText("06 Track 6.mp3").assertExists()
        compose.onNodeWithText("Not tagged from the release").assertExists()
    }

    @Test fun tracksSayHowManyOfTheReleaseAndHowTheyAreTagged() {
        abbeyRoad()
        open()
        compose.onNodeWithText("6\u00a0of\u00a017\u00a0tracks ·\u00a0tagged\u00a0as\u00a0copies").assertExists()
        button("Write Tags").assertExists()
        button("Split and Write Tags").assertDoesNotExist()
    }

    @Test fun aTapOpensTheRowsChangesAndTheRestOpenOnATap() {
        abbeyRoad()
        open()
        compose.onNodeWithText("Come Together").performClick()
        compose.onNodeWithContentDescription("Artist: Beatles → The Beatles").assertExists()
        compose.onNodeWithContentDescription("Album: none → Abbey Road").assertExists()
        compose.onNodeWithContentDescription("Label: none → Warner Bros.").assertDoesNotExist()
        compose.onNodeWithText("and 11 more: MusicBrainz IDs, label, ISRC …").performClick()
        compose.onNodeWithContentDescription("Label: none → Warner Bros.").assertExists()
        // A second tap closes it.
        compose.onNodeWithText("Come Together").performClick()
        compose.onNodeWithContentDescription("Artist: Beatles → The Beatles").assertDoesNotExist()
    }

    @Test fun matchToTrackOpensAtTheRowsPlaceAndMatches() {
        open()
        button("Match to Track…").performClick()
        compose.onNodeWithText("Which track is A6 (3:44)?").assertExists()
        compose.onNodeWithText("A6 Songbird · 3:20").assertIsSelected()
        compose.onNodeWithText("its place: the 6th on side A").assertExists()
        compose.onNodeWithText("matched to 05 Go Your Own Way.mp3").assertExists()
        compose.onNodeWithText("Leave Unmatched").assertExists()
        compose.onNodeWithText("A6 Songbird · 3:20").performClick()
        compose.onNodeWithText("Match").performClick()
        compose.waitForIdle()
        assertEquals(listOf("match 5 A6"), source.log)
        compose.onNodeWithText("Songbird").assertExists()
        compose.onNodeWithText("11\u00a0tracks").assertExists()
    }

    @Test fun leaveUnmatchedMatchesNothing() {
        open(matchFor = 5)
        compose.onNodeWithText("Leave Unmatched").performClick()
        compose.onNodeWithText("Match").performClick()
        compose.waitForIdle()
        assertEquals(listOf("match 5 null"), source.log)
    }

    @Test fun cancelLeavesTheMatchAsItWas() {
        open(matchFor = 5)
        compose.onNodeWithText("Cancel").performClick()
        compose.waitForIdle()
        compose.onNodeWithText("Which track is A6 (3:44)?").assertDoesNotExist()
        assertEquals(emptyList<String>(), source.log)
    }

    @Test fun splitAndWriteTagsAsksFirstWhileAPointIsFlagged() {
        open()
        button("Split and Write Tags").performClick()
        compose.onNodeWithText("1 split point not checked. Split anyway?").assertExists()
        compose.onNodeWithText("Split point 3 found no silence within 10 s, so a track may start or end in the wrong place.").assertExists()
        assertEquals(emptyList<String>(), source.log)
        compose.onNodeWithText("Cancel").performClick()
        compose.waitForIdle()
        compose.onNodeWithText("1 split point not checked. Split anyway?").assertDoesNotExist()
        assertEquals(emptyList<String>(), source.log)
    }

    @Test fun checkSplitPointGoesToTheSplitStep() {
        open(ask = true)
        compose.onNodeWithText("Check Split Point").performClick()
        compose.waitForIdle()
        assertEquals(1, checks)
        assertEquals(emptyList<String>(), source.log)
    }

    @Test fun splitAnywayWrites() {
        open(ask = true)
        compose.onNodeWithText("Split Anyway").performClick()
        compose.waitForIdle()
        assertEquals(listOf("write true"), source.log)
        assertEquals(WriteOutcome(9uL, 11u, "Music/Fleetwood Mac/Rumours (1977)"), written)
        assertEquals(written, TagsWritten.last)
    }

    @Test fun twoFlaggedPointsAreBothNamed() {
        source = Tags(RumoursTags.preview(toCheck = 2), RumoursTags.release(), listOf(3, 5))
        open()
        button("Split and Write Tags").performClick()
        compose.onNodeWithText("2 split points not checked. Split anyway?").assertExists()
        compose.onNodeWithText("Split points 3 and 5 found no silence within 10 s, so tracks may start or end in the wrong place.").assertExists()
    }

    @Test fun writeTagsWritesAtOnce() {
        abbeyRoad()
        open()
        button("Write Tags").performClick()
        compose.waitForIdle()
        assertEquals(listOf("write false"), source.log)
        assertEquals(6u, written?.files)
    }

    @Test fun aWriteThatEndsAfterTheScreenClosedIsStillKept() {
        abbeyRoad()
        TagsWritten.last = null
        val entered = java.util.concurrent.CountDownLatch(1)
        val go = java.util.concurrent.CountDownLatch(1)
        val slow = object : TagsSource by source {
            override fun write(splitAnyway: Boolean): WriteOutcome {
                entered.countDown()
                go.await(10, java.util.concurrent.TimeUnit.SECONDS)
                return source.write(splitAnyway)
            }
        }
        val pool = java.util.concurrent.Executors.newSingleThreadExecutor()
        var shown by androidx.compose.runtime.mutableStateOf(true)
        compose.setContent {
            RemixerTheme { if (shown) TagPreview(slow, work = pool.asCoroutineDispatcher()) }
        }
        button("Write Tags").performClick()
        entered.await(10, java.util.concurrent.TimeUnit.SECONDS)
        // The job turned Done and its screen closed while the write was still returning.
        shown = false
        compose.waitForIdle()
        go.countDown()
        pool.shutdown()
        pool.awaitTermination(10, java.util.concurrent.TimeUnit.SECONDS)
        assertEquals(WriteOutcome(9uL, 6u, "Music/The Beatles/Abbey Road (1969)"), TagsWritten.last)
    }

    @Test fun aPointFlaggedSinceThePreviewStillAsks() {
        source.view = RumoursTags.preview(toCheck = 0)
        source.refuseWrite = BackendException.SplitPointsToCheck(1u)
        open()
        button("Split and Write Tags").performClick()
        compose.waitForIdle()
        assertEquals(listOf("write false"), source.log)
        compose.onNodeWithText("1 split point not checked. Split anyway?").assertExists()
    }

    @Test fun aRefusedWriteSaysWhy() {
        abbeyRoad()
        source.refuseWrite = BackendException.Io("the Music folder is full")
        open()
        button("Write Tags").performClick()
        compose.waitForIdle()
        compose.onNodeWithText("the Music folder is full").assertExists()
        assertEquals(null, written)
    }

    @Test fun theCoverSizeIsPickedFromItsMenu() {
        open()
        button("Cover 500 px").performClick()
        compose.onNodeWithText("1200 px").performClick()
        compose.waitForIdle()
        assertEquals(listOf("cover PX1200"), source.log)
        compose.onNodeWithText("Cover 1200 px").assertExists()
    }

    @Test fun savedEditionNeedsItsLookupAfterRestart() {
        val found = RumoursReleases.view()
        val saved = found.copy(candidates = emptyList())
        assertEquals("rumours-gb-1977", saved.pickedReleaseId)
        assertEquals(R.string.tags_resume_lookup, tagsBlocker(JobState.LookingUp, true, false, saved))
        assertEquals(R.string.tags_wait_lookup, tagsBlocker(JobState.LookingUp, false, false, saved))
        assertEquals(R.string.tags_no_release, tagsBlocker(JobState.ReadyToWrite, false, false, saved))
        assertEquals(null, tagsBlocker(JobState.ReadyToWrite, false, false, found))
        assertEquals(null, tagsBlocker(JobState.ReadyToWrite, false, true, saved))
    }

    @Test fun previewRecoversWhenIdentificationFinishes() {
        var reads by androidx.compose.runtime.mutableIntStateOf(0)
        var ready = false
        val resumed = object : TagsSource by source {
            override fun preview(): TagPreview {
                if (!ready) throw BackendException.Invalid(InvalidCode.Other, "the job hasn't been identified yet")
                return source.view
            }
        }
        compose.setContent { RemixerTheme { TagPreview(resumed, reads = reads) } }
        compose.onNodeWithText("identified yet", substring = true).assertExists()
        compose.runOnIdle { ready = true; reads++ }
        button("Split and Write Tags").assertExists()
        compose.onNodeWithText("identified yet", substring = true).assertDoesNotExist()
    }

    @Test fun anUnreadablePreviewSaysWhy() {
        val failing = object : TagsSource by Tags(RumoursTags.preview(), emptyList()) {
            override fun preview(): TagPreview = throw BackendException.Io("the job's file can't be read")
        }
        compose.setContent { RemixerTheme { TagPreview(failing) } }
        compose.onNodeWithText("Can't show the tags: the job's file can't be read").assertExists()
    }

    // ---- lyrics (design/lyrics/layout.md, Android)

    @Test fun eachTrackSaysItsLyricsAndTheTopBarCountsTheUnsettled() {
        lyrics(); open()
        // Each part's words are held together by no-break spaces: the line wraps only at " · ".
        compose.onNodeWithText("1 waits for lyrics · 2 still looking up".replace(" · ", "|").replace(' ', '\u00A0').replace("|", " · "))
            .assertExists()
        listOf("Keeps its own lyrics", "Lyrics found").forEach { compose.onNodeWithText(it).assertExists() }
        button("Lyrics chosen").assertExists()
        button("Choose lyrics (2 songs)").assertExists()
        val list = compose.onNode(androidx.compose.ui.test.hasScrollAction())
        list.performScrollToNode(hasText("Instrumental"))
        button("No lyrics (your choice)").assertExists()
        listOf("Looking up lyrics…", "LRCLIB not reached, tries again", "No lyrics on LRCLIB", "Instrumental")
            .forEach { compose.onNodeWithText(it).assertExists() }
    }

    @Test fun withTheLookupOffTheRowsHaveNoLyricsAndTheBarItsUsualLine() {
        abbeyRoad(); open()
        compose.onNodeWithText("The Beatles · 6 tracks").assertExists()
        compose.onNodeWithText("Lyrics", substring = true).assertDoesNotExist()
    }

    @Test fun chooseOpensTheChooserOnTheBestSongAndUseChoosesIt() {
        lyrics(); open()
        button("Choose lyrics (2 songs)").performClick()
        compose.onNodeWithText("Here Comes the Sun · your track 3:05").assertExists()
        compose.onNodeWithText("Same length as your track").assertExists()
        compose.onNodeWithText("14 s longer than your track").assertExists()
        compose.onNodeWithText("Write this track without lyrics.").assertExists()
        compose.onNodeWithText("Anthology 3", substring = true).performClick()
        button("Use").performClick()
        compose.waitForIdle()
        assertEquals(listOf("lyrics 3 402"), source.log)
        compose.onNodeWithText("Here Comes the Sun · your track 3:05").assertDoesNotExist()
        button("Choose lyrics (2 songs)").assertDoesNotExist()
    }

    @Test fun theChooserOpensOnTheSongChosenBefore() {
        lyrics(); open(lyricsFor = 2)
        button("Use").performClick()
        compose.waitForIdle()
        assertEquals(listOf("lyrics 2 302"), source.log)
    }

    @Test fun noLyricsIsAChoiceToo() {
        lyrics(); open(lyricsFor = 3)
        compose.onNodeWithText("Write this track without lyrics.").performClick()
        button("Use").performClick()
        compose.waitForIdle()
        assertEquals(listOf("lyrics 3 null"), source.log)
    }

    @Test fun cancelLeavesTheLyricsAsTheyWere() {
        lyrics(); open(lyricsFor = 3)
        button("Cancel").performClick()
        compose.waitForIdle()
        compose.onNodeWithText("Here Comes the Sun · your track 3:05").assertDoesNotExist()
        assertEquals(emptyList<String>(), source.log)
    }

    @Test fun writeTagsIsNeverBlockedByLyrics() {
        lyrics(); open()
        button("Write Tags").performClick()
        compose.waitForIdle()
        assertEquals(listOf("write false"), source.log)
    }

    // ---- pictures (design/tag-preview.png)

    @Test fun picturesLongFile() {
        open(); shot("tags-long")
    }

    @Test fun picturesLongFileDark() {
        open(dark = true); shot("tags-long-dark")
    }

    @Test fun picturesTracksOpen() {
        abbeyRoad(); open(openRow = 0); shot("tags-tracks")
    }

    @Test fun picturesTracksOpenDark() {
        abbeyRoad(); open(dark = true, openRow = 0); shot("tags-tracks-dark")
    }

    @Test fun picturesTracksAllFields() {
        abbeyRoad(); open(openRow = 0, more = true); shot("tags-tracks-more")
    }

    @Test fun picturesMatchToTrack() {
        open(matchFor = 5); shot("tags-match")
    }

    @Test fun picturesMatchToTrackDark() {
        open(dark = true, matchFor = 5); shot("tags-match-dark")
    }

    @Test fun picturesSplitAnyway() {
        open(ask = true); shot("tags-ask")
    }

    @Test fun picturesSplitAnywayDark() {
        open(dark = true, ask = true); shot("tags-ask-dark")
    }

    @Test fun picturesLargeFont() {
        open(font = 1.3f); shot("tags-long-font1.3")
    }

    @Test fun picturesLargeFontTracks() {
        abbeyRoad(); open(font = 1.3f, openRow = 0); shot("tags-tracks-font1.3")
    }

    @Test fun picturesWriteTip() {
        open(tip = true); shot("tags-write-tip")
    }

    @Test fun picturesTracksAllFieldsDark() {
        abbeyRoad(); open(dark = true, openRow = 0, more = true); shot("tags-tracks-more-dark")
    }

    @Test fun picturesTracksAllFieldsDarkLargeFont() {
        abbeyRoad(); open(dark = true, font = 1.3f, openRow = 0, more = true); shot("tags-tracks-more-dark-font1.3")
    }

    @Test fun picturesWriteTipDark() {
        open(dark = true, tip = true); shot("tags-write-tip-dark")
    }

    @Test fun picturesBottomOfTheListDark() {
        open(dark = true)
        compose.onNode(androidx.compose.ui.test.hasScrollAction()).performScrollToNode(hasText("Gold Dust Woman"))
        shot("tags-long-end-dark")
    }

    @Test fun picturesBottomOfTheList() {
        open()
        compose.onNode(androidx.compose.ui.test.hasScrollAction()).performScrollToNode(hasText("Gold Dust Woman"))
        shot("tags-long-end")
    }

    // ---- lyrics pictures (design/lyrics/android.svg)

    private fun toTheEnd() {
        compose.onNode(androidx.compose.ui.test.hasScrollAction()).performScrollToNode(hasText("Instrumental"))
    }

    @Test fun picturesLyrics() { lyrics(); open(); shot("tags-lyrics") }

    @Test fun picturesLyricsDark() { lyrics(); open(dark = true); shot("tags-lyrics-dark") }

    @Test fun picturesLyricsEnd() { lyrics(); open(); toTheEnd(); shot("tags-lyrics-end") }

    @Test fun picturesLyricsEndDark() { lyrics(); open(dark = true); toTheEnd(); shot("tags-lyrics-end-dark") }

    @Test fun picturesLyricsChooser() { lyrics(); open(lyricsFor = 3); shot("tags-lyrics-chooser") }

    @Test fun picturesLyricsChooserDark() { lyrics(); open(dark = true, lyricsFor = 3); shot("tags-lyrics-chooser-dark") }

    private fun chooseTip(dark: Boolean, name: String) {
        lyrics(); open(dark = dark)
        button("Choose lyrics (2 songs)").performTouchInput { longClick() }
        compose.onNodeWithText("LRCLIB has more than one song that may fit. Choose one, or No lyrics.").assertExists()
        shot(name)
    }

    @Test fun picturesLyricsChooseTip() = chooseTip(false, "tags-lyrics-choose-tooltip")

    @Test fun picturesLyricsChooseTipDark() = chooseTip(true, "tags-lyrics-choose-tooltip-dark")

    @Test fun picturesLyricsLargeFont() { lyrics(); open(font = 1.3f); shot("tags-lyrics-font1.3") }

    @Test fun picturesLyricsEndLargeFont() { lyrics(); open(font = 1.3f); toTheEnd(); shot("tags-lyrics-end-font1.3") }

    /** The sheet is a window of its own, which a LocalDensity override doesn't reach: the whole test runs at 1.3. */
    @Config(fontScale = 1.3f)
    @Test fun picturesLyricsChooserLargeFont() {
        lyrics(); open(font = 1.3f, lyricsFor = 3)
        compose.onNodeWithText("Choose lyrics").assertExists()
        assertEquals(1.3f, RuntimeEnvironment.getApplication().resources.configuration.fontScale, 0.01f)
        shot("tags-lyrics-chooser-font1.3")
    }
}
