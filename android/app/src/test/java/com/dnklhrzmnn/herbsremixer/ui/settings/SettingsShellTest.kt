package com.dnklhrzmnn.herbsremixer.ui.settings

import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.unit.Density
import com.dropbox.differ.SimpleImageComparator
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureScreenRoboImage
import com.dnklhrzmnn.herbsremixer.core.CoverSize
import com.dnklhrzmnn.herbsremixer.core.Id3Version
import com.dnklhrzmnn.herbsremixer.core.Language
import com.dnklhrzmnn.herbsremixer.core.Settings
import com.dnklhrzmnn.herbsremixer.theme.RemixerTheme
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/**
 * Settings (R29) on design/settings.png: every setting with its default, the switches, a sheet for each other setting,
 * click removal and Clear Cache… asking first, the AcoustID key never shown. Pictures as AppShotsTest takes them,
 * light and dark, with NAME.controls.json beside each.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "w411dp-h914dp-xxhdpi")
class SettingsShellTest {
    @get:Rule val compose = createComposeRule()

    private companion object {
        val SAME = RoborazziOptions(
            compareOptions = RoborazziOptions.CompareOptions(
                changeThreshold = 0f,
                imageComparator = SimpleImageComparator(maxDistance = 0.007f),
            ),
        )
        /** The core's defaults (core/src/model/settings.rs), as design/settings.png shows them. */
        val DEFAULTS = Settings(
            Language.FOLLOW_PHONE, "Music", "Artist/Album (Year)/NN Title", false, Id3Version.V24, CoverSize.PX500,
            false, true, 300u, -50, 1500u, true, 85u, 10u, 60u, false, null, false, false,
        )
        const val CACHE = 214_000_000L
    }

    private class Calls(start: Settings) : SettingsActions {
        val log = mutableListOf<String>()
        var settings by mutableStateOf(start)
        var cache by mutableStateOf(CACHE)
        override fun save(settings: Settings): Boolean { this.settings = settings; log += "save"; return true }
        override fun pickFolder() { log += "folder" }
        override fun clearCache() { cache = 0; log += "clear" }
        override fun back() { log += "back" }
    }

    private fun open(
        start: Settings = DEFAULTS, dark: Boolean = false, font: Float = 1f,
        sheet: SettingsSheet? = null, ask: SettingsAsk? = null, end: Boolean = false, phone: String = "English",
    ): Calls {
        val calls = Calls(start)
        compose.setContent {
            val d = LocalDensity.current
            CompositionLocalProvider(LocalDensity provides Density(d.density, font)) {
                RemixerTheme(dark = dark) {
                    SettingsShell(calls.settings, calls.cache, phone, calls, sheetOpen = sheet, asking = ask, scrolledToEnd = end)
                }
            }
        }
        return calls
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
                    c.getOrNull(SemanticsActions.OnLongClick)?.let { put("longPress", true) }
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
    private fun row(s: String) = compose.onNodeWithText(s, substring = true).performScrollTo()

    // --- What it says -------------------------------------------------------------------------------------------

    @Test fun everySettingShowsItsDefault() {
        open()
        listOf(
            "Follow the phone (English)", "Files", "Music", "Artist/Album (Year)/NN Title", "Tagged as copies; the originals stay",
            "ID3v2.4", "Cover Art", "500 px", "Also as a file in the album folder", "Splitting", "At the start and end of each track",
            "0.3 s of silence kept", "\u221250 dB", "1.5 s", "Matching", "Score above 85, and 10 ahead of the next",
            "60: below it a track stays Unmatched", "Vinyl", "Re-encodes split MP3s only", "Lookups",
            "Lookups wait while on mobile data", "214 MB of releases and covers", "AcoustID", "None: the app's own key",
        ).forEach { compose.onNodeWithText(it, useUnmergedTree = true).performScrollTo().assertExists() }
    }

    @Test fun switchesShowTheirDefaults() {
        open()
        row("Save cover.jpg").assertIsOff()
        row("Trim silence").assertIsOn()
        row("Click removal").assertIsOff()
        row("Only on Wi-Fi").assertIsOff()
        row("Look up lyrics on LRCLIB").assertIsOff()
    }

    @Test fun theLyricsLookupSaysWhatGoesToLrclibAndSavesAtOnce() {
        val calls = open()
        text("Sends each track's title, artist, album and length to lrclib.net, never the audio. Lyrics a file already has are kept. Off until you turn it on.")
            .performScrollTo().assertExists()
        row("Look up lyrics on LRCLIB").performClick()
        assertEquals(true, calls.settings.lyricsLookup)
        row("Look up lyrics on LRCLIB").assertIsOn()
    }

    @Test fun aPickedFolderShowsItsPath() {
        open(DEFAULTS.copy(outputFolder = "content://com.android.externalstorage.documents/tree/primary%3AMusic%2FRips"))
        text("Music/Rips").assertExists()
    }

    @Test fun anOwnKeyIsNeverShown() {
        open(DEFAULTS.copy(acoustidApiKey = "Secret123"))
        text("Your own key").performScrollTo().assertExists()
        compose.onAllNodesWithText("Secret123", substring = true).fetchSemanticsNodes().let { assertEquals(0, it.size) }
    }

    @Test fun anEmptyCacheCantBeCleared() {
        val calls = open()
        calls.cache = 0
        row("Clear Cache…").assertIsNotEnabled()
        text("The cache is empty").assertExists()
    }

    // --- What it does -------------------------------------------------------------------------------------------

    @Test fun aSwitchSavesAtOnce() {
        val calls = open()
        row("Only on Wi-Fi").performClick()
        assertEquals(true, calls.settings.wifiOnly)
        row("Only on Wi-Fi").assertIsOn()
    }

    @Test fun clickRemovalAsksBeforeItTurnsOn() {
        val calls = open()
        row("Click removal").performClick()
        text("Turn on click removal?").assertExists()
        assertEquals(false, calls.settings.clickRemoval)
        compose.onNodeWithText("Cancel").performClick()
        text("Turn on click removal?").assertDoesNotExist()
        assertEquals(false, calls.settings.clickRemoval)
        row("Click removal").performClick()
        compose.onNodeWithText("Turn On").performClick()
        assertEquals(true, calls.settings.clickRemoval)
    }

    @Test fun clickRemovalTurnsOffWithoutAsking() {
        val calls = open(DEFAULTS.copy(clickRemoval = true))
        row("Click removal").performClick()
        text("Turn on click removal?").assertDoesNotExist()
        assertEquals(false, calls.settings.clickRemoval)
    }

    @Test fun clearCacheAsksFirst() {
        val calls = open()
        row("Clear Cache…").performClick()
        text("Clear the cache?").assertExists()
        text("Releases and covers are fetched again when needed.").assertExists()
        compose.onNodeWithText("Clear Cache").performClick()
        assertEquals(listOf("clear"), calls.log)
        text("The cache is empty").assertExists()
    }

    @Test fun outputFolderOpensThePicker() {
        val calls = open()
        row("Output folder").performClick()
        assertEquals(listOf("folder"), calls.log)
    }

    @Test fun backGoesBack() {
        val calls = open()
        compose.onNodeWithContentDescription("Back").performClick()
        assertEquals(listOf("back"), calls.log)
    }

    @Test fun aChoiceSavesAndCloses() {
        val calls = open()
        row("Cover art size").performClick()
        compose.onNodeWithText("1200 px").performClick()
        assertEquals(CoverSize.PX1200, calls.settings.coverSize)
        compose.onAllNodesWithText("Original size").fetchSemanticsNodes().let { assertEquals(0, it.size) }
    }

    @Test fun singleTracksCanBeTaggedInPlace() {
        val calls = open()
        row("Single tracks").performClick()
        compose.onNodeWithText("Replace the original tags permanently").performClick()
        assertEquals(true, calls.settings.tagInPlace)
    }

    @Test fun bestMatchWordsOpenItsLevelAndTheSwitchTurnsItOff() {
        val calls = open()
        row("Score above 85, and 10 ahead of the next").performClick()
        text("Score above").assertExists()
        text("85").assertExists()
        text("Ahead of the next by").assertExists()
        text("10").assertExists()
        // Each slider carries its name for TalkBack.
        compose.onNodeWithContentDescription("Score above").assertExists()
        compose.onNodeWithText("Cancel").performClick()
        assertEquals(true, calls.settings.autoBestMatch)
        compose.onNodeWithContentDescription("Use the best match automatically").performScrollTo().assertIsOn().performClick()
        assertEquals(false, calls.settings.autoBestMatch)
    }

    @Test fun aNamingPatternWithoutTitleCantBeSaved() {
        val calls = open(sheet = SettingsSheet.Naming)
        compose.onNode(hasSetTextAction()).performTextReplacement("Artist/Album")
        text("The pattern needs Title, or every track gets the same name.").assertExists()
        compose.onNodeWithText("Save").assertIsNotEnabled()
        compose.onNode(hasSetTextAction()).performTextReplacement("Artist/NN Title")
        compose.onNodeWithText("Save").performClick()
        assertEquals("Artist/NN Title", calls.settings.fileNaming)
    }

    @Test fun aLineBreakNeverReachesTheNamingPattern() {
        val calls = open(sheet = SettingsSheet.Naming)
        compose.onNode(hasSetTextAction()).performTextReplacement("Artist\nAlbum/NN Title")
        compose.onNodeWithText("Save").performClick()
        assertEquals("ArtistAlbum/NN Title", calls.settings.fileNaming)
    }

    @Test fun theKeyTakesLettersAndDigitsAndCanGoBackToTheAppsKey() {
        val calls = open(sheet = SettingsSheet.ApiKey)
        compose.onNode(hasSetTextAction()).performTextReplacement("bad key!")
        compose.onNodeWithText("Save").assertIsNotEnabled()
        compose.onNode(hasSetTextAction()).performTextReplacement("Ab12")
        compose.onNodeWithText("Save").performClick()
        assertEquals("Ab12", calls.settings.acoustidApiKey)
        row("API key").performClick()
        compose.onNodeWithText("Use the App's Key").performClick()
        assertNull(calls.settings.acoustidApiKey)
    }

    @Test fun aSliderSheetSavesItsValue() {
        val calls = open(sheet = SettingsSheet.MatchThreshold)
        text("60").assertExists()
        compose.onNodeWithText("Save").performClick()
        assertEquals(60.toUByte(), calls.settings.matchThreshold)
        assertEquals(listOf("save"), calls.log)
    }

    // --- Pictures -----------------------------------------------------------------------------------------------

    @Test fun pictureSettings() { open(); shot("settings") }
    @Test fun pictureSettingsDark() { open(dark = true); shot("settings-dark") }
    @Test fun pictureEnd() { open(end = true); shot("settings-end") }
    @Test fun pictureEndDark() { open(dark = true, end = true); shot("settings-end-dark") }
    @Test fun pictureClickRemoval() { open(end = true, ask = SettingsAsk.ClickRemoval); shot("settings-click-removal") }
    @Test fun pictureClickRemovalDark() { open(dark = true, end = true, ask = SettingsAsk.ClickRemoval); shot("settings-click-removal-dark") }
    @Test fun pictureClearCache() { open(end = true, ask = SettingsAsk.ClearCache); shot("settings-clear-cache") }
    @Test fun pictureClearCacheDark() { open(dark = true, end = true, ask = SettingsAsk.ClearCache); shot("settings-clear-cache-dark") }
    @Test fun pictureCoverSize() { open(sheet = SettingsSheet.CoverSize); shot("settings-cover-size") }
    @Test fun pictureCoverSizeDark() { open(dark = true, sheet = SettingsSheet.CoverSize); shot("settings-cover-size-dark") }
    @Test fun pictureBestMatch() { open(sheet = SettingsSheet.BestMatch); shot("settings-best-match") }
    @Test fun pictureBestMatchDark() { open(dark = true, sheet = SettingsSheet.BestMatch); shot("settings-best-match-dark") }
    @Test fun pictureKey() { open(sheet = SettingsSheet.ApiKey); shot("settings-key") }
    @Test fun pictureKeyDark() { open(dark = true, sheet = SettingsSheet.ApiKey); shot("settings-key-dark") }
    private val KEYED = DEFAULTS.copy(acoustidApiKey = "Ab12Cd34Ef")
    private val LONG = DEFAULTS.copy(fileNaming = "Artist/Album (Year)/Disc D/D-NN Artist - Title")
    @Test fun pictureKeyHidden() { open(KEYED, sheet = SettingsSheet.ApiKey); shot("settings-key-hidden") }
    @Test fun pictureKeyHiddenDark() { open(KEYED, dark = true, sheet = SettingsSheet.ApiKey); shot("settings-key-hidden-dark") }
    @Test fun pictureOwnKeyEmptyCache() { val c = open(KEYED, end = true); c.cache = 0; shot("settings-end-own-key") }
    @Test fun pictureOwnKeyEmptyCacheDark() { val c = open(KEYED, dark = true, end = true); c.cache = 0; shot("settings-end-own-key-dark") }
    @Test fun pictureNaming() { open(LONG, sheet = SettingsSheet.Naming); shot("settings-naming") }
    @Test fun pictureNamingDark() { open(LONG, dark = true, sheet = SettingsSheet.Naming); shot("settings-naming-dark") }
    @Test fun picturePadding() { open(sheet = SettingsSheet.Padding); shot("settings-padding") }
    @Test fun picturePaddingDark() { open(dark = true, sheet = SettingsSheet.Padding); shot("settings-padding-dark") }
    @Test fun pictureNamingLargeText() { open(LONG, font = 1.3f, sheet = SettingsSheet.Naming); shot("settings-naming-font130") }
    @Config(qualifiers = "+es") @Test fun pictureSpanish() { open(phone = "Español"); shot("settings-es") }
    @Config(qualifiers = "+es") @Test fun pictureSpanishDark() { open(dark = true, end = true, phone = "Español"); shot("settings-es-end-dark") }
    @Test fun pictureId3() { open(sheet = SettingsSheet.Id3); shot("settings-id3") }
    @Test fun pictureId3Dark() { open(dark = true, sheet = SettingsSheet.Id3); shot("settings-id3-dark") }
    @Test fun pictureThreshold() { open(sheet = SettingsSheet.Threshold); shot("settings-threshold") }
    @Test fun pictureThresholdDark() { open(dark = true, sheet = SettingsSheet.Threshold); shot("settings-threshold-dark") }
    private val NO_TITLE = DEFAULTS.copy(fileNaming = "Artist/Album (Year)/NN")
    @Test fun pictureNamingError() { open(NO_TITLE, sheet = SettingsSheet.Naming); shot("settings-naming-error") }
    @Test fun pictureNamingErrorDark() { open(NO_TITLE, dark = true, sheet = SettingsSheet.Naming); shot("settings-naming-error-dark") }
    @Test fun pictureEndLargeText() { open(font = 1.3f, end = true); shot("settings-end-font130") }
    @Test fun pictureEndLargeTextDark() { open(dark = true, font = 1.3f, end = true); shot("settings-end-font130-dark") }
    @Test fun pictureLargeText() { open(font = 1.3f); shot("settings-font130") }
    @Test fun pictureLargeTextDark() { open(dark = true, font = 1.3f); shot("settings-font130-dark") }
    private val LYRICS = DEFAULTS.copy(lyricsLookup = true)
    @Test fun pictureLyrics() { open(LYRICS, end = true); shot("settings-lyrics") }
    @Test fun pictureLyricsDark() { open(LYRICS, dark = true, end = true); shot("settings-lyrics-dark") }
    @Test fun pictureLyricsLargeText() { open(LYRICS, font = 1.3f, end = true); shot("settings-lyrics-font130") }
}
