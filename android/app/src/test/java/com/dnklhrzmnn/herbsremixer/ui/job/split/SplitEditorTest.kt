package com.dnklhrzmnn.herbsremixer.ui.job.split

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.click
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipe
import androidx.compose.ui.unit.Density
import com.dropbox.differ.SimpleImageComparator
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureScreenRoboImage
import com.dnklhrzmnn.herbsremixer.core.BackendException
import com.dnklhrzmnn.herbsremixer.core.InvalidCode
import com.dnklhrzmnn.herbsremixer.core.Segment
import com.dnklhrzmnn.herbsremixer.core.SplitPoint
import com.dnklhrzmnn.herbsremixer.core.SplitView
import com.dnklhrzmnn.herbsremixer.core.Waveform
import com.dnklhrzmnn.herbsremixer.theme.RemixerTheme
import com.dnklhrzmnn.herbsremixer.ui.job.shell.JobActions
import com.dnklhrzmnn.herbsremixer.ui.job.shell.JobFrame
import com.dnklhrzmnn.herbsremixer.ui.job.shell.JobShell
import com.dnklhrzmnn.herbsremixer.ui.job.shell.JobStep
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
import kotlin.math.abs
import kotlin.math.sin

/**
 * The Split step (R24) inside the job's frame, on design/waveform.png's Rumours: split point 3 flagged, Side B from
 * split point 6, A6 24 s longer than the release. A Kotlin double stands in for the backend (the native library
 * doesn't load on the JVM). Pictures as AppShotsTest takes them, light and dark, NAME.controls.json beside each.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "w411dp-h914dp-xxhdpi")
class SplitEditorTest {
    @get:Rule val compose = createComposeRule()

    private companion object {
        val SAME = RoborazziOptions(
            compareOptions = RoborazziOptions.CompareOptions(
                changeThreshold = 0f,
                imageComparator = SimpleImageComparator(maxDistance = 0.007f),
            ),
        )
        const val LENGTH = 2_394_000L
        /** Rumours' sides, as the mockup lists them; the file's lengths, A6 the one off (3:44 against 3:20). */
        val TRACKS = listOf(
            Triple("A1", "Second Hand News", 167_000L), Triple("A2", "Dreams", 254_000L),
            Triple("A3", "Never Going Back Again", 122_000L), Triple("A4", "Don't Stop", 191_000L),
            Triple("A5", "Go Your Own Way", 218_000L), Triple("A6", "Songbird", 224_000L),
            Triple("B1", "The Chain", 270_000L), Triple("B2", "You Make Loving Fun", 211_000L),
            Triple("B3", "I Don't Want to Know", 195_000L), Triple("B4", "Oh Daddy", 234_000L),
            Triple("B5", "Gold Dust Woman", 308_000L),
        )
    }

    /** The backend's Split calls for Rumours, with an undo stack, recording each call. */
    private class Rumours : SplitSource {
        val log = mutableListOf<String>()
        var failSnap = false
        var points: List<SplitPoint>
        private val undos = ArrayDeque<List<SplitPoint>>()
        private var next = 100uL

        init {
            var at = 0L
            points = TRACKS.dropLast(1).mapIndexed { i, t ->
                at += t.third
                SplitPoint((i + 1).toULong(), at.toULong(), check = i == 2, startsSide = i == 5)
            }
        }

        private fun view(): SplitView {
            val bounds = listOf(0L) + points.map { it.atMs.toLong() } + LENGTH
            val matched = bounds.size - 1 == TRACKS.size
            val segs = bounds.zipWithNext().mapIndexed { i, (a, b) ->
                val t = TRACKS.getOrNull(i)
                Segment(
                    if (matched) t!!.first else "${i + 1}", if (matched) t!!.second else "Track ${i + 1}",
                    a.toULong(), (b - a).toULong(),
                    if (matched) (if (i == 5) 200_000uL else t!!.third.toULong()) else null,
                )
            }
            return SplitView(LENGTH.toULong(), points, segs, undos.isNotEmpty(), false)
        }

        private fun change(f: () -> List<SplitPoint>): SplitView {
            val before = points
            points = f().sortedBy { it.atMs }
            undos.addLast(before)
            return view()
        }

        override fun split() = view()
        override fun waveform(fromMs: Long, toMs: Long, buckets: Int): Waveform {
            val peaks = ByteArray(buckets) { b ->
                val t = fromMs + (toMs - fromMs) * (2 * b + 1) / (2 * buckets)
                // Loud music that swells and fades, quiet between tracks except at split point 3.
                val gap = points.filter { it.id != 3uL }.any { abs(it.atMs.toLong() - t) < 1_200 }
                // The quiet after split point 3 is short and not silent: a dip, not a gap.
                val dip = abs(t - 544_200) < 400
                val level = if (dip) 70.0 else if (gap) 18.0 else 150 + 45 * sin(t / 9_000.0) + 40 * sin(t / 1_300.0 + 1) * sin(t / 377.0)
                level.toInt().coerceIn(0, 255).toByte()
            }
            return Waveform(fromMs.toULong(), toMs.toULong(), peaks)
        }
        override fun add(atMs: Long) = change { log += "add $atMs"; points + SplitPoint(next++, atMs.toULong(), false, false) }
        override fun remove(id: ULong) = change { log += "remove $id"; points.filter { it.id != id } }
        override fun move(id: ULong, atMs: Long) = change {
            log += "move $id $atMs"; points.map { if (it.id == id) it.copy(atMs = atMs.toULong(), check = false) else it }
        }
        override fun snap(id: ULong): SplitView {
            log += "snap $id"
            if (failSnap) throw BackendException.Invalid(InvalidCode.NoQuietPoint, "No quiet point within 10 s: move it by hand")
            return change { points.map { if (it.id == id) it.copy(atMs = it.atMs + 1_200uL, check = false) else it } }
        }
        override fun sideStart(id: ULong, on: Boolean) = change {
            log += "side $id $on"; points.map { if (it.id == id) it.copy(startsSide = on) else it }
        }
        override fun checked(id: ULong) = change { log += "checked $id"; points.map { if (it.id == id) it.copy(check = false) else it } }
        override fun detect(thresholdDb: Int, minMs: Long, tracks: Int?): Detected {
            log += "detect $thresholdDb $minMs $tracks"
            change { points.map { it.copy(check = false) } }
            return Detected(change { points.map { it.copy(atMs = it.atMs + 1uL) } }, 2)
        }
        /** A change made elsewhere (the frame's Undo): split point 1 goes. */
        fun dropFirst() { points = points.drop(1) }
        override fun undo(): SplitView {
            log += "undo"
            undos.removeLastOrNull()?.let { points = it }
            return view()
        }
        override fun silenceDefaults() = -50 to 1_500L
    }

    private class Player : Previewer {
        val plays = mutableListOf<Pair<Long, Long>>()
        var done: ((Boolean) -> Unit)? = null
        override fun play(fromMs: Long, toMs: Long, at: (Long) -> Unit, done: (failed: Boolean) -> Unit) {
            plays += fromMs to toMs; this.done = done
        }
        override fun stop() { done?.invoke(false); done = null }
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
    private val player = Player()

    private fun open(
        dark: Boolean = false, font: Float = 1f, menu: Boolean = false, detect: Boolean = false,
        firstRow: Int = 0, tipForRow: Int? = null, readsOf: () -> Int = { 0 },
    ) {
        compose.setContent {
            val base = LocalDensity.current
            androidx.compose.runtime.CompositionLocalProvider(LocalDensity provides Density(base.density, font)) {
                RemixerTheme(dark = dark) {
                    var view by remember { mutableStateOf(source.split()) }
                    val frame = JobFrame(
                        title = "Rumours", subtitle = "Fleetwood Mac · long file", longFile = true,
                        toCheck = view.points.count { it.check }, paused = false, failed = null,
                        canUndo = view.canUndo, canRedo = false, tracklistOnly = false,
                    )
                    JobShell(frame, JobStep.Split, {}, NoActions) {
                        SplitEditor(
                            object : SplitSource by source {
                                override fun split() = source.split().also { view = it }
                            }.let { s -> Tracked(s) { view = it } },
                            player, reads = readsOf(), menuOpen = menu, detectOpen = detect,
                            firstRow = firstRow, tipForRow = tipForRow,
                        )
                    }
                }
            }
        }
        compose.waitForIdle()
    }

    /** Passes every change's view on to the frame, as the backend's change events do in the app. */
    private class Tracked(private val s: SplitSource, private val seen: (SplitView) -> Unit) : SplitSource by s {
        private fun t(v: SplitView) = v.also(seen)
        override fun add(atMs: Long) = t(s.add(atMs))
        override fun remove(id: ULong) = t(s.remove(id))
        override fun move(id: ULong, atMs: Long) = t(s.move(id, atMs))
        override fun snap(id: ULong) = t(s.snap(id))
        override fun sideStart(id: ULong, on: Boolean) = t(s.sideStart(id, on))
        override fun checked(id: ULong) = t(s.checked(id))
        override fun detect(thresholdDb: Int, minMs: Long, tracks: Int?) = s.detect(thresholdDb, minMs, tracks).also { seen(it.view) }
        override fun undo() = t(s.undo())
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
                    // The touch area, where Material pads a smaller control out to 48 dp.
                    if (acts) n.touchBoundsInRoot.let { tb ->
                        put("touchW", Math.round(tb.width / density)); put("touchH", Math.round(tb.height / density))
                    }
                })
            }
            n.children.forEach { walk(it) }
        }
        compose.onAllNodes(isRoot()).fetchSemanticsNodes().forEach { walk(it) }
        return out.toString(1) + "\n"
    }

    private fun tool(name: String) = compose.onNodeWithContentDescription("$name:", substring = true)

    // ---- behaviour

    @Test fun opensOnTheFlaggedSplitPoint() {
        open()
        compose.onNodeWithText("Split point 3 · 9:03.0").assertExists()
        compose.onNodeWithText("no silence within 10\u00a0s").assertExists()
        compose.onNodeWithText("Check Split Point").assertExists()
        compose.onNodeWithText("Second Hand News").assertExists()
    }

    @Test fun snapMovesItAndTheNoteUndoes() {
        open()
        tool("Snap to Silence").performClick()
        compose.onNodeWithText("Split point 3 · 9:04.2").assertExists()
        compose.onNodeWithText("between A3 and A4").assertExists()
        compose.onNodeWithText("Split point 3 moved 1.2\u00a0s into silence").assertExists()
        compose.onNodeWithText("Undo").performClick()
        compose.waitForIdle()
        compose.onNodeWithText("Split point 3 · 9:03.0").assertExists()
        assertEquals(listOf("snap 3", "undo"), source.log)
    }

    @Test fun aRefusalIsSaid() {
        source.failSnap = true
        open()
        tool("Snap to Silence").performClick()
        compose.onNodeWithText("No quiet point within 10 s: move it by hand").assertExists()
        compose.onNodeWithText("Split point 3 · 9:03.0").assertExists()
    }

    @Test fun checkSplitPointClearsTheMark() {
        open()
        compose.onNodeWithText("1 split point to check").assertExists()
        compose.onNodeWithText("Check Split Point").performClick()
        compose.onNodeWithText("between A3 and A4").assertExists()
        compose.onNodeWithText("all split points checked").assertExists()
        assertEquals(listOf("checked 3"), source.log)
    }

    @Test fun stepsAndNudges() {
        open()
        compose.onNodeWithContentDescription("Next split point:", substring = true).performClick()
        compose.onNodeWithText("Split point 4 · 12:14.0").assertExists()
        compose.onNodeWithContentDescription("Later by 0.1\u00a0s:", substring = true).performClick()
        compose.onNodeWithText("Split point 4 · 12:14.1").assertExists()
        compose.onNodeWithContentDescription("Previous split point:", substring = true).performClick()
        compose.onNodeWithContentDescription("Previous split point:", substring = true).performClick()
        compose.onNodeWithContentDescription("Earlier by 0.1\u00a0s:", substring = true).performClick()
        compose.onNodeWithText("Split point 2 · 7:00.9").assertExists()
        assertEquals(listOf("move 4 734100", "move 2 420900"), source.log)
    }

    @Test fun theFirstSplitPointHasNoPrevious() {
        open()
        repeat(2) { compose.onNodeWithContentDescription("Previous split point:", substring = true).performClick() }
        compose.onNodeWithText("Split point 1 · 2:47.0").assertExists()
        compose.onNodeWithContentDescription("Previous split point:", substring = true).assertIsNotEnabled()
    }

    @Test fun removeAndAdd() {
        open()
        tool("Remove Split Point").performClick()
        compose.onNodeWithText("Split point 3 removed").assertExists()
        compose.onNodeWithText("Track 1").assertExists()
        // With no place tapped, it adds in the middle of the longest track: Track 3 (A3 and A4 joined), 7:01 to 12:14.
        tool("Add Split Point").performClick()
        compose.onNodeWithText("Split point added at 9:37.5").assertExists()
        compose.onNodeWithText("Split point 3 · 9:37.5").assertExists()
        assertEquals(listOf("remove 3", "add 577500"), source.log)
    }

    @Test fun playPreviewsTwoSecondsEitherSide() {
        open()
        compose.onNodeWithContentDescription("Play:", substring = true).performClick()
        assertEquals(listOf(541_000L to 545_000L), player.plays)
        compose.onNodeWithContentDescription("Stop:", substring = true).performClick()
        compose.onNodeWithContentDescription("Play:", substring = true).assertExists()
    }

    @Test fun dragTheHandleMovesThePoint() {
        open()
        compose.onNodeWithContentDescription("Zoomed strip", substring = true).performTouchInput {
            swipe(center, center.copy(x = center.x + width / 6f), durationMillis = 400)
        }
        compose.waitForIdle()
        val move = source.log.single()
        assertTrue(move, move.startsWith("move 3 "))
        val at = move.substringAfterLast(' ').toLong()
        assertTrue("$at", at in 544_000..546_500)
    }

    @Test fun longPressMenuSetsTheSide() {
        open(menu = true)
        compose.onNodeWithText("Side B Starts Here").performClick()
        compose.onNodeWithText("A new side starts at split point 3").assertExists()
        assertEquals(listOf("side 3 true"), source.log)
    }

    @Test fun detectSilenceUsesTheSheetsValues() {
        open()
        tool("Detect Silence…").performClick()
        compose.onNodeWithText("−50 dB").assertExists()
        compose.onNodeWithText("Detect Again").performClick()
        compose.waitForIdle()
        assertEquals(listOf("detect -50 1500 11"), source.log)
        compose.onNodeWithText("10 split points from the silences").assertExists()
        // Its Undo takes back both backend changes (the gaps, then the track count).
        compose.onNodeWithText("Undo").performClick()
        compose.waitForIdle()
        assertEquals(listOf("detect -50 1500 11", "undo", "undo"), source.log)
        compose.onNodeWithText("Split point 3 · 9:03.0").assertExists()
        compose.onNodeWithText("no silence within 10\u00a0s").assertExists()
    }

    @Test fun aChangeFromElsewhereKeepsTheSelectedPoint() {
        var reads by mutableIntStateOf(0)
        open(readsOf = { reads })
        compose.onNodeWithText("Split point 3 · 9:03.0").assertExists()
        source.dropFirst()
        reads++
        compose.waitForIdle()
        // The same split point, now the second in the list.
        compose.onNodeWithText("Split point 2 · 9:03.0").assertExists()
        compose.onNodeWithContentDescription("Zoomed strip, 8:57.0 to 9:09.0", substring = true).assertExists()
    }

    @Test fun aChangeFromTheFrameTakesTheNoteAway() {
        var reads by mutableIntStateOf(0)
        open(readsOf = { reads })
        tool("Snap to Silence").performClick()
        compose.onNodeWithText("Split point 3 moved 1.2\u00a0s into silence").assertExists()
        // The step's own change is reported back too: the note stays.
        reads++
        compose.waitForIdle()
        compose.onNodeWithText("Split point 3 moved 1.2\u00a0s into silence").assertExists()
        // The frame's Undo takes the snap back: the note goes, its Undo can't take back an earlier change.
        source.undo()
        reads++
        compose.waitForIdle()
        compose.onNodeWithText("Split point 3 moved 1.2\u00a0s into silence").assertDoesNotExist()
        compose.onNodeWithText("Split point 3 · 9:03.0").assertExists()
    }

    @Test fun selectingAPointPutsThePlayheadAway() {
        open()
        // Tap a place on the strip, left of split point 3: the playhead.
        compose.onNodeWithContentDescription("Zoomed strip", substring = true).performTouchInput { click(centerLeft.copy(x = width / 8f)) }
        compose.onNodeWithText("Add Split Point puts one here").assertExists()
        compose.onNodeWithContentDescription("Next split point:", substring = true).performClick()
        tool("Add Split Point").performClick()
        // Not at the tapped place: in the middle of the longest track, B5 (34:46 to 39:54).
        assertEquals("add 2240000", source.log.single())
    }

    @Test fun aLaterChangeTakesTheNoteAway() {
        open()
        tool("Snap to Silence").performClick()
        compose.onNodeWithText("Split point 3 moved 1.2\u00a0s into silence").assertExists()
        compose.onNodeWithContentDescription("Later by 0.1\u00a0s:", substring = true).performClick()
        compose.waitForIdle()
        compose.onNodeWithText("Split point 3 moved 1.2\u00a0s into silence").assertDoesNotExist()
    }

    @Test fun aLengthThatIsOffSaysBothFigures() {
        open(firstRow = 4)
        compose.onNodeWithContentDescription("A6 Songbird, 3:44, off: the release says 3:20 (24\u00a0s longer)").assertExists()
        compose.onNodeWithText("3:44", useUnmergedTree = true).performTouchInput { longClick() }
        compose.onNodeWithText("A6 Songbird: 3:44 in the file").assertExists()
        compose.onNodeWithText("the release says 3:20 (24\u00a0s longer)").assertExists()
    }

    @Test fun rowsShowSideB() {
        open(firstRow = 5)
        compose.onNodeWithText("Side B").assertExists()
        compose.onNodeWithText("The Chain").assertExists()
    }

    // ---- pictures (design/waveform.png, sheets.png's Detect Silence…, bar-tooltips.png's Snap to Silence)

    @Test fun picture() { open(); shot("split") }
    @Test fun pictureDark() { open(dark = true); shot("split-dark") }
    @Test fun pictureLargeText() { open(font = 1.3f); shot("split-font130") }

    private fun snapped(dark: Boolean, name: String) {
        open(dark = dark, firstRow = 4, tipForRow = 5)
        tool("Snap to Silence").performClick()
        compose.onNodeWithText("Split point 3 moved 1.2\u00a0s into silence").assertExists()
        shot(name)
    }

    @Test fun pictureSnapped() = snapped(false, "split-snapped")
    @Test fun pictureSnappedDark() = snapped(true, "split-snapped-dark")

    @Test fun pictureDetect() { open(detect = true); shot("split-detect") }
    @Test fun pictureDetectDark() { open(dark = true, detect = true); shot("split-detect-dark") }
    @Test fun pictureMenu() { open(menu = true); shot("split-menu") }
    @Test fun pictureMenuDark() { open(dark = true, menu = true); shot("split-menu-dark") }

    private fun snapTip(dark: Boolean, name: String) {
        open(dark = dark)
        tool("Snap to Silence").performTouchInput { longClick() }
        compose.onNodeWithText("move split point 3 to the quietest point within 10\u00a0s; Undo puts it back").assertExists()
        shot(name)
    }

    @Test fun pictureSnapTooltip() = snapTip(false, "split-snap-tooltip")
    @Test fun pictureSnapTooltipDark() = snapTip(true, "split-snap-tooltip-dark")
}
