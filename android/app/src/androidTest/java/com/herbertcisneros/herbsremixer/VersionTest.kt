package com.herbertcisneros.herbsremixer

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.herbertcisneros.herbsremixer.core.coreVersion
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/** The APK and the Rust core it carries are the same version, scripts/version.sh's answer at build time. */
@RunWith(AndroidJUnit4::class)
class VersionTest {
    @Test fun apkAndCoreMatchVersionSh() {
        val expected = InstrumentationRegistry.getArguments().getString("expectedVersion")
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val apk = context.packageManager.getPackageInfo(context.packageName, 0).versionName
        assertEquals(expected, apk)
        assertEquals(expected, coreVersion())
    }
}
