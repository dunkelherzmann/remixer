package com.dnklhrzmnn.herbsremixer.ui.queue

import android.os.Looper
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import com.dnklhrzmnn.herbsremixer.core.AddWay
import com.dnklhrzmnn.herbsremixer.nav.Dest
import com.dnklhrzmnn.herbsremixer.nav.Navigator
import com.dnklhrzmnn.herbsremixer.theme.RemixerTheme
import com.dnklhrzmnn.herbsremixer.ui.importscreen.ImportWork
import com.dnklhrzmnn.herbsremixer.ui.importscreen.ImportWorkTest
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** B335: Undo on Queue's start note adds a folder back from its provider off the main thread, so Queue never freezes. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class QueueOffMainTest {
    @get:Rule val compose = createComposeRule()

    @Test fun undoStartRunsOffTheMainThread() {
        val core = ImportWorkTest.Core()
        val start = ImportWork(core.backend)
        start.add(listOf("content://tree/Albums"), AddWay.BATCH).getOrThrow()
        start.start().getOrThrow()
        val onMain = mutableListOf<Boolean>()
        core.beforeAdd = { synchronized(onMain) { onMain += Looper.myLooper() == Looper.getMainLooper() } }
        val nav = object : Navigator {
            override fun open(dest: Dest) = Unit
            override fun back() = Unit
        }
        compose.setContent { RemixerTheme(dark = false) { QueueScreen(nav, QueueWork(core.backend), start) } }
        compose.onNodeWithText("Undo").performClick()
        compose.waitUntil(5_000) { synchronized(onMain) { onMain.isNotEmpty() } }
        shadowOf(Looper.getMainLooper()).idle()
        assertEquals(listOf(false), synchronized(onMain) { onMain.toList() })
    }
}
