package com.dnklhrzmnn.herbsremixer.ui.queue

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.Density
import com.dropbox.differ.SimpleImageComparator
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureScreenRoboImage
import com.dnklhrzmnn.herbsremixer.core.AudioFile
import com.dnklhrzmnn.herbsremixer.core.FileKind
import com.dnklhrzmnn.herbsremixer.core.Hints
import com.dnklhrzmnn.herbsremixer.core.JobCard
import com.dnklhrzmnn.herbsremixer.core.JobKind
import com.dnklhrzmnn.herbsremixer.core.JobState
import com.dnklhrzmnn.herbsremixer.core.PickReason
import com.dnklhrzmnn.herbsremixer.core.Progress
import com.dnklhrzmnn.herbsremixer.core.QueueGroup
import com.dnklhrzmnn.herbsremixer.core.QueueSection
import com.dnklhrzmnn.herbsremixer.core.QueueView
import com.dnklhrzmnn.herbsremixer.nav.BottomBar
import com.dnklhrzmnn.herbsremixer.nav.Dest
import com.dnklhrzmnn.herbsremixer.theme.RemixerTheme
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

/**
 * Queue (R27) on design/batch.png's six jobs and empty.png: the sections in order, one state per card, Pick… and Open,
 * Pause All and Resume All with the note's Undo, the long press's menu, Cancel Job… asking first, Move to Album… and
 * the bar's count badge. Pictures as AppShotsTest takes them, light and dark, with NAME.controls.json beside each.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "w411dp-h914dp-xxhdpi")
class QueueShellTest {
    @get:Rule val compose = createComposeRule()

    private companion object {
        val SAME = RoborazziOptions(
            compareOptions = RoborazziOptions.CompareOptions(
                changeThreshold = 0f,
                imageComparator = SimpleImageComparator(maxDistance = 0.007f),
            ),
        )
        val HINTS = Hints(null, null, null, null, null, emptyList(), null)

        fun card(id: Int, kind: JobKind, title: String, subtitle: String, state: JobState, cover: Boolean = false) =
            JobCard(id.toULong(), kind, title, subtitle, state, false, if (cover) "https://covers.test/$id.jpg" else null)

        /** design/batch.png, left. */
        fun mockup(paused: Boolean = false): QueueView {
            fun JobCard.p() = copy(paused = paused)
            return QueueView(
                listOf(
                    QueueGroup(QueueSection.WAITING_FOR_YOU, listOf(
                        card(1, JobKind.SPLIT_LONG_FILE, "Kind of Blue", "Miles Davis · 2 sides",
                            JobState.NeedsYourPick(PickReason.Release(3u))).p(),
                        card(2, JobKind.SPLIT_LONG_FILE, "Rumours", "Fleetwood Mac · long file",
                            JobState.NeedsYourPick(PickReason.SplitPoints(1u)), cover = true).p(),
                    )),
                    QueueGroup(QueueSection.RUNNING, listOf(
                        card(3, JobKind.TAG_TRACKS, "Abbey Road", "The Beatles · 6 tracks",
                            JobState.Fingerprinting(Progress(4u, 6u)), cover = true).p(),
                    )),
                    QueueGroup(QueueSection.NEXT, listOf(
                        card(4, JobKind.TAG_TRACKS, "Greatest Hits", "Queen · 4 tracks", JobState.Waiting).p(),
                        card(5, JobKind.TAG_TRACKS, "Album title", "1 track",
                            JobState.Failed("No network", "waits to retry", true)).p(),
                    )),
                    QueueGroup(QueueSection.DONE, listOf(
                        card(6, JobKind.TAG_TRACKS, "Blue", "Joni Mitchell · 10 tracks",
                            JobState.Failed("Unreadable", "choose another file", false), cover = true).p(),
                    )),
                ),
                waitingForYou = 2u, paused = paused,
            )
        }
        val EMPTY = QueueView(emptyList(), 0u, false)
        val LONE = mapOf(5uL to AudioFile(51uL, "content://track07", "track07.mp3", FileKind.TRACK, 238_000uL, HINTS))
    }

    private class Calls(start: QueueView) : QueueActions {
        val log = mutableListOf<String>()
        var view by mutableStateOf(start)
        var fail = false
        override fun open(id: ULong) { log += "open $id" }
        override fun pauseAll(): Boolean { log += "pauseAll"; if (fail) return false; view = mockup(paused = true); return true }
        override fun undoPauseAll() { log += "undoPause"; view = mockup() }
        override fun resumeAll() { log += "resumeAll"; view = mockup() }
        override fun pause(id: ULong) { log += "pause $id" }
        override fun resume(id: ULong) { log += "resume $id" }
        override fun remove(id: ULong) { log += "remove $id false" }
        override fun cancel(id: ULong) { log += "cancel $id" }
        override fun moveToAlbum(fileId: ULong, toJob: ULong?): Boolean {
            log += "move $fileId to $toJob"; if (fail) return false
            // track07 (job 5) into Greatest Hits (job 4), as the backend does: the lone card goes, the album grows.
            if (fileId == 51uL && toJob == 4uL) view = view.copy(groups = view.groups.map { g ->
                g.copy(jobs = g.jobs.filter { it.id != 5uL }.map { if (it.id == 4uL) it.copy(subtitle = "Queen · 5 tracks") else it })
            })
            return true
        }
        override fun undoStart() { log += "undoStart" }
        override fun forgetStart() { log += "forgetStart" }
    }

    private fun open(
        view: QueueView, dark: Boolean = false, font: Float = 1f, started: Int? = null,
        select: Boolean = false, confirm: Boolean = false,
        menuFor: ULong? = null, moveFor: ULong? = null, cancelFor: ULong? = null, bar: Boolean = true,
    ): Calls {
        val calls = Calls(view)
        compose.setContent {
            val d = LocalDensity.current
            CompositionLocalProvider(LocalDensity provides Density(d.density, font)) {
                RemixerTheme(dark = dark) {
                    Column(Modifier.fillMaxSize()) {
                        Box(Modifier.weight(1f).fillMaxWidth()) {
                            QueueShell(
                                calls.view, LONE, calls, startedCount = started,
                                selectOpen = select, confirmOpen = confirm,
                                menuOpenFor = menuFor, moveOpenFor = moveFor, askCancelFor = cancelFor,
                            )
                        }
                        if (bar) BottomBar(Dest.Queue, calls.view.waitingForYou.toInt(), calls.view.groups.sumOf { it.jobs.size }, onTab = {}, onMenu = {})
                    }
                }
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
                })
            }
            n.children.forEach { walk(it) }
        }
        compose.onAllNodes(isRoot()).fetchSemanticsNodes().forEach { walk(it) }
        return out.toString(1) + "\n"
    }

    private fun text(s: String) = compose.onNodeWithText(s, useUnmergedTree = true)

    // --- What it says -------------------------------------------------------------------------------------------

    @Test fun topBarCountsJobsAndWhatWaits() {
        open(mockup())
        compose.onNodeWithText("6 jobs · 2 wait for you").assertExists()
        compose.onNodeWithText("Pause All").assertExists()
    }

    @Test fun sectionsComeInOrderWithTheirCounts() {
        open(mockup())
        val tops = listOf("Waiting for you · 2", "Running · 1", "Next · 2", "Failed · 1").map {
            text(it).fetchSemanticsNode().positionInRoot.y
        }
        assertEquals(tops.sorted(), tops)
    }

    @Test fun eachCardSaysOneState() {
        open(mockup())
        text("Needs your pick: 3 versions").assertExists()
        text("1 split point to check").assertExists()
        text("Fingerprinting 4 of 6").assertExists()
        text("Waiting").assertExists()
        text("No network: waits to retry").assertExists()
        text("Unreadable: choose another file").assertExists()
    }

    @Test fun aLoneTrackShowsItsFileAndLength() {
        open(mockup())
        text("1 track").assertExists()
        text("track07.mp3 · 3:58").assertExists()
    }

    @Test fun pausedSaysSoOnTheBarTheSectionAndTheCard() {
        open(mockup(paused = true))
        compose.onNodeWithText("6 jobs · 2 wait for you · paused").assertExists()
        compose.onNodeWithText("Resume All").assertExists()
        text("Paused · 1").assertExists()
        text("Paused · 4 of 6 fingerprinted").assertExists()
    }

    @Test fun emptySaysNoJobsWithoutPauseAll() {
        open(EMPTY)
        text("No jobs").assertExists()
        text("Add files on Import, then Start:\neach album becomes a job here.").assertExists()
        compose.onNodeWithText("Pause All").assertDoesNotExist()
        compose.onNodeWithText("wait for you", substring = true).assertDoesNotExist()
    }

    @Test fun controlsCarryTheirTalkBackLabels() {
        open(mockup())
        compose.onNodeWithContentDescription("Pause All: every job waits; the running one stops where it is; Resume All goes on").assertExists()
        compose.onNodeWithContentDescription("Rumours, Fleetwood Mac, long file: 1 split point to check").assertExists()
        compose.onNodeWithContentDescription("Pick a version: Kind of Blue").assertExists()
        compose.onNodeWithContentDescription("Open Rumours").assertExists()
        compose.onNodeWithContentDescription("2 wait for you", substring = true, useUnmergedTree = true).assertExists()
    }

    // --- What it does -------------------------------------------------------------------------------------------

    @Test fun tapAndButtonsOpenTheJob() {
        val calls = open(mockup())
        compose.onNodeWithContentDescription("Pick a version: Kind of Blue").performClick()
        compose.onNodeWithContentDescription("Open Rumours").performClick()
        compose.onNodeWithContentDescription("Greatest Hits, Queen, 4 tracks: Waiting").performClick()
        assertEquals(listOf("open 1", "open 2", "open 4"), calls.log)
    }

    @Test fun pauseAllSaysSoAndUndoGoesBack() {
        val calls = open(mockup())
        compose.onNodeWithText("Pause All").performClick()
        compose.onNodeWithText("Queue paused").assertExists()
        compose.onNodeWithText("Resume All").assertExists()
        compose.onNodeWithText("Undo").performClick()
        compose.onNodeWithText("Pause All").assertExists()
        assertEquals(listOf("pauseAll", "undoPause"), calls.log)
    }

    @Test fun aFailedPauseAllOffersNoUndo() {
        val calls = open(mockup()).also { it.fail = true }
        compose.onNodeWithText("Pause All").performClick()
        compose.onNodeWithText("Queue paused").assertDoesNotExist()
        assertEquals(listOf("pauseAll"), calls.log)
    }

    @Test fun resumeAllResumes() {
        val calls = open(mockup(paused = true))
        compose.onNodeWithText("Resume All").performClick()
        compose.onNodeWithText("Pause All").assertExists()
        assertEquals(listOf("resumeAll"), calls.log)
    }

    @Test fun longPressOffersOpenPauseCancel() {
        val calls = open(mockup())
        compose.onNodeWithContentDescription("Greatest Hits", substring = true).performTouchInput { longClick() }
        compose.onAllNodesWithText("Open").assertCountEquals(2) // the menu's, and Rumours' button
        compose.onNodeWithText("Cancel Job…").assertExists()
        compose.onNodeWithText("Move to Album…").assertDoesNotExist()
        compose.onNodeWithText("Pause").performClick()
        assertEquals(listOf("pause 4"), calls.log)
    }

    @Test fun aJobPausedAloneOffersResume() {
        val v = mockup().let { m -> m.copy(groups = m.groups.map { g -> g.copy(jobs = g.jobs.map { if (it.id == 4uL) it.copy(paused = true) else it }) }) }
        val calls = open(v, menuFor = 4uL)
        compose.onNodeWithText("Resume").performClick()
        assertEquals(listOf("resume 4"), calls.log)
    }

    @Test fun whileAllIsPausedOnlyResumeAllResumes() {
        open(mockup(paused = true), menuFor = 4uL)
        compose.onNodeWithText("Cancel Job…").assertExists()
        compose.onNodeWithText("Resume").assertDoesNotExist()
        compose.onNodeWithText("Pause").assertDoesNotExist()
    }

    @Test fun dismissKeepsJobAndFiles() {
        val calls = open(mockup(), menuFor = 6uL)
        compose.onNodeWithText("Remove from Queue").performClick()
        compose.onNodeWithText("Cancel").performClick()
        compose.onNodeWithText("Failed · 1").assertExists()
        assertEquals(emptyList<String>(), calls.log)
    }

    private fun removePicture(name: String) {
        val cancel = compose.onNodeWithText("Cancel").fetchSemanticsNode().boundsInRoot
        val remove = compose.onNodeWithText("Remove from Queue").fetchSemanticsNode().boundsInRoot
        org.junit.Assert.assertTrue("Cancel must come before Remove", cancel.bottom <= remove.top)
        shot(name)
    }

    @Test fun removingAFailedJobKeepsFiles() {
        val calls = open(mockup(), cancelFor = 6uL)
        removePicture("queue-remove")
        compose.onNodeWithText("Remove from Queue").performClick()
        assertEquals(listOf("remove 6 false"), calls.log)
    }

    @Test fun failedJobNeverOffersDeletion() {
        val calls = open(mockup(), dark = true, cancelFor = 6uL)
        removePicture("queue-remove-dark")
        compose.onNodeWithText("Delete files permanently").assertDoesNotExist()
        assertEquals(emptyList<String>(), calls.log)
    }

    @Config(fontScale = 1.3f)
    @Test fun removeQuestionDarkLarge() { open(mockup(), dark = true, cancelFor = 6uL); removePicture("queue-remove-dark-font130") }
    @Test fun finishedMenuLight() { open(mockup(), menuFor = 6uL); shot("queue-finished-menu") }
    @Test fun finishedMenuDark() { open(mockup(), dark = true, menuFor = 6uL); shot("queue-finished-menu-dark") }

    @Test fun aFailedJobOffersOpenAndRemove() {
        open(mockup(), menuFor = 6uL)
        compose.onNodeWithText("Remove from Queue").assertExists()
        compose.onAllNodesWithText("Open").assertCountEquals(2)
        compose.onNodeWithText("Pause").assertDoesNotExist()
        compose.onNodeWithText("Cancel Job…").assertDoesNotExist()
    }

    @Test fun cancelAsksFirstAndCancelKeepsTheJob() {
        val calls = open(mockup(), menuFor = 4uL)
        compose.onNodeWithText("Cancel Job…").performClick()
        compose.onNodeWithText("Cancel Greatest Hits?").assertExists()
        compose.onNodeWithText("Cancel").performClick()
        text("Greatest Hits").assertExists()
        assertEquals(emptyList<String>(), calls.log)
    }

    @Test fun cancelJobTakesTheCardAndUndoBringsItBack() {
        val calls = open(mockup(), cancelFor = 4uL)
        compose.onNodeWithText("Cancel Job").performClick()
        compose.onNodeWithText("Greatest Hits cancelled").assertExists()
        compose.onNodeWithText("Next · 1").assertExists()
        compose.onNodeWithText("Undo").performClick()
        compose.onNodeWithText("Next · 2").assertExists()
        assertEquals(emptyList<String>(), calls.log)
    }

    @Test fun cancelJobIsDoneOnceItsNoteIsGone() {
        val calls = open(mockup(), cancelFor = 4uL)
        compose.onNodeWithText("Cancel Job").performClick()
        compose.mainClock.advanceTimeBy(12_000)
        compose.waitForIdle()
        assertEquals(listOf("cancel 4"), calls.log)
    }

    @Test fun aLoneTrackMovesToAnotherAlbumWithUndo() {
        val calls = open(mockup(), menuFor = 5uL)
        compose.onNodeWithText("Move to Album…").performClick()
        text("track07.mp3").assertExists()
        text("Greatest Hits · Queen").assertExists()
        text("Abbey Road · The Beatles").assertExists()
        text("Rumours · Fleetwood Mac").assertDoesNotExist() // a long file's job takes no tracks
        text("Blue · Joni Mitchell").assertDoesNotExist()    // nor does a finished one
        text("Greatest Hits · Queen").performClick()
        compose.onNodeWithText("Move").performClick()
        compose.onNodeWithText("Moved to Greatest Hits").assertExists()
        compose.onNodeWithText("Undo").performClick()
        assertEquals(listOf("move 51 to 4", "move 51 to null"), calls.log)
    }

    @Test fun theStartNoteOffersUndo() {
        val calls = open(mockup(), started = 4)
        compose.onNodeWithText("4 jobs started").assertExists()
        compose.onNodeWithText("Undo").performClick()
        compose.waitForIdle()
        assertEquals(listOf("undoStart"), calls.log)
    }

    @Test fun theStartNoteIsForgottenOnceGone() {
        val calls = open(mockup(), started = 1)
        compose.onNodeWithText("1 job started").assertExists()
        compose.mainClock.advanceTimeBy(12_000)
        compose.waitForIdle()
        assertEquals(listOf("forgetStart"), calls.log)
    }

    // --- Pictures -----------------------------------------------------------------------------------------------

    @Test fun bulkSelectionRechecksTheReviewedSnapshot() {
        val calls = open(mockup())
        compose.onNodeWithContentDescription("Select jobs to remove").performClick()
        compose.onNodeWithText("Select all").performClick()
        compose.onNodeWithText("Deselect all").performClick()
        compose.onNodeWithText("Select all").performClick()
        compose.onNodeWithText("Rumours\nFleetwood Mac · long file").performClick()
        compose.onNodeWithText("Select all").assertExists()
        compose.onNodeWithText("Deselect all").performClick()
        compose.onNodeWithText("Deselect all").assertDoesNotExist()
        compose.onNodeWithText("Select all").performClick()
        compose.onNodeWithText("Rumours\nFleetwood Mac · long file").performClick()
        compose.onNodeWithText("Review selection (5)").performClick()
        compose.onNodeWithText("Cancel").performClick()
        assertEquals(emptyList<String>(), calls.log)
        compose.onNodeWithContentDescription("Select jobs to remove").performClick()
        compose.onNodeWithText("Select all").performClick()
        compose.onNodeWithText("Review selection (6)").performClick()
        compose.waitForIdle()
        compose.mainClock.advanceTimeBy(700)
        compose.runOnIdle {
            val groups = calls.view.groups.map { g ->
                g.copy(jobs = g.jobs.map { card ->
                    when (card.id) {
                        1uL -> card.copy(id = 7uL)
                        3uL -> card.copy(state = JobState.Writing(Progress(1u, 6u)))
                        else -> card
                    }
                })
            }
            calls.view = calls.view.copy(groups = groups)
        }
        compose.onNodeWithText("Remove from Queue").performClick()
        assertEquals(listOf(2, 4, 5, 6).map { "remove $it false" }, calls.log)
    }

    @Test fun pictureSelect() { open(mockup(), select = true); shot("queue-select") }
    @Test fun pictureSelectDark() { open(mockup(), dark = true, select = true); shot("queue-select-dark") }
    @Test fun pictureConfirm() { open(mockup(), confirm = true); shot("queue-confirm") }
    @Test fun pictureConfirmDark() { open(mockup(), dark = true, confirm = true); shot("queue-confirm-dark") }

    @Test fun pictureQueue() { open(mockup()); shot("queue") }
    @Test fun pictureQueueDark() { open(mockup(), dark = true); shot("queue-dark") }
    @Test fun pictureQueueLargeText() { open(mockup(), font = 1.3f); shot("queue-font130") }
    @Test fun picturePaused() { open(mockup()).also { compose.onNodeWithText("Pause All").performClick() }; shot("queue-paused") }
    @Test fun picturePausedDark() { open(mockup(), dark = true).also { compose.onNodeWithText("Pause All").performClick() }; shot("queue-paused-dark") }
    @Test fun pictureEmpty() { open(EMPTY); shot("queue-empty") }
    @Test fun pictureEmptyDark() { open(EMPTY, dark = true); shot("queue-empty-dark") }
    @Test fun pictureMenu() { open(mockup(), menuFor = 5uL); shot("queue-menu") }
    @Test fun pictureMenuDark() { open(mockup(), dark = true, menuFor = 5uL); shot("queue-menu-dark") }
    @Test fun pictureMove() { open(mockup(), moveFor = 5uL); shot("queue-move") }
    @Test fun pictureMoveDark() { open(mockup(), dark = true, moveFor = 5uL); shot("queue-move-dark") }
    @Test fun pictureCancel() { open(mockup(), cancelFor = 2uL); shot("queue-cancel") }
    @Test fun pictureCancelDark() { open(mockup(), dark = true, cancelFor = 2uL); shot("queue-cancel-dark") }

    private fun pauseTip(dark: Boolean, name: String) {
        open(mockup(), dark = dark)
        compose.onNodeWithText("Pause All").performTouchInput { longClick() }
        compose.onNodeWithText("every job waits; the running one stops where it is; Resume All goes on").assertExists()
        shot(name)
    }

    @Test fun picturePauseTooltip() = pauseTip(dark = false, name = "queue-pause-tooltip")
    @Test fun picturePauseTooltipDark() = pauseTip(dark = true, name = "queue-pause-tooltip-dark")

    @Test fun theSelectionIconExplainsItselfOnLongPress() {
        open(mockup())
        compose.onNodeWithContentDescription("Select jobs to remove").performTouchInput { longClick() }
        compose.onNodeWithText("Unfinished jobs will stop. Files stay intact. Jobs writing files stay in the queue.").assertExists()
        // The selection sheet repeats that sentence; a long press shows the tip and leaves the sheet closed.
        compose.onNodeWithText("Review selection", substring = true).assertDoesNotExist()
    }

    private fun resumeTip(dark: Boolean, name: String) {
        open(mockup(paused = true), dark = dark)
        compose.onNodeWithText("Resume All").performTouchInput { longClick() }
        compose.onNodeWithText("every job goes on from where it stopped").assertExists()
        shot(name)
    }

    private fun pickTip(dark: Boolean, name: String) {
        open(mockup(), dark = dark)
        compose.onNodeWithContentDescription("Pick a version: Kind of Blue").performTouchInput { longClick() }
        compose.onNodeWithText("choose which of its versions the tags come from").assertExists()
        shot(name)
    }

    @Test fun picturePickTooltip() = pickTip(dark = false, name = "queue-pick-tooltip")
    @Test fun picturePickTooltipDark() = pickTip(dark = true, name = "queue-pick-tooltip-dark")

    private fun barTip(dark: Boolean, name: String) {
        open(mockup(), dark = dark)
        compose.onNodeWithContentDescription("2 wait for you", useUnmergedTree = true).performTouchInput { longClick() }
        compose.onNodeWithText("Queue, 2 wait for you").assertExists()
        compose.onNodeWithText("6 jobs; 2 wait for you to pick a release or check a split point").assertExists()
        shot(name)
    }

    @Test fun pictureBarTooltip() = barTip(dark = false, name = "queue-bar-tooltip")
    @Test fun pictureBarTooltipDark() = barTip(dark = true, name = "queue-bar-tooltip-dark")

    private fun movePicked(dark: Boolean, name: String) {
        open(mockup(), dark = dark, moveFor = 5uL)
        text("Greatest Hits · Queen").performClick()
        shot(name)
    }

    @Test fun pictureMovePicked() = movePicked(dark = false, name = "queue-move-picked")
    @Test fun pictureMovePickedDark() = movePicked(dark = true, name = "queue-move-picked-dark")

    @Test fun aMovedTrackLeavesItsCard() {
        open(mockup(), moveFor = 5uL)
        text("Greatest Hits · Queen").performClick()
        compose.onNodeWithText("Move").performClick()
        compose.onNodeWithText("5 jobs · 2 wait for you").assertExists()
        text("Queen · 5 tracks").assertExists()
        text("track07.mp3 · 3:58").assertDoesNotExist()
    }

    @Test fun pictureResumeTooltip() = resumeTip(dark = false, name = "queue-resume-tooltip")
    @Test fun pictureResumeTooltipDark() = resumeTip(dark = true, name = "queue-resume-tooltip-dark")

    private fun moved(dark: Boolean, name: String) {
        open(mockup(), dark = dark, moveFor = 5uL)
        text("Greatest Hits · Queen").performClick()
        compose.onNodeWithText("Move").performClick()
        compose.onNodeWithText("Moved to Greatest Hits").assertExists()
        shot(name)
    }

    @Test fun pictureMovedNote() = moved(dark = false, name = "queue-moved-note")
    @Test fun pictureMovedNoteDark() = moved(dark = true, name = "queue-moved-note-dark")

    private fun cancelled(dark: Boolean, name: String) {
        open(mockup(), dark = dark, cancelFor = 4uL)
        compose.onNodeWithText("Cancel Job").performClick()
        compose.onNodeWithText("Greatest Hits cancelled").assertExists()
        shot(name)
    }

    @Test fun pictureCancelledNote() = cancelled(dark = false, name = "queue-cancelled-note")
    @Test fun pictureCancelledNoteDark() = cancelled(dark = true, name = "queue-cancelled-note-dark")
    @Test fun picturePausedMenu() { open(mockup(paused = true), menuFor = 4uL); shot("queue-paused-menu") }
    @Test fun picturePausedMenuDark() { open(mockup(paused = true), dark = true, menuFor = 4uL); shot("queue-paused-menu-dark") }

    @Test fun whileAllIsPausedAQueuedJobReadsWaiting() {
        open(mockup(paused = true))
        text("Waiting").assertExists()
        text("Paused · Waiting").assertDoesNotExist()
    }
}
