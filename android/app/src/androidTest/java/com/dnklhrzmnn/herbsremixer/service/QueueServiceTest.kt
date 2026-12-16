package com.dnklhrzmnn.herbsremixer.service

import android.content.Context
import android.content.Intent
import android.os.SystemClock
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until
import com.dnklhrzmnn.herbsremixer.MainActivity
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.core.AddWay
import com.dnklhrzmnn.herbsremixer.core.JobState
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink
import org.junit.After
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/** Exercise the installed backend and notification actions using disposable audio in a fresh test app. */
@RunWith(AndroidJUnit4::class)
class QueueServiceTest {
    private val instr = InstrumentationRegistry.getInstrumentation()
    private val context: Context = instr.targetContext
    private val device = UiDevice.getInstance(instr)
    private val pkg = context.packageName

    private fun shell(cmd: String): String =
        instr.uiAutomation.executeShellCommand(cmd).use { fd ->
            android.os.ParcelFileDescriptor.AutoCloseInputStream(fd).bufferedReader().readText()
        }

    private fun foreground(): Boolean = shell("dumpsys activity services $pkg/.service.QueueService").contains("isForeground=true")

    private fun waitFor(ms: Long, what: () -> Boolean): Boolean {
        val end = SystemClock.uptimeMillis() + ms
        while (SystemClock.uptimeMillis() < end) { if (what()) return true; SystemClock.sleep(250) }
        return what()
    }

    private val source by lazy { File.createTempFile("queue-", ".wav", context.cacheDir) }
    private var jobs = emptyList<ULong>()

    // A sparse PCM recording keeps the real analyser busy without a download or a music library.
    private fun wav(file: File, seconds: Int) {
        val bytes = 44_100 * 2 * seconds
        val header = java.nio.ByteBuffer.allocate(44).order(java.nio.ByteOrder.LITTLE_ENDIAN)
            .put("RIFF".toByteArray()).putInt(bytes + 36).put("WAVEfmt ".toByteArray())
            .putInt(16).putShort(1).putShort(1).putInt(44_100).putInt(88_200)
            .putShort(2).putShort(16).put("data".toByteArray()).putInt(bytes)
        java.io.RandomAccessFile(file, "rw").use { it.write(header.array()); it.setLength(bytes + 44L) }
    }

    private val sample by lazy { File.createTempFile("sample-", ".wav", context.cacheDir) }
    private val cue by lazy { File(context.cacheDir, sample.nameWithoutExtension + ".cue") }
    private val output by lazy { File(context.getExternalFilesDir(null), "write-${sample.nameWithoutExtension}") }

    private fun enqueue() {
        val backend = CoreLink.backend
        check(backend.added().isEmpty() && backend.queue().groups.isEmpty())
        backend.setSettings(backend.settings().copy(outputFolder = "Android/data/$pkg/files/${output.name}"))
        wav(sample, 42)
        cue.writeText("""
            FILE "${sample.name}" WAVE
              TRACK 01 AUDIO
                TITLE "Opening"
                INDEX 01 00:00:00
              TRACK 02 AUDIO
                TITLE "Finale"
                INDEX 01 00:20:15
        """.trimIndent())
        backend.add(listOf(cue.path, sample.path), AddWay.SPLIT_LONG_FILE)
        jobs = backend.start()
        val first = jobs.single()
        backend.setTracklistOnly(first, true)
        assertTrue("CUE job: ${backend.job(first).state}", waitFor(90_000) {
            backend.job(first).state is JobState.ReadyToWrite
        })
        wav(source, 45 * 60)
        backend.add(List(4) { source.path }, AddWay.SPLIT_LONG_FILE)
        jobs = jobs + backend.start()
    }

    @After fun wake() {
        device.wakeUp()
        device.pressHome()
        jobs.forEach { CoreLink.backend.cancelJob(it) }
        if (jobs.isNotEmpty()) CoreLink.backend.resumeAll()
        source.delete()
        cue.delete()
        sample.delete()
        output.deleteRecursively()
    }

    @Test fun theLastJobLeavingStopsTheService() {
        instr.uiAutomation.grantRuntimePermission(pkg, android.Manifest.permission.POST_NOTIFICATIONS)
        context.startActivity(Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        device.wait(Until.hasObject(By.pkg(pkg)), 5_000)
        enqueue()
        assertTrue("the service didn't reach the foreground", waitFor(10_000) { foreground() })
        device.pressHome()

        // Use only this app's notification. No access to other notifications is needed.
        val manager = context.getSystemService(android.app.NotificationManager::class.java)!!
        fun current() = manager.activeNotifications.firstOrNull { it.id == Notices.ID }?.notification
        val pauseAll = context.getString(R.string.service_pause_all)
        assertTrue(waitFor(5_000) { current()?.actions?.any { it.title == pauseAll } == true })
        val actions = current()!!.actions
        assertTrue(actions.any { it.title == context.getString(R.string.service_open_queue) })
        actions.first { it.title == pauseAll }.actionIntent.send()
        assertTrue("Pause All didn't stop the service", waitFor(5_000) { !foreground() })
        assertTrue(CoreLink.backend.queue().paused)
        val resume = context.getString(R.string.service_resume_all)
        assertTrue(waitFor(5_000) { current()?.actions?.any { it.title == resume } == true })
        current()!!.actions.first { it.title == resume }.actionIntent.send()
        assertTrue("Resume All didn't start the service", waitFor(10_000) { foreground() })
        device.pressHome()
        device.sleep()
        assertTrue(waitFor(5_000) { !device.isScreenOn })
        assertTrue("no background service", foreground())
        val backend = CoreLink.backend
        val first = jobs.first()
        backend.write(first, false)
        assertTrue(backend.queue().groups.flatMap { it.jobs }.none { it.id == first })
        val written = output.walkTopDown().single { it.extension == "txt" }
        assertTrue(written.readText().contains("Finale"))
        assertTrue("screen came on during write", !device.isScreenOn)
        assertTrue("updated title and job count missing", waitFor(10_000) {
            val words = noticeText(context.resources, queueStatus(backend.queue()))
            val extras = current()?.extras
            extras?.getCharSequence(android.app.Notification.EXTRA_TITLE)?.toString() == words.title &&
                extras?.getCharSequence(android.app.Notification.EXTRA_TEXT)?.toString() == words.line
        })
        jobs = jobs.drop(1)
        assertTrue("removing a job must preserve its output", written.exists())
        assertTrue(backend.history().isEmpty())
        jobs.forEach { backend.cancelJob(it) }
        jobs = emptyList()
        assertTrue("queue didn't drain", CoreLink.backend.queue().groups.isEmpty())
        assertTrue("service left behind", waitFor(10_000) { !foreground() })
        assertTrue("notification left behind", waitFor(5_000) { current() == null })
    }
}
