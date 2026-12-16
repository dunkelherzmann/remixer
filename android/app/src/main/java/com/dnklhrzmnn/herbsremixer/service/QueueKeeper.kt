package com.dnklhrzmnn.herbsremixer.service

import android.content.Context
import android.content.Intent
import androidx.core.content.ContextCompat
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.core.Change
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink

/**
 * Keeps the service in step with the queue (SPECIFICATION.md §8): it runs while a job runs or is next and isn't
 * paused, and stops when nothing is left that can move on its own. Then the notification says the queue is paused
 * (Resume All) or how many jobs wait for the user, or goes. Everything here runs on the main thread.
 */
object QueueKeeper {
    private var watching: AutoCloseable? = null
    private var shown: Pair<Notice, NoticeText>? = null

    /** Android stopped the service (dataSync's daily time ran out): it starts again only from the window. */
    @Volatile var stoppedByAndroid = false

    /** Watches the queue from now on (once per process) and brings the service in step at once. */
    fun start(context: Context) {
        val app = context.applicationContext
        if (watching == null) {
            watching = CoreLink.watch { change ->
                if (change is Change.Queue || change is Change.Job || change is Change.Added) sync(app)
            }
        }
        sync(app)
    }

    /** The window is in sight: the service may start again even after Android stopped it. */
    fun windowShown(context: Context) {
        stoppedByAndroid = false
        start(context)
    }

    fun sync(context: Context) {
        val app = context.applicationContext
        val s = runCatching { queueStatus(CoreLink.backend.queue()) }.getOrElse { return }
        val kind = notice(s)
        val service = QueueService.instance
        if (kind == Notice.RUNNING) {
            when {
                service != null -> { service.keepAwake(); show(app, s) }
                !stoppedByAndroid -> {
                    shown = null
                    // Android refuses a start from the background (ForegroundServiceStartNotAllowedException):
                    // the queue then waits for the window, which starts it again, and a note says so.
                    runCatching { ContextCompat.startForegroundService(app, Intent(app, QueueService::class.java)) }
                        .onFailure { Notices.note(app, app.getString(R.string.service_stopped), noticeText(app.resources, s).line) }
                }
            }
            return
        }
        service?.finish(removeNotice = kind == Notice.NONE)
        if (kind == Notice.NONE) {
            shown = null
            Notices.cancel(app)
        } else {
            show(app, s)
        }
    }

    private fun show(app: Context, s: QueueStatus) {
        val now = notice(s) to noticeText(app.resources, s)
        if (now == shown) return
        shown = now
        Notices.post(app, Notices.build(app, now.second, now.first))
    }

    /** Android stopped the service: say so, with Open Queue. */
    fun stopped(context: Context) {
        stoppedByAndroid = true
        shown = null
        Notices.note(context, context.getString(R.string.service_stopped), null)
    }

    internal fun forget() { shown = null }
}
