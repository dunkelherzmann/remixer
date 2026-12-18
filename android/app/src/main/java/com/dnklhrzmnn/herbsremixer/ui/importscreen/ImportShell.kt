package com.dnklhrzmnn.herbsremixer.ui.importscreen

import com.dnklhrzmnn.herbsremixer.ui.job.shell.LocalFiles
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.KeyboardArrowRight
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.GraphicEq
import androidx.compose.material.icons.outlined.Layers
import androidx.compose.material.icons.outlined.LocalOffer
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material3.Button
import com.dnklhrzmnn.herbsremixer.ui.fitsOneLine
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Checkbox
import androidx.compose.material3.TriStateCheckbox
import androidx.compose.material3.TextButton
import androidx.compose.ui.state.ToggleableState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.selection.triStateToggleable
import androidx.compose.material3.Snackbar
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.ProvideTextStyle
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.PopupPositionProvider
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.core.AddWay
import com.dnklhrzmnn.herbsremixer.core.AddedItem
import com.dnklhrzmnn.herbsremixer.core.AddedWhat
import com.dnklhrzmnn.herbsremixer.theme.Remixer
import kotlinx.coroutines.launch

/** What the Import screen asks for; ImportScreen answers on the backend, the tests with a double. */
interface ImportActions {
    /** Opens Files' picker for [way]: one file or CUE, many tracks, or a folder. */
    fun pick(way: AddWay, folder: Boolean)
    /** Only after success, offer the Undo action bound to that removal. */
    fun remove(item: AddedItem, onRemoved: (() -> Unit) -> Unit)
    fun clearAll(onRemoved: (() -> Unit) -> Unit)
    /** Start: the added items become jobs and the Queue shows. */
    fun start(selected: List<ULong>)
    /** Edit Tags: the checked songs become one job, tagged by hand. */
    fun editTags(selected: List<ULong>) {}
    /** Search MusicBrainz: the same, opened on the search for their album. */
    fun searchTags(selected: List<ULong>) {}
}

/** A length as the mockups write it: 3:58, 39:54, 1:02:03. */
fun clock(ms: ULong): String {
    val s = (ms / 1000u).toLong() + if (ms % 1000u >= 500uL) 1 else 0
    val h = s / 3600
    return if (h > 0) "%d:%02d:%02d".format(h, s / 60 % 60, s % 60) else "%d:%02d".format(s / 60, s % 60)
}

/** The whole length in the top bar's line: "2 h 5 min", "45 min", "40 s". */
@Composable
private fun total(ms: ULong): String {
    val s = (ms / 1000u).toLong() + if (ms % 1000u >= 500uL) 1 else 0
    return when {
        s >= 3600 -> stringResource(R.string.import_hours, (s / 3600).toInt(), (s / 60 % 60).toInt())
        s >= 60 -> stringResource(R.string.import_minutes, (s / 60).toInt())
        else -> stringResource(R.string.import_seconds, s.toInt())
    }
}

/** The row's second line: what it is and how long ("Long file · 39:54", "Batch · 23 tracks in 3 folders"). */
@Composable
private fun AddedItem.kindLine(): String = when (val w = what) {
    is AddedWhat.LongFile -> stringResource(R.string.import_long_file, clock(lengthMs))
    is AddedWhat.Sides -> pluralStringResource(R.plurals.import_sides, w.count.toInt(), w.count.toInt(), clock(lengthMs))
    is AddedWhat.Tracks -> if (w.count == 1u) stringResource(R.string.import_track, clock(lengthMs))
        else pluralStringResource(R.plurals.import_tracks, w.count.toInt(), w.count.toInt(), clock(lengthMs))
    is AddedWhat.Batch -> {
        val tracks = pluralStringResource(R.plurals.import_batch_tracks, w.tracks.toInt(), w.tracks.toInt())
        val what = if (w.longFiles == 0u) tracks
            else stringResource(R.string.import_and, tracks, pluralStringResource(R.plurals.import_batch_long, w.longFiles.toInt(), w.longFiles.toInt()))
        pluralStringResource(R.plurals.import_batch_folders, w.folders.toInt(), what, w.folders.toInt())
    }
}

/** The tags read from the file's name, folder or own tags; null when there are none. */
@Composable
private fun AddedItem.tagLine(): String? {
    if (what is AddedWhat.Batch && hints.artistsInBatch.isNotEmpty()) {
        return stringResource(R.string.import_from_tags, hints.artistsInBatch.joinToString(", "))
    }
    val parts = listOfNotNull(hints.artist?.text, hints.album?.text, hints.year?.toString()).filter { it.isNotBlank() }
    return parts.takeIf { it.isNotEmpty() }?.joinToString(" · ")
}

/**
 * Import (§10.1, design/import.png and empty.png). With nothing added the ways to add take the room; once
 * something is added its rows do, + Add opens the same ways as a sheet, and Clear All and Start N Files sit at the
 * thumb. Clear All and Remove say what went with Undo beside it.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ImportShell(items: List<AddedItem>, actions: ImportActions, sheetOpen: Boolean = false, menuOpenFor: ULong? = null,
    exclusions: androidx.compose.runtime.MutableState<LongArray>? = null,
    taggingFrom: LongArray? = null,
) {
    var sheet by rememberSaveable { mutableStateOf(sheetOpen) }
    val notes = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()
    val undo = stringResource(R.string.import_undo)
    fun say(text: String, restore: () -> Unit) {
        scope.launch {
            notes.currentSnackbarData?.dismiss()
            val r = notes.showSnackbar(text, actionLabel = undo, duration = SnackbarDuration.Short)
            if (r == SnackbarResult.ActionPerformed) restore()
        }
    }
    val state: androidx.compose.runtime.MutableState<LongArray> = exclusions ?: rememberSaveable { mutableStateOf(longArrayOf()) }
    var excluded by state
    // Songs checked for Edit Tags (a long press, then taps), apart from what Start starts: ✕ brings Start's back.
    var tagging by rememberSaveable { mutableStateOf(taggingFrom) }
    val all = remember(items) { items.flatMap { it.files }.map { it.id.toLong() } }
    val omitted = remember(excluded, tagging, all) {
        tagging?.toSet()?.let { on -> all.filterNot { it in on }.toSet() } ?: excluded.toSet()
    }
    val selected = remember(all, omitted) { all.filterNot { it in omitted }.map { it.toULong() } }
    var expanded by rememberSaveable { mutableStateOf<Long?>(null) }
    fun choose(ids: Set<Long>, include: Boolean) {
        val now = (if (include) omitted - ids else omitted + ids)
        if (tagging != null) tagging = all.filterNot { it in now }.toLongArray() else excluded = now.toLongArray()
    }
    androidx.activity.compose.BackHandler(tagging != null) { tagging = null }
    // Songs that left Import (started, removed) leave the selection; with none left, Start comes back.
    LaunchedEffect(all) { if (tagging?.none { it in all } == true) tagging = null }
    val cleared = pluralStringResource(R.plurals.import_cleared, all.size, all.size)
    val removedFmt = stringResource(R.string.import_removed, "%s")
    // The Files app's text has no extra letter spacing (Material's body style adds 0.5 sp): the ways' lines fit on one line.
    ProvideTextStyle(Plain) {
    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Column(Modifier.fillMaxSize()) {
            if (tagging != null) SelectionBar(selected.size, all.size, total(items.sumOf { it.lengthMs })) { tagging = null }
            else TopBar(items, all.size) { sheet = true }
            if (all.size > 1) {
                val selectionColors = ButtonDefaults.textButtonColors(
                    disabledContentColor = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Row(
                    Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TextButton(modifier = Modifier.heightIn(min = 48.dp), colors = selectionColors,
                        onClick = { choose(all.toSet(), true) }, enabled = selected.size < all.size) {
                        Text(stringResource(R.string.bulk_select_all))
                    }
                    TextButton(modifier = Modifier.heightIn(min = 48.dp), colors = selectionColors,
                        onClick = { choose(all.toSet(), false) }, enabled = selected.isNotEmpty()) {
                        Text(stringResource(R.string.bulk_deselect_all))
                    }
                    Spacer(Modifier.weight(1f))
                    Text("${selected.size} / ${all.size}", color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
            Box(Modifier.weight(1f).fillMaxWidth()) {
                if (items.isEmpty()) {
                    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp)) {
                        Ways(actions::pick)
                        Text(
                            stringResource(R.string.import_share_hint), fontSize = 14.sp, lineHeight = 21.sp,
                            textAlign = TextAlign.Center, color = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 40.dp, vertical = 24.dp),
                        )
                    }
                } else {
                    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(vertical = 8.dp)) {
                        items.forEach { row ->
                            val open = expanded == row.id.toLong()
                            item(key = row.id.toLong()) {
                                val ids = row.files.map { it.id.toLong() }.toSet()
                                val count = ids.count { it !in omitted }
                                ItemRow(row, row.id == menuOpenFor, count, open, tagging != null,
                                    onCheck = { choose(ids, count != ids.size) },
                                    onExpand = { expanded = if (open) null else row.id.toLong() },
                                    onTag = { tagging = ids.toLongArray() },
                                ) {
                                    actions.remove(row) { say(removedFmt.replace("%s", row.label), it) }
                                }
                            }
                            if (open) items(row.files, key = { "file-${it.id}" }) { file ->
                                val id = file.id.toLong()
                                val checked = id !in omitted
                                Row(
                                    Modifier.fillMaxWidth().padding(vertical = 4.dp).toggleable(checked, role = Role.Checkbox) { choose(setOf(id), it) }
                                        .heightIn(min = 48.dp).padding(start = 32.dp, end = 16.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Checkbox(checked, onCheckedChange = null)
                                    Text(LocalFiles.shown(file.uri), Modifier.padding(start = 12.dp), fontSize = 14.sp)
                                }
                            }
                        }
                    }
                }
                SnackbarHost(notes, Modifier.align(Alignment.BottomCenter)) { data ->
                    Snackbar(
                        modifier = Modifier.padding(12.dp),
                        action = {
                            TextButton(
                                onClick = data::performAction,
                                modifier = Modifier.heightIn(min = 48.dp),
                                colors = ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.inversePrimary),
                            ) { Text(undo) }
                        },
                    ) { Text(data.visuals.message) }
                }
            }
            if (items.isNotEmpty() && tagging != null) TagBar(selected.size, onEdit = { actions.editTags(selected); tagging = null },
                onSearch = { actions.searchTags(selected); tagging = null })
            else if (items.isNotEmpty()) ActionBar(all.size, selected.size,
                onClear = { actions.clearAll { say(cleared, it) } }, onStart = { actions.start(selected) })
        }
    }
    if (sheet) AddSheet(onDismiss = { sheet = false }) { way, folder -> sheet = false; actions.pick(way, folder) }
    }
}

private val Plain = TextStyle(letterSpacing = 0.sp)

/**
 * Places a tooltip under its control (over it at the screen's foot) and inside the screen, 8 dp from either edge,
 * as the job screen's are: + Add at the right edge would otherwise push a centred tooltip half off.
 */
@Composable
private fun rememberInScreen(): PopupPositionProvider {
    val margin = with(LocalDensity.current) { 8.dp.roundToPx() }
    return remember(margin) {
        object : PopupPositionProvider {
            override fun calculatePosition(
                anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize,
            ): IntOffset {
                val centred = anchorBounds.left + (anchorBounds.width - popupContentSize.width) / 2
                val x = centred.coerceAtMost(windowSize.width - margin - popupContentSize.width).coerceAtLeast(margin)
                val below = anchorBounds.bottom + margin / 2
                val y = if (below + popupContentSize.height <= windowSize.height) below
                else (anchorBounds.top - popupContentSize.height - margin / 2).coerceAtLeast(0)
                return IntOffset(x, y)
            }
        }
    }
}

/** A control with its long-press tooltip: its name in bold, then what it does (design/layout.md, Tooltips). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Tip(name: String, does: String, content: @Composable () -> Unit) {
    TooltipBox(
        positionProvider = rememberInScreen(),
        tooltip = {
            PlainTooltip(maxWidth = 300.dp) {
                Column(Modifier.padding(vertical = 2.dp)) {
                    Text(name, fontWeight = FontWeight.Bold)
                    Text(does)
                }
            }
        },
        state = rememberTooltipState(),
    ) { content() }
}

@Composable
private fun TopBar(items: List<AddedItem>, count: Int, onAdd: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    Row(
        Modifier.fillMaxWidth().statusBarsPadding().heightIn(min = 56.dp).padding(start = 16.dp, end = 8.dp, top = 4.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(stringResource(R.string.import_title), fontSize = 20.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface)
            val line = if (items.isEmpty()) stringResource(R.string.import_nothing)
                else pluralStringResource(R.plurals.import_added, count, count, total(items.sumOf { it.lengthMs }))
            Text(line, fontSize = 14.sp, color = scheme.onSurfaceVariant)
        }
        if (items.isNotEmpty()) {
            val name = stringResource(R.string.import_add)
            val does = stringResource(R.string.import_add_tip)
            Tip(name, does) {
                Button(
                    onClick = onAdd,
                    modifier = Modifier.heightIn(min = 48.dp).semantics { contentDescription = "$name: $does" },
                    colors = ButtonDefaults.buttonColors(containerColor = scheme.surfaceVariant, contentColor = scheme.onSurface),
                    contentPadding = PaddingValues(start = 12.dp, end = 16.dp),
                ) {
                    Icon(Icons.Outlined.Add, null, Modifier.size(22.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(name, fontSize = 16.sp, fontWeight = FontWeight.Bold)
                }
            }
        }
    }
}

private data class Way(val way: AddWay, val name: Int, val line: Int, val tip: Int, val icon: ImageVector, val folder: Boolean = false)

private val WAYS = listOf(
    Way(AddWay.SPLIT_LONG_FILE, R.string.import_way_split, R.string.import_way_split_line, R.string.import_way_split_tip, Icons.Outlined.GraphicEq),
    Way(AddWay.TAG_TRACKS, R.string.import_way_tracks, R.string.import_way_tracks_line, R.string.import_way_tracks_tip, Icons.Outlined.MusicNote),
    Way(AddWay.TAG_TRACKS, R.string.import_folder, R.string.import_folder_line, R.string.import_folder_line, Icons.Outlined.Folder, true),
    Way(AddWay.BATCH, R.string.import_mixed, R.string.import_mixed_line, R.string.import_mixed_line, Icons.Outlined.Layers),
    Way(AddWay.BATCH, R.string.import_way_batch, R.string.import_way_batch_line, R.string.import_way_batch_tip, Icons.Outlined.Folder, true),
)

/** The three ways to add as large full-width rows [6]: glyph, name, one line and ›. */
@Composable
private fun Ways(onPick: (AddWay, Boolean) -> Unit) {
    Column(Modifier.fillMaxWidth().padding(top = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WAYS.forEach { w ->
            val name = stringResource(w.name)
            val tip = stringResource(w.tip)
            Tip(name, tip) {
                Surface(
                    onClick = { onPick(w.way, w.folder) },
                    shape = RoundedCornerShape(12.dp),
                    color = MaterialTheme.colorScheme.background,
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                    modifier = Modifier.fillMaxWidth().semantics { contentDescription = "$name: $tip"; role = Role.Button },
                ) {
                    Row(Modifier.heightIn(min = 72.dp).padding(horizontal = 12.dp, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                        Glyph(w.icon)
                        Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
                            Text(name, fontSize = 16.sp, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurface)
                            Text(stringResource(w.line), fontSize = 13.sp, lineHeight = 18.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                        Icon(Icons.AutoMirrored.Outlined.KeyboardArrowRight, null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                }
            }
        }
    }
}

/** A kind's glyph on its 40 dp grey tile, as the Files app draws a file's type. */
@Composable
private fun Glyph(icon: ImageVector) {
    Box(
        Modifier.size(40.dp).background(MaterialTheme.colorScheme.surfaceVariant, RoundedCornerShape(10.dp)),
        contentAlignment = Alignment.Center,
    ) { Icon(icon, null, Modifier.size(24.dp), tint = MaterialTheme.colorScheme.onSurface) }
}

/** One added file or folder [7]: glyph, name, kind and length, and the tags read from its name [8]. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun ItemRow(
    item: AddedItem, menuOpen: Boolean, selected: Int, expanded: Boolean, tagging: Boolean,
    onCheck: () -> Unit, onExpand: () -> Unit, onTag: () -> Unit, onRemove: () -> Unit,
) {
    val scheme = MaterialTheme.colorScheme
    var menu by remember { mutableStateOf(menuOpen) }
    val kind = item.kindLine()
    val tags = item.tagLine()
    val noTags = stringResource(R.string.import_no_tags)
    val said = listOf(item.label, kind.replace(" · ", ", "), (tags ?: noTags).replace(" · ", ", ")).joinToString(", ")
    Box {
        Row(
            Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 12.dp),
        ) {
            val state = when (selected) {
                0 -> ToggleableState.Off
                item.files.size -> ToggleableState.On
                else -> ToggleableState.Indeterminate
            }
            Box(
                Modifier.size(48.dp).triStateToggleable(state, role = Role.Checkbox, onClick = onCheck)
                    .semantics { contentDescription = item.label },
                contentAlignment = Alignment.Center,
            ) { TriStateCheckbox(state, onClick = null) }
            Column(Modifier.weight(1f).padding(start = 8.dp)) {
                Column(
                    Modifier.fillMaxWidth()
                        // A long press checks the song for Edit Tags; then taps check more.
                        .combinedClickable(
                            onClick = { if (tagging) onCheck() else menu = true },
                            onLongClick = { if (tagging) onCheck() else onTag() },
                        )
                        .semantics(mergeDescendants = true) { contentDescription = said },
                ) {
                    Text(item.label, fontSize = 16.sp, lineHeight = 22.sp, color = scheme.onSurface)
                    Text(kind, fontSize = 14.sp, lineHeight = 20.sp, color = scheme.onSurfaceVariant, modifier = Modifier.padding(top = 2.dp))
                    Row(Modifier.padding(top = 4.dp, bottom = 12.dp)) {
                        // At the first line's middle, so a wrapped tag line keeps its glyph beside its start.
                        Icon(
                            Icons.Outlined.LocalOffer, null, Modifier.padding(top = 2.dp).size(16.dp),
                            tint = if (tags != null) Remixer.colors.link else Remixer.colors.faint,
                        )
                        Spacer(Modifier.width(8.dp))
                        if (tags != null) {
                            Text(tags, fontSize = 14.sp, lineHeight = 20.sp, color = scheme.onSurface)
                        } else {
                            Text(noTags, fontSize = 14.sp, lineHeight = 20.sp, fontStyle = FontStyle.Italic, color = scheme.onSurfaceVariant)
                        }
                    }
                }
                if (item.files.size > 1) TextButton(
                    onClick = onExpand, modifier = Modifier.padding(vertical = 8.dp).heightIn(min = 48.dp),
                ) {
                    Text(stringResource(if (expanded) R.string.import_hide_files else R.string.import_show_files, selected, item.files.size))
                }
                HorizontalDivider(color = scheme.outlineVariant)
            }
        }
        // Edged and raised as the job screen's ⋮ menu, so it reads as a menu over the list.
        DropdownMenu(
            expanded = menu, onDismissRequest = { menu = false }, offset = DpOffset(72.dp, 4.dp),
            modifier = Modifier.widthIn(min = 200.dp),
            containerColor = scheme.surfaceContainerLow,
            border = BorderStroke(1.dp, scheme.outlineVariant),
            shadowElevation = 6.dp,
        ) {
            DropdownMenuItem(
                text = { Text(stringResource(R.string.import_remove), fontSize = 16.sp) },
                leadingIcon = { Icon(Icons.Outlined.Close, contentDescription = null) },
                onClick = { menu = false; onRemove() },
            )
        }
    }
}

/** The top bar while songs are checked for Edit Tags (manual-tagging/android.png frame 1): ✕, the count, the total. */
@Composable
private fun SelectionBar(count: Int, added: Int, length: String, onClose: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    Row(
        Modifier.fillMaxWidth().background(scheme.secondaryContainer).statusBarsPadding().heightIn(min = 56.dp)
            .padding(start = 4.dp, end = 16.dp, top = 4.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        val close = stringResource(R.string.manual_clear_checks)
        val tip = stringResource(R.string.manual_clear_checks_tip)
        Tip(close, tip) {
            androidx.compose.material3.IconButton(onClick = onClose, modifier = Modifier.size(48.dp).semantics { contentDescription = "$close: $tip" }) {
                Icon(Icons.Outlined.Close, null)
            }
        }
        Column(Modifier.weight(1f).padding(start = 4.dp)) {
            Text(pluralStringResource(R.plurals.manual_selected, count, count), fontSize = 20.sp, fontWeight = FontWeight.Bold,
                color = scheme.onSecondaryContainer)
            Text(pluralStringResource(R.plurals.manual_selected_of, added, added, length), fontSize = 14.sp,
                color = scheme.onSecondaryContainer)
        }
    }
}

/**
 * The bar at the thumb while songs are checked: Edit Tags or Search MusicBrainz for them as one album (frame 1). Side
 * by side while both labels fit one line; otherwise stacked full width, Search MusicBrainz on top.
 */
@Composable
private fun TagBar(count: Int, onEdit: () -> Unit, onSearch: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    HorizontalDivider(color = scheme.outlineVariant)
    val edit = stringResource(R.string.manual_title)
    val editTip = stringResource(R.string.manual_edit_tags_tip)
    val search = stringResource(R.string.manual_search)
    val searchTip = stringResource(R.string.manual_search_tip)
    val label = TextStyle(fontSize = 16.sp, fontWeight = FontWeight.Bold)
    @Composable
    fun EditButton(m: Modifier) = Tip(edit, editTip) {
        FilledTonalButton(
            onClick = onEdit, enabled = count > 0, contentPadding = PaddingValues(horizontal = 12.dp),
            modifier = m.heightIn(min = 48.dp).semantics { contentDescription = "$edit: $editTip" },
        ) {
            Icon(Icons.Outlined.Edit, null, Modifier.size(20.dp))
            Spacer(Modifier.width(8.dp))
            Text(edit, style = label, textAlign = TextAlign.Center)
        }
    }
    @Composable
    fun SearchButton(m: Modifier) = Tip(search, searchTip) {
        Button(
            onClick = onSearch, enabled = count > 0, contentPadding = PaddingValues(horizontal = 12.dp),
            modifier = m.heightIn(min = 48.dp).semantics { contentDescription = "$search: $searchTip" },
        ) {
            Icon(Icons.Outlined.Search, null, Modifier.size(20.dp))
            Spacer(Modifier.width(8.dp))
            Text(search, style = label, textAlign = TextAlign.Center)
        }
    }
    BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp)) {
        val share = (maxWidth - 8.dp) / 2.25f
        val inline = fitsOneLine(listOf(edit to share, search to share * 1.25f), label, listOf(52.dp, 52.dp))
        if (inline) Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Box(Modifier.weight(1f).fillMaxHeight()) { EditButton(Modifier.fillMaxSize()) }
            Box(Modifier.weight(1.25f).fillMaxHeight()) { SearchButton(Modifier.fillMaxSize()) }
        } else Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            SearchButton(Modifier.fillMaxWidth())
            EditButton(Modifier.fillMaxWidth())
        }
    }
}

/** The action bar at the thumb [9]: Clear All, then Start N Files filled and taking the rest. */
@Composable
private fun ActionBar(count: Int, starts: Int, onClear: () -> Unit, onStart: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    HorizontalDivider(color = scheme.outlineVariant)
    Row(
        Modifier.fillMaxWidth().heightIn(min = 64.dp).padding(horizontal = 16.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        val clear = stringResource(R.string.import_clear_all)
        val clearTip = pluralStringResource(R.plurals.import_clear_tip, count, count)
        Tip(clear, clearTip) {
            Button(
                onClick = onClear,
                modifier = Modifier.heightIn(min = 48.dp).semantics { contentDescription = "$clear: $clearTip" },
                colors = ButtonDefaults.buttonColors(containerColor = scheme.surfaceVariant, contentColor = scheme.onSurface),
                contentPadding = PaddingValues(start = 14.dp, end = 18.dp),
            ) {
                Icon(Icons.Outlined.Close, null, Modifier.size(20.dp))
                Spacer(Modifier.width(8.dp))
                Text(clear, fontSize = 16.sp, fontWeight = FontWeight.Bold)
            }
        }
        val start = pluralStringResource(R.plurals.import_start, starts, starts)
        val startTip = stringResource(R.string.import_start_tip)
        Box(Modifier.weight(1f)) {
            Tip(start, startTip) {
                Button(
                    onClick = onStart, enabled = starts > 0,
                    colors = ButtonDefaults.buttonColors(disabledContentColor = scheme.onSurface),
                    modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp).semantics { contentDescription = "$start: $startTip" },
                ) {
                    Icon(Icons.Filled.PlayArrow, null, Modifier.size(20.dp))
                    Spacer(Modifier.width(8.dp))
                    Text(start, fontSize = 16.sp, fontWeight = FontWeight.Bold)
                }
            }
        }
    }
}

/** + Add's sheet [5, 6]: titled Add, the same ways with the same rows and words. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun AddSheet(onDismiss: () -> Unit, onPick: (AddWay, Boolean) -> Unit) {
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = MaterialTheme.colorScheme.background,
    ) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).navigationBarsPadding().padding(start = 16.dp, end = 16.dp, bottom = 16.dp)) {
            Text(
                stringResource(R.string.import_add), fontSize = 22.sp, fontWeight = FontWeight.Bold,
                color = MaterialTheme.colorScheme.onSurface, modifier = Modifier.padding(bottom = 8.dp),
            )
            Ways(onPick)
            Spacer(Modifier.height(8.dp))
        }
    }
}
