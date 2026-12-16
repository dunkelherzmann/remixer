package com.dnklhrzmnn.herbsremixer.service

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink

/** The notification's Pause All and Resume All. The keeper then stops or starts the service to match. */
class QueueActions : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        when (intent.action) {
            PAUSE_ALL -> CoreLink.backend.pauseAll()
            RESUME_ALL -> CoreLink.backend.resumeAll()
            else -> return
        }
        QueueKeeper.sync(context)
    }

    companion object {
        const val PAUSE_ALL = "com.dnklhrzmnn.herbsremixer.PAUSE_ALL"
        const val RESUME_ALL = "com.dnklhrzmnn.herbsremixer.RESUME_ALL"
    }
}
