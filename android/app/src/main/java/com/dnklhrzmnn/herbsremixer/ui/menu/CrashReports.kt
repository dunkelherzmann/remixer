package com.dnklhrzmnn.herbsremixer.ui.menu

import java.io.File
import java.io.PrintWriter
import java.io.StringWriter

/**
 * Crash reports kept on the phone (spec §12) and offered at the next start. A crash writes what went wrong into
 * [dir] (the app's own files, nothing leaves the phone); the next start offers the newest to share, and Share… or
 * Delete Report removes them all.
 */
class CrashReports(private val dir: File) {
    /** Writes the report of [error] in [thread] at [atMs]; never throws (the app is already falling). */
    fun record(thread: String, error: Throwable, atMs: Long, version: String) {
        runCatching {
            dir.mkdirs()
            val trace = StringWriter().also { error.printStackTrace(PrintWriter(it)) }.toString()
            File(dir, "crash-$atMs.txt").writeText(
                "Herb's Remixer $version\nAndroid ${android.os.Build.VERSION.RELEASE} (API ${android.os.Build.VERSION.SDK_INT})\n" +
                    "Thread: $thread\n\n$trace",
            )
        }
    }

    /** The newest report's text, or null when none is kept. */
    fun newest(): String? = reports().maxByOrNull { it.name.removePrefix("crash-").removeSuffix(".txt").toLongOrNull() ?: 0 }
        ?.let { runCatching { it.readText() }.getOrNull() }

    fun clear() { reports().forEach { it.delete() } }

    private fun reports(): List<File> =
        dir.listFiles { f -> f.name.startsWith("crash-") && f.name.endsWith(".txt") }?.toList().orEmpty()

    companion object {
        @Volatile private var installed = false

        /** Keeps a report of every uncaught crash, then lets Android's own handler close the app as before. */
        fun install(reports: CrashReports, version: String) {
            if (installed) return
            installed = true
            val before = Thread.getDefaultUncaughtExceptionHandler()
            Thread.setDefaultUncaughtExceptionHandler { t, e ->
                reports.record(t.name, e, System.currentTimeMillis(), version)
                before?.uncaughtException(t, e)
            }
        }
    }
}
