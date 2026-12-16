package com.dnklhrzmnn.herbsremixer.ui.menu

import com.dnklhrzmnn.herbsremixer.core.BackendInterface
import com.dnklhrzmnn.herbsremixer.core.QueueSection
import com.dnklhrzmnn.herbsremixer.core.QueueView
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink

/** Quit's question counts: every unfinished job, as the notification does, and how many of them wait for the user. */
data class JobsLeft(val left: Int, val waiting: Int)

fun jobsLeft(queue: QueueView): JobsLeft = JobsLeft(
    left = queue.groups.filter { it.section != QueueSection.DONE }.sumOf { it.jobs.size },
    waiting = queue.waitingForYou.toInt(),
)

class MenuWork(private val backend: BackendInterface) {
    fun jobsLeft(): JobsLeft = jobsLeft(backend.queue())

    companion object {
        /** The app's one, on CoreLink's backend; null without the core's library (the JVM tests of the frame). */
        val app: MenuWork? by lazy { runCatching { MenuWork(CoreLink.backend) }.getOrNull() }
    }
}
