package com.dnklhrzmnn.herbsremixer.ui.importscreen

import android.net.Uri
import android.os.Looper
import androidx.activity.compose.LocalActivityResultRegistryOwner
import androidx.activity.result.ActivityResultRegistry
import androidx.activity.result.ActivityResultRegistryOwner
import androidx.activity.result.contract.ActivityResultContract
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import androidx.core.app.ActivityOptionsCompat
import androidx.test.core.app.ApplicationProvider
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.core.AddWay
import com.dnklhrzmnn.herbsremixer.core.AddedItem
import com.dnklhrzmnn.herbsremixer.core.BackendInterface
import com.dnklhrzmnn.herbsremixer.core.BackendException
import com.dnklhrzmnn.herbsremixer.core.InvalidCode
import com.dnklhrzmnn.herbsremixer.nav.Dest
import com.dnklhrzmnn.herbsremixer.nav.Navigator
import com.dnklhrzmnn.herbsremixer.theme.RemixerTheme
import com.dnklhrzmnn.herbsremixer.ui.failureText
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowToast

/**
 * RC9: a refusal reaches the toast in the phone's language and never as the binding's "reason=" text: Add on a folder
 * with no audio, Undo when the selection changed, and a refusal the core words itself (its text, nothing added).
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class ImportErrorTextTest {
    @get:Rule val compose = createComposeRule()
    private val res get() = ApplicationProvider.getApplicationContext<android.content.Context>().resources

    private fun addEmptyFolder(): String? {
        // Not the stand-in's proxy: it would wrap the core's (checked) exception.
        val backend = object : BackendInterface by ImportWorkTest.Core().backend {
            override fun add(uris: List<String>, way: AddWay): List<AddedItem> =
                throw BackendException.Invalid(InvalidCode.NoAudioInFolder, "No audio files in that folder")
        }
        val owner = object : ActivityResultRegistryOwner {
            override val activityResultRegistry = object : ActivityResultRegistry() {
                override fun <I, O> onLaunch(code: Int, contract: ActivityResultContract<I, O>, input: I, options: ActivityOptionsCompat?) {
                    dispatchResult(code, listOf(Uri.parse("content://test/Empty/x.mp3")))
                }
            }
        }
        val nav = object : Navigator {
            override fun open(dest: Dest) = Unit
            override fun back() = Unit
        }
        compose.setContent {
            CompositionLocalProvider(LocalActivityResultRegistryOwner provides owner) {
                RemixerTheme(dark = false) { ImportScreen(nav, ImportWork(backend)) }
            }
        }
        compose.onNodeWithContentDescription(res.getString(R.string.import_way_tracks), substring = true).performClick()
        compose.waitUntil(5_000) {
            shadowOf(Looper.getMainLooper()).idle()
            ShadowToast.getTextOfLatestToast() != null
        }
        return ShadowToast.getTextOfLatestToast()
    }

    /** Undo after Remove, once the picked folder holds one song fewer: the selection changed. */
    private fun undoAfterChange(): Throwable {
        val core = ImportWorkTest.Core()
        val work = ImportWork(core.backend)
        work.add(listOf("content://test/Album"), AddWay.BATCH).getOrThrow()
        work.remove(work.added().single()).getOrThrow()
        core.folders = listOf(1, 2)
        return work.undoRemove().exceptionOrNull() ?: error("Undo worked")
    }

    @Test fun englishSaysTheCauseWithoutReason() {
        assertEquals("Couldn't add: No audio files in that folder", addEmptyFolder())
        assertEquals("Only 3 tracks found: add the other 2 split points by hand",
            failureText(BackendException.Invalid(InvalidCode.TracksMissing(3u, 2u), "x"), res))
        assertEquals("that was undone already",
            failureText(BackendException.Invalid(InvalidCode.Other, "that was undone already"), res))
        assertEquals("The files in this selection changed, so Undo couldn't put them back.", failureText(undoAfterChange(), res))
    }

    @Config(qualifiers = "es")
    @Test fun spanishSaysTheCauseInSpanish() {
        assertEquals("No se pudo añadir: No hay archivos de audio en esa carpeta", addEmptyFolder())
        assertEquals("Solo se encontraron 3 pistas: añade a mano los otros 2 puntos de corte",
            failureText(BackendException.Invalid(InvalidCode.TracksMissing(3u, 2u), "x"), res))
        assertEquals("Los archivos de esta selección cambiaron, así que Deshacer no pudo devolverlos.",
            failureText(undoAfterChange(), res))
    }
}
