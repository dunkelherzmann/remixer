package com.dnklhrzmnn.herbsremixer.service

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink

/**
 * After the phone restarts, the queue goes on (SPECIFICATION.md §8). Up to Android 14 the service starts again at
 * once. Android 15 forbids starting a dataSync service from BOOT_COMPLETED (developer.android.com, Android 15
 * behaviour changes), so there a note with Open Queue says the queue waits, and opening the app starts it.
 */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Intent.ACTION_BOOT_COMPLETED) return
        if (Build.VERSION.SDK_INT < 35) {
            QueueKeeper.start(context)
            return
        }
        val s = runCatching { queueStatus(CoreLink.backend.queue()) }.getOrNull() ?: return
        if (s.runnable) {
            Notices.note(context, context.getString(R.string.service_after_restart), noticeText(context.resources, s).line)
        } else {
            QueueKeeper.start(context)
        }
    }
}
