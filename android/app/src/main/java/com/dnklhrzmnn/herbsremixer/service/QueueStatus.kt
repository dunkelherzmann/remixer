package com.dnklhrzmnn.herbsremixer.service

import android.content.res.Resources
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.core.JobState
import com.dnklhrzmnn.herbsremixer.core.QueueSection
import com.dnklhrzmnn.herbsremixer.core.QueueView
import com.dnklhrzmnn.herbsremixer.ui.menu.jobsLeft

/** What the queue's job in front is doing, as the notification names it. */
enum class Doing { FINGERPRINTING, LOOKING_UP, WRITING, STARTING, RETRYING }

data class Current(
    val title: String,
    val doing: Doing,
    val done: Int = 0,
    val total: Int = 0,
    val cause: String = "",
    val nextStep: String = "",
)

/**
 * The queue as the notification sees it (SPECIFICATION.md §8, design/layout.md's Queue [36]): the job in front,
 * every unfinished job (the running one included, as Quit counts them), those that wait for the user, Pause All, and
 * whether the queue can move on its own (a job runs or is next and isn't paused), which is when the service runs.
 */
data class QueueStatus(val current: Current?, val left: Int, val waiting: Int, val paused: Boolean, val runnable: Boolean)

fun queueStatus(q: QueueView): QueueStatus {
    val moving = q.groups.filter { it.section == QueueSection.RUNNING || it.section == QueueSection.NEXT }
        .flatMap { it.jobs }.filter { !it.paused && (it.state as? JobState.Failed)?.retries != false }
    val front = moving.firstOrNull()
    val current = front?.let { c ->
        when (val s = c.state) {
            is JobState.Fingerprinting -> Current(c.title, Doing.FINGERPRINTING, s.progress.done.toInt(), s.progress.total.toInt())
            is JobState.Writing -> Current(c.title, Doing.WRITING, s.progress.done.toInt(), s.progress.total.toInt())
            JobState.LookingUp -> Current(c.title, Doing.LOOKING_UP)
            is JobState.Failed -> Current(c.title, Doing.RETRYING, cause = s.cause, nextStep = s.nextStep)
            else -> Current(c.title, Doing.STARTING)
        }
    }
    val left = jobsLeft(q)
    return QueueStatus(current, left.left, left.waiting, q.paused, !q.paused && front != null)
}

/** Which notification shows: the service's while the queue moves, else a note that can be swiped away, or none. */
enum class Notice { RUNNING, PAUSED, WAITS, NONE }

fun notice(s: QueueStatus): Notice = when {
    s.runnable -> Notice.RUNNING
    s.paused && s.left > 0 -> Notice.PAUSED
    s.waiting > 0 -> Notice.WAITS
    else -> Notice.NONE
}

/** The notification's two lines and its bar (done of total), e.g. "Fingerprinting Abbey Road: 4 of 6". */
data class NoticeText(val title: String, val line: String?, val progress: Pair<Int, Int>?)

fun noticeText(r: Resources, s: QueueStatus): NoticeText {
    val left = r.getQuantityString(R.plurals.service_left, s.left, s.left)
    val line = if (s.waiting > 0) r.getString(R.string.service_and, left, r.getQuantityString(R.plurals.service_wait, s.waiting, s.waiting)) else left
    val c = s.current
    return when (notice(s)) {
        Notice.PAUSED -> NoticeText(r.getString(R.string.service_paused), line, null)
        Notice.WAITS, Notice.NONE -> NoticeText(r.getQuantityString(R.plurals.service_wait_title, s.waiting, s.waiting), null, null)
        Notice.RUNNING -> when (c!!.doing) {
            Doing.FINGERPRINTING -> NoticeText(r.getString(R.string.service_fingerprinting, c.title, c.done, c.total), line, c.done to c.total)
            Doing.WRITING -> NoticeText(r.getString(R.string.service_writing, c.title, c.done, c.total), line, c.done to c.total)
            Doing.LOOKING_UP -> NoticeText(r.getString(R.string.service_looking_up, c.title), line, null)
            Doing.STARTING -> NoticeText(r.getString(R.string.service_starting, c.title), line, null)
            Doing.RETRYING -> NoticeText(r.getString(R.string.service_retrying, c.title, c.cause, c.nextStep), line, null)
        }
    }
}
