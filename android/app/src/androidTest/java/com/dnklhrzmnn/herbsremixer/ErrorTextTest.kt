package com.dnklhrzmnn.herbsremixer

import android.content.res.Configuration
import android.content.res.Resources
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.dnklhrzmnn.herbsremixer.core.AddWay
import com.dnklhrzmnn.herbsremixer.core.BackendException
import com.dnklhrzmnn.herbsremixer.core.InvalidCode
import com.dnklhrzmnn.herbsremixer.ui.failureText
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink
import java.io.File
import java.util.Locale
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test
import org.junit.runner.RunWith

/**
 * RC9 on the device: the real core refuses an empty folder with a code across the binding, and the note reads in the
 * phone's language, English and Spanish, never with "reason=".
 */
@RunWith(AndroidJUnit4::class)
class ErrorTextTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val work = File(context.cacheDir, "rc9-errors")

    @After fun tidy() { work.deleteRecursively() }

    private fun resIn(language: String): Resources {
        val config = Configuration(context.resources.configuration).apply { setLocale(Locale.forLanguageTag(language)) }
        return context.createConfigurationContext(config).resources
    }

    @Test fun anEmptyFolderIsSaidInThePhonesLanguage() {
        work.deleteRecursively()
        val empty = File(work, "in/Empty").apply { mkdirs() }
        val backend = CoreLink.real(context, File(work, "core"))
        val e = runCatching { backend.add(listOf("file://" + empty.path), AddWay.BATCH) }.exceptionOrNull()
        assertEquals(InvalidCode.NoAudioInFolder, (e as BackendException.Invalid).code)
        val en = resIn("en")
        val es = resIn("es")
        assertEquals("Couldn't add: No audio files in that folder",
            en.getString(R.string.import_failed, failureText(e, en)))
        assertEquals("No se pudo añadir: No hay archivos de audio en esa carpeta",
            es.getString(R.string.import_failed, failureText(e, es)))
        assertFalse(failureText(e, es).contains("reason="))
    }
}
