package com.herbertcisneros.herbsremixer.nav

import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import com.github.takahirom.roborazzi.captureRoboImage
import com.herbertcisneros.herbsremixer.theme.RemixerTheme
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * The app's frame on the Mac (Robolectric), with Roborazzi's pictures in src/test/screenshots/: the screen pieces
 * copy this pattern (a Pixel 8 sized phone, light and dark). Record with ./gradlew :app:recordRoborazziDebug,
 * compare with :app:verifyRoborazziDebug.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "w411dp-h914dp-xxhdpi")
class AppShotsTest {
    @get:Rule val compose = createComposeRule()

    private fun frame(dark: Boolean, name: String) {
        compose.setContent { RemixerTheme(dark = dark) { RemixerApp() } }
        compose.onNodeWithText("Queue").performClick()
        compose.onNodeWithText("Import").performClick()
        compose.onAllNodesWithText("Import").assertCountEquals(2)   // the bar's label and the screen
        compose.onRoot().captureRoboImage("src/test/screenshots/$name.png")
    }

    @Test fun frameLight() = frame(dark = false, name = "frame")

    @Test fun frameDark() = frame(dark = true, name = "frame-dark")
}
