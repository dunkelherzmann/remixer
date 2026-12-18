package com.dnklhrzmnn.herbsremixer.ui.importscreen

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import com.dropbox.differ.SimpleImageComparator
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureScreenRoboImage
import com.dnklhrzmnn.herbsremixer.core.AddWay
import com.dnklhrzmnn.herbsremixer.core.AddedItem
import com.dnklhrzmnn.herbsremixer.core.AddedWhat
import com.dnklhrzmnn.herbsremixer.core.Guess
import com.dnklhrzmnn.herbsremixer.core.HintSource
import com.dnklhrzmnn.herbsremixer.core.Hints
import com.dnklhrzmnn.herbsremixer.theme.RemixerTheme
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/**
 * Import (R22) on design/import.png's four items and empty.png: the rows, + Add's sheet, Clear All and Start with
 * their notes, the tooltips and TalkBack labels. Pictures as AppShotsTest takes them, light and dark, with
 * NAME.controls.json beside each for the Designer.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "w411dp-h914dp-xxhdpi")
class ImportShellTest {
    @get:Rule val compose = createComposeRule()

    private companion object {
        /** As AppShotsTest's SAME: each pixel may be off by under two colour levels, no more. */
        val SAME = RoborazziOptions(
            compareOptions = RoborazziOptions.CompareOptions(
                changeThreshold = 0f,
                imageComparator = SimpleImageComparator(maxDistance = 0.007f),
            ),
        )
        fun ms(min: Int, sec: Int): ULong = ((min * 60 + sec) * 1000).toULong()

        fun hints(artist: String? = null, album: String? = null, year: UShort? = null, batch: List<String> = emptyList()) = Hints(
            artist = artist?.let { Guess(it, 80u) }, album = album?.let { Guess(it, 80u) }, year = year, media = null,
            side = null, artistsInBatch = batch, source = if (artist == null && batch.isEmpty()) null else HintSource.FILE_NAME,
        )

        fun item(id: Int, way: AddWay, label: String, what: AddedWhat, ms: ULong, hints: Hints) =
            AddedItem(id.toULong(), way, label, what, ms, hints, List(
                when (what) {
                    is AddedWhat.Batch -> (what.tracks + what.longFiles).toInt()
                    is AddedWhat.Sides -> what.count.toInt()
                    is AddedWhat.Tracks -> what.count.toInt()
                    is AddedWhat.LongFile -> 1
                },
            ) { index ->
                val name = if (index == 0) label else "$index.mp3"
                com.dnklhrzmnn.herbsremixer.core.AudioFile(
                    (id * 100 + index).toULong(), name, name, com.dnklhrzmnn.herbsremixer.core.FileKind.TRACK, ms, hints,
                )
            })

        /** design/import.png: 2 h 5 min in all. */
        val MOCKUP = listOf(
            item(1, AddWay.SPLIT_LONG_FILE, "Fleetwood Mac - Rumours (1977) [Vinyl Rip].mp3", AddedWhat.LongFile,
                ms(39, 54), hints("Fleetwood Mac", "Rumours", 1977u)),
            item(2, AddWay.SPLIT_LONG_FILE, "Kind of Blue / Side A.mp3, Side B.mp3", AddedWhat.Sides(2u),
                ms(45, 44), hints("Miles Davis", "Kind of Blue")),
            item(3, AddWay.BATCH, "Music/To sort", AddedWhat.Batch(23u, 0u, 3u),
                ms(35, 24), hints(batch = listOf("The Beatles", "Queen", "ABBA"))),
            item(4, AddWay.TAG_TRACKS, "track07.mp3", AddedWhat.Tracks(1u), ms(3, 58), hints()),
        )
    }

    /** Records what the screen asked for, and plays the backend's part on the list. */
    private class Calls(start: List<AddedItem>) : ImportActions {
        val log = mutableListOf<String>()
        var items by mutableStateOf(start)
        override fun pick(way: AddWay, folder: Boolean) { log += "pick $way $folder" }
        var fail = false
        override fun remove(item: AddedItem, onRemoved: (() -> Unit) -> Unit) {
            log += "remove ${item.id}"; if (fail) return
            items = items - item
            onRemoved { log += "undo"; items = items + item }
        }
        override fun clearAll(onRemoved: (() -> Unit) -> Unit) {
            log += "clear"; if (fail) return
            val taken = items
            items = emptyList()
            onRemoved { log += "undo"; items = items + taken }
        }
        override fun start(selected: List<ULong>) { log += "start $selected" }
        override fun editTags(selected: List<ULong>) { log += "edit $selected" }
    }

    private fun open(items: List<AddedItem>, dark: Boolean = false, sheet: Boolean = false, font: Float = 1f, menuFor: ULong? = null): Calls {
        val calls = Calls(items)
        compose.setContent {
            val d = LocalDensity.current
            CompositionLocalProvider(LocalDensity provides Density(d.density, font)) {
                RemixerTheme(dark = dark) { ImportShell(calls.items, calls, sheetOpen = sheet, menuOpenFor = menuFor) }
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

    /** As AppShotsTest's: every control and text on screen with its place and size in dp. */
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

    // --- What it says -------------------------------------------------------------------------------------------

    @Test fun lengthsAreWrittenAsTheMockupsDo() {
        assertEquals("3:58", clock(ms(3, 58)))
        assertEquals("39:54", clock(ms(39, 54)))
        assertEquals("1:02:03", clock(ms(62, 3)))
        assertEquals("0:00", clock(0uL))
        assertEquals("0:59", clock(59_499uL))
        assertEquals("1:00", clock(59_500uL))
    }

    @Test fun emptyShowsTheThreeWaysAndNoActions() {
        open(emptyList())
        compose.onNodeWithText("Nothing added yet").assertExists()
        compose.onNodeWithText("Split One Long File", useUnmergedTree = true).assertExists()
        compose.onNodeWithText("Tag Tracks", useUnmergedTree = true).assertExists()
        compose.onNodeWithText("Batch", useUnmergedTree = true).assertExists()
        compose.onNodeWithText("Or share files", substring = true).assertExists()
        compose.onNodeWithText("Clear All").assertDoesNotExist()
        compose.onNodeWithText("Add").assertDoesNotExist()
    }

    @Test fun eachWayOpensItsPicker() {
        val calls = open(emptyList())
        compose.onNodeWithContentDescription("Split One Long File", substring = true).performClick()
        compose.onNodeWithContentDescription("Tag Tracks", substring = true).performClick()
        compose.onNodeWithContentDescription("Tag a Folder:", substring = true).performClick()
        compose.onNodeWithContentDescription("Batch Files:", substring = true).performClick()
        compose.onNodeWithContentDescription("Batch:", substring = true).performClick()
        assertEquals(listOf("pick SPLIT_LONG_FILE false", "pick TAG_TRACKS false", "pick TAG_TRACKS true", "pick BATCH false", "pick BATCH true"), calls.log)
    }

    @Test fun rowsSayKindLengthAndTags() {
        open(MOCKUP)
        compose.onNodeWithText("27 added · 2 h 5 min in all").assertExists()
        compose.onNodeWithText("Long file · 39:54").assertExists()
        compose.onNodeWithText("Fleetwood Mac · Rumours · 1977").assertExists()
        compose.onNodeWithText("2 sides of one album · 45:44").assertExists()
        compose.onNodeWithText("Batch · 23 tracks in 3 folders").assertExists()
        compose.onNodeWithText("from their tags: The Beatles, Queen, ABBA").assertExists()
        compose.onNodeWithText("Track · 3:58").assertExists()
        compose.onNodeWithText("No tags: identified by fingerprint").assertExists()
        compose.onNodeWithText("Start 27 Files").assertExists()
        compose.onNodeWithContentDescription(
            "Fleetwood Mac - Rumours (1977) [Vinyl Rip].mp3, Long file, 39:54, Fleetwood Mac, Rumours, 1977",
        ).assertExists()
    }

    @Test fun aBatchWithLongFilesNamesBoth() {
        open(listOf(item(9, AddWay.BATCH, "Mixed", AddedWhat.Batch(4u, 1u, 1u), ms(1, 0), hints())))
        compose.onNodeWithText("Batch · 4 tracks and 1 long file in 1 folder").assertExists()
        compose.onNodeWithText("5 added · 1 min in all").assertExists()
        compose.onNodeWithText("Start 5 Files").assertExists()
    }

    @Test fun controlsCarryTheirTalkBackLabels() {
        open(MOCKUP)
        compose.onNodeWithContentDescription("Add: pick a long file, tracks or a folder").assertExists()
        compose.onNodeWithContentDescription("Clear All: remove the 27 files from Import; Undo puts them back").assertExists()
        compose.onNodeWithContentDescription("Start 27 Files: send them to the Queue").assertExists()
    }

    // --- What it does -------------------------------------------------------------------------------------------

    @Test fun addOpensTheSheetWhosePickClosesIt() {
        val calls = open(MOCKUP)
        compose.onNodeWithText("Add").performClick()
        compose.onNodeWithText("A folder of both kinds, sorted into albums", useUnmergedTree = true).assertExists()
        compose.onNodeWithContentDescription("Batch:", substring = true).performClick()
        compose.waitForIdle()
        assertEquals(listOf("pick BATCH true"), calls.log)
        compose.onNodeWithText("A folder of both kinds, sorted into albums", useUnmergedTree = true).assertDoesNotExist()
    }

    @Test fun clearAllSaysSoAndUndoPutsThemBack() {
        val calls = open(MOCKUP)
        compose.onNodeWithText("Clear All").performClick()
        compose.onNodeWithText("27 files cleared").assertExists()
        compose.onNodeWithText("Nothing added yet").assertExists()
        compose.onNodeWithText("Undo").performClick()
        compose.onNodeWithText("27 added · 2 h 5 min in all").assertExists()
        assertEquals(listOf("clear", "undo"), calls.log)
    }

    @Test fun aTapRemovesARowWithUndo() {
        val calls = open(MOCKUP)
        compose.onNodeWithText("track07.mp3").performClick()
        compose.onNodeWithText("Remove").performClick()
        compose.onNodeWithText("track07.mp3 removed").assertExists()
        compose.onNodeWithText("26 added", substring = true).assertExists()
        compose.onNodeWithText("Undo").performClick()
        assertEquals(listOf("remove 4", "undo"), calls.log)
    }

    @Test fun aFailedClearAllOffersNoUndo() {
        val calls = open(MOCKUP).also { it.fail = true }
        compose.onNodeWithText("Clear All").performClick()
        compose.onNodeWithText("27 files cleared").assertDoesNotExist()
        compose.onNodeWithText("Start 27 Files").assertExists()
        assertEquals(listOf("clear"), calls.log)
    }

    @Test fun uncheckedTracksStayInImport() {
        val original = MOCKUP.first()
        val files = (1..3).map { original.files.single().copy(id = it.toULong(), uri = "Album/$it.mp3") }
        val calls = open(listOf(original.copy(files = files, what = AddedWhat.Tracks(3u), way = AddWay.TAG_TRACKS)))
        compose.onNodeWithText("Deselect all").performClick()
        compose.onNodeWithText("Start 0 Files").assertIsNotEnabled()
        compose.onNodeWithText("Select all").performClick()
        compose.onNodeWithText("Show files · 3 of 3 selected").performClick()
        compose.onNodeWithText("Album/2.mp3").performClick()
        compose.onNodeWithText("Start 2 Files").performClick()
        assertEquals(listOf("start [1, 3]"), calls.log)
    }

    @Test fun removeUndoStartsOnlyCheckedSongs() = checkUndoSelection(clear = false)

    @Test fun clearUndoStartsOnlyCheckedSongs() = checkUndoSelection(clear = true)

    private fun checkUndoSelection(clear: Boolean) {
        val core = ImportWorkTest.Core()
        val work = ImportWork(core.backend)
        val paths = listOf("Album/1.mp3", "Album/2.mp3", "Album/3.mp3")
        var rows by mutableStateOf(work.add(paths, AddWay.TAG_TRACKS).getOrThrow())
        val calls = object : ImportActions {
            override fun pick(way: AddWay, folder: Boolean) = Unit
            override fun remove(item: AddedItem, onRemoved: (() -> Unit) -> Unit) {
                val token = work.remove(item).getOrThrow()
                rows = work.added()
                onRemoved { restore(token) }
            }
            override fun clearAll(onRemoved: (() -> Unit) -> Unit) {
                val token = work.clearAll(rows).getOrThrow()
                rows = work.added()
                onRemoved { restore(token) }
            }
            private fun restore(token: ImportWork.UndoToken) {
                checkNotNull(work.claimUndoRemove(token))().getOrThrow()
                rows = work.added()
            }
            override fun start(selected: List<ULong>) { work.start(selected).getOrThrow() }
        }
        compose.setContent {
            RemixerTheme(dark = false) { ImportShell(rows, calls, exclusions = work.exclusions) }
        }
        compose.onNodeWithText("Show files · 3 of 3 selected").performClick()
        compose.onNodeWithText("Album/2.mp3").performClick()
        if (clear) compose.onNodeWithText("Clear All").performClick() else {
            compose.onNodeWithText("1.mp3").performClick()
            compose.onNodeWithText("Remove").performClick()
        }
        compose.onNodeWithText("Undo").performClick()
        compose.onNodeWithText("Start 2 Files").performClick()
        assertEquals(listOf(paths.first(), paths.last()), core.jobs.getValue(123uL).map { it.uri })
    }

    @Test fun uncheckedFilesSurviveLeavingImportTwice() {
        val original = MOCKUP.first()
        val files = (1..3).map { original.files.single().copy(id = it.toULong(), uri = "Album/$it.mp3") }
        val calls = Calls(listOf(original.copy(files = files, what = AddedWhat.Tracks(3u), way = AddWay.TAG_TRACKS)))
        val visible = androidx.compose.runtime.mutableStateOf(true)
        compose.setContent {
            val state = androidx.compose.runtime.saveable.rememberSaveableStateHolder()
            if (visible.value) state.SaveableStateProvider("import") {
                RemixerTheme(dark = false) { ImportShell(calls.items, calls) }
            }
        }
        compose.onNodeWithText("Show files · 3 of 3 selected").performClick()
        compose.onNodeWithText("Album/2.mp3").performClick()
        repeat(2) {
            compose.runOnIdle { visible.value = false }
            compose.waitForIdle()
            compose.runOnIdle { visible.value = true }
            compose.onNodeWithText("Start 2 Files").assertExists()
        }
        compose.onNodeWithText("Start 2 Files").performClick()
        assertEquals(listOf("start [1, 3]"), calls.log)
    }

    @Test fun startAsksForTheJobs() {
        val calls = open(MOCKUP)
        compose.onNodeWithText("Start 27 Files").performClick()
        assertEquals(listOf("start ${MOCKUP.flatMap { it.files }.map { it.id }}"), calls.log)
    }

    @Test fun aLongPressChecksSongsForEditTags() {
        val calls = open(MOCKUP)
        compose.onNodeWithText("track07.mp3").performTouchInput { longClick() }
        compose.onNodeWithText("1 selected").assertExists()
        compose.onNodeWithText("Start", substring = true).assertDoesNotExist()
        // In tagging mode a tap checks more songs, it opens no menu.
        compose.onNodeWithText("Fleetwood Mac - Rumours (1977) [Vinyl Rip].mp3").performClick()
        compose.onNodeWithText("Remove").assertDoesNotExist()
        compose.onNodeWithText("2 selected").assertExists()
        compose.onNodeWithContentDescription("Edit Tags:", substring = true).performClick()
        assertEquals(listOf("edit [100, 400]"), calls.log)
    }

    @Test fun editTagsLeavesTaggingModeAndStartComesBack() {
        val calls = open(MOCKUP)
        compose.onNodeWithText("track07.mp3").performTouchInput { longClick() }
        compose.onNodeWithContentDescription("Edit Tags:", substring = true).performClick()
        // The backend took the song into its job: Import has the rest, with Start for all of them.
        compose.runOnIdle { calls.items = MOCKUP.dropLast(1) }
        compose.onNodeWithText("1 selected").assertDoesNotExist()
        compose.onNodeWithText("Start 26 Files").assertExists()
        assertEquals(listOf("edit [400]"), calls.log)
    }

    @Test fun clearingTheChecksBringsStartBackAsItWas() {
        val calls = open(MOCKUP)
        compose.onNodeWithText("track07.mp3").performTouchInput { longClick() }
        compose.onNodeWithContentDescription("Clear the checks", substring = true).performClick()
        compose.onNodeWithText("1 selected").assertDoesNotExist()
        compose.onNodeWithText("Start 27 Files").performClick()
        assertEquals(listOf("start ${MOCKUP.flatMap { it.files }.map { it.id }}"), calls.log)
    }

    // --- Pictures -----------------------------------------------------------------------------------------------

    @Test fun pictureImport() { open(MOCKUP); shot("import") }
    @Test fun pictureImportDark() { open(MOCKUP, dark = true); shot("import-dark") }
    @Test fun pictureImportLargeText() { open(MOCKUP, font = 1.3f); shot("import-font130") }
    @Test fun pictureEmpty() { open(emptyList()); shot("import-empty") }
    @Test fun pictureEmptyDark() { open(emptyList(), dark = true); shot("import-empty-dark") }
    @Test fun pictureEmptyLargeText() { open(emptyList(), font = 1.3f); shot("import-empty-font130") }
    @Test fun pictureTagging() { open(MOCKUP); tagTwo(); shot("import-tagging") }
    @Test fun pictureTaggingDark() { open(MOCKUP, dark = true); tagTwo(); shot("import-tagging-dark") }
    @Test fun pictureTaggingLargeText() { open(MOCKUP, font = 1.3f); tagTwo(); shot("import-tagging-font130") }
    private fun tagTwo() {
        compose.onNodeWithText("track07.mp3").performTouchInput { longClick() }
        compose.onNodeWithText("Fleetwood Mac - Rumours (1977) [Vinyl Rip].mp3").performClick()
    }
    /** Back from Edit Tags: the checks are gone and Start is in the bar again. */
    private fun afterTags() {
        tagTwo()
        compose.onNode(androidx.compose.ui.test.hasClickAction() and androidx.compose.ui.test.hasText("Edit Tags")).performClick()
        compose.waitForIdle()
    }
    @Test fun pictureAfterTags() { open(MOCKUP); afterTags(); shot("import-after-tags") }
    @Test fun pictureAfterTagsDark() { open(MOCKUP, dark = true); afterTags(); shot("import-after-tags-dark") }
    @Test fun pictureAfterTagsLargeText() { open(MOCKUP, font = 1.3f); afterTags(); shot("import-after-tags-font130") }
    @Test fun pictureSheet() { open(MOCKUP, sheet = true); shot("import-sheet") }
    @Test fun pictureSheetDark() { open(MOCKUP, dark = true, sheet = true); shot("import-sheet-dark") }

    private fun addTip(dark: Boolean, name: String) {
        open(MOCKUP, dark = dark)
        compose.onNodeWithText("Add").performTouchInput { longClick() }
        compose.onNodeWithText("pick a long file, tracks or a folder").assertExists()
        shot(name)
    }

    @Test fun pictureAddTooltip() = addTip(dark = false, name = "import-add-tooltip")
    @Test fun pictureAddTooltipDark() = addTip(dark = true, name = "import-add-tooltip-dark")

    /** Opened without a touch: Linux leaves one pixel of the press's ripple where the finger was, the Mac none.
     *  longPressRemovesARowWithUndo covers the long press itself. */
    private fun rowMenu(dark: Boolean, name: String) {
        open(MOCKUP, dark = dark, menuFor = 4uL)
        compose.onNodeWithText("Remove").assertExists()
        shot(name)
    }

    @Test fun pictureRemoveMenu() = rowMenu(dark = false, name = "import-row-menu")
    @Test fun pictureRemoveMenuDark() = rowMenu(dark = true, name = "import-row-menu-dark")

    private fun cleared(dark: Boolean, name: String) {
        open(MOCKUP, dark = dark)
        compose.onNodeWithText("Clear All").performClick()
        shot(name)
    }

    @Test fun pictureClearedNote() = cleared(dark = false, name = "import-cleared")
    @Test fun pictureClearedNoteDark() = cleared(dark = true, name = "import-cleared-dark")

    private fun wayTip(dark: Boolean, name: String) {
        open(emptyList(), dark = dark)
        compose.onNodeWithContentDescription("Tag Tracks", substring = true).performTouchInput { longClick() }
        compose.onNodeWithText("one or many single tracks that need their tags").assertExists()
        shot(name)
    }

    @Test fun pictureWayTooltip() = wayTip(dark = false, name = "import-way-tooltip")
    @Test fun pictureWayTooltipDark() = wayTip(dark = true, name = "import-way-tooltip-dark")

    @Test fun waysAreButtons() {
        open(emptyList())
        compose.onNodeWithContentDescription("Batch:", substring = true)
            .assert(androidx.compose.ui.test.SemanticsMatcher.expectValue(SemanticsProperties.Role, androidx.compose.ui.semantics.Role.Button))
    }
}
