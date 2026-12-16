package com.dnklhrzmnn.herbsremixer.ui.settings

import com.dnklhrzmnn.herbsremixer.core.BackendInterface
import com.dnklhrzmnn.herbsremixer.core.Settings
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink
import java.net.URLDecoder
import java.util.Locale

/**
 * Settings' work on the backend, apart from the screen so it can be tested on the JVM. The backend checks every value
 * before it saves; a refusal comes back as the call's Throwable for the screen to say. Nothing here logs a setting:
 * the AcoustID key must never reach a log.
 */
class SettingsWork(private val backend: BackendInterface) {
    fun settings(): Settings = backend.settings()

    fun save(settings: Settings): Result<Unit> = runCatching { backend.setSettings(settings) }

    fun cacheBytes(): Long = backend.cacheBytes().toLong()

    fun clearCache(): Result<Unit> = runCatching { backend.clearCache() }

    companion object {
        /** The app's one, on CoreLink's backend; null without the core's library (the JVM tests of the frame). */
        val app: SettingsWork? by lazy { runCatching { SettingsWork(CoreLink.backend) }.getOrNull() }
    }
}

/**
 * The output folder as Settings shows it: a tree URI from Android's folder picker
 * ("content://com.android.externalstorage.documents/tree/primary%3AMusic%2FRips") reads "Music/Rips"; a folder on
 * another volume keeps its volume ("1234-ABCD: Music"); anything else (the default "Music") as it is.
 */
fun folderName(folder: String): String {
    val tree = folder.substringAfter("/tree/", "")
    if (!folder.startsWith("content://") || tree.isEmpty()) return folder
    val id = URLDecoder.decode(tree.substringBefore('/'), "UTF-8")
    val volume = id.substringBefore(':', "")
    val path = id.substringAfter(':')
    return when {
        volume.isEmpty() -> id
        volume == "primary" -> path.ifEmpty { "/" }
        else -> "$volume: ${path.ifEmpty { "/" }}"
    }
}

/** Milliseconds as seconds with one decimal, in the locale's way ("0.3", "1,5"). */
fun seconds(ms: Int, locale: Locale): String = String.format(locale, "%.1f", ms / 1000.0)

/** Decibels with a true minus sign ("−50"), as the mockup writes them. */
fun decibels(db: Int): String = if (db < 0) "−${-db}" else db.toString()

/** The cache's size in whole megabytes (1 MB = 1,000,000 bytes, as Android's Files counts), at least 1 when not empty. */
fun megabytes(bytes: Long): Long = if (bytes <= 0) 0 else maxOf(1, (bytes + 500_000) / 1_000_000)

/** Why a file naming pattern is refused before it reaches the backend, or null when it's fine (the core's rules). */
enum class NamingProblem { NoTitle, Outside }

fun namingProblem(pattern: String): NamingProblem? = when {
    !pattern.contains("Title") -> NamingProblem.NoTitle
    pattern.startsWith("/") || pattern.split('/').any { it == ".." } -> NamingProblem.Outside
    else -> null
}

/** An AcoustID key the core accepts: letters and digits only. */
fun keyIsValid(key: String): Boolean = key.isNotEmpty() && key.all { it in 'a'..'z' || it in 'A'..'Z' || it in '0'..'9' }
