package com.dnklhrzmnn.herbsremixer

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import com.dnklhrzmnn.herbsremixer.nav.RemixerApp
import com.dnklhrzmnn.herbsremixer.service.AppLinks
import com.dnklhrzmnn.herbsremixer.service.AskForNotifications
import com.dnklhrzmnn.herbsremixer.service.QueueKeeper
import com.dnklhrzmnn.herbsremixer.service.SharedFiles
import com.dnklhrzmnn.herbsremixer.theme.RemixerTheme
import com.dnklhrzmnn.herbsremixer.ui.job.shell.OriginalPrompts

/**
 * The one window: the theme (light and dark follow the phone) around the app's navigation. It also takes the Share
 * sheet's files and the notification's Open Queue, and keeps the queue's service in step while it is in sight.
 */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent { RemixerTheme { RemixerApp(); AskForNotifications(); OriginalPrompts() } }
        if (savedInstanceState == null) take(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        take(intent)
    }

    override fun onStart() {
        super.onStart()
        QueueKeeper.windowShown(this)
    }

    private fun take(intent: Intent) {
        if (intent.action == AppLinks.OPEN_QUEUE) AppLinks.open.value = AppLinks.QUEUE else SharedFiles.accept(this, intent)
    }
}
