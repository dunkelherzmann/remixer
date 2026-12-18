package com.dnklhrzmnn.herbsremixer

import android.content.Intent
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until
import org.junit.After
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The phone's Back closes About and Help (AF1), also after the keyboard was up elsewhere in the app. After
 * ManualEditorDeviceTest left its activity with the keyboard up, Back stopped closing them; that came from the test
 * (it now hides the keyboard first), not the app (docs/test-results.md, 2026-12-18).
 */
@RunWith(AndroidJUnit4::class)
class AboutFocusTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context = instrumentation.targetContext
    private val device = UiDevice.getInstance(instrumentation)
    private val pkg = context.packageName

    @After fun tearDown() {
        // A failed check can leave a dialog up: closed by its own control, so the next test starts at the bar.
        device.unfreezeRotation()
        runCatching { device.findObject(By.text("Close"))?.click() }
        runCatching { device.findObject(By.desc("Back: close Help"))?.click() }
        device.pressHome()
    }

    @Test fun backClosesAboutAndHelp() {
        open()
        backCloses()
    }

    /**
     * As a person would, three times in one process: the keyboard up in a Settings sheet, Home and back to the app, the
     * phone turned (the window is made again with the keyboard up), the sheet cancelled and Settings left by its ←.
     */
    @Test fun backClosesAboutAndHelpAfterTheKeyboard() {
        open()
        repeat(3) {
            tap("Menu"); tap("Settings"); tap("File naming")
            (device.wait(Until.findObject(By.clazz("android.widget.EditText")), 10_000) ?: error("no field")).click()
            keyboardUp()
            device.pressHome(); settle()
            context.startActivity(launch()); settle()
            if (!device.hasObject(By.text("Cancel"))) tap("File naming")
            (device.wait(Until.findObject(By.clazz("android.widget.EditText")), 10_000) ?: error("no field")).click()
            keyboardUp()
            device.setOrientationLeft(); settle(); device.setOrientationNatural(); settle()
            if (!device.hasObject(By.text("Cancel"))) tap("File naming")
            tap("Cancel")
            (device.wait(Until.findObject(By.desc("Back")), 10_000) ?: error("no ← in Settings")).click()
            settle()
            backCloses()
        }
    }

    private fun launch() = Intent(Intent.ACTION_MAIN).setClassName(pkg, "$pkg.MainActivity").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)

    private fun keyboardUp() {
        val until = SystemClock.uptimeMillis() + 10_000
        while ("mInputShown=true" !in shell("dumpsys input_method")) {
            check(SystemClock.uptimeMillis() < until) { "the keyboard didn't show" }
            SystemClock.sleep(200)
        }
    }

    private fun open() {
        shell("pm grant $pkg android.permission.POST_NOTIFICATIONS")
        context.startActivity(launch())
        assertTrue("the app didn't open", device.wait(Until.hasObject(By.text("Queue")), 20_000))
    }

    private fun backCloses() {
        for ((item, inside) in listOf("About Herb's Remixer" to By.text("Close"), "Help" to By.desc("Back: close Help"))) {
            tap("Menu"); tap(item)
            assertTrue("$item didn't open", device.wait(Until.hasObject(inside), 10_000))
            device.pressBack(); settle()
            assertFalse("Back left $item open", device.hasObject(inside))
            assertTrue("Back from $item left no Menu", device.hasObject(By.text("Menu")))
        }
    }

    private fun tap(text: String) {
        (device.wait(Until.findObject(By.text(text)), 10_000) ?: error("no \"$text\" on screen")).click()
        settle()
    }

    private fun settle() { device.waitForIdle(); SystemClock.sleep(1_200) }

    private fun shell(command: String): String =
        ParcelFileDescriptor.AutoCloseInputStream(instrumentation.uiAutomation.executeShellCommand(command))
            .bufferedReader().use { it.readText() }
}
