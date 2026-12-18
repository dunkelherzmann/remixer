package com.dnklhrzmnn.herbsremixer.ui.job.shell

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.unit.dp
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import com.dropbox.differ.SimpleImageComparator
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureScreenRoboImage
import com.dnklhrzmnn.herbsremixer.theme.RemixerTheme
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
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
 * The job screen's frame (R23): its top bar, the step switch, ⋮, Cancel Job…'s question and the export sheets, on
 * the mockups' sample jobs (design/menu.png, sheets.png, top-tooltips.png). Pictures as AppShotsTest takes them,
 * light and dark, with NAME.controls.json beside each for the Designer.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "w411dp-h914dp-xxhdpi")
class JobShellTest {
    @get:Rule val compose = createComposeRule()

    private companion object {
        /** As AppShotsTest's SAME: each pixel may be off by under two colour levels, no more. */
        val SAME = RoborazziOptions(
            compareOptions = RoborazziOptions.CompareOptions(
                changeThreshold = 0f,
                imageComparator = SimpleImageComparator(maxDistance = 0.007f),
            ),
        )

        /** design/sheets.png's tracklist: Rumours, A6 unmatched. */
        val TRACKLIST = listOf(
            "00:04 Fleetwood Mac – Second Hand News", "02:47 Fleetwood Mac – Dreams",
            "07:01 Fleetwood Mac – Never Going Back Again", "09:03 Fleetwood Mac – Don't Stop",
            "12:14 Fleetwood Mac – Go Your Own Way", "15:52 Unknown", "19:42 Fleetwood Mac – The Chain",
            "24:18 Fleetwood Mac – You Make Loving Fun", "28:52 Fleetwood Mac – I Don't Want to Know",
            "32:07 Fleetwood Mac – Oh Daddy", "35:58 Fleetwood Mac – Gold Dust Woman",
        ).joinToString("\n") + "\n"

        val RUMOURS = JobFrame(
            title = "Rumours", subtitle = "Fleetwood Mac · long file", longFile = true, toCheck = 1,
            paused = false, failed = null, canUndo = true, canRedo = false, tracklistOnly = false, hasRelease = true,
        )
        val ABBEY_ROAD = JobFrame(
            title = "Abbey Road", subtitle = "The Beatles · 6 tracks", longFile = false, toCheck = 0,
            paused = false, failed = null, canUndo = false, canRedo = false, tracklistOnly = false,
        )
    }

    /** Records what the shell asked for. */
    private class Calls : JobActions {
        val log = mutableListOf<String>()
        var frame by mutableStateOf(RUMOURS)
        var fail = false
        override fun back() { log += "back" }
        override fun undo() { log += "undo" }
        override fun redo() { log += "redo" }
        override fun pause() { log += "pause"; frame = frame.copy(paused = true) }
        override fun resume() { log += "resume"; frame = frame.copy(paused = false) }
        override fun cancel() { log += "cancel" }
        override fun tracklist(): String = if (fail) throw IllegalStateException("Job not found") else TRACKLIST
        override fun cue(): String = "PERFORMER \"Fleetwood Mac\"\nTITLE \"Rumours\"\nFILE \"Rumours.mp3\" MP3\n" +
            "  TRACK 01 AUDIO\n    TITLE \"Second Hand News\"\n    INDEX 01 00:04:00\n"
        override fun setTracklistOnly(on: Boolean) { log += "tracklistOnly=$on"; frame = frame.copy(tracklistOnly = on) }
        override fun editTags() { log += "editTags" }
        override fun saveToFiles(name: String, text: String) { log += "save $name" }
        override fun share(name: String, text: String) { log += "share $name" }
        override fun copy(text: String) { log += "copy ${text.lines().size}" }
    }

    private fun open(frame: JobFrame, dark: Boolean = false, step: JobStep? = null): Calls {
        val calls = Calls().also { it.frame = frame }
        compose.setContent {
            RemixerTheme(dark = dark) {
                var at by remember { mutableStateOf(step ?: frame.steps().first()) }
                JobShell(calls.frame, at, { at = it }, calls) { s -> StepStandIn(s) }
            }
        }
        return calls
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
                    c.getOrNull(SemanticsProperties.Selected)?.let { put("selected", it) }
                    c.getOrNull(SemanticsActions.OnLongClick)?.let { put("longPress", true) }
                    put("x", Math.round(at.x / density)); put("y", Math.round(at.y / density))
                    put("w", Math.round(n.size.width / density)); put("h", Math.round(n.size.height / density))
                })
            }
            n.children.forEach { walk(it) }
        }
        compose.onAllNodes(isRoot()).fetchSemanticsNodes().forEach { walk(it) }
        return out.toString(1) + "\n"
    }

    private fun menu() = compose.onNodeWithContentDescription("This job", substring = true).performClick()

    // ---- pictures

    private fun splitFrame(dark: Boolean, name: String) {
        open(RUMOURS, dark, JobStep.Split)
        compose.onNodeWithText("1 split point to check").assertExists()
        shot(name)
    }

    @Test fun splitLight() = splitFrame(false, "job-split")
    @Test fun splitDark() = splitFrame(true, "job-split-dark")

    private fun menuOpen(dark: Boolean, name: String) {
        open(RUMOURS, dark); menu()
        compose.onNodeWithText("Export Cue Sheet…").assertExists()
        shot(name)
    }

    @Test fun menuLight() = menuOpen(false, "job-menu")
    @Test fun menuDark() = menuOpen(true, "job-menu-dark")

    private fun tracklistSheet(dark: Boolean, name: String) {
        open(RUMOURS, dark, JobStep.Tags); menu()
        compose.onNodeWithText("Export Tracklist…").performClick()
        compose.onNodeWithText("Rumours.txt · 11 lines · unmatched parts say Unknown").assertExists()
        compose.onNodeWithText("… 3 more").assertExists()
        shot(name)
    }

    @Test fun tracklistLight() = tracklistSheet(false, "job-tracklist")
    @Test fun tracklistDark() = tracklistSheet(true, "job-tracklist-dark")

    private fun tracksJob(dark: Boolean, name: String) {
        open(ABBEY_ROAD, dark, JobStep.Tags)
        compose.onNodeWithText("The Beatles · 6 tracks").assertExists()
        shot(name)
    }

    @Test fun tracksLight() = tracksJob(false, "job-tracks")
    @Test fun tracksDark() = tracksJob(true, "job-tracks-dark")

    private fun backTip(dark: Boolean, name: String) {
        open(RUMOURS, dark)
        compose.onNodeWithContentDescription("Back", substring = true).performTouchInput { longClick() }
        compose.onNodeWithText("to the Queue; the job keeps its place").assertExists()
        shot(name)
    }

    @Test fun backTooltip() = backTip(false, "job-back-tooltip")
    @Test fun backTooltipDark() = backTip(true, "job-back-tooltip-dark")

    /** Large text (font scale 1.3): the two-line title and the 38 dp step switch must still fit. */
    @Config(qualifiers = "w411dp-h914dp-xxhdpi", fontScale = 1.3f)
    @Test fun splitLargeText() = splitFrame(false, "job-split-font130")

    // B500: at 130% Undo and Redo leave the state line room to wrap; it is never cut short.
    @Config(qualifiers = "w411dp-h914dp-xxhdpi", fontScale = 1.3f)
    @Test fun aLongStateLineWrapsWholeAtLargeText() {
        open(RUMOURS.copy(toCheck = 2, paused = true), step = JobStep.Split)
        val layouts = mutableListOf<androidx.compose.ui.text.TextLayoutResult>()
        compose.onNodeWithText("Paused · 2 split points to check").fetchSemanticsNode()
            .config[SemanticsActions.GetTextLayoutResult].action!!.invoke(layouts)
        val line = layouts.single()
        assertEquals(2, line.lineCount)
        assertFalse(line.isLineEllipsized(line.lineCount - 1))
    }

    @Config(qualifiers = "w411dp-h914dp-xxhdpi", fontScale = 1.3f)
    @Test fun tracklistLargeText() = tracklistSheet(false, "job-tracklist-font130")

    // ---- behaviour

    private fun checkStepTargets(vararg labels: String) {
        val density = RuntimeEnvironment.getApplication().resources.displayMetrics.density
        val tabs = compose.onNodeWithText("Release").fetchSemanticsNode().boundsInRoot
        labels.forEach { label ->
            val bounds = compose.onNodeWithText(label).fetchSemanticsNode().boundsInRoot
            org.junit.Assert.assertTrue("$label needs 48 dp", bounds.height >= 48 * density)
            org.junit.Assert.assertTrue("$label needs 8 dp below the tabs", bounds.top - tabs.bottom >= 8 * density)
        }
    }

    @Test fun nextAndBackOnlyChangeTheReviewStep() {
        val calls = open(RUMOURS)
        compose.onNodeWithText("1 of 3").assertExists()
        checkStepTargets("Queue", "Next: Split")
        compose.onNodeWithText("Next: Split").performClick()
        compose.onNodeWithText("Split step stand-in").assertExists()
        checkStepTargets("Back", "Next: Tags")
        compose.onNodeWithText("Next: Tags").performClick()
        compose.onNodeWithText("Tags step stand-in").assertExists()
        compose.onNodeWithText("Back").performClick()
        compose.onNodeWithText("2 of 3").assertExists()
        assertEquals(emptyList<String>(), calls.log)
    }

    @Test fun songsGoDirectlyToReview() {
        open(ABBEY_ROAD)
        compose.onNodeWithText("1 of 2").assertExists()
        checkStepTargets("Queue", "Next: Tags")
        compose.onNodeWithText("Next: Tags").performClick()
        compose.onNodeWithText("2 of 2").assertExists()
    }

    @Test fun stepsFollowTheKind() {
        assertEquals(listOf(JobStep.Release, JobStep.Split, JobStep.Tags), RUMOURS.steps())
        assertEquals(listOf(JobStep.Release, JobStep.Tags), ABBEY_ROAD.steps())
    }

    @Test fun tracksJobHasNoSplitNoUndoNoExports() {
        open(ABBEY_ROAD)
        compose.onNodeWithText("Split").assertDoesNotExist()
        compose.onNodeWithContentDescription("Undo", substring = true).assertDoesNotExist()
        menu()
        compose.onNodeWithText("Export Tracklist…").assertDoesNotExist()
        compose.onNodeWithText("Export Cue Sheet…").assertDoesNotExist()
        compose.onNodeWithText("Pause This Job").assertExists()
    }

    @Test fun undoAndRedoOnTheSplitStepOnly() {
        val calls = open(RUMOURS, step = JobStep.Split)
        compose.onNodeWithContentDescription("Undo", substring = true).assertIsEnabled().performClick()
        compose.onNodeWithContentDescription("Redo", substring = true).assertIsNotEnabled()
        assertEquals(listOf("undo"), calls.log)
        compose.onNodeWithText("Release").performClick()
        compose.onNodeWithText("Release step stand-in").assertExists()
        compose.onNodeWithContentDescription("Undo", substring = true).assertDoesNotExist()
        compose.onNodeWithText("1 split point to check").assertExists()   // the same line on every step
    }

    // B495: the prompt to pick a release keeps clear of Back and Next instead of touching them.
    @Test fun theReleasePromptKeepsClearOfBackAndNext() {
        open(RUMOURS.copy(hasRelease = false), step = JobStep.Split)
        compose.onNodeWithText("Next: Tags").performClick()
        val next = compose.onNodeWithText("Next: Tags").getUnclippedBoundsInRoot()
        val prompt = compose.onNodeWithText("Pick a release on the Release step first").getUnclippedBoundsInRoot()
        assertTrue("gap ${prompt.top - next.bottom}", prompt.top - next.bottom >= 8.dp)
    }

    // RC2's re-check: the filled Next ended 4 dp past the step switch's right margin.
    @Test fun nextEndsOnTheStepSwitchMargin() {
        open(RUMOURS)
        val root = compose.onNode(isRoot()).getUnclippedBoundsInRoot()
        val tags = compose.onNodeWithText("Tags").getUnclippedBoundsInRoot()
        val next = compose.onNodeWithText("Next: Split").getUnclippedBoundsInRoot()
        assertEquals(root.right - 16.dp, tags.right)
        assertEquals(tags.right, next.right)
    }

    @Test fun stateLines() {
        val calls = open(RUMOURS.copy(toCheck = 0))
        compose.onNodeWithText("all split points checked").assertExists()
        calls.frame = RUMOURS.copy(toCheck = 3, paused = true)
        compose.onNodeWithText("Paused · 3 split points to check").assertExists()
        calls.frame = ABBEY_ROAD.copy(failed = "No network: waits to retry")
        compose.onNodeWithText("No network: waits to retry").assertExists()
    }

    @Test fun editTagsIsInTheJobsMenu() {
        val calls = open(ABBEY_ROAD)
        menu(); compose.onNodeWithText("Edit Tags").performClick()
        assertEquals(listOf("editTags"), calls.log)
    }

    @Test fun pauseAndResume() {
        val calls = open(RUMOURS)
        menu(); compose.onNodeWithText("Pause This Job").performClick()
        menu(); compose.onNodeWithText("Resume This Job").performClick()
        assertEquals(listOf("pause", "resume"), calls.log)
    }

    @Test fun cancelAsksFirst() {
        val calls = open(RUMOURS)
        menu(); compose.onNodeWithText("Cancel Job…").performClick()
        compose.onNodeWithText("Cancel Rumours?").assertExists()
        compose.onNodeWithText("Cancel").performClick()
        assertEquals(emptyList<String>(), calls.log)
        menu(); compose.onNodeWithText("Cancel Job…").performClick()
        compose.onNodeWithText("Cancel Job").performClick()
        assertEquals(listOf("cancel"), calls.log)
    }

    private fun cancelPicture(dark: Boolean, name: String) {
        open(RUMOURS, dark); menu(); compose.onNodeWithText("Cancel Job…").performClick()
        shot(name)
    }

    @Test fun cancelQuestionPicture() = cancelPicture(false, "job-cancel")

    @Config(qualifiers = "w411dp-h914dp-xxhdpi", fontScale = 1.3f)
    @Test fun cancelLargeText() = cancelPicture(false, "job-cancel-font130")

    @Config(qualifiers = "w411dp-h914dp-xxhdpi", fontScale = 1.3f)
    @Test fun menuLargeText() = menuOpen(false, "job-menu-font130")

    /** Long press on ⋮ and on Undo (design/top-tooltips.png): each names itself, then what it does. */
    private fun moreTip(dark: Boolean, name: String) {
        open(RUMOURS, dark)
        compose.onNodeWithContentDescription("This job", substring = true).performTouchInput { longClick() }
        compose.onNodeWithText("export it, pause it, cancel it; help").assertExists()
        shot(name)
    }

    @Test fun moreTooltip() = moreTip(false, "job-more-tooltip")
    @Test fun moreTooltipDark() = moreTip(true, "job-more-tooltip-dark")

    private fun undoTip(dark: Boolean, name: String) {
        open(RUMOURS, dark, JobStep.Split)
        compose.onNodeWithContentDescription("Undo", substring = true).performTouchInput { longClick() }
        compose.onNodeWithText("put back the last change to the split points").assertExists()
        shot(name)
    }

    @Test fun undoTooltip() = undoTip(false, "job-undo-tooltip")
    @Test fun undoTooltipDark() = undoTip(true, "job-undo-tooltip-dark")

    private fun cuePicture(dark: Boolean, name: String) {
        open(RUMOURS, dark, JobStep.Release); menu()
        compose.onNodeWithText("Export Cue Sheet…").performClick()
        compose.onNodeWithText("Rumours.cue · 1 track").assertExists()
        shot(name)
    }

    @Test fun cueLight() = cuePicture(false, "job-cue")
    @Test fun cueDark() = cuePicture(true, "job-cue-dark")

    @Config(qualifiers = "w411dp-h914dp-xxhdpi", fontScale = 1.3f)
    @Test fun cueLargeText() = cuePicture(false, "job-cue-font130")

    /** A paused job's ⋮ offers Resume This Job. */
    @Test fun pausedMenu() {
        open(RUMOURS.copy(paused = true)); menu()
        compose.onNodeWithText("Resume This Job").assertExists()
        shot("job-menu-paused")
    }

    @Test fun pausedMenuDark() {
        open(RUMOURS.copy(paused = true), true); menu()
        shot("job-menu-paused-dark")
    }
    @Test fun cancelQuestionPictureDark() = cancelPicture(true, "job-cancel-dark")

    @Test fun tracklistSheetActions() {
        val calls = open(RUMOURS); menu()
        compose.onNodeWithText("Export Tracklist…").performClick()
        compose.onNodeWithText("Copy").performClick()
        compose.onNodeWithText("Share…").performClick()
        compose.onNodeWithText("Save to Files…").performClick()
        compose.onNodeWithText("Tracklist only: no split files").performClick()
        assertEquals(listOf("copy 12", "share Rumours.txt", "save Rumours.txt", "tracklistOnly=true"), calls.log)
    }

    /** An export the backend refuses says so, and its buttons do nothing. */
    @Test fun failedExportSaysSo() {
        val calls = open(RUMOURS); calls.fail = true; menu()
        compose.onNodeWithText("Export Tracklist…").performClick()
        compose.onNodeWithText("Couldn't make it: Job not found").assertExists()
        compose.onNodeWithText("Copy").assertIsNotEnabled()
        compose.onNodeWithText("Share…").assertIsNotEnabled()
        compose.onNodeWithText("Save to Files…").assertIsNotEnabled()
        assertEquals(emptyList<String>(), calls.log)
    }

    @Test fun cueSheet() {
        val calls = open(RUMOURS); menu()
        compose.onNodeWithText("Export Cue Sheet…").performClick()
        compose.onNodeWithText("Rumours.cue · 1 track").assertExists()
        compose.onNodeWithText("Tracklist only: no split files").assertDoesNotExist()
        compose.onNodeWithText("Save to Files…").performClick()
        assertEquals(listOf("save Rumours.cue"), calls.log)
    }

    @Test fun helpHasOneClose() {
        open(RUMOURS); menu()
        compose.onNodeWithText("Help").performClick()
        compose.onNodeWithText("Close").performClick()
        compose.onNodeWithText("Close").assertDoesNotExist()
    }

    @Test fun backGoesBack() {
        val calls = open(RUMOURS)
        compose.onNodeWithContentDescription("Back", substring = true).performClick()
        assertEquals(listOf("back"), calls.log)
    }
}

/** Stands in for the step pieces' screens (R24–R26), so the frame's pictures don't change when a step does. */
@Composable
private fun StepStandIn(step: JobStep) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Text("${step.name} step stand-in", color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
