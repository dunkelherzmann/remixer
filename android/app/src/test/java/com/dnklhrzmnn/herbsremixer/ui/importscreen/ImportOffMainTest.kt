package com.dnklhrzmnn.herbsremixer.ui.importscreen

import android.net.Uri
import android.os.Looper
import androidx.activity.compose.LocalActivityResultRegistryOwner
import androidx.activity.result.ActivityResultRegistry
import androidx.activity.result.ActivityResultRegistryOwner
import androidx.activity.result.contract.ActivityResultContract
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.core.app.ActivityOptionsCompat
import com.dnklhrzmnn.herbsremixer.nav.Dest
import com.dnklhrzmnn.herbsremixer.nav.Navigator
import com.dnklhrzmnn.herbsremixer.theme.RemixerTheme
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** B16: Import's Add reaches the backend off the main thread, so a long copy never freezes the screen. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class ImportOffMainTest {
    @get:Rule val compose = createComposeRule()

    @Test fun addAndUndoRunOffTheMainThread() {
        val core = ImportWorkTest.Core()
        val onMain = mutableListOf<Boolean>()
        core.beforeAdd = { synchronized(onMain) { onMain += Looper.myLooper() == Looper.getMainLooper() } }
        val picked = listOf(Uri.parse("content://test/Album/1.mp3"))
        val owner = object : ActivityResultRegistryOwner {
            override val activityResultRegistry = object : ActivityResultRegistry() {
                override fun <I, O> onLaunch(code: Int, contract: ActivityResultContract<I, O>, input: I, options: ActivityOptionsCompat?) {
                    dispatchResult(code, picked)
                }
            }
        }
        val nav = object : Navigator {
            override fun open(dest: Dest) = Unit
            override fun back() = Unit
        }
        compose.setContent {
            CompositionLocalProvider(LocalActivityResultRegistryOwner provides owner) {
                RemixerTheme(dark = false) { ImportScreen(nav, ImportWork(core.backend)) }
            }
        }
        compose.onNodeWithContentDescription("Tag Tracks", substring = true).performClick()
        compose.waitUntil(5_000) { synchronized(onMain) { onMain.isNotEmpty() } }
        shadowOf(Looper.getMainLooper()).idle()
        assertEquals(listOf(false), synchronized(onMain) { onMain.toList() })
        assertEquals(listOf(picked.map { it.toString() }), core.adds.map { it.first })
        // B339: Undo after Clear All copies the files back from their provider; that must not block the screen.
        compose.waitUntil(5_000) { compose.onAllNodesWithText("Clear All").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("Clear All").performClick()
        // Clear All runs off the main thread too; its note with Undo comes once it is done.
        compose.waitUntil(5_000) { compose.onAllNodesWithText("Undo").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("Undo").performClick()
        compose.waitUntil(5_000) { synchronized(onMain) { onMain.size == 2 } }
        shadowOf(Looper.getMainLooper()).idle()
        assertEquals(listOf(false, false), synchronized(onMain) { onMain.toList() })
    }
}
