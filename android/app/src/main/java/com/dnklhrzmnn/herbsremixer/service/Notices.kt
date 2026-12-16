package com.dnklhrzmnn.herbsremixer.service

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import com.dnklhrzmnn.herbsremixer.MainActivity
import com.dnklhrzmnn.herbsremixer.R

/**
 * The queue's one notification (design/batch.png): "Fingerprinting Abbey Road: 4 of 6", "5 jobs left · 2 wait for
 * you", a bar, Pause All and Open Queue; the small icon is icon/icon-small.svg's glyph. While the queue runs it is the
 * service's (it can't be swiped away); paused, it offers Resume All; when only jobs that wait for the user are left,
 * it says how many. A tap opens the Queue.
 */
object Notices {
    const val CHANNEL = "queue"
    const val ID = 21

    /** The app's accent (theme/Theme.kt's light primary, the Files app's blue): the icon's tint in the shade. */
    private const val ACCENT = 0xFF1A73E8.toInt()

    fun channel(context: Context) {
        val nm = context.getSystemService(NotificationManager::class.java) ?: return
        // Default importance, so it sits among the shade's alerting notifications expanded with its buttons (a low one
        // goes to Silent, collapsed), but without a sound or vibration: the bar moves quietly.
        val ch = NotificationChannel(CHANNEL, context.getString(R.string.service_channel), NotificationManager.IMPORTANCE_DEFAULT)
        ch.setSound(null, null)
        ch.enableVibration(false)
        ch.setShowBadge(false)
        ch.description = context.getString(R.string.service_channel_about)
        nm.createNotificationChannel(ch)
    }

    fun build(context: Context, s: QueueStatus): Notification = build(context, noticeText(context.resources, s), notice(s))

    fun build(context: Context, t: NoticeText, kind: Notice): Notification {
        channel(context)
        val b = NotificationCompat.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setColor(ACCENT)
            .setContentTitle(t.title)
            .setContentIntent(openQueue(context))
            .setCategory(NotificationCompat.CATEGORY_PROGRESS)
            .setOnlyAlertOnce(true)
            .setSilent(true)
            .setOngoing(kind == Notice.RUNNING)
            .setAutoCancel(kind != Notice.RUNNING)
            // The service's notification shows at once, not after Android's 10 s grace for short services.
            .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
        t.line?.let { b.setContentText(it) }
        when {
            t.progress != null -> b.setProgress(t.progress.second, t.progress.first, false)
            kind == Notice.RUNNING -> b.setProgress(0, 0, true)
        }
        when (kind) {
            Notice.RUNNING -> b.addAction(0, context.getString(R.string.service_pause_all), action(context, QueueActions.PAUSE_ALL))
            Notice.PAUSED -> b.addAction(0, context.getString(R.string.service_resume_all), action(context, QueueActions.RESUME_ALL))
            else -> {}
        }
        b.addAction(0, context.getString(R.string.service_open_queue), openQueue(context))
        return b.build()
    }

    /** A note that can be swiped away, with Open Queue: after a restart or when Android stopped the service. */
    fun note(context: Context, title: String, line: String?) {
        post(context, build(context, NoticeText(title, line, null), Notice.WAITS))
    }

    fun post(context: Context, n: Notification) {
        val nm = NotificationManagerCompat.from(context)
        if (Build.VERSION.SDK_INT >= 33 && !nm.areNotificationsEnabled()) return
        runCatching { nm.notify(ID, n) }
    }

    fun cancel(context: Context) = NotificationManagerCompat.from(context).cancel(ID)

    fun openQueue(context: Context): PendingIntent = PendingIntent.getActivity(
        context, 0,
        Intent(context, MainActivity::class.java).setAction(AppLinks.OPEN_QUEUE).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    private fun action(context: Context, what: String): PendingIntent = PendingIntent.getBroadcast(
        context, what.hashCode(),
        Intent(context, QueueActions::class.java).setAction(what),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )
}
