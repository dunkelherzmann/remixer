package com.dnklhrzmnn.herbsremixer.ui.menu

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.net.Uri
import android.os.Handler
import android.os.Looper
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import com.dnklhrzmnn.herbsremixer.BuildConfig
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.nav.Dest
import com.dnklhrzmnn.herbsremixer.nav.Navigator
import java.io.File
import kotlin.system.exitProcess

/** The project's page, which About's link opens in the browser. */
const val REPO_URL = "https://github.com/dunkelherzmann/remixer"

/**
 * ☰ Menu (design/menu.png) and what its items open: Settings, Help, About and Quit.
 * [onDismiss] runs once nothing of the menu is left on screen.
 */
@Composable
fun MainMenu(nav: Navigator, onDismiss: () -> Unit) {
    val context = LocalContext.current
    val work = MenuWork.app
    var sheet by rememberSaveable { mutableStateOf(true) }
    var askKey by rememberSaveable { mutableStateOf<String?>(null) }
    fun ask(to: MenuAsk?) { askKey = to?.key() }

    if (sheet) {
        MenuSheet(onDismiss = onDismiss, onItem = { item ->
            sheet = false
            when (item) {
                MenuItem.SETTINGS -> { nav.open(Dest.Settings); onDismiss() }
                MenuItem.HELP -> ask(MenuAsk.Help)
                MenuItem.ABOUT -> ask(MenuAsk.About)
                MenuItem.QUIT -> {
                    // Without the core there is no queue to stop; a count that fails still asks.
                    val left = if (work == null) JobsLeft(0, 0) else runCatching { work.jobsLeft() }.getOrNull()
                    if (left == null || left.left > 0) ask(MenuAsk.Quit(left)) else quit(context)
                }
            }
        })
    }
    val close = { ask(null); onDismiss() }
    when (val a = askKey?.let(::menuAskOf)) {
        is MenuAsk.Quit -> QuitQuestion(a.left, onCancel = close, onQuit = { ask(null); quit(context) })
        MenuAsk.About -> AboutDialog(BuildConfig.VERSION_NAME, BuildConfig.VERSION_CODE.toString(), onLink = { openLink(context) }, onClose = close)
        MenuAsk.Help -> HelpScreen(onBack = close)
        null -> Unit
    }
}

/**
 * At every start: keeps a report of any crash from now on, and offers the one a crash left last time: Share… sends
 * and removes it once the Share sheet opens, Not Now keeps it to offer at the next start.
 */
@Composable
fun StartChecks() {
    val context = LocalContext.current
    val reports = remember { CrashReports(File(context.filesDir, "crash")) }
    remember { CrashReports.install(reports, BuildConfig.VERSION_NAME) }
    var report by rememberSaveable { mutableStateOf(reports.newest()) }
    val text = report ?: return
    CrashOffer(
        onLater = { report = null },
        onShare = {
            val send = Intent(Intent.ACTION_SEND).setType("text/plain")
                .putExtra(Intent.EXTRA_SUBJECT, context.getString(R.string.menu_crash_subject))
                .putExtra(Intent.EXTRA_TEXT, text)
            // Removed only once the Share sheet opened; otherwise it is offered again at the next start.
            if (runCatching { context.startActivity(Intent.createChooser(send, null)) }.isSuccess) reports.clear()
            report = null
        },
    )
}

private fun openLink(context: Context) {
    runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(REPO_URL))) }
}

/** Quit Herb's Remixer: closes the window and stops the process, so the queue stops; jobs keep their state. */
private fun quit(context: Context) {
    var c: Context? = context
    while (c is ContextWrapper && c !is Activity) c = c.baseContext
    (c as? Activity)?.finishAndRemoveTask()
    Handler(Looper.getMainLooper()).postDelayed({ exitProcess(0) }, 300)
}
