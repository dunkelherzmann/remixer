package com.dnklhrzmnn.herbsremixer

import android.content.Intent
import android.os.Environment
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until
import com.dnklhrzmnn.herbsremixer.core.AddWay
import com.dnklhrzmnn.herbsremixer.core.BackendInterface
import com.dnklhrzmnn.herbsremixer.core.JobState
import com.dnklhrzmnn.herbsremixer.core.PickReason
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink
import java.io.File
import org.junit.After
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Every screen of the running app on the device, on the real backend with real work in it, light and dark, for the
 * Designer to set beside design/'s mockups (R40): Import with a row, the Queue with The Slip waiting and Brad Sucks done,
 * the menu, Settings, About, Help, Quit's question, and the job's Split,
 * Release and Tags steps; the menu's dialogs again dark at 130% font (bugs.md). The test audio is the pushed files
 * EndToEndTest uses. Run on a cleared app (`adb shell pm clear` first, docs/test-results.md): it fills the app's own
 * queue. The pictures go to the test's extra output (pulled by Gradle).
 */
@RunWith(AndroidJUnit4::class)
class ScreensTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context = instrumentation.targetContext
    private val device = UiDevice.getInstance(instrumentation)
    private val pkg = context.packageName
    private val work = File(context.filesDir, "screens-in")

    @Suppress("DEPRECATION")
    private val shared = Environment.getExternalStorageDirectory()

    @Before fun setUp() {
        assumeTrue("the test audio isn't on the device", shell("ls $PUSHED").contains("album.mp3"))
        val backend = CoreLink.backend
        check(backend.added().isEmpty() && backend.queue().groups.isEmpty())
        ran = true
        shell("pm grant $pkg android.permission.POST_NOTIFICATIONS")
        for (dir in OUTPUTS) File(shared, dir).deleteRecursively()
    }

    /** Set once the test audio is there: a skipped run (another device, my phone) touches nothing. */
    private var ran = false
    private val imports = mutableSetOf<ULong>()
    private val jobs = mutableSetOf<ULong>()

    @After fun tearDown() {
        if (!ran) return
        device.pressHome()
        shell("cmd uimode night no")
        shell("settings put system font_scale 1.0")
        // The service tests use this same backend. Remove only our fixture rows.
        val backend = CoreLink.backend
        backend.added().filter { it.id in imports }.forEach { backend.removeAdded(it.id) }
        backend.queue().groups.flatMap { it.jobs }.filter { it.id in jobs }.forEach { backend.removeJob(it.id, false) }
        for (dir in OUTPUTS) File(shared, dir).deleteRecursively()
    }

    @Test fun everyScreenLightAndDark() {
        fill(CoreLink.backend)
        context.startActivity(
            Intent(Intent.ACTION_MAIN).setClassName(pkg, "$pkg.MainActivity").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        )
        assertTrue("the app didn't open", device.wait(Until.hasObject(By.text("Queue")), 20_000))
        // Once round without pictures: the covers come over the network the first time each is shown.
        shooting = false
        everyScreen("warm-up")
        shooting = true
        for (night in listOf(false, true)) {
            shell("cmd uimode night ${if (night) "yes" else "no"}")
            settle()
            val mode = if (night) "dark" else "light"
            everyScreen(mode)
        }
        shell("settings put system font_scale 1.3")
        settle()
        everyScreen("dark-130")

        assertTrue(!device.hasObject(By.text("History")))
        assertTrue(CoreLink.backend.history().isEmpty())
        assertTrue(CoreLink.backend.queue().groups.flatMap { it.jobs }.none { it.state is JobState.Done })
    }

    private fun everyScreen(mode: String) {
        tap("Import"); shot("import-$mode")
        tap("Queue"); shot("queue-$mode")
        tap("Menu"); shot("menu-$mode")
        tap("Settings"); shot("settings-$mode"); back()
        menuDialogs(mode)
        tap("Queue"); tap("The Slip")
        tap("Release"); shot("job-release-$mode")
        tap("Next: Split"); shot("job-split-$mode")
        tap("Next: Tags"); shot("job-tags-$mode")
        back(); back(); back()
    }

    /**
     * Each dialog is closed by its own button, not Back: after ManualEditorDeviceTest's activity the dialog's window
     * can show without taking key focus (mCurrentFocus stays MainActivity's), and Back then misses it (ST1).
     */
    private fun menuDialogs(mode: String) {
        tap("Menu"); tap("About Herb's Remixer"); shot("about-$mode"); tap("Close")
        tap("Menu"); tap("Help"); shot("help-$mode"); tapDesc("Back: close Help")
        tap("Menu"); tap("Quit Herb's Remixer"); shot("quit-$mode"); tap("Cancel")
    }

    /**
     * The app's own queue as the pictures show it: The Slip as one long file waiting (Split, Release, Tags), Brad
     * Sucks’ two tracks written and removed from the queue, and a
     * track on Import not yet started.
     */
    private fun fill(b: BackendInterface) {
        b.add(listOf(uri(input("album.mp3", "The Slip.mp3"))), AddWay.SPLIT_LONG_FILE).forEach { imports.add(it.id) }
        b.add(BRAD.map { uri(input("brad-$it.mp3", "two/$it.mp3")) }, AddWay.TAG_TRACKS).forEach { imports.add(it.id) }
        val (album, two) = b.start().also { jobs.addAll(it) }
        picked(b, two)
        b.write(two, false)
        settled(b, album)
        b.add(listOf(uri(input("slip-01_999999.mp3", "single/01_999999.mp3"))), AddWay.TAG_TRACKS).forEach { imports.add(it.id) }
    }

    /** Settled, with the best release taken when the job asks for a pick (as Use This Release does). */
    private fun picked(b: BackendInterface, id: ULong) {
        settled(b, id)
        val s = b.job(id).state
        if (s is JobState.NeedsYourPick && s.reason is PickReason.Release) {
            b.useRelease(id, b.candidates(id).candidates.first().release.id)
            val until = System.currentTimeMillis() + 120_000
            while (b.job(id).state !is JobState.ReadyToWrite) {
                check(System.currentTimeMillis() < until) { "job $id still ${b.job(id).state}" }
                Thread.sleep(250)
            }
        }
    }

    private fun settled(b: BackendInterface, id: ULong) {
        val until = System.currentTimeMillis() + 600_000
        while (true) {
            val s = b.job(id).state
            if (s is JobState.ReadyToWrite || s is JobState.NeedsYourPick) return
            check(s !is JobState.Failed || s.retries) { "job $id: $s" }
            check(System.currentTimeMillis() < until) { "job $id still $s" }
            Thread.sleep(250)
        }
    }

    /** Taps the control its description names (an icon button). */
    private fun tapDesc(desc: String) {
        (device.wait(Until.findObject(By.desc(desc)), 10_000) ?: missing(desc)).click()
        settle()
    }

    /** Taps the text; a sheet still sliding in can swap its node meanwhile, so a stale one is looked up again. */
    private fun tap(text: String) {
        repeat(3) {
            val o = device.wait(Until.findObject(By.text(text)), 10_000) ?: missing(text)
            try {
                o.click()
                settle()
                return
            } catch (_: androidx.test.uiautomator.StaleObjectException) {
                SystemClock.sleep(500)
            }
        }
        error("\"$text\" kept changing under the tap")
    }

    /** A miss leaves the screen's hierarchy and the window and activities in focus beside the pictures, then fails. */
    private fun missing(text: String): Nothing {
        val dir = outDir()
        device.dumpWindowHierarchy(File(dir, "missing.xml"))
        val window = shell("dumpsys window").lines().filter { l -> WINDOW_KEYS.any { it in l } }
        val tasks = shell("dumpsys activity activities").lines().filter { "Hist #" in it || "ResumedActivity" in it }
        File(dir, "missing.txt").writeText((window + tasks).joinToString("\n") + "\n")
        error("no \"$text\" on screen (missing.xml, missing.txt)")
    }

    private fun outDir() = (InstrumentationRegistry.getArguments().getString("additionalTestOutputDir")?.let(::File)
        ?: context.getExternalFilesDir(null))!!.also { it.mkdirs() }

    private fun back() { device.pressBack(); settle() }

    private fun settle() { device.waitForIdle(); SystemClock.sleep(1_200) }

    private var shooting = true

    private fun shot(name: String) {
        if (!shooting) return
        device.takeScreenshot(File(outDir(), "$name.png"))
    }

    private fun input(pushed: String, to: String): File {
        val out = File(work, to)
        out.parentFile!!.mkdirs()
        val pfd = instrumentation.uiAutomation.executeShellCommand("cat $PUSHED/$pushed")
        ParcelFileDescriptor.AutoCloseInputStream(pfd).use { i -> out.outputStream().use { i.copyTo(it) } }
        return out
    }

    private fun shell(cmd: String): String {
        val pfd = instrumentation.uiAutomation.executeShellCommand(cmd)
        return ParcelFileDescriptor.AutoCloseInputStream(pfd).use { it.readBytes().decodeToString() }
    }

    private fun uri(f: File) = "file://" + f.path.replace(" ", "%20")

    companion object {
        const val PUSHED = EndToEndTest.PUSHED
        val OUTPUTS = EndToEndTest.OUTPUTS
        val BRAD = EndToEndTest.BRAD
        val WINDOW_KEYS = listOf("mCurrentFocus", "mFocusedApp", "mRotation", "mInputMethodWindow", "isImeShowing")
    }
}
