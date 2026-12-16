package com.dnklhrzmnn.herbsremixer.service

import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import androidx.core.app.ServiceCompat
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink

/**
 * The queue's foreground service (dataSync; SPECIFICATION.md §8): while it runs, Android keeps the app's process,
 * and the queue in it, going with the screen off, and its notification shows the queue's progress. It holds a
 * partial wake lock so the processor doesn't sleep under the work. [QueueKeeper] starts and stops it.
 */
class QueueService : Service() {
    private var lock: PowerManager.WakeLock? = null
    private val main = Handler(Looper.getMainLooper())
    private val renew = object : Runnable {
        override fun run() { keepAwake(); main.postDelayed(this, RENEW_MS) }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val status = runCatching { queueStatus(CoreLink.backend.queue()) }.getOrNull()
        val first = if (status != null && notice(status) == Notice.RUNNING) {
            Notices.build(this, status)
        } else {
            // Nothing to run: Android still wants startForeground before the service may stop.
            Notices.build(this, NoticeText(getString(com.dnklhrzmnn.herbsremixer.R.string.service_channel), null, null), Notice.RUNNING)
        }
        val type = if (Build.VERSION.SDK_INT >= 29) ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC else 0
        val started = runCatching { ServiceCompat.startForeground(this, Notices.ID, first, type) }
        if (started.isFailure) {
            // A restart Android made on its own, from the background, may not go to the foreground.
            stopSelf()
            QueueKeeper.stopped(this)
            return START_NOT_STICKY
        }
        instance = this
        QueueKeeper.forget()
        main.removeCallbacks(renew)
        renew.run()
        QueueKeeper.start(this)
        return START_STICKY
    }

    /** Holds the processor awake for the next 15 minutes; renewed every 10 while the service runs. */
    fun keepAwake() {
        val pm = getSystemService(PowerManager::class.java) ?: return
        val l = lock ?: pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "herbsremixer:queue").also {
            it.setReferenceCounted(false)
            lock = it
        }
        l.acquire(RENEW_MS + 5 * 60 * 1000L)
    }

    /** Remove an empty queue’s notification with its service. Detach only to show a follow-up note. */
    fun finish(removeNotice: Boolean = false) {
        instance = null
        main.removeCallbacks(renew)
        lock?.let { if (it.isHeld) it.release() }
        ServiceCompat.stopForeground(
            this,
            if (removeNotice) ServiceCompat.STOP_FOREGROUND_REMOVE else ServiceCompat.STOP_FOREGROUND_DETACH,
        )
        stopSelf()
    }

    /** Android 15+: dataSync may run 6 hours a day; when they are spent the service must stop. */
    override fun onTimeout(startId: Int, fgsType: Int) {
        finish()
        QueueKeeper.stopped(this)
    }

    override fun onDestroy() {
        if (instance === this) instance = null
        main.removeCallbacks(renew)
        lock?.let { if (it.isHeld) it.release() }
        super.onDestroy()
    }

    companion object {
        private const val RENEW_MS = 10 * 60 * 1000L

        @Volatile var instance: QueueService? = null
            private set
    }
}
