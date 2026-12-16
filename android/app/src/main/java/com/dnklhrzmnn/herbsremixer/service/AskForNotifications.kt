package com.dnklhrzmnn.herbsremixer.service

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.core.content.ContextCompat
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink

/**
 * Android 13+ asks before an app may show notifications. The app asks once, when the queue first has a job (so the
 * question comes with a reason in sight), not at the first start. Without it the queue still runs; only the shade
 * stays empty.
 */
@Composable
fun AskForNotifications() {
    if (Build.VERSION.SDK_INT < 33) return
    val context = LocalContext.current
    val prefs = remember { context.getSharedPreferences("service", Context.MODE_PRIVATE) }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { QueueKeeper.start(context) }
    var hasJobs by remember { mutableStateOf(false) }
    val need = !prefs.getBoolean(ASKED, false) &&
        ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
    // The launcher stays composed after the question, so its answer still arrives.
    if (!need) return
    DisposableEffect(Unit) {
        fun read() { hasJobs = runCatching { queueStatus(CoreLink.backend.queue()).left > 0 }.getOrDefault(false) }
        read()
        val w = CoreLink.watch { read() }
        onDispose { w.close() }
    }
    LaunchedEffect(hasJobs) {
        if (hasJobs) {
            prefs.edit().putBoolean(ASKED, true).apply()
            ask.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
    }
}

private const val ASKED = "asked_notifications"
