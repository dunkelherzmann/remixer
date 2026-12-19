package com.dnklhrzmnn.herbsremixer.ui.settings

import com.dnklhrzmnn.herbsremixer.core.BackendInterface
import com.dnklhrzmnn.herbsremixer.core.Settings
import com.dnklhrzmnn.herbsremixer.core.defaultSettings
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.lang.reflect.Proxy
import java.util.Locale

/** SettingsWork on a stand-in for the core's Backend: read, save, the cache; failures returned; and the words each
 *  value is shown in. */
class SettingsWorkTest {
    private var saved: Settings? = null
    private var cache = 214_000_000L
    private var fail: String? = null
    private val start = Settings(
        com.dnklhrzmnn.herbsremixer.core.Language.FOLLOW_PHONE, "Music", "Artist/Album (Year)/NN Title", false,
        com.dnklhrzmnn.herbsremixer.core.Id3Version.V24, com.dnklhrzmnn.herbsremixer.core.CoverSize.PX500,
        false, true, 300u, -50, 1500u, true, 85u, 10u, 60u, false, null, false, false,
    )
    private val backend: BackendInterface = Proxy.newProxyInstance(
        BackendInterface::class.java.classLoader, arrayOf(BackendInterface::class.java),
    ) { _, m, args ->
        val name = m.name.substringBefore('-')
        fail?.let { if (name != "settings" && name != "cacheBytes") throw IllegalStateException(it) }
        when (name) {
            "settings" -> saved ?: start
            "setSettings" -> { saved = args[0] as Settings; Unit }
            "cacheBytes" -> cache
            "clearCache" -> { cache = 0; Unit }
            else -> throw UnsupportedOperationException(m.name)
        }
    } as BackendInterface

    @Test fun savesAndReadsBack() {
        val w = SettingsWork(backend)
        assertTrue(w.save(w.settings().copy(wifiOnly = true)).isSuccess)
        assertTrue(w.settings().wifiOnly)
    }

    @Test fun clearsTheCache() {
        val w = SettingsWork(backend)
        assertEquals(214_000_000L, w.cacheBytes())
        assertTrue(w.clearCache().isSuccess)
        assertEquals(0L, w.cacheBytes())
    }

    @Test fun failuresComeBack() {
        fail = "Padding must be between 0 and 5 s"
        val w = SettingsWork(backend)
        assertEquals(fail, w.save(start).exceptionOrNull()?.message)
        assertFalse(w.clearCache().isSuccess)
    }

    @Test fun folderNames() {
        assertEquals("Music", folderName("Music"))
        assertEquals("Music/Rips", folderName("content://com.android.externalstorage.documents/tree/primary%3AMusic%2FRips"))
        assertEquals("/", folderName("content://com.android.externalstorage.documents/tree/primary%3A"))
        assertEquals("1234-ABCD: Music", folderName("content://com.android.externalstorage.documents/tree/1234-ABCD%3AMusic"))
        assertEquals(
            "Music",
            folderName("content://com.android.externalstorage.documents/tree/primary%3AMusic/document/primary%3AMusic"),
        )
    }

    @Test fun numbers() {
        assertEquals("0.3", seconds(300, Locale.ENGLISH))
        assertEquals("1,5", seconds(1500, Locale.forLanguageTag("es")))
        assertEquals("−50", decibels(-50))
        assertEquals(214L, megabytes(214_000_000))
        assertEquals(12L, megabytes(12_400_000))
        assertEquals(1L, megabytes(10))
        assertEquals(0L, megabytes(0))
    }

    @Test fun namingAndKeyChecks() {
        assertNull(namingProblem("Artist/Album (Year)/NN Title"))
        assertEquals(NamingProblem.NoTitle, namingProblem("Artist/Album"))
        assertEquals(NamingProblem.Outside, namingProblem("/Artist/Title"))
        assertEquals(NamingProblem.Outside, namingProblem("../Title"))
        assertTrue(keyIsValid("Ab12cD"))
        assertFalse(keyIsValid("ab 12"))
        assertFalse(keyIsValid(""))
    }

    @Test fun theDefaultsAreTheSpecs() {
        // Guarded where the core's library loads; the JVM tests run without it.
        val d = runCatching { defaultSettings() }.getOrNull() ?: return
        assertEquals(start, d)
    }
}
