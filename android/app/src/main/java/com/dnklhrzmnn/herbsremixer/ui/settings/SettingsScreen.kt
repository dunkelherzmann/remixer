package com.dnklhrzmnn.herbsremixer.ui.settings

import android.app.LocaleManager
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.res.Resources
import android.net.Uri
import android.os.Build
import android.os.LocaleList
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.core.Change
import com.dnklhrzmnn.herbsremixer.core.Language
import com.dnklhrzmnn.herbsremixer.core.Settings
import com.dnklhrzmnn.herbsremixer.core.defaultSettings
import com.dnklhrzmnn.herbsremixer.nav.Navigator
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink
import com.dnklhrzmnn.herbsremixer.ui.failureText

/** The phone's own language as "Follow the phone" gives it: Spanish if the phone is in Spanish, else English. */
private fun phoneIsSpanish(context: Context): Boolean {
    val locale = if (Build.VERSION.SDK_INT >= 33) {
        context.getSystemService(LocaleManager::class.java)?.systemLocales?.get(0)
    } else {
        Resources.getSystem().configuration.locales[0]
    }
    return locale?.language == "es"
}

/** Sets the app's own language (Android 13 and later keep it; earlier phones follow the phone's language). */
private fun applyLanguage(context: Context, language: Language) {
    if (Build.VERSION.SDK_INT < 33) return
    val tags = when (language) { Language.FOLLOW_PHONE -> ""; Language.ENGLISH -> "en"; Language.SPANISH -> "es" }
    val lm = context.getSystemService(LocaleManager::class.java) ?: return
    if (lm.applicationLocales.toLanguageTags() != tags) lm.applicationLocales = LocaleList.forLanguageTags(tags)
}

/**
 * Settings on the backend: reads them again on every change, saves each change at once (the backend checks it and
 * the screen says what it refused), picks the output folder with Android's folder picker, and clears the cache.
 * Without the core's library it shows the defaults.
 */
@Composable
fun SettingsScreen(nav: Navigator) {
    val work = SettingsWork.app
    val context = LocalContext.current
    var reads by remember { mutableIntStateOf(0) }
    DisposableEffect(work) {
        val watch = work?.let { runCatching { CoreLink.watch { c -> if (c is Change.Settings) reads++ } }.getOrNull() }
        onDispose { watch?.close() }
    }
    val settings: Settings = remember(work, reads) {
        work?.let { runCatching { it.settings() }.getOrNull() } ?: runCatching { defaultSettings() }.getOrNull()
    } ?: return
    val cache = remember(work, reads) { work?.let { runCatching { it.cacheBytes() }.getOrNull() } ?: 0L }

    fun failed(e: Throwable) {
        Toast.makeText(context, context.getString(R.string.settings_failed, failureText(e, context.resources)), Toast.LENGTH_LONG).show()
    }
    fun saveNow(s: Settings): Boolean {
        val r = work?.save(s) ?: return false
        r.exceptionOrNull()?.let(::failed)
        reads++
        if (r.isSuccess && s.language != settings.language) applyLanguage(context, s.language)
        return r.isSuccess
    }

    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri: Uri? ->
        if (uri != null) {
            // Keep the access across restarts: the jobs write there long after the picker has closed.
            val flags = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
            runCatching { context.contentResolver.takePersistableUriPermission(uri, flags) }
                .onFailure(::failed)
                .onSuccess {
                    val old = settings.outputFolder
                    if (saveNow(settings.copy(outputFolder = uri.toString())) && old.startsWith("content://") && old != uri.toString()) {
                        // The old folder's grant isn't needed any more; the phone keeps only so many.
                        runCatching { context.contentResolver.releasePersistableUriPermission(Uri.parse(old), flags) }
                    }
                }
        }
    }

    val actions = object : SettingsActions {
        override fun save(settings: Settings) = saveNow(settings)
        override fun pickFolder() {
            try {
                picker.launch(null)
            } catch (_: ActivityNotFoundException) {
                Toast.makeText(context, R.string.settings_no_picker, Toast.LENGTH_LONG).show()
            }
        }
        override fun clearCache() {
            work?.clearCache()?.exceptionOrNull()?.let(::failed)
            reads++
        }
        override fun back() = nav.back()
    }
    val phone = context.getString(if (phoneIsSpanish(context)) R.string.settings_spanish else R.string.settings_english)
    SettingsShell(settings, cache, phone, actions)
}
