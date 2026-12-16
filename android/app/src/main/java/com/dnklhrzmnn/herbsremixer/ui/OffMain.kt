package com.dnklhrzmnn.herbsremixer.ui

import android.os.Handler
import android.os.Looper
import java.util.concurrent.Executors

/**
 * The backend's slow calls (such as copying a large import) run here, one at a time and
 * in the order asked, so the screen never waits on them; [then] gets the result back on the main thread. A screen
 * that has closed meanwhile still gets its note said.
 */
object OffMain {
    private val worker = Executors.newSingleThreadExecutor { r -> Thread(r, "hrx-off-main").apply { isDaemon = true } }
    private val main = Handler(Looper.getMainLooper())

    fun <T> run(call: () -> T, then: (T) -> Unit) {
        worker.execute {
            val r = call()
            main.post { then(r) }
        }
    }
}
