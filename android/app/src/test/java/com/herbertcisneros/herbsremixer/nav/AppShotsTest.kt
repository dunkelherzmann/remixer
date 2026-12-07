package com.herbertcisneros.herbsremixer.nav

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import com.dropbox.differ.SimpleImageComparator
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureScreenRoboImage
import com.herbertcisneros.herbsremixer.theme.RemixerTheme
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/**
 * The app's frame on the Mac (Robolectric), with Roborazzi's pictures in src/test/screenshots/: the screen pieces
 * copy this pattern (a Pixel 8 sized phone, light and dark). Beside each NAME.png the test writes
 * NAME.controls.json (each control's role, label or text, and its place and size in dp), from which the Designer
 * judges spacing; the lists are output only (rewritten on every run, compared by no test). Record with
 * ./gradlew :app:recordRoborazziDebug, compare with :app:verifyRoborazziDebug.
 *
 * The pictures are recorded on the Mac and compared on the Linux worker (scripts/check.sh), whose fonts and graphics
 * libraries can round a few anti-aliased pixels one colour level apart (47 of 3.4 million in bar-tooltip-dark,
 * 2026-12-07). [SAME] allows each pixel that small a difference and no more: a pixel further off fails the picture.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "w411dp-h914dp-xxhdpi")
class AppShotsTest {
    @get:Rule val compose = createComposeRule()

    private companion object {
        /** Roborazzi 1.81's own default, written out so that an update can't change it unseen: a pixel may be off by
         *  0.007 of the colour range (under two levels of 255), and no pixel may be further off. */
        val SAME = RoborazziOptions(
            compareOptions = RoborazziOptions.CompareOptions(
                changeThreshold = 0f,
                imageComparator = SimpleImageComparator(maxDistance = 0.007f),
            ),
        )
    }

    private fun open(dark: Boolean) {
        compose.setContent { RemixerTheme(dark = dark) { RemixerApp() } }
        compose.onNodeWithText("Queue").performClick()
        compose.onNodeWithText("Import").performClick()
        compose.onAllNodesWithText("Import").assertCountEquals(2)   // the bar's label and the screen
    }

    @OptIn(ExperimentalRoborazziApi::class)
    private fun shot(name: String) {
        compose.waitForIdle()
        captureScreenRoboImage("src/test/screenshots/$name.png", roborazziOptions = SAME)
        File("src/test/screenshots/$name.controls.json").writeText(controls())
    }

    /** Every control and text on screen, with its place and size in dp, from the semantics tree. */
    private fun controls(): String {
        val density = RuntimeEnvironment.getApplication().resources.displayMetrics.density
        val out = JSONArray()
        fun walk(n: SemanticsNode) {
            val c = n.config
            val label = c.getOrNull(SemanticsProperties.ContentDescription)?.joinToString(" ")
            val text = c.getOrNull(SemanticsProperties.Text)?.joinToString(" ") { it.text }?.ifEmpty { null }
            val role = c.getOrNull(SemanticsProperties.Role)?.toString()
            val acts = c.contains(SemanticsActions.OnClick)
            if (label != null || text != null || role != null || acts) {
                // On the screen, not in its own window: a tooltip is a popup window of its own.
                val at = n.positionOnScreen
                val size = n.size
                out.put(JSONObject().apply {
                    put("role", role ?: if (acts) "Clickable" else "Text")
                    label?.let { put("label", it) }
                    text?.let { put("text", it) }
                    c.getOrNull(SemanticsProperties.Selected)?.let { put("selected", it) }
                    c.getOrNull(SemanticsActions.OnLongClick)?.let { put("longPress", true) }
                    put("x", Math.round(at.x / density)); put("y", Math.round(at.y / density))
                    put("w", Math.round(size.width / density)); put("h", Math.round(size.height / density))
                })
            }
            n.children.forEach { walk(it) }
        }
        compose.onAllNodes(isRoot()).fetchSemanticsNodes().forEach { walk(it) }
        return out.toString(1) + "\n"
    }

    @Test fun frameLight() { open(dark = false); shot("frame") }

    @Test fun frameDark() { open(dark = true); shot("frame-dark") }

    /** A long press on Queue in the bar shows its tooltip: its name, then what it holds. */
    private fun queueTip(dark: Boolean, name: String) {
        open(dark)
        compose.onNodeWithText("Queue").performTouchInput { longClick() }
        compose.onNodeWithText("The jobs at work and those waiting for you").assertExists()
        shot(name)
    }

    @Test fun barTooltipLight() = queueTip(dark = false, name = "bar-tooltip")

    @Test fun barTooltipDark() = queueTip(dark = true, name = "bar-tooltip-dark")
}
