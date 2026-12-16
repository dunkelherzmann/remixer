package com.dnklhrzmnn.herbsremixer.service

import android.app.Notification
import android.content.Intent
import android.net.Uri
import com.dnklhrzmnn.herbsremixer.core.JobCard
import com.dnklhrzmnn.herbsremixer.core.JobKind
import com.dnklhrzmnn.herbsremixer.core.JobState
import com.dnklhrzmnn.herbsremixer.core.PickReason
import com.dnklhrzmnn.herbsremixer.core.Progress
import com.dnklhrzmnn.herbsremixer.core.QueueGroup
import com.dnklhrzmnn.herbsremixer.core.QueueSection
import com.dnklhrzmnn.herbsremixer.core.QueueView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** The queue's notification (design/batch.png): what it says, when the service runs, its buttons; Wi-Fi only; shared files. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class QueueStatusTest {
    private val context get() = RuntimeEnvironment.getApplication()
    private fun card(id: Int, title: String, state: JobState, paused: Boolean = false) =
        JobCard(id.toULong(), JobKind.TAG_TRACKS, title, "", state, paused, null)

    /** The mockup's queue: Abbey Road fingerprints 4 of 6, two wait for you, two are next, one is done. */
    private fun mockup(paused: Boolean = false) = QueueView(
        listOf(
            QueueGroup(QueueSection.WAITING_FOR_YOU, listOf(
                card(1, "Kind of Blue", JobState.NeedsYourPick(PickReason.Release(3u))),
                card(2, "Rumours", JobState.NeedsYourPick(PickReason.SplitPoints(1u))))),
            QueueGroup(QueueSection.RUNNING, listOf(card(3, "Abbey Road", JobState.Fingerprinting(Progress(4u, 6u))))),
            QueueGroup(QueueSection.NEXT, listOf(card(4, "Greatest Hits", JobState.Waiting), card(5, "1 track", JobState.Waiting))),
            QueueGroup(QueueSection.DONE, listOf(card(6, "Blue", JobState.Done("Music/Joni Mitchell")))),
        ),
        2u, paused,
    )

    @Test fun theMockupsNotificationSaysWhatRunsAndWhatIsLeft() {
        val s = queueStatus(mockup())
        assertEquals(Current("Abbey Road", Doing.FINGERPRINTING, 4, 6), s.current)
        assertEquals(5, s.left)
        assertEquals(2, s.waiting)
        assertTrue(s.runnable)
        val t = noticeText(context.resources, s)
        assertEquals("Fingerprinting Abbey Road: 4 of 6", t.title)
        assertEquals("5 jobs left · 2 wait for you", t.line)
        assertEquals(4 to 6, t.progress)
    }

    @Test fun eachRunningStateHasItsWords() {
        val r = context.resources
        fun say(state: JobState) = noticeText(r, queueStatus(QueueView(
            listOf(QueueGroup(QueueSection.RUNNING, listOf(card(1, "Tusk", state)))), 0u, false))).title
        assertEquals("Looking up Tusk", say(JobState.LookingUp))
        assertEquals("Writing Tusk: 2 of 9", say(JobState.Writing(Progress(2u, 9u))))
        val next = queueStatus(QueueView(listOf(QueueGroup(QueueSection.NEXT, listOf(
            card(1, "1 track", JobState.Failed("No network", "waits to retry", true)), card(2, "Tusk", JobState.Waiting)))), 0u, false))
        assertEquals("1 track · No network: waits to retry", noticeText(r, next).title)
        assertEquals("1 job left", noticeText(r, queueStatus(QueueView(listOf(QueueGroup(QueueSection.NEXT,
            listOf(card(2, "Tusk", JobState.Waiting)))), 0u, false))).line)
    }

    @Test fun theServiceRunsOnlyWhileTheQueueCanMoveOnItsOwn() {
        assertFalse(queueStatus(mockup(paused = true)).runnable)
        val onlyWaits = QueueView(listOf(QueueGroup(QueueSection.WAITING_FOR_YOU, listOf(card(1, "Rumours", JobState.ReadyToWrite)))), 1u, false)
        assertFalse(queueStatus(onlyWaits).runnable)
        val pausedJob = QueueView(listOf(QueueGroup(QueueSection.NEXT, listOf(card(1, "Tusk", JobState.Waiting, paused = true)))), 0u, false)
        assertFalse(queueStatus(pausedJob).runnable)
        val failedForGood = QueueView(listOf(QueueGroup(QueueSection.DONE, listOf(card(1, "Tusk", JobState.Failed("Unreadable", "remove it", false))))), 0u, false)
        assertEquals(Notice.NONE, notice(queueStatus(failedForGood)))
        // Even shown among the next jobs, a failure that won't retry keeps nothing running.
        val failedInNext = QueueView(listOf(QueueGroup(QueueSection.NEXT, listOf(card(1, "Tusk", JobState.Failed("Unreadable", "remove it", false))))), 0u, false)
        assertFalse(queueStatus(failedInNext).runnable)
        assertEquals(Notice.RUNNING, notice(queueStatus(mockup())))
        assertEquals(Notice.PAUSED, notice(queueStatus(mockup(paused = true))))
        assertEquals(Notice.WAITS, notice(queueStatus(onlyWaits)))
        assertEquals("1 job waits for you", noticeText(context.resources, queueStatus(onlyWaits)).title)
        assertNull(noticeText(context.resources, queueStatus(onlyWaits)).progress)
        assertEquals("Queue paused", noticeText(context.resources, queueStatus(mockup(paused = true))).title)
    }

    @Test fun runningNotificationHasPauseAllAndOpenQueueAndStays() {
        val n = Notices.build(context, queueStatus(mockup()))
        assertTrue(n.flags and Notification.FLAG_ONGOING_EVENT != 0)
        assertEquals(listOf("Pause All", "Open Queue"), n.actions.map { it.title.toString() })
        assertEquals("Fingerprinting Abbey Road: 4 of 6", n.extras.getCharSequence(Notification.EXTRA_TITLE).toString())
        assertEquals("5 jobs left · 2 wait for you", n.extras.getCharSequence(Notification.EXTRA_TEXT).toString())
        assertEquals(6, n.extras.getInt(Notification.EXTRA_PROGRESS_MAX))
        assertEquals(4, n.extras.getInt(Notification.EXTRA_PROGRESS))
        assertEquals(Notices.CHANNEL, n.channelId)
        val paused = Notices.build(context, queueStatus(mockup(paused = true)))
        assertEquals(listOf("Resume All", "Open Queue"), paused.actions.map { it.title.toString() })
        assertEquals(0, paused.flags and Notification.FLAG_ONGOING_EVENT)
    }

    @Test @Config(sdk = [36], qualifiers = "es")
    fun spanish() {
        val t = noticeText(context.resources, queueStatus(mockup()))
        assertEquals("Huella de Abbey Road: 4 de 6", t.title)
        assertEquals("Quedan 5 trabajos · 2 te esperan", t.line)
    }

    @Test fun wifiOnlyKeepsLookupsOffOtherNetworks() {
        assertTrue(lookupsAllowed(online = true, unmeteredLink = false, wifiOnly = false))
        assertFalse(lookupsAllowed(online = true, unmeteredLink = false, wifiOnly = true))
        assertTrue(lookupsAllowed(online = true, unmeteredLink = true, wifiOnly = true))
        assertFalse(lookupsAllowed(online = false, unmeteredLink = true, wifiOnly = false))
    }

    @Test fun theShareSheetsFilesAreRead() {
        val a = Uri.parse("content://files/a.mp3")
        val b = Uri.parse("content://files/b.flac")
        assertEquals(listOf(a), SharedFiles.uris(Intent(Intent.ACTION_SEND).setType("audio/mpeg").putExtra(Intent.EXTRA_STREAM, a)))
        assertEquals(listOf(a, b), SharedFiles.uris(Intent(Intent.ACTION_SEND_MULTIPLE).setType("audio/*")
            .putParcelableArrayListExtra(Intent.EXTRA_STREAM, arrayListOf(a, b))))
        assertEquals(listOf(b), SharedFiles.uris(Intent(Intent.ACTION_VIEW, b)))
        assertEquals(emptyList<Uri>(), SharedFiles.uris(Intent(Intent.ACTION_MAIN)))
        // Reopened from Recents, the window gets the Share's intent again: nothing is added twice.
        val again = Intent(Intent.ACTION_SEND).setType("audio/mpeg").putExtra(Intent.EXTRA_STREAM, a)
            .addFlags(Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY)
        assertFalse(SharedFiles.accept(context, again))
        assertEquals(null, AppLinks.open.value)
    }
}
