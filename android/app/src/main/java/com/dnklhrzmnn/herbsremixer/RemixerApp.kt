package com.dnklhrzmnn.herbsremixer

import android.app.Application
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink

/** Gives the core its context before any window, the queue's service or the boot receiver asks for it (R20). */
class RemixerApp : Application() {
    override fun onCreate() {
        super.onCreate()
        CoreLink.init(this)
    }
}
