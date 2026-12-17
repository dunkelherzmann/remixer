package com.dnklhrzmnn.herbsremixer

import android.content.Intent
import android.content.pm.PackageManager
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Android's own lists name the app "Remixer", the short name (spec, Two names): Settings ▸ Apps and notifications
 * read the application's label, the launcher and the Share sheet the activity's.
 */
@RunWith(AndroidJUnit4::class)
class LabelTest {
    @Test fun androidListsShowTheShortName() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val pm = context.packageManager
        val app = pm.getApplicationInfo(context.packageName, 0)
        assertEquals("Settings ▸ Apps", "Remixer", app.loadLabel(pm).toString())
        val share = Intent(Intent.ACTION_SEND).setType("audio/mpeg").setPackage(context.packageName)
        val target = pm.queryIntentActivities(share, PackageManager.MATCH_DEFAULT_ONLY).single()
        assertEquals("Share sheet", "Remixer", target.loadLabel(pm).toString())
    }
}
