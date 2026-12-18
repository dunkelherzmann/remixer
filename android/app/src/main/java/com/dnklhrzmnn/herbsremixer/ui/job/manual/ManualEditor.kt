package com.dnklhrzmnn.herbsremixer.ui.job.manual

import android.graphics.BitmapFactory
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.outlined.ArrowDropDown
import androidx.compose.material.icons.outlined.Check
import androidx.compose.material.icons.outlined.KeyboardArrowDown
import androidx.compose.material.icons.outlined.KeyboardArrowUp
import androidx.compose.material.icons.outlined.WarningAmber
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.core.CoverEdit
import com.dnklhrzmnn.herbsremixer.core.CoverFacts
import com.dnklhrzmnn.herbsremixer.core.FieldEdit
import com.dnklhrzmnn.herbsremixer.core.ManualDraft
import com.dnklhrzmnn.herbsremixer.core.ManualSong
import com.dnklhrzmnn.herbsremixer.core.ManualValues
import com.dnklhrzmnn.herbsremixer.theme.Remixer
import com.dnklhrzmnn.herbsremixer.ui.failureText
import com.dnklhrzmnn.herbsremixer.ui.importscreen.clock
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import com.dnklhrzmnn.herbsremixer.ui.ButtonPair
import com.dnklhrzmnn.herbsremixer.ui.wholeDpHeight
import kotlinx.coroutines.withContext
import kotlin.coroutines.CoroutineContext
import kotlin.coroutines.EmptyCoroutineContext

/** How long typing waits before the draft is kept in the job: every change is kept, so a restart loses nothing. */
const val SAVE_PAUSE_MS = 300L

/** The picked picture at each opening (by the draft it opened with), so Cancel can put it back after a rotation. */
private val openedCovers = java.util.concurrent.ConcurrentHashMap<String, ByteArray>()

/**
 * Edit Tags (design/manual-tagging/android.png frames 3-5, layout.md Android 2-10) on [source]: the album form, then
 * the track list with one row open. Every change is kept in the job's draft as it is made. Apply and ← keep them and
 * call [onDone]; Cancel puts back the draft (and its picked cover) as it was when the editor opened. [openRow] and
 * [menuFor] open the screen in that state for a picture.
 */
@Composable
fun ManualEditor(
    source: ManualSource,
    work: CoroutineContext = EmptyCoroutineContext,
    onDone: () -> Unit = {},
    openRow: Int? = null,
    menuFor: Shared? = null,
    startView: ManualView = ManualView.FORM,
) {
    var loaded by remember { mutableStateOf<Result<Pair<ManualDraft, ManualValues>>?>(null) }
    var longFile by remember { mutableStateOf(false) }
    LaunchedEffect(source) {
        loaded = withContext(work) {
            runCatching {
                longFile = source.longFile()
                source.open()
            }
        }
    }
    val res = LocalContext.current.resources
    when (val l = loaded) {
        null -> Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {}
        else -> l.fold(
            onSuccess = { (d, v) -> Editor(source, work, d, v, longFile, onDone, openRow, menuFor, startView) },
            onFailure = { e ->
                BackHandler { onDone() }
                Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
                    Box(Modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
                        Text(stringResource(R.string.manual_cant_read, failureText(e, res)), color = MaterialTheme.colorScheme.error)
                    }
                }
            },
        )
    }
}

@OptIn(ExperimentalLayoutApi::class, ExperimentalFoundationApi::class)
@Composable
private fun Editor(
    source: ManualSource, work: CoroutineContext, opened: ManualDraft, first: ManualValues, longFile: Boolean,
    onDone: () -> Unit, openRow: Int?, menuFor: Shared?, startView: ManualView,
) {
    val scheme = MaterialTheme.colorScheme
    val res = LocalContext.current.resources
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val notes = remember { SnackbarHostState() }
    // Cancel's starting point, kept through rotation and the process being stopped.
    val snapshot = rememberSaveable { encode(opened) }
    LaunchedEffect(snapshot) {
        if (opened.cover == CoverEdit.PICKED && !openedCovers.containsKey(snapshot)) {
            val kept = openedFile(context, snapshot)
            withContext(work) {
                runCatching { if (kept.exists()) kept.readBytes() else source.cover(null)?.also { kept.parentFile?.mkdirs(); kept.writeBytes(it) } }.getOrNull()
            }?.let { openedCovers[snapshot] = it }
        }
    }
    var draft by remember { mutableStateOf(opened) }
    var saved by remember { mutableStateOf(opened) }
    var values by remember { mutableStateOf(first) }
    var coverReads by remember { mutableIntStateOf(0) }
    var open by rememberSaveable { mutableStateOf(openRow) }
    var focusOpen by remember { mutableStateOf(false) }
    var resets by remember { mutableStateOf(mapOf<Shared, Int>()) }
    var numbering by rememberSaveable { mutableStateOf(false) }
    var choosing by rememberSaveable { mutableStateOf(false) }
    var leaving by remember { mutableStateOf(false) }
    val songs = values.songs
    val shown = ordered(draft, songs)

    fun say(text: String) = scope.launch { notes.currentSnackbarData?.dismiss(); notes.showSnackbar(text) }

    LaunchedEffect(draft) {
        if (draft == saved || leaving) return@LaunchedEffect
        delay(SAVE_PAUSE_MS)
        // Cancel or Apply may have started meanwhile: their own save must be the last.
        if (leaving) return@LaunchedEffect
        val d = draft
        withContext(work) { runCatching { source.save(d) } }
            .onSuccess { saved = d }.onFailure { say(res.getString(R.string.manual_cant_save, failureText(it, res))) }
    }

    fun leave(to: ManualDraft, picture: ByteArray?) {
        if (leaving) return
        leaving = true
        scope.launch {
            withContext(work) {
                runCatching {
                    picture?.let(source::pick)
                    source.save(to)
                }
            }.onSuccess { openedCovers.remove(snapshot); openedFile(context, snapshot).delete(); onDone() }
                .onFailure { leaving = false; say(res.getString(R.string.manual_cant_save, failureText(it, res))) }
        }
    }
    val apply = { leave(draft, null) }
    val cancel = { leave(decode(snapshot), openedCovers[snapshot]) }
    var view by rememberSaveable { mutableStateOf(startView) }
    BackHandler(enabled = view == ManualView.FORM) { apply() }
    val search = remember { SearchModel(source, work, scope) { say(failureText(it, res)) } }
    LaunchedEffect(Unit) {
        search.fill(draft, songs)
        // The view outlives a rotation but the search doesn't: an edition or covers with nothing behind them go
        // back to the terms (Search Cover searches again when it can).
        when (view) {
            ManualView.EDITION -> if (search.opened == null) view = ManualView.SEARCH
            ManualView.COVER -> if (search.submitted == null) { if (search.canSearch()) search.search() else view = ManualView.SEARCH }
            else -> {}
        }
    }
    // Back on the form, a busy search's waiting retry stops.
    LaunchedEffect(view) { if (view == ManualView.FORM) search.stopRetry() }
    val current = currentCover(source, work, draft, values, coverReads)

    /** A cover from Search Cover or Import is in the draft: read the songs' values again, as after the photo picker. */
    fun took(v: ManualValues) {
        values = v; coverReads++
        draft = draft.copy(cover = CoverEdit.PICKED); saved = saved.copy(cover = CoverEdit.PICKED)
    }

    /** Import's Apply: the edition's ticked fields fill the draft (kept at once), its front cover too if ticked. */
    fun importEdition() {
        val release = search.opened ?: return
        val withCover = Chip.COVER in search.chips
        val fields = search.chips.fields()
        scope.launch {
            withContext(work) {
                runCatching {
                    val imported = source.import(fields)
                    source.save(imported.draft)
                    val taken = withCover && runCatching { source.takeCover(release) }.getOrDefault(false)
                    Triple(imported.draft, taken, if (taken) source.values() else null)
                }
            }.onSuccess { (d, taken, v) ->
                draft = d; saved = d
                v?.let { took(it) }
                resets = Shared.entries.associateWith { (resets[it] ?: 0) + 1 }
                open = null; focusOpen = false
                view = ManualView.FORM
                if (withCover && !taken) say(res.getString(R.string.manual_cover_kept))
            }.onFailure { say(res.getString(R.string.manual_cant_save, failureText(it, res))) }
        }
    }

    /** Use Cover: the picked edition's front cover, downloaded once; a failure keeps the current cover. */
    fun useCover() {
        val release = search.coverPick ?: run { view = ManualView.FORM; return }
        search.taking = true; search.takeFailed = false
        scope.launch {
            val r = withContext(work) { runCatching { if (source.takeCover(release)) source.values() else null } }
            search.taking = false
            val v = r.getOrNull()
            if (v == null) search.takeFailed = true else { took(v); view = ManualView.FORM }
        }
    }

    val picker = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            withContext(work) {
                runCatching {
                    val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() } ?: error("empty")
                    source.pick(bytes)
                    source.values()
                }
            }.onSuccess { v ->
                values = v; coverReads++
                draft = draft.copy(cover = CoverEdit.PICKED); saved = saved.copy(cover = CoverEdit.PICKED)
            }.onFailure { say(res.getString(R.string.manual_picture_failed, failureText(it, res))) }
        }
    }

    val list = rememberLazyListState()
    val firstRow = 8 + if (warnings(draft, songs).any) 1 else 0
    LaunchedEffect(open, focusOpen) {
        val o = open ?: return@LaunchedEffect
        if (focusOpen) list.animateScrollToItem(firstRow + o)
    }

    val subtitle = listOfNotNull(draft.shared.album.text() ?: fieldView(draft, songs, Shared.ALBUM).common,
        pluralStringResource(R.plurals.manual_songs, songs.size, songs.size)).joinToString(" · ")
    if (view != ManualView.FORM) {
        Box(Modifier.fillMaxSize()) {
            when (view) {
                ManualView.SEARCH -> SearchScreen(search, subtitle,
                    onBack = { view = if (search.forCover) ManualView.COVER else ManualView.FORM; search.forCover = false },
                    onOpen = { id -> search.open(id); view = ManualView.EDITION },
                    // ✎ from Search Cover: once the new search has answered, the covers show again.
                    onSearched = { if (search.forCover) { search.forCover = false; view = ManualView.COVER } })
                ManualView.EDITION -> EditionScreen(search, songs, onBack = { view = ManualView.SEARCH },
                    onCancel = { view = ManualView.FORM }, onApply = { importEdition() })
                else -> CoverScreen(search, current, onBack = { search.takeFailed = false; view = ManualView.FORM },
                    onEditTerms = { search.forCover = true; view = ManualView.SEARCH }, onUse = { useCover() }, onRetry = { useCover() })
            }
            SnackbarHost(notes, Modifier.align(Alignment.BottomCenter).padding(bottom = 80.dp))
        }
        return
    }
    Surface(Modifier.fillMaxSize(), color = scheme.background) {
        Column(Modifier.fillMaxSize().imePadding()) {
            TopBar(draft, songs, onBack = apply)
            Box(Modifier.weight(1f).fillMaxWidth()) {
                LazyColumn(Modifier.fillMaxSize(), state = list, contentPadding = PaddingValues(bottom = 16.dp)) {
                    item(key = "applies") { AppliesTo(draft, songs, longFile) { choosing = true } }
                    item(key = "cover") {
                        CoverRow(draft, values, current.picture,
                            onChoose = { picker.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)) },
                            onSearch = {
                                search.coverPick = null; search.takeFailed = false
                                if (search.submitted == null && search.canSearch()) search.search()
                                view = ManualView.COVER
                            },
                            onCover = { draft = draft.copy(cover = it) })
                    }
                    for (f in listOf(Shared.ALBUM, Shared.ALBUM_ARTIST, Shared.ARTIST)) item(key = f.name) {
                        SharedField(f, draft, songs, resets[f] ?: 0, Modifier.fillMaxWidth(), menuFor == f) { e, reset ->
                            draft = draft.copy(shared = draft.shared.with(f, e))
                            if (reset) resets = resets + (f to (resets[f] ?: 0) + 1)
                        }
                    }
                    item(key = "year") {
                        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            for (f in listOf(Shared.DATE, Shared.GENRE)) SharedField(f, draft, songs, resets[f] ?: 0,
                                Modifier.weight(1f), menuFor == f, side = 0.dp) { e, reset ->
                                draft = draft.copy(shared = draft.shared.with(f, e))
                                if (reset) resets = resets + (f to (resets[f] ?: 0) + 1)
                            }
                        }
                    }
                    item(key = "discs") {
                        // Three across; under one another when large text leaves no room. A text field won't shrink
                        // below 280 dp when asked its size, so FlowRow alone would always stack them.
                        if (androidx.compose.ui.platform.LocalDensity.current.fontScale <= 1.15f) Row(
                            Modifier.fillMaxWidth().padding(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            for (f in listOf(Shared.DISC, Shared.DISC_TOTAL, Shared.TRACK_TOTAL)) SharedField(f, draft, songs,
                                resets[f] ?: 0, Modifier.weight(1f), menuFor == f, side = 0.dp) { e, reset ->
                                draft = draft.copy(shared = draft.shared.with(f, e))
                                if (reset) resets = resets + (f to (resets[f] ?: 0) + 1)
                            }
                        } else FlowRow(Modifier.fillMaxWidth().padding(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), maxItemsInEachRow = 3) {
                            for (f in listOf(Shared.DISC, Shared.DISC_TOTAL, Shared.TRACK_TOTAL)) SharedField(f, draft, songs,
                                resets[f] ?: 0, Modifier.weight(1f).widthIn(min = 108.dp), menuFor == f, side = 0.dp) { e, reset ->
                                draft = draft.copy(shared = draft.shared.with(f, e))
                                if (reset) resets = resets + (f to (resets[f] ?: 0) + 1)
                            }
                        }
                    }
                    // Sticky, so Number from… is never half under the top bar.
                    stickyHeader(key = "tracks") { TracksHeader(shown.size) { numbering = true } }
                    val w = warnings(draft, songs)
                    if (w.any) item(key = "warn") { WarningLine(w) }
                    itemsIndexed(shown, key = { _, s -> s.source.toString() }) { i, s ->
                        if (open == i) {
                            OpenRow(draft, s, i, shown.size, longFile, focus = focusOpen || openRow == null,
                                onDraft = { draft = it },
                                onScroll = { list.scrollBy(it) },
                                onMove = { by -> draft = move(draft, songs, i, by); open = i + by },
                                onNext = {
                                    if (i + 1 < shown.size) { open = i + 1; focusOpen = true } else { open = null; focusOpen = false }
                                })
                        } else {
                            TrackRow(draft, s, number(draft, s).toIntOrNull()?.let { it in w.twice } == true) {
                                open = i; focusOpen = true
                            }
                        }
                    }
                }
                SnackbarHost(notes, Modifier.align(Alignment.BottomCenter))
            }
            if (!WindowInsets.isImeVisible) BottomBar(onCancel = cancel, onApply = apply)
        }
    }
    if (numbering) NumberFrom(onDismiss = { numbering = false }) { n ->
        numbering = false; draft = numberFrom(draft, songs, n)
    }
    if (choosing) AppliesDialog(draft, songs, onDismiss = { choosing = false }) { file, on ->
        draft = tick(draft, songs, file, on)
    }
}

// ---- the top bar and the bar at the thumb

@Composable
private fun TopBar(draft: ManualDraft, songs: List<ManualSong>, onBack: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val album = draft.shared.album.text() ?: fieldView(draft, songs, Shared.ALBUM).common
    val count = pluralStringResource(R.plurals.manual_songs, songs.size, songs.size)
    Row(
        Modifier.fillMaxWidth().statusBarsPadding().heightIn(min = 56.dp).padding(horizontal = 4.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconButton(onClick = onBack, modifier = Modifier.size(48.dp)) {
            Icon(Icons.AutoMirrored.Outlined.ArrowBack, stringResource(R.string.job_back))
        }
        Column(Modifier.weight(1f).padding(start = 4.dp)) {
            Text(stringResource(R.string.manual_title), fontSize = 20.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface)
            Text(
                listOfNotNull(album, count).joinToString(" · "), fontSize = 14.sp, color = scheme.onSurfaceVariant,
                maxLines = 1, overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun BottomBar(onCancel: () -> Unit, onApply: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    HorizontalDivider(color = scheme.outlineVariant)
    val cancel = stringResource(R.string.manual_cancel)
    val cancelTip = stringResource(R.string.manual_cancel_tip)
    val apply = stringResource(R.string.manual_apply)
    val applyTip = stringResource(R.string.manual_apply_tip)
    Box(Modifier.fillMaxWidth().navigationBarsPadding().heightIn(min = 64.dp).padding(horizontal = 16.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center) {
        com.dnklhrzmnn.herbsremixer.ui.ButtonPair(cancel, apply, icon = true, first = { m ->
            FilledTonalButton(onClick = onCancel, modifier = m.heightIn(min = 48.dp).semantics { contentDescription = "$cancel: $cancelTip" }) {
                Text(cancel, fontSize = 16.sp, fontWeight = FontWeight.Bold, textAlign = androidx.compose.ui.text.style.TextAlign.Center)
            }
        }, main = { m, icon ->
            Button(onClick = onApply, modifier = m.heightIn(min = 48.dp).semantics { contentDescription = "$apply: $applyTip" }) {
                if (icon) { Icon(Icons.Outlined.Check, null, Modifier.size(20.dp)); Spacer(Modifier.width(8.dp)) }
                Text(apply, fontSize = 16.sp, fontWeight = FontWeight.Bold, textAlign = androidx.compose.ui.text.style.TextAlign.Center)
            }
        })
    }
}

// ---- the album form

@Composable
private fun AppliesTo(draft: ManualDraft, songs: List<ManualSong>, longFile: Boolean, onOpen: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val on = ticked(draft, songs).size
    Row(
        Modifier.fillMaxWidth().padding(start = 20.dp, end = 16.dp, top = 8.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(stringResource(R.string.manual_applies_to), fontSize = 14.sp, color = scheme.onSurfaceVariant)
        Spacer(Modifier.width(12.dp))
        val label = pluralStringResource(R.plurals.manual_applies_count, songs.size, on, songs.size)
        if (longFile) {
            Text(stringResource(R.string.manual_together), fontSize = 14.sp, color = scheme.onSurfaceVariant)
        } else {
            FilledTonalButton(onClick = onOpen, modifier = Modifier.heightIn(min = 48.dp),
                contentPadding = PaddingValues(start = 14.dp, end = 8.dp)) {
                Text(label, fontSize = 14.sp)
                Icon(Icons.Outlined.ArrowDropDown, null)
            }
        }
    }
}

@Composable
private fun AppliesDialog(draft: ManualDraft, songs: List<ManualSong>, onDismiss: () -> Unit, onTick: (ULong, Boolean) -> Unit) {
    val on = tickedFiles(draft, songs).toSet()
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.manual_applies_to)) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                songs.distinctBy { it.fileId }.forEach { s ->
                    val checked = s.fileId in on
                    Row(
                        Modifier.fillMaxWidth().heightIn(min = 48.dp).toggleable(checked, role = Role.Checkbox) { onTick(s.fileId, it) },
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Checkbox(checked, onCheckedChange = null)
                        Text(s.fileName, Modifier.padding(start = 12.dp), fontSize = 15.sp)
                    }
                }
            }
        },
        confirmButton = { TextButton(onClick = onDismiss, modifier = Modifier.heightIn(min = 48.dp)) { Text(stringResource(R.string.manual_apply)) } },
    )
}

/** The cover's facts the most ticked songs share. */
private fun commonCover(draft: ManualDraft, songs: List<ManualSong>): Pair<CoverFacts, ULong>? =
    ticked(draft, songs).mapNotNull { s -> s.cover?.let { it to s.fileId } }
        .groupBy { it.first }.maxByOrNull { it.value.size }?.let { it.key to it.value.first().second }

/** The draft's cover as the editor and Search Cover show it: its picture, how many songs have it, its size. */
@Composable
private fun currentCover(source: ManualSource, work: CoroutineContext, draft: ManualDraft, values: ManualValues, reads: Int): CurrentCover {
    val songs = values.songs
    val on = ticked(draft, songs)
    val common = commonCover(draft, songs)
    val picked = draft.cover == CoverEdit.PICKED
    val file = if (picked) null else common?.second
    var picture by remember { mutableStateOf<androidx.compose.ui.graphics.ImageBitmap?>(null) }
    LaunchedEffect(file, picked, reads) {
        picture = if (!picked && file == null) null else withContext(work) {
            runCatching { source.cover(file) }.getOrNull()?.let { b ->
                BitmapFactory.decodeByteArray(b, 0, b.size)?.asImageBitmap()
            }
        }
    }
    val facts = if (picked) values.pickedCover else common?.first
    val withCover = on.count { it.cover != null }
    val line = when {
        picked -> stringResource(R.string.manual_cover_picked)
        withCover == 0 -> stringResource(R.string.manual_cover_none)
        else -> pluralStringResource(R.plurals.manual_cover_on, on.size, withCover, on.size)
    }
    return CurrentCover(picture, line, facts?.let { f ->
        if (f.width > 0u) stringResource(R.string.manual_cover_facts, f.width.toInt(), f.height.toInt(), f.format) else f.format
    })
}

@Composable
private fun CoverRow(
    draft: ManualDraft, values: ManualValues, picture: androidx.compose.ui.graphics.ImageBitmap?,
    onChoose: () -> Unit, onSearch: () -> Unit, onCover: (CoverEdit) -> Unit,
) {
    val scheme = MaterialTheme.colorScheme
    val songs = values.songs
    val on = ticked(draft, songs)
    val common = commonCover(draft, songs)
    val withCover = on.count { it.cover != null }
    val picked = draft.cover == CoverEdit.PICKED
    val facts = if (picked) values.pickedCover else common?.first
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            val shape = RoundedCornerShape(8.dp)
            Box(
                Modifier.size(72.dp).clip(shape).background(scheme.surfaceVariant).border(1.dp, scheme.outlineVariant, shape)
                    .alpha(if (draft.cover == CoverEdit.REMOVE) 0.38f else 1f),
            ) {
                picture?.let {
                    Image(it, stringResource(R.string.manual_cover), Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
                }
            }
            Column(Modifier.padding(start = 14.dp)) {
                Text(stringResource(R.string.manual_cover), fontSize = 15.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface)
                val state = when (draft.cover) {
                    CoverEdit.PICKED -> stringResource(R.string.manual_cover_picked)
                    CoverEdit.REMOVE -> stringResource(R.string.manual_removes, withCover)
                    CoverEdit.KEEP -> if (withCover == 0) stringResource(R.string.manual_cover_none)
                        else pluralStringResource(R.plurals.manual_cover_keep, on.size, withCover, on.size)
                }
                val tone = when (draft.cover) {
                    CoverEdit.PICKED -> scheme.primary; CoverEdit.REMOVE -> Remixer.colors.warn; else -> scheme.onSurfaceVariant
                }
                Text(state, fontSize = 13.sp, color = tone)
                facts?.let { f ->
                    Text(
                        if (f.width > 0u) stringResource(R.string.manual_cover_facts, f.width.toInt(), f.height.toInt(), f.format) else f.format,
                        fontSize = 13.sp, color = scheme.onSurfaceVariant,
                        textDecoration = if (draft.cover == CoverEdit.REMOVE) TextDecoration.LineThrough else null,
                    )
                }
            }
        }
        Spacer(Modifier.size(10.dp))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            val pad = PaddingValues(horizontal = 14.dp)
            val choose = stringResource(R.string.manual_choose_picture)
            val tip = stringResource(R.string.manual_choose_picture_tip)
            FilledTonalButton(onClick = onChoose, contentPadding = pad, modifier = Modifier.heightIn(min = 48.dp).semantics { contentDescription = "$choose: $tip" }) {
                Text(choose, fontWeight = FontWeight.Bold)
            }
            val find = stringResource(R.string.manual_search_cover)
            val findTip = stringResource(R.string.manual_search_cover_tip)
            FilledTonalButton(onClick = onSearch, contentPadding = pad, modifier = Modifier.heightIn(min = 48.dp).semantics { contentDescription = "$find: $findTip" }) {
                Text(find, fontWeight = FontWeight.Bold)
            }
            if (draft.cover == CoverEdit.KEEP) {
                val remove = stringResource(R.string.manual_remove)
                val removeTip = stringResource(R.string.manual_remove_cover_tip)
                if (withCover > 0) FilledTonalButton(onClick = { onCover(CoverEdit.REMOVE) }, contentPadding = pad,
                    modifier = Modifier.heightIn(min = 48.dp).semantics { contentDescription = "$remove: $removeTip" }) {
                    Text(stringResource(R.string.manual_remove), fontWeight = FontWeight.Bold)
                }
            } else {
                FilledTonalButton(onClick = { onCover(CoverEdit.KEEP) }, contentPadding = pad, modifier = Modifier.heightIn(min = 48.dp)) {
                    Text(stringResource(R.string.manual_keep), fontWeight = FontWeight.Bold)
                }
            }
        }
    }
}

@Composable
private fun label(f: Shared): String = stringResource(when (f) {
    Shared.ALBUM -> R.string.manual_album; Shared.ALBUM_ARTIST -> R.string.manual_album_artist
    Shared.ARTIST -> R.string.manual_track_artist; Shared.DATE -> R.string.manual_year; Shared.GENRE -> R.string.manual_genre
    Shared.DISC -> R.string.manual_disc_number; Shared.DISC_TOTAL -> R.string.manual_disc_count
    Shared.TRACK_TOTAL -> R.string.manual_tracks_on_disc
})

/**
 * One shared field (layout.md, Android 3-6): Keep shows the songs' common value or Varies; a typed value turns it
 * blue and says how many songs it sets; ▾ lists Keep, each value with its count, then Remove. [reset] changes when
 * the menu sets the field, so the text follows it.
 */
@Composable
private fun SharedField(
    f: Shared, draft: ManualDraft, songs: List<ManualSong>, reset: Int, modifier: Modifier, menuOpen: Boolean,
    side: androidx.compose.ui.unit.Dp = 16.dp, onEdit: (FieldEdit, Boolean) -> Unit,
) {
    var fieldWidth by remember { mutableIntStateOf(0) }
    var focused by remember { mutableStateOf(false) }
    val scheme = MaterialTheme.colorScheme
    val warn = Remixer.colors.warn
    val view = fieldView(draft, songs, f)
    val edit = view.edit
    var text by remember(reset) {
        mutableStateOf(when (edit) { is FieldEdit.Set -> edit.v1; FieldEdit.Remove -> view.old.orEmpty(); FieldEdit.Keep -> view.common.orEmpty() })
    }
    var menu by remember { mutableStateOf(menuOpen) }
    val name = label(f)
    val accent = when (edit) { is FieldEdit.Set -> scheme.primary; FieldEdit.Remove -> warn; FieldEdit.Keep -> null }
    val colors = OutlinedTextFieldDefaults.colors(
        unfocusedBorderColor = accent ?: scheme.outline, focusedBorderColor = accent ?: scheme.primary,
        unfocusedLabelColor = accent ?: scheme.onSurfaceVariant, focusedLabelColor = accent ?: scheme.primary,
    )
    val helper: String? = when {
        edit is FieldEdit.Set -> pluralStringResource(R.plurals.manual_sets, view.songs, view.songs)
        edit is FieldEdit.Remove -> stringResource(R.string.manual_removes, view.songs)
        view.varies -> stringResource(R.string.manual_keeps_each)
        else -> null
    }
    Box(modifier.padding(start = side, end = side, top = 6.dp, bottom = 2.dp)) {
        OutlinedTextField(
            value = text,
            onValueChange = { t -> text = t; onEdit(typedShared(view, t), false) },
            label = { Text(name, maxLines = 1, overflow = TextOverflow.Ellipsis) },
            placeholder = if (view.varies && edit is FieldEdit.Keep) {
                { Text(stringResource(R.string.manual_varies), fontStyle = FontStyle.Italic, color = scheme.onSurfaceVariant) }
            } else null,
            visualTransformation = if (!focused && view.varies && edit is FieldEdit.Keep)
                Hint(stringResource(R.string.manual_varies), scheme.onSurfaceVariant) else VisualTransformation.None,
            textStyle = MaterialTheme.typography.bodyLarge.copy(
                fontWeight = if (edit is FieldEdit.Set) FontWeight.Bold else FontWeight.Normal,
                textDecoration = if (edit is FieldEdit.Remove) TextDecoration.LineThrough else null,
                color = if (edit is FieldEdit.Remove) scheme.onSurfaceVariant else scheme.onSurface,
            ),
            singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = if (f.numeric) KeyboardType.Number else KeyboardType.Text, imeAction = ImeAction.Next),
            trailingIcon = {
                IconButton(onClick = { menu = true }, modifier = Modifier.size(48.dp)) {
                    Icon(Icons.Outlined.ArrowDropDown, stringResource(R.string.manual_choices, name))
                }
            },
            supportingText = helper?.let { h -> { Text(h, color = accent ?: scheme.onSurfaceVariant, maxLines = 2) } },
            colors = colors,
            modifier = Modifier.fillMaxWidth().onSizeChanged { fieldWidth = it.width }.onFocusChanged { focused = it.isFocused },
        )
        val density = androidx.compose.ui.platform.LocalDensity.current
        DropdownMenu(
            expanded = menu, onDismissRequest = { menu = false },
            // As wide as its field, so names stay on one line and the counts form one column.
            modifier = with(density) { Modifier.width(fieldWidth.toDp().coerceAtLeast(240.dp)) },
            containerColor = scheme.surfaceContainerLow,
            border = BorderStroke(1.dp, scheme.outlineVariant),
            shadowElevation = 6.dp,
        ) {
            val keepText = stringResource(R.string.manual_keep_value, view.common ?: stringResource(R.string.manual_varies))
            Choice(keepText, null, edit is FieldEdit.Keep) { menu = false; onEdit(keep(), true) }
            for ((v, n) in view.values) {
                Choice(v, pluralStringResource(R.plurals.manual_songs, n, n), edit.text() == v) {
                    menu = false; onEdit(if (v == view.common) keep() else FieldEdit.Set(v), true)
                }
            }
            HorizontalDivider(color = scheme.outlineVariant)
            Choice(pluralStringResource(R.plurals.manual_remove_from, view.songs, view.songs), null, edit is FieldEdit.Remove, warn) {
                menu = false; onEdit(FieldEdit.Remove, true)
            }
        }
    }
}

@Composable
private fun Choice(text: String, count: String?, on: Boolean, tone: androidx.compose.ui.graphics.Color? = null, onClick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    DropdownMenuItem(
        text = {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(text, Modifier.weight(1f), fontSize = 16.sp, color = tone ?: scheme.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
                count?.let { Spacer(Modifier.width(16.dp)); Text(it, fontSize = 14.sp, color = scheme.onSurfaceVariant) }
            }
        },
        leadingIcon = { if (on) Icon(Icons.Outlined.Check, null) else Spacer(Modifier.size(24.dp)) },
        modifier = Modifier.heightIn(min = 48.dp).background(if (on) scheme.secondaryContainer else androidx.compose.ui.graphics.Color.Transparent),
        onClick = onClick,
    )
}

// ---- the track list

@Composable
private fun TracksHeader(count: Int, onNumber: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.background).padding(start = 20.dp, end = 16.dp, top = 16.dp, bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(pluralStringResource(R.plurals.manual_tracks, count, count), Modifier.weight(1f), fontSize = 16.sp,
            fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurface)
        FilledTonalButton(onClick = onNumber, modifier = Modifier.heightIn(min = 48.dp)) {
            Text(stringResource(R.string.manual_number_from), fontWeight = FontWeight.Bold)
        }
    }
}

@Composable
private fun WarningLine(w: Warnings) {
    val c = Remixer.colors
    val and = stringResource(R.string.manual_and)
    val parts = buildList {
        if (w.twice.isNotEmpty()) add(stringResource(R.string.manual_warn_twice, w.twice.joinToString(and)))
        if (w.untitled.isNotEmpty()) add(stringResource(R.string.manual_warn_untitled, w.untitled.joinToString(and)))
        w.countBelow?.let { add(stringResource(R.string.manual_warn_count, it)) }
    }
    val text = parts.joinToString(" · ").replaceFirstChar { it.uppercase() }
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp).clip(RoundedCornerShape(10.dp))
            .background(c.warnBackground).border(1.dp, c.warn, RoundedCornerShape(10.dp)).padding(horizontal = 12.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(Icons.Outlined.WarningAmber, null, Modifier.size(20.dp), tint = c.warn)
        Spacer(Modifier.width(10.dp))
        Text(text, fontSize = 14.sp, fontWeight = FontWeight.Bold, color = c.warn)
    }
}

@Composable
private fun NumberBadge(n: String, twice: Boolean) {
    val c = Remixer.colors
    val scheme = MaterialTheme.colorScheme
    Box(
        Modifier.widthIn(min = 36.dp).clip(RoundedCornerShape(6.dp)).background(if (twice) c.warnBackground else scheme.surfaceVariant)
            .then(if (twice) Modifier.border(1.dp, c.warn, RoundedCornerShape(6.dp)) else Modifier).padding(horizontal = 6.dp, vertical = 3.dp),
        contentAlignment = Alignment.Center,
    ) { Text(n.ifEmpty { "–" }, fontSize = 14.sp, fontWeight = FontWeight.Bold, color = if (twice) c.warn else scheme.onSurface) }
}

@Composable
private fun TrackRow(draft: ManualDraft, s: ManualSong, twice: Boolean, onOpen: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val t = title(draft, s)
    Row(
        Modifier.fillMaxWidth().clickable(onClick = onOpen).heightIn(min = 56.dp).padding(start = 16.dp, end = 20.dp, top = 8.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        NumberBadge(number(draft, s), twice)
        Column(Modifier.weight(1f).padding(start = 12.dp)) {
            if (t.isNotBlank()) Text(t, fontSize = 16.sp, color = scheme.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis)
            else Text(stringResource(R.string.manual_title_missing_plain), fontSize = 16.sp, fontStyle = FontStyle.Italic, color = Remixer.colors.warn)
            Text(s.fileName, fontSize = 13.sp, color = scheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Text(clock(s.lengthMs), Modifier.padding(start = 8.dp), fontSize = 14.sp, color = scheme.onSurfaceVariant)
    }
}

/**
 * The open row (layout.md, Android 7): Title, No., Disc and Artist, Move Up and Move Down at 48 dp. The keyboard's
 * Next goes to the next title; the row stays above the keyboard.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun OpenRow(
    draft: ManualDraft, s: ManualSong, index: Int, count: Int, longFile: Boolean, focus: Boolean,
    onDraft: (ManualDraft) -> Unit, onScroll: suspend (Float) -> Unit, onMove: (Int) -> Unit, onNext: () -> Unit,
) {
    val scheme = MaterialTheme.colorScheme
    val c = Remixer.colors
    var rowBottom by remember { mutableStateOf(0f) }
    val root = androidx.compose.ui.platform.LocalView.current.rootView
    val focusTitle = remember { FocusRequester() }
    val into = remember { BringIntoViewRequester() }
    var cardHeight by remember { mutableIntStateOf(0) }
    var cardWidth by remember { mutableIntStateOf(0) }
    var rowFocused by remember { mutableStateOf(false) }
    val gap = with(androidx.compose.ui.platform.LocalDensity.current) { 16.dp.toPx() }
    LaunchedEffect(s.source, focus) { if (focus) runCatching { focusTitle.requestFocus() } }
    var titleText by remember(s.source) { mutableStateOf(title(draft, s)) }
    var numberText by remember(s.source, rowOf(draft, s.source).track) { mutableStateOf(number(draft, s)) }
    var discText by remember(s.source) { mutableStateOf(rowOf(draft, s.source).disc.text().orEmpty()) }
    var artistText by remember(s.source) { mutableStateOf(rowOf(draft, s.source).artist.text().orEmpty()) }
    Column(
        Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp).bringIntoViewRequester(into)
            .onSizeChanged { cardHeight = it.height; cardWidth = it.width }
            .onGloballyPositioned { rowBottom = it.positionInWindow().y + it.size.height }
            .onFocusChanged { rowFocused = it.hasFocus }
            .clip(RoundedCornerShape(14.dp)).background(scheme.surfaceContainerLow)
            .border(1.5.dp, scheme.primary, RoundedCornerShape(14.dp)).padding(start = 12.dp, end = 8.dp, top = 4.dp, bottom = 12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("${s.fileName} · ${clock(s.lengthMs)}", Modifier.weight(1f), fontSize = 13.sp, color = scheme.onSurfaceVariant,
                maxLines = 2, overflow = TextOverflow.Ellipsis)
            if (!longFile) {
                FilledTonalIconButton(onClick = { onMove(-1) }, enabled = index > 0, modifier = Modifier.size(48.dp)) {
                    Icon(Icons.Outlined.KeyboardArrowUp, stringResource(R.string.manual_move_up))
                }
                Spacer(Modifier.width(8.dp))
                FilledTonalIconButton(onClick = { onMove(1) }, enabled = index < count - 1, modifier = Modifier.size(48.dp)) {
                    Icon(Icons.Outlined.KeyboardArrowDown, stringResource(R.string.manual_move_down))
                }
            }
        }
        Spacer(Modifier.size(8.dp))
        val missing = titleText.isBlank()
        OutlinedTextField(
            value = titleText,
            onValueChange = { titleText = it; onDraft(setTitle(draft, s, it)) },
            label = { Text(stringResource(R.string.manual_title_field)) },
            singleLine = true,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Next),
            keyboardActions = KeyboardActions(onNext = { onNext() }),
            supportingText = if (missing) { { Text(stringResource(R.string.manual_title_missing_plain), color = c.warn) } } else null,
            modifier = Modifier.fillMaxWidth().wholeDpHeight().focusRequester(focusTitle),
        )
        // The file's own title, a target of its own below the field.
        val hint = s.suggestedTitle
        if (missing && hint != null) Spacer(Modifier.size(8.dp))
        if (missing && hint != null) TextButton(
            onClick = { titleText = hint; onDraft(setTitle(draft, s, hint)) },
            modifier = Modifier.heightIn(min = 48.dp),
        ) { Text(stringResource(R.string.manual_use_file_title, hint), fontWeight = FontWeight.Bold) }
        Spacer(Modifier.size(8.dp))
        var discFocused by remember { mutableStateOf(false) }
        var artistFocused by remember { mutableStateOf(false) }
        // No., Disc and Artist share the row 0.9 : 0.8 : 2, the first two in whole dp so the 8 dp gaps stay exact.
        androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxWidth()) {
        val unit = (maxWidth - 16.dp) / 3.7f
        val noW = kotlin.math.floor((unit * 0.9f).value).dp
        val discW = kotlin.math.floor((unit * 0.8f).value).dp
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(
                value = numberText, onValueChange = { t -> numberText = t.filter { it in '0'..'9' }; onDraft(setNumber(draft, s, numberText)) },
                label = { Text(stringResource(R.string.manual_no), maxLines = 1) }, singleLine = true,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Next),
                modifier = Modifier.width(noW),
            )
            OutlinedTextField(
                value = discText, onValueChange = { t -> discText = t.filter { it in '0'..'9' }; onDraft(setDisc(draft, s, discText)) },
                label = { Text(stringResource(R.string.manual_disc), maxLines = 1) }, singleLine = true,
                placeholder = { Text(disc(draft.copy(rows = emptyList()), s), color = scheme.onSurfaceVariant, fontStyle = FontStyle.Italic) },
                visualTransformation = if (discFocused) VisualTransformation.None else Hint(disc(draft.copy(rows = emptyList()), s), scheme.onSurfaceVariant),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Next),
                modifier = Modifier.width(discW).onFocusChanged { discFocused = it.isFocused },
            )
            val (own, grey) = artist(draft.copy(rows = draft.rows.map { if (it.source == s.source) it.copy(artist = keep()) else it }), s)
            OutlinedTextField(
                value = artistText, onValueChange = { t -> artistText = t; onDraft(setArtist(draft, s, t)) },
                label = { Text(stringResource(R.string.manual_artist), maxLines = 1) }, singleLine = true,
                placeholder = {
                    Text(own.ifEmpty { stringResource(R.string.manual_same_as_album) }, color = scheme.onSurfaceVariant,
                        fontStyle = if (grey || own.isEmpty()) FontStyle.Italic else FontStyle.Normal, maxLines = 1, overflow = TextOverflow.Ellipsis)
                },
                visualTransformation = if (artistFocused) VisualTransformation.None
                    else Hint(own.ifEmpty { stringResource(R.string.manual_same_as_album) }, scheme.onSurfaceVariant, grey || own.isEmpty()),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Next),
                keyboardActions = KeyboardActions(onNext = { onNext() }),
                modifier = Modifier.weight(1f).onFocusChanged { artistFocused = it.isFocused },
            )
        }
        }
    }
    LaunchedEffect(focus) { if (focus) into.bringIntoView() }
    // While the keyboard is up, the whole open row sits above it, not only the focused field: again each time the
    // keyboard's height or the row's own height changes (larger text).
    val imeBottom = WindowInsets.ime.getBottom(androidx.compose.ui.platform.LocalDensity.current)
    LaunchedEffect(imeBottom, cardHeight, rowFocused) {
        if (imeBottom > 0 && rowFocused) {
            // bringIntoView can stay suspended while the list settles (the device test saw it never return), so it
            // runs beside the check that matters: measure the row against the keyboard's top and scroll by what is
            // left under it, until none is.
            launch { delay(50); into.bringIntoView(androidx.compose.ui.geometry.Rect(0f, 0f, cardWidth.toFloat(), cardHeight + gap)) }
            repeat(10) {
                delay(120)
                val over = rowBottom + gap - (root.height - imeBottom)
                if (over <= 1f) return@LaunchedEffect
                onScroll(over)
            }
        }
    }
}

@Composable
private fun NumberFrom(onDismiss: () -> Unit, onNumber: (Int) -> Unit) {
    var text by rememberSaveable { mutableStateOf("1") }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.manual_number_from_title)) },
        text = {
            Column {
                Text(stringResource(R.string.manual_number_from_line), fontSize = 15.sp)
                Spacer(Modifier.size(12.dp))
                OutlinedTextField(
                    value = text, onValueChange = { text = it.filter { it in '0'..'9' }.take(4) },
                    label = { Text(stringResource(R.string.manual_first_number)) }, singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(onDone = { text.toIntOrNull()?.let(onNumber) }),
                )
            }
        },
        confirmButton = {
            TextButton(onClick = { text.toIntOrNull()?.let(onNumber) }, enabled = text.toIntOrNull() != null,
                modifier = Modifier.heightIn(min = 48.dp)) { Text(stringResource(R.string.manual_number)) }
        },
        dismissButton = {
            TextButton(onClick = onDismiss, modifier = Modifier.heightIn(min = 48.dp)) { Text(stringResource(R.string.manual_cancel)) }
        },
    )
}

/**
 * What an empty field starts from (Varies, the album's disc, Same as album), drawn in grey while it isn't focused.
 * As the field's own text, it floats the label as the mockup's frames 3 and 5 draw it; typing replaces it.
 */
private data class Hint(val text: String, val color: androidx.compose.ui.graphics.Color, val italic: Boolean = true) : VisualTransformation {
    override fun filter(text: AnnotatedString): TransformedText =
        if (text.isNotEmpty() || this.text.isEmpty()) TransformedText(text, OffsetMapping.Identity)
        else TransformedText(
            AnnotatedString(this.text, SpanStyle(color = color, fontStyle = if (italic) FontStyle.Italic else FontStyle.Normal)),
            object : OffsetMapping {
                override fun originalToTransformed(offset: Int) = 0
                override fun transformedToOriginal(offset: Int) = 0
            },
        )
}

/** Where the picked cover as Edit Tags opened is kept, so Cancel can put it back after the process was stopped. */
private fun openedFile(context: android.content.Context, snapshot: String) =
    java.io.File(context.cacheDir, "manual-opened/${snapshot.hashCode().toUInt()}.img")
