package com.dnklhrzmnn.herbsremixer.ui.menu

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.hasScrollAction
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeUp
import androidx.compose.ui.unit.Density
import com.dropbox.differ.SimpleImageComparator
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureScreenRoboImage
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.core.Done
import com.dnklhrzmnn.herbsremixer.ui.queue.BulkChoice
import com.dnklhrzmnn.herbsremixer.ui.job.shell.offersOriginals
import com.dnklhrzmnn.herbsremixer.nav.BottomBar
import com.dnklhrzmnn.herbsremixer.nav.Dest
import com.dnklhrzmnn.herbsremixer.theme.RemixerTheme
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/**
 * ☰ Menu, Quit with jobs left (design/menu.png), About (design/about.png), Help and the crash
 * offer: what each says, Cancel first, the taps passed on; pictures light and dark with NAME.controls.json beside.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "w411dp-h914dp-xxhdpi")
class MenuShellTest {
    @get:Rule val compose = createComposeRule()

    private companion object {
        val SAME = RoborazziOptions(
            compareOptions = RoborazziOptions.CompareOptions(
                changeThreshold = 0f,
                imageComparator = SimpleImageComparator(maxDistance = 0.007f),
            ),
        )
    }

    // One setContent a test (the rule allows no more); later scenes swap what it draws.
    private var scene by mutableStateOf<@Composable () -> Unit>({})
    private var dark by mutableStateOf(false)
    private var font by mutableStateOf(1f)
    private var started = false

    private fun show(dark: Boolean = false, font: Float = 1f, content: @Composable () -> Unit) {
        this.dark = dark; this.font = font; scene = content
        if (started) return
        started = true
        compose.setContent {
            val d = LocalDensity.current
            CompositionLocalProvider(LocalDensity provides Density(d.density, this.font)) {
                RemixerTheme(dark = this.dark) {
                    Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background)) { scene() }
                }
            }
        }
    }

    /** The sheet over the screen, above the bar, where Menu is the one selected and Queue keeps its count. */
    private fun menu(dark: Boolean = false, font: Float = 1f, picked: MutableList<MenuItem> = mutableListOf()) = show(dark, font) {
        Column(Modifier.fillMaxSize()) {
            Box(Modifier.weight(1f).fillMaxWidth()) { MenuSheet(onItem = { picked += it }, onDismiss = {}) }
            BottomBar(Dest.Queue, 2, 6, onTab = {}, onMenu = {}, menuOpen = true)
        }
    }

    @OptIn(ExperimentalRoborazziApi::class)
    private fun shot(name: String) {
        compose.waitForIdle()
        captureScreenRoboImage("src/test/screenshots/$name.png", roborazziOptions = SAME)
        File("src/test/screenshots/$name.controls.json").writeText(controls())
    }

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
                val at = n.positionOnScreen
                out.put(JSONObject().apply {
                    put("role", role ?: if (acts) "Clickable" else "Text")
                    label?.let { put("label", it) }
                    text?.let { put("text", it) }
                    put("x", Math.round(at.x / density)); put("y", Math.round(at.y / density))
                    put("w", Math.round(n.size.width / density)); put("h", Math.round(n.size.height / density))
                })
            }
            n.children.forEach { walk(it) }
        }
        compose.onAllNodes(isRoot()).fetchSemanticsNodes().forEach { walk(it) }
        return out.toString(1) + "\n"
    }

    private fun text(s: String) = compose.onNodeWithText(s, useUnmergedTree = true)

    // --- What it says and does ----------------------------------------------------------------------------------

    @Test fun theMenuHoldsItsFourItemsInOrderAndPassesTheTapOn() {
        val picked = mutableListOf<MenuItem>()
        menu(picked = picked)
        val words = listOf("Settings", "Help", "About Herb's Remixer", "Quit Herb's Remixer")
        val ys = words.map { text(it).fetchSemanticsNode().positionInRoot.y }
        assertEquals(ys.sorted(), ys)
        compose.onAllNodesWithText("Menu", useUnmergedTree = true).assertCountEquals(2) // the sheet's title, the bar's item
        words.forEach { text(it).performClick() }
        assertEquals(MenuItem.entries.toList(), picked)
    }

    @Test fun quitCountsTheJobsLeftAndPutsCancelFirst() {
        var did = ""
        show { QuitQuestion(JobsLeft(5, 2), onCancel = { did = "cancel" }, onQuit = { did = "quit" }) }
        text("Quit with 5 jobs left?").assertExists()
        text("2 of them wait for you. The queue stops and the notification goes. The jobs wait, as they are, until you open Herb's Remixer again.").assertExists()
        assertTrue(text("Cancel").fetchSemanticsNode().positionInRoot.x < text("Quit").fetchSemanticsNode().positionInRoot.x)
        text("Cancel").performClick(); assertEquals("cancel", did)
        text("Quit").performClick(); assertEquals("quit", did)
    }

    @Test fun quitWithOnlyOneWaitingJobUsesTheSingular() {
        show { QuitQuestion(JobsLeft(1, 1), onCancel = {}, onQuit = {}) }
        text("Quit with 1 job left?").assertExists()
        compose.onNodeWithText("It waits for you.", substring = true).assertExists()
    }

    @Test fun quitWithNoneWaitingSaysOnlyWhatHappens() {
        show { QuitQuestion(JobsLeft(1, 0), onCancel = {}, onQuit = {}) }
        text("Quit with 1 job left?").assertExists()
        text("The queue stops and the notification goes. The jobs wait, as they are, until you open Herb's Remixer again.").assertExists()
    }

    @Test fun quitStillAsksWhenTheJobsCantBeCounted() {
        show { QuitQuestion(null, onCancel = {}, onQuit = {}) }
        text("Quit Herb's Remixer?").assertExists()
        text("Cancel").assertExists()
    }

    @Test fun aboutSaysNameVersionLineAuthorAndLinkWithOneClose() {
        var did = ""
        show { AboutDialog("1.2.3", "10203", onLink = { did = "link" }, onClose = { did = "close" }) }
        listOf("Herb's Remixer", "Version 1.2.3 (10203)", "Long recordings into tagged tracks.", "By dunkelherzmann").forEach { text(it).assertExists() }
        text("github.com/dunkelherzmann/remixer").performClick(); assertEquals("link", did)
        text("Close").performClick(); assertEquals("close", did)
    }

    @Test fun helpIsHelpMd() {
        val res = RuntimeEnvironment.getApplication().getString(R.string.menu_help_text)
        // Android folds runs of spaces in a resource; what Help draws (its blocks) must be the same.
        assertEquals(helpBlocks(File("../../HELP.md").readText()), helpBlocks(res))
        show { HelpScreen(onBack = {}) }
        text("Help").assertExists()
        text("Add files").assertExists()
    }

    @Test fun theCrashOfferPutsNotNowFirst() {
        var did = ""
        show { CrashOffer(onLater = { did = "later" }, onShare = { did = "share" }) }
        text("Herb's Remixer closed unexpectedly").assertExists()
        assertTrue(text("Not Now").fetchSemanticsNode().positionInRoot.x < text("Share…").fetchSemanticsNode().positionInRoot.x)
        text("Not Now").performClick(); assertEquals("later", did)
        text("Share…").performClick(); assertEquals("share", did)
    }

    // --- Pictures -----------------------------------------------------------------------------------------------

    @Test fun pictures() {
        for (dark in listOf(false, true)) {
            val s = if (dark) "-dark" else ""
            menu(dark); shot("menu$s")
        }
    }

    @Config(qualifiers = "es-w411dp-h914dp-xxhdpi", fontScale = 1.3f)
    @Test fun darkLargeDialogs() {
        show(true) { CrashOffer({}, {}) }; shot("menu-crash-dark-es-font130")
    }

    @Test fun onlySuccessfulAudioCopiesAndSplitsOfferRemoval() {
        assertTrue(offersOriginals(Done.Split(2u)))
        assertTrue(offersOriginals(Done.TaggedAsCopies(1u)))
        assertTrue(!offersOriginals(Done.TaggedInPlace(1u)))
        assertTrue(!offersOriginals(Done.TracklistOnly(2u)))
    }

    private val sources = mapOf(1 to "Side A.wav\nMusic/Tapes", 2 to "Side B.wav\nMusic/Tapes")

    @Test fun originalsOnlyDeletesReviewedFiles() {
        var answer = emptySet<Int>()
        show { BulkChoice(sources, true, false, {}, { answer = it }) }
        compose.onNodeWithText("Select all").performClick()
        compose.onNodeWithText("Deselect all").performClick()
        compose.onNodeWithText(sources.getValue(1)).performClick()
        compose.onNodeWithText("Deselect all").performClick()
        assertEquals(emptySet<Int>(), answer)
        compose.onNodeWithText(sources.getValue(2)).performClick()
        compose.onNodeWithText("Review selection (1)").performClick()
        compose.onNodeWithText(sources.getValue(1)).assertDoesNotExist()
        assertEquals(emptySet<Int>(), answer)
        compose.onNodeWithText("Delete permanently (1)").assertIsNotEnabled().performClick()
        assertEquals(emptySet<Int>(), answer)
        compose.waitForIdle()
        compose.mainClock.advanceTimeBy(700)
        compose.onNodeWithText("Delete permanently (1)").performClick()
        assertEquals(setOf(2), answer)
    }

    @Config(qualifiers = "es-w411dp-h914dp-xxhdpi", fontScale = 1.3f)
    @Test fun picturesBulkLargeText() {
        for (originals in listOf(true, false)) {
            val labels = if (originals) sources else mapOf(1 to "Kind of Blue\nMiles Davis · 2 caras", 2 to "Rumours\nFleetwood Mac")
            for (confirm in listOf(false, true)) {
                val name = when {
                    originals && confirm -> "originals-confirm"
                    originals -> "originals"
                    confirm -> "queue-confirm"
                    else -> "queue-select"
                }
                show(dark = true) {
                    androidx.compose.runtime.key(name) {
                        BulkChoice(labels, originals, false, {}, {}, labels.keys, confirm)
                    }
                }
                shot("$name-dark-es-font130")
            }
        }
    }

    @Test fun picturesOriginals() {
        for (dark in listOf(false, true)) {
            val suffix = if (dark) "-dark" else ""
            show(dark) { BulkChoice(sources, true, false, {}, {}) }
            shot("originals$suffix")
            show(dark) { BulkChoice(sources, true, false, {}, {}, sources.keys, true) }
            shot("originals-confirm$suffix")
        }
    }

    @Test fun originalRequiresExplicitAction() {
        val answers = mutableListOf<String>()
        show { BulkChoice(mapOf(1 to "Side A.wav"), true, false, { answers += "keep" }, { answers += "delete" }) }
        shot("original")
        compose.onNodeWithText("Delete original permanently").assertDoesNotExist()
        compose.onNodeWithText("Side A.wav").performClick()
        assertEquals(emptyList<String>(), answers)
        compose.onNodeWithText("Review selection (1)").performClick()
        compose.onNodeWithText("Delete original permanently").assertExists()
        assertEquals(emptyList<String>(), answers)
        compose.onNodeWithText("Keep original").performClick()
        assertEquals(listOf("keep"), answers)
    }

    @Test fun originalConfirmedAfterReview() {
        var deleted = emptySet<Int>()
        show { BulkChoice(mapOf(1 to "Side A.wav"), true, false, {}, { deleted = it }) }
        compose.onNodeWithText("Side A.wav").performClick()
        compose.onNodeWithText("Review selection (1)").performClick()
        assertEquals(emptySet<Int>(), deleted)
        compose.waitForIdle()
        compose.mainClock.advanceTimeBy(700)
        compose.onNodeWithText("Delete original permanently").performClick()
        assertEquals(setOf(1), deleted)
    }

    @Config(qualifiers = "es-w411dp-h914dp-xxhdpi", fontScale = 1.3f)
    @Test fun originalLargeDark() {
        show(true) { BulkChoice(mapOf(1 to "Concierto en directo, primera cara.wav"), true, false, {}, {}) }
        shot("original-dark-es-font130")
    }

    @Test fun picturesQuit() {
        for (dark in listOf(false, true)) {
            show(dark) { QuitQuestion(JobsLeft(5, 2), {}, {}) }; shot("menu-quit${if (dark) "-dark" else ""}")
        }
    }

    @Test fun picturesAbout() {
        for (dark in listOf(false, true)) {
            show(dark) { AboutDialog("1.2.3", "10203", {}, {}) }; shot("about${if (dark) "-dark" else ""}")
        }
    }

    @Test fun picturesHelpCrash() {
        for (dark in listOf(false, true)) {
            val s = if (dark) "-dark" else ""
            show(dark) { HelpScreen {} }; shot("menu-help$s")
            show(dark) { CrashOffer({}, {}) }; shot("menu-crash$s")
        }
    }

    // The phone's own font size, so the dialogs' windows grow too (a LocalDensity reaches no dialog window).
    @Config(qualifiers = "es-w411dp-h914dp-xxhdpi", fontScale = 1.3f)
    @Test fun picturesSpanishLargeText() {
        // The test's own root keeps fontScale 1 under @Config; the dialogs' windows take @Config's 1.3.
        menu(font = 1.3f); shot("menu-es-font130")
        show { AboutDialog("1.2.3", "10203", {}, {}) }; shot("about-es-font130")
    }

    /** The dialogs and Help at 130% in Spanish, the longest words; Help also scrolled to its end. */
    @Config(qualifiers = "es-w411dp-h914dp-xxhdpi", fontScale = 1.3f)
    @Test fun picturesSpanishLargeTextDialogs() {
        show { QuitQuestion(JobsLeft(5, 2), {}, {}) }; shot("menu-quit-es-font130")
        show { CrashOffer({}, {}) }; shot("menu-crash-es-font130")
        show { HelpScreen {} }; shot("menu-help-es-font130")
        // To the very end, the space under the last line included.
        compose.onNode(hasScrollAction()).performTouchInput { repeat(4) { swipeUp() } }
        shot("menu-help-end-es-font130")
    }
}
