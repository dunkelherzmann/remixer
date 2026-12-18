package com.dnklhrzmnn.herbsremixer.ui.job.release

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Sync
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.WarningAmber
import androidx.compose.material.icons.automirrored.outlined.KeyboardArrowRight
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.core.BackendException
import com.dnklhrzmnn.herbsremixer.core.Candidate
import com.dnklhrzmnn.herbsremixer.core.CandidatesView
import com.dnklhrzmnn.herbsremixer.core.LengthPair
import com.dnklhrzmnn.herbsremixer.core.MediaHint
import com.dnklhrzmnn.herbsremixer.theme.Remixer
import com.dnklhrzmnn.herbsremixer.ui.job.shell.LocalReleaseAdvance
import com.dnklhrzmnn.herbsremixer.ui.job.split.length
import com.dnklhrzmnn.herbsremixer.ui.queue.QueueQuestion
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.coroutines.CoroutineContext
import kotlin.coroutines.EmptyCoroutineContext
import kotlin.math.abs
import kotlin.math.roundToLong
import com.dnklhrzmnn.herbsremixer.ui.failureText

/** How long the Artist and Album fields wait after the last key before searching again. */
const val SEARCH_PAUSE_MS = 1_000L

/**
 * The Release step (§10.3, design/candidates.png) on [source]. The best match used automatically shows as one big
 * answer with the others in short rows under it; otherwise, or after a tap on another release, the tags from the
 * file name (a change searches again) and every release best first, the open one with its versions to pick from.
 * Compare Lengths opens a sheet; Use This Release uses the open release's picked version and calls [onUsed].
 * [reads] counts changes from elsewhere (the job's change events): each reads the releases again. Calls run on
 * [work]. [browseFor] (a release open in the full list) and [compareOpen] open the screen in that state for a picture.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ReleasePicker(
    source: ReleaseSource,
    covers: Covers = Covers { null },
    reads: Int = 0,
    work: CoroutineContext = EmptyCoroutineContext,
    onUsed: () -> Unit = {},
    browseFor: Int? = null,
    compareOpen: Boolean = false,
    searchingNow: Boolean = false,
    useTipOpen: Boolean = false,
    onEditTags: (() -> Unit)? = null,
    onSearch: (() -> Unit)? = null,
) {
    var view by remember { mutableStateOf(runCatching { source.candidates() }) }
    val level = remember { runCatching { source.bestMatchLevel() }.getOrDefault(85) }
    val advance = LocalReleaseAdvance.current
    val v = view.getOrElse { e ->
        DisposableEffect(advance) {
            advance?.beforeLeaving = { needsRelease, go -> if (!needsRelease) go() }
            onDispose { advance?.beforeLeaving = null }
        }
        Box(Modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
            Text(stringResource(R.string.release_cant_read, says(e, LocalContext.current.resources)), color = MaterialTheme.colorScheme.error)
        }
        return
    }
    var browsing by remember { mutableStateOf(browseFor != null || !v.autoPicked) }
    // The open release by its id, so a fresh read (a new search) keeps it open where it is still listed.
    var openId by remember { mutableStateOf((browseFor ?: opened(v))?.let { v.candidates.getOrNull(it)?.release?.id }) }
    val open = v.candidates.indexOfFirst { it.release.id == openId }.takeIf { it >= 0 } ?: opened(v)
    var version by remember { mutableStateOf(open?.let { versionPick(v.candidates[it], v.pickedReleaseId) }) }
    var comparing by remember { mutableStateOf(compareOpen) }
    var artist by remember { mutableStateOf(v.hints.artist?.text.orEmpty()) }
    var album by remember { mutableStateOf(v.hints.album?.text.orEmpty()) }
    var searched by remember { mutableStateOf(artist to album) }
    var searching by remember { mutableStateOf(searchingNow) }
    val searches = remember { intArrayOf(0) }
    var using by remember { mutableStateOf(false) }
    val notes = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()
    val res = LocalContext.current.resources

    fun say(text: String) = scope.launch {
        notes.currentSnackbarData?.dismiss()
        notes.showSnackbar(text, duration = SnackbarDuration.Short)
    }

    fun show(nv: CandidatesView) {
        view = Result.success(nv)
        val i = nv.candidates.indexOfFirst { it.release.id == openId }.takeIf { it >= 0 } ?: opened(nv)
        openId = i?.let { nv.candidates[it].release.id }
        val c = i?.let { nv.candidates[it] }
        // The version stays where the user put it while it is still one of the open release's.
        if (c == null) version = null
        else if (version == null || (c.release.id != version && c.versions.none { it.releaseId == version })) {
            version = versionPick(c, nv.pickedReleaseId)
        }
    }

    fun pick(i: Int) {
        val c = v.candidates[i]
        if (c.release.id != openId) version = versionPick(c, v.pickedReleaseId)
        openId = c.release.id
        browsing = true
    }

    fun search() {
        val want = artist to album
        if (want == searched) return
        val before = searched
        searched = want
        searching = true
        // Only the newest search's answer counts: an older one that comes back later is dropped.
        val mine = ++searches[0]
        scope.launch {
            val r = runCatching { withContext(work) { source.search(want.first, want.second) } }
            if (mine != searches[0]) return@launch
            searching = false
            r.onSuccess { show(it) }.onFailure {
                // Not searched after all: the Search key or the next pause tries again.
                searched = before
                say(says(it, res))
            }
        }
    }

    fun use(id: String, after: () -> Unit = {}) {
        if (using || searching) return
        using = true
        scope.launch {
            val r = runCatching { withContext(work) { source.use(id); source.candidates() } }
            using = false
            r.onSuccess { nv ->
                comparing = false
                show(nv)
                val c = holding(nv.candidates, id)?.let { nv.candidates[it] }
                if (c != null) say(res.getString(R.string.release_used, sheetTitle(c, id, countries(res))))
                onUsed()
                after()
            }.onFailure { say(says(it, res)) }
        }
    }

    LaunchedEffect(reads) {
        if (reads == 0) return@LaunchedEffect
        runCatching { withContext(work) { source.candidates() } }.onSuccess { show(it) }
    }
    // A change to Artist or Album searches again once typing pauses.
    LaunchedEffect(artist, album) {
        if (artist to album == searched) return@LaunchedEffect
        delay(SEARCH_PAUSE_MS)
        search()
    }

    val auto = !browsing && v.autoPicked && v.candidates.isNotEmpty()
    val usedId = if (auto) v.pickedReleaseId else version
    val pending = usedId?.takeIf { it != v.pickedReleaseId }
    var destination by remember(pending) { mutableStateOf<(() -> Unit)?>(null) }
    var needsPick by remember(pending) { mutableStateOf(false) }
    val beforeLeaving by rememberUpdatedState<(Boolean, () -> Unit) -> Unit> { needsRelease, go ->
        if (!using && !searching) {
            needsPick = needsRelease && v.pickedReleaseId == null
            when {
                pending != null -> destination = go
                needsPick -> say(res.getString(R.string.tags_no_release))
                else -> go()
            }
        }
    }
    DisposableEffect(advance) {
        advance?.beforeLeaving = { needsRelease, go -> beforeLeaving(needsRelease, go) }
        onDispose { advance?.beforeLeaving = null }
    }
    val go = destination
    if (go != null && pending != null && open != null) {
        QueueQuestion(onDismiss = { destination = null }) {
            Column(
                Modifier.verticalScroll(rememberScrollState()).padding(24.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(stringResource(R.string.release_confirm_version), style = MaterialTheme.typography.titleLarge)
                Text(sheetTitle(v.candidates[open], pending, countries(res)), modifier = Modifier.padding(vertical = 8.dp))
                val size = Modifier.fillMaxWidth().heightIn(min = 48.dp)
                TextButton(onClick = { destination = null; if (!needsPick) go() }, modifier = size) {
                    Text(stringResource(when {
                        needsPick -> R.string.job_cancel
                        v.pickedReleaseId == null -> R.string.release_skip
                        else -> R.string.release_keep
                    }))
                }
                Button(onClick = { destination = null; use(pending, go) }, modifier = size) {
                    Text(stringResource(R.string.release_apply_next))
                }
            }
        }
    }
    Column(Modifier.fillMaxSize()) {
        Box(Modifier.weight(1f).fillMaxWidth()) {
            if (auto) BigAnswer(v, level, covers, work) { pick(it) }
            else ReleaseList(
                v, open, version, level, covers, work, artist, album, searching,
                onArtist = { artist = it }, onAlbum = { album = it }, onSearch = { search() },
                onOpen = { pick(it) }, onVersion = { version = it }, onEditTags = onEditTags, onSearchMb = onSearch,
            )
            SnackbarHost(notes, Modifier.align(Alignment.BottomCenter)) { d ->
                Snackbar(Modifier.padding(horizontal = 12.dp, vertical = 2.dp), shape = RoundedCornerShape(12.dp)) {
                    Text(d.visuals.message)
                }
            }
        }
        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
        ActionBar(
            auto = auto, can = usedId != null && !searching && !using, useTipOpen = useTipOpen,
            onCompare = { comparing = true },
            onUse = { version?.let { use(it) } },
        )
    }
    val compareId = usedId
    val compareOf = compareId?.let { id -> holding(v.candidates, id)?.let { v.candidates[it] } }
    if (comparing && compareId != null && compareOf != null) {
        CompareSheet(
            source, compareOf, compareId, work,
            canUse = !auto && !searching && !using,
            onClose = { comparing = false },
            onUse = { use(compareId) },
        )
    }
}

/** What a refusal says on the screen. */
internal fun says(e: Throwable, res: android.content.res.Resources): String = when (e) {
    is BackendException.NotFound -> res.getString(R.string.release_gone)
    else -> failureText(e, res)
}

private fun countries(res: android.content.res.Resources) = CountryNames(
    res.configuration.locales[0], res.getString(R.string.release_worldwide), res.getString(R.string.release_europe),
)

/** "Rumours · United Kingdom 1977 · 12″ Vinyl": the release and the version [id]. */
internal fun sheetTitle(c: Candidate, id: String, countries: CountryNames): String {
    val v = c.versions.firstOrNull { it.releaseId == id }
    val place = listOfNotNull(countries(v?.country ?: c.release.country), (v?.year ?: c.release.year)?.toString()).joinToString(" ")
    val media = (v?.media ?: c.release.media).ifEmpty { null }
    return listOfNotNull(c.release.title, place.ifEmpty { null }, media).joinToString(SEP)
}

/** What TalkBack says for a release: "Rumours, Fleetwood Mac, 1977, 12-inch vinyl, 11 tracks, score 96 of 100". */
@Composable
private fun cardLabel(c: Candidate): String {
    val res = LocalContext.current.resources
    val r = c.release
    return listOfNotNull(
        r.title, r.artist.ifEmpty { null }, r.year?.toString(), spoken(r.media, res).ifEmpty { null },
        r.tracks.size.takeIf { it > 0 }?.let { res.getQuantityString(R.plurals.release_tracks, it, it) },
        res.getString(R.string.release_score_label, c.score.toInt()),
    ).joinToString(", ")
}

/** What TalkBack says for a version: "United Kingdom, 1977, Warner Bros. K 56344, 12-inch vinyl". */
@Composable
private fun versionLabel(v: com.dnklhrzmnn.herbsremixer.core.Version): String {
    val res = LocalContext.current.resources
    val label = listOfNotNull(v.label, v.catalogNumber).joinToString(" ").ifEmpty { null }
    return listOfNotNull(countries(res)(v.country), v.year?.toString(), label, spoken(v.media, res).ifEmpty { null }).joinToString(", ")
}

/** Media as said aloud: "12″ Vinyl" → "12-inch vinyl". */
internal fun spoken(media: String, res: android.content.res.Resources): String =
    Regex("(\\d+)\\s*[″\"]").replace(media) { m -> res.getString(R.string.release_inch, m.groupValues[1]) }
        .replace("Vinyl", res.getString(R.string.release_media_vinyl))

@Composable
private fun tracks(): (Int) -> String {
    val res = LocalContext.current.resources
    return { k -> res.getQuantityString(R.plurals.release_tracks, k, k) }
}

// ---- the best match as one big answer

@Composable
private fun BigAnswer(v: CandidatesView, level: Int, covers: Covers, work: CoroutineContext, onOther: (Int) -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val best = v.candidates[holding(v.candidates, v.pickedReleaseId) ?: 0]
    val count = tracks()
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 16.dp)) {
        item {
            Column(Modifier.fillMaxWidth().padding(horizontal = 24.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                Spacer(Modifier.height(20.dp))
                Cover(best, 150.dp, covers, work)
                Spacer(Modifier.height(18.dp))
                Text(best.release.title, fontSize = 26.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface, textAlign = TextAlign.Center)
                Spacer(Modifier.height(4.dp))
                Text(artistYear(best), fontSize = 17.sp, color = scheme.onSurfaceVariant, textAlign = TextAlign.Center)
                Spacer(Modifier.height(4.dp))
                Text(
                    mediaTracks(pressing(best, v.pickedReleaseId, countries(LocalContext.current.resources)), best.release.tracks.size, count),
                    fontSize = 15.sp, color = scheme.onSurfaceVariant, textAlign = TextAlign.Center,
                )
                Spacer(Modifier.height(14.dp))
                val ahead = lead(v.candidates)
                val words = if (ahead != null) stringResource(R.string.release_best, best.score.toInt(), ahead)
                else stringResource(R.string.release_best_alone, best.score.toInt())
                Tip(words, stringResource(R.string.release_best_tip)) {
                    Row(
                        Modifier.clip(RoundedCornerShape(50)).background(scheme.primaryContainer)
                            .padding(horizontal = 18.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(Icons.Filled.Check, null, Modifier.size(18.dp), tint = scheme.onPrimaryContainer)
                        Spacer(Modifier.width(8.dp))
                        Text(words, fontSize = 15.sp, fontWeight = FontWeight.Bold, color = scheme.onPrimaryContainer)
                    }
                }
                Spacer(Modifier.height(22.dp))
            }
        }
        val others = v.candidates.withIndex().filter { it.value !== best }
        if (others.isNotEmpty()) item {
            Text(
                stringResource(R.string.release_others, others.size),
                Modifier.padding(horizontal = 24.dp, vertical = 6.dp).semantics { heading() },
                fontSize = 15.sp, fontWeight = FontWeight.Bold, color = scheme.onSurfaceVariant,
            )
        }
        others.forEach { (i, c) ->
            item(key = c.release.id) {
                val tip = stringResource(R.string.release_other_tip)
                val said = cardLabel(c)
                Row(
                    Modifier.fillMaxWidth().clickable(onClickLabel = tip, role = Role.Button) { onOther(i) }
                        .semantics { contentDescription = said }
                        .padding(horizontal = 24.dp, vertical = 9.dp).heightIn(min = 48.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Cover(c, 42.dp, covers, work, named = false)
                    Spacer(Modifier.width(16.dp))
                    Column(Modifier.weight(1f)) {
                        Text(c.release.title, fontSize = 16.sp, color = scheme.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis)
                        val line = listOfNotNull(c.release.year?.toString(), mediaTracks(c.release.media, c.release.tracks.size, count).ifEmpty { null })
                        Text(line.joinToString(SEP), fontSize = 14.sp, color = scheme.onSurfaceVariant)
                    }
                    Spacer(Modifier.width(12.dp))
                    Text(
                        "${c.score}", fontSize = 17.sp, fontWeight = FontWeight.Bold,
                        color = if (clears(c.score, level)) scheme.primary else scheme.onSurfaceVariant,
                    )
                }
            }
        }
    }
}

@Composable
private fun ByHandRow(icon: androidx.compose.ui.graphics.vector.ImageVector, title: String, line: String, onClick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(scheme.surfaceContainerLow)
            .border(0.8.dp, scheme.outlineVariant, RoundedCornerShape(14.dp)).clickable(onClick = onClick)
            .heightIn(min = 64.dp).padding(horizontal = 16.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(icon, null, tint = scheme.onSurface)
        Column(Modifier.weight(1f).padding(start = 16.dp)) {
            Text(title, fontSize = 16.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface)
            Text(line, fontSize = 14.sp, color = scheme.onSurfaceVariant)
        }
        Icon(Icons.AutoMirrored.Outlined.KeyboardArrowRight, null, tint = scheme.onSurfaceVariant)
    }
}

private fun artistYear(c: Candidate): String =
    listOfNotNull(c.release.artist.ifEmpty { null }, c.release.year?.toString()).joinToString(SEP)

// ---- every release, best first

@Composable
private fun ReleaseList(
    v: CandidatesView, open: Int?, version: String?, level: Int, covers: Covers, work: CoroutineContext,
    artist: String, album: String, searching: Boolean,
    onArtist: (String) -> Unit, onAlbum: (String) -> Unit, onSearch: () -> Unit,
    onOpen: (Int) -> Unit, onVersion: (String) -> Unit, onEditTags: (() -> Unit)? = null, onSearchMb: (() -> Unit)? = null,
) {
    val scheme = MaterialTheme.colorScheme
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 14.dp, bottom = 16.dp)) {
        item {
            Hints(v, artist, album, onArtist, onAlbum, onSearch)
            Spacer(Modifier.height(18.dp))
            val line = when {
                searching -> stringResource(R.string.release_searching)
                v.candidates.isEmpty() && onEditTags != null -> stringResource(R.string.release_none_or_tag)
                v.candidates.isEmpty() -> stringResource(R.string.release_none)
                v.pickedReleaseId == null && v.candidates.size > 1 -> stringResource(R.string.release_pick_one)
                else -> pluralStringResource(R.plurals.release_count, v.candidates.size, v.candidates.size)
            }
            Row(Modifier.padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                if (searching) {
                    // A still icon, not a spinner: the pictures must draw the same on every machine.
                    Icon(Icons.Filled.Sync, null, Modifier.size(18.dp), tint = scheme.primary)
                    Spacer(Modifier.width(10.dp))
                } else if (v.candidates.isEmpty() && onEditTags != null) {
                    Icon(Icons.Outlined.WarningAmber, null, Modifier.size(24.dp), tint = Remixer.colors.warn)
                    Spacer(Modifier.width(10.dp))
                }
                Text(line, fontSize = 15.sp, color = scheme.onSurfaceVariant)
            }
            Spacer(Modifier.height(10.dp))
            // No release found: tag the songs by hand (manual-tagging/android.png frame 2).
            if (!searching && v.candidates.isEmpty() && onEditTags != null) {
                ByHandRow(Icons.Outlined.Edit, stringResource(R.string.manual_title), stringResource(R.string.manual_release_line), onEditTags)
                Spacer(Modifier.height(8.dp))
                onSearchMb?.let {
                    ByHandRow(Icons.Outlined.Search, stringResource(R.string.manual_search), stringResource(R.string.manual_search_line), it)
                    Spacer(Modifier.height(10.dp))
                }
            }
        }
        itemsIndexed(v.candidates, key = { _, c -> c.release.id }) { i, c ->
            // While a new search runs the old releases stay, dimmed: Use This Release waits for the new ones.
            Box(Modifier.alpha(if (searching) 0.5f else 1f)) { ReleaseCard(
                c, open = i == open, inUse = holding(listOf(c), v.pickedReleaseId) != null,
                version = version, level = level, covers = covers, work = work,
                onOpen = { onOpen(i) }, onVersion = onVersion,
            ) }
            Spacer(Modifier.height(12.dp))
        }
    }
}

@Composable
private fun Hints(
    v: CandidatesView, artist: String, album: String,
    onArtist: (String) -> Unit, onAlbum: (String) -> Unit, onSearch: () -> Unit,
) {
    val scheme = MaterialTheme.colorScheme
    Row(Modifier.padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(
            stringResource(R.string.release_hints), Modifier.weight(1f).semantics { heading() },
            fontSize = 15.sp, fontWeight = FontWeight.Bold, color = scheme.onSurfaceVariant,
        )
        val media = when (v.hints.media) {
            MediaHint.VINYL -> stringResource(R.string.release_media_vinyl)
            MediaHint.CD -> stringResource(R.string.release_media_cd)
            MediaHint.CASSETTE -> stringResource(R.string.release_media_cassette)
            MediaHint.DIGITAL -> stringResource(R.string.release_media_digital)
            null -> null
        }
        val read = listOfNotNull(v.hints.year?.toString(), media).joinToString(SEP)
        if (read.isNotEmpty()) Text(read, fontSize = 15.sp, color = scheme.onSurfaceVariant)
    }
    Spacer(Modifier.height(6.dp))
    val tip = stringResource(R.string.release_hints_tip)
    val keys = KeyboardOptions(imeAction = ImeAction.Search)
    val go = KeyboardActions(onSearch = { onSearch() })
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        listOf(
            Triple(R.string.release_artist, artist, onArtist),
            Triple(R.string.release_album, album, onAlbum),
        ).forEach { (label, value, change) ->
            val name = stringResource(label)
            Box(Modifier.weight(1f)) { Tip(name, tip) {
                val said = stringResource(R.string.release_field_label, name, value)
                OutlinedTextField(
                    value, change, Modifier.fillMaxWidth().semantics { contentDescription = said },
                    label = { Text(name) }, singleLine = true, keyboardOptions = keys, keyboardActions = go,
                    textStyle = MaterialTheme.typography.bodyLarge.copy(fontSize = 17.sp),
                    shape = RoundedCornerShape(10.dp),
                )
            } }
        }
    }
}

@Composable
private fun ReleaseCard(
    c: Candidate, open: Boolean, inUse: Boolean, version: String?, level: Int, covers: Covers, work: CoroutineContext,
    onOpen: () -> Unit, onVersion: (String) -> Unit,
) {
    val scheme = MaterialTheme.colorScheme
    val count = tracks()
    val openWord = stringResource(R.string.release_open)
    val useWord = stringResource(R.string.release_in_use)
    val label = cardLabel(c)
    val cardShape = RoundedCornerShape(14.dp)
    Box(
        Modifier.clip(cardShape).background(scheme.background)
            .border(if (open) BorderStroke(2.dp, scheme.primary) else BorderStroke(1.dp, scheme.outlineVariant), cardShape),
    ) {
        Column {
            Row(
                Modifier.fillMaxWidth()
                    .clickable(role = Role.Button, onClick = onOpen)
                    .semantics { contentDescription = label; stateDescription = listOfNotNull(openWord.takeIf { open }, useWord.takeIf { inUse }).joinToString(", ") }
                    .padding(start = 12.dp, end = 8.dp, top = 16.dp, bottom = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Cover(c, 52.dp, covers, work, named = false)
                Spacer(Modifier.width(12.dp))
                Column(Modifier.weight(1f)) {
                    Text(c.release.title, fontSize = 17.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis)
                    Spacer(Modifier.height(2.dp))
                    Text(artistYear(c), fontSize = 15.sp, color = scheme.onSurfaceVariant)
                    Text(mediaTracks(c.release.media, c.release.tracks.size, count), fontSize = 15.sp, color = scheme.onSurfaceVariant)
                }
                Spacer(Modifier.width(10.dp))
                Score(c.score, level)
            }
            if (open && c.versions.size > 1) {
                HorizontalDivider(Modifier.padding(horizontal = 16.dp), color = scheme.outlineVariant)
                Text(
                    stringResource(R.string.release_versions, c.versions.size),
                    Modifier.padding(start = 16.dp, end = 16.dp, top = 14.dp, bottom = 4.dp).semantics { heading() },
                    fontSize = 15.sp, fontWeight = FontWeight.Bold, color = scheme.onSurfaceVariant,
                )
                c.versions.forEach { ver ->
                    val on = ver.releaseId == version
                    val said = versionLabel(ver)
                    Row(
                        Modifier.fillMaxWidth().heightIn(min = 52.dp)
                            .selectable(on, role = Role.RadioButton) { onVersion(ver.releaseId) }
                            .semantics { contentDescription = said }
                            .padding(start = 6.dp, end = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        RadioButton(on, null, Modifier.padding(start = 4.dp, end = 6.dp))
                        Text(versionLine(ver, countries(LocalContext.current.resources)), Modifier.weight(1f), fontSize = 15.sp, color = scheme.onSurface)
                        Spacer(Modifier.width(8.dp))
                        Text(unbroken(ver.media), fontSize = 15.sp, color = scheme.onSurfaceVariant)
                    }
                }
                Spacer(Modifier.height(8.dp))
            }
        }
    }
}

/** The score out of 100, tinted when it clears the best-match level. */
@Composable
private fun Score(score: UByte, level: Int) {
    val scheme = MaterialTheme.colorScheme
    val tinted = clears(score, level)
    run {
        Column(
            Modifier.clearAndSetSemantics { }.widthIn(min = 56.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Box(
                Modifier.clip(RoundedCornerShape(50)).background(if (tinted) scheme.primaryContainer else scheme.surfaceVariant)
                    .padding(horizontal = 14.dp, vertical = 5.dp),
            ) {
                Text("$score", fontSize = 20.sp, fontWeight = FontWeight.Bold, color = if (tinted) scheme.onPrimaryContainer else scheme.onSurface)
            }
            Spacer(Modifier.height(4.dp))
            Text(stringResource(R.string.release_score_of), fontSize = 12.sp, color = scheme.onSurfaceVariant)
        }
    }
}

/** A release's cover, or a disc on the theme's light blue while there is none. */
@Composable
private fun Cover(c: Candidate, size: Dp, covers: Covers, work: CoroutineContext, named: Boolean = true) {
    val url = c.release.coverUrl
    val image by produceState<androidx.compose.ui.graphics.ImageBitmap?>(null, url) {
        value = url?.let { u -> runCatching { withContext(work) { covers.load(u) } }.getOrNull() }
    }
    val name = stringResource(R.string.release_cover, c.release.title)
    val shape = RoundedCornerShape(if (size > 80.dp) 10.dp else 6.dp)
    val img = image
    if (img != null) {
        Image(img, if (named) name else null, Modifier.size(size).clip(shape), contentScale = ContentScale.Crop)
        return
    }
    val line = MaterialTheme.colorScheme.onSurfaceVariant
    Box(Modifier.size(size).clip(shape).background(Remixer.colors.band).semantics { if (named) contentDescription = name }) {
        Canvas(Modifier.fillMaxSize()) {
            val w = this.size.minDimension
            val stroke = Stroke(width = maxOf(1.5f, w / 60f))
            val mid = Offset(this.size.width / 2, this.size.height / 2)
            drawCircle(line, radius = w * 0.30f, center = mid, style = stroke)
            drawCircle(line, radius = w * 0.08f, center = mid, style = stroke)
        }
    }
}

// ---- the action bar

@Composable
private fun ActionBar(auto: Boolean, can: Boolean, useTipOpen: Boolean, onCompare: () -> Unit, onUse: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val compare = stringResource(R.string.release_compare)
    val compareTip = stringResource(R.string.release_compare_tip)
    val use = stringResource(R.string.release_use)
    val useTip = stringResource(R.string.release_use_tip)
    val label = androidx.compose.ui.text.TextStyle(fontSize = 17.sp, fontWeight = FontWeight.Bold)
    @Composable
    fun CompareButton(m: Modifier) = Tip(compare, compareTip) {
        Button(
            onCompare, m.heightIn(min = 52.dp).semantics { contentDescription = "$compare: $compareTip" },
            enabled = can,
            colors = ButtonDefaults.buttonColors(containerColor = scheme.surfaceVariant, contentColor = scheme.onSurface,
                disabledContentColor = scheme.onSurfaceVariant),
            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
        ) { Text(compare, style = label, textAlign = TextAlign.Center) }
    }
    @Composable
    fun UseButton(m: Modifier) = Tip(use, useTip, open = useTipOpen) {
        Button(
            onUse, m.heightIn(min = 52.dp).semantics { contentDescription = "$use: $useTip" },
            enabled = can,
            colors = ButtonDefaults.buttonColors(disabledContentColor = scheme.onSurfaceVariant),
            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
        ) {
            Icon(Icons.Filled.Check, null, Modifier.size(20.dp))
            Spacer(Modifier.width(8.dp))
            Text(use, style = label, textAlign = TextAlign.Center)
        }
    }
    // Side by side while both labels fit one line; stacked full width otherwise (large text), Use This Release on top.
    androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp)) {
        val share = (maxWidth - 12.dp) / 2.1f
        val inline = auto || com.dnklhrzmnn.herbsremixer.ui.fitsOneLine(listOf(compare to share, use to share * 1.1f), label, listOf(24.dp, 52.dp))
        if (inline) Row(
            Modifier.fillMaxWidth().height(androidx.compose.foundation.layout.IntrinsicSize.Min),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            // The tooltip's box doesn't pass a weight on: each button gets its share from a Box around it.
            Box(Modifier.weight(1f).fillMaxHeight()) { CompareButton(Modifier.fillMaxSize()) }
            if (!auto) Box(Modifier.weight(1.1f).fillMaxHeight()) { UseButton(Modifier.fillMaxSize()) }
        } else Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            UseButton(Modifier.fillMaxWidth())
            CompareButton(Modifier.fillMaxWidth())
        }
    }
}

// ---- Compare Lengths

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun CompareSheet(
    source: ReleaseSource, c: Candidate, id: String, work: CoroutineContext,
    canUse: Boolean, onClose: () -> Unit, onUse: () -> Unit,
) {
    val scheme = MaterialTheme.colorScheme
    val res = LocalContext.current.resources
    val pairs by produceState<Result<List<LengthPair>>?>(null, id) {
        value = runCatching { withContext(work) { source.compare(id) } }
    }
    val state = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    ModalBottomSheet(onDismissRequest = onClose, sheetState = state, containerColor = scheme.background) {
        Column(Modifier.padding(horizontal = 16.dp)) {
            Text(sheetTitle(c, id, countries(res)), fontSize = 22.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface)
            Spacer(Modifier.height(6.dp))
            val got = pairs
            val list = got?.getOrNull()
            if (got != null && list == null) {
                Text(
                    stringResource(R.string.release_compare_failed, says(got.exceptionOrNull()!!, res)),
                    fontSize = 15.sp, color = scheme.error,
                )
            }
            if (list != null) {
                val (near, of) = close(list)
                Text(stringResource(R.string.release_reasons, c.score.toInt(), near, of), fontSize = 15.sp, color = scheme.onSurfaceVariant)
                Spacer(Modifier.height(16.dp))
                LengthTable(list)
            }
            Spacer(Modifier.height(12.dp))
            Row(Modifier.fillMaxWidth().padding(bottom = 16.dp), horizontalArrangement = Arrangement.End, verticalAlignment = Alignment.CenterVertically) {
                TextButton(onClose, Modifier.heightIn(min = 48.dp)) {
                    Text(stringResource(R.string.release_close), fontSize = 17.sp, fontWeight = FontWeight.Bold, color = Remixer.colors.link)
                }
                if (canUse) {
                    Spacer(Modifier.width(12.dp))
                    Button(onUse, Modifier.heightIn(min = 48.dp), contentPadding = PaddingValues(horizontal = 24.dp, vertical = 8.dp)) {
                        Text(stringResource(R.string.release_use), fontSize = 17.sp, fontWeight = FontWeight.Bold)
                    }
                }
            }
        }
    }
}

private val COL_RELEASE = 58.dp
private val COL_FILE = 76.dp
private val COL_OFF = 46.dp

@Composable
private fun LengthTable(pairs: List<LengthPair>) {
    val scheme = MaterialTheme.colorScheme
    val warn = warnText()
    val faint = Remixer.colors.faint
    val res = LocalContext.current.resources
    Row(Modifier.padding(horizontal = 2.dp, vertical = 6.dp)) {
        Text(stringResource(R.string.release_col_track), Modifier.weight(1f), fontSize = 14.sp, fontWeight = FontWeight.Bold, color = scheme.onSurfaceVariant)
        Text(stringResource(R.string.release_col_release), Modifier.width(COL_RELEASE), fontSize = 14.sp, fontWeight = FontWeight.Bold, color = scheme.onSurfaceVariant, textAlign = TextAlign.End, maxLines = 1)
        Text(stringResource(R.string.release_col_file), Modifier.width(COL_FILE), fontSize = 14.sp, fontWeight = FontWeight.Bold, color = scheme.onSurfaceVariant, textAlign = TextAlign.End, maxLines = 1)
        Text(stringResource(R.string.release_col_off), Modifier.width(COL_OFF), fontSize = 14.sp, fontWeight = FontWeight.Bold, color = scheme.onSurfaceVariant, textAlign = TextAlign.End, maxLines = 1)
    }
    HorizontalDivider(color = scheme.outlineVariant)
    Column(Modifier.heightIn(max = 560.dp).verticalScroll(rememberScrollState())) {
        compareRows(pairs).forEach { row ->
            when (row) {
                is CompareRow.Side -> Text(
                    stringResource(R.string.release_side, row.name),
                    Modifier.padding(start = 2.dp, top = 12.dp, bottom = 6.dp).semantics { heading() },
                    fontSize = 15.sp, fontWeight = FontWeight.Bold, color = scheme.onSurfaceVariant,
                )
                is CompareRow.Track -> {
                    val p = row.pair
                    val rel = p.releaseMs?.toLong()?.let { length(it) } ?: "—"
                    val file = p.fileMs?.toLong()?.let { length(it) } ?: stringResource(R.string.release_missing)
                    val bad = row.off != null || row.missing
                    val said = res.getString(R.string.release_off_row, p.number, p.title, rel, file) +
                        (if (bad) "" else ", " + res.getString(R.string.release_close_enough))
                    Row(
                        Modifier.fillMaxWidth().heightIn(min = 44.dp).padding(horizontal = 2.dp)
                            .clearAndSetSemantics { contentDescription = said },
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("${p.number} ${p.title}", Modifier.weight(1f), fontSize = 15.sp, color = scheme.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis)
                        Text(rel, Modifier.width(COL_RELEASE), fontSize = 15.sp, color = scheme.onSurface, textAlign = TextAlign.End)
                        Text(
                            file, Modifier.width(COL_FILE), fontSize = 15.sp, textAlign = TextAlign.End, maxLines = 1,
                            color = if (bad) warn else scheme.onSurface, fontWeight = if (bad) FontWeight.Bold else FontWeight.Normal,
                        )
                        Text(
                            row.off?.let { offWords(it) } ?: "—", Modifier.width(COL_OFF), fontSize = 15.sp, textAlign = TextAlign.End,
                            color = if (row.off != null) warn else faint, fontWeight = if (row.off != null) FontWeight.Bold else FontWeight.Normal,
                        )
                    }
                }
            }
        }
    }
}

/** "+24 s", "−12 s": how far the file's piece is off, with a real minus sign. */
internal fun offWords(ms: Long): String {
    val s = (abs(ms) / 1000.0).roundToLong()
    return (if (ms < 0) "−" else "+") + "$s\u00a0s"
}

// ---- tooltips and colours

/** Small amber text: the theme's warning colour, darkened in light mode for 4.5:1 on white (as R24's). */
@Composable
private fun warnText(): Color {
    val warn = Remixer.colors.warn
    val light = MaterialTheme.colorScheme.background.luminance() > 0.5f
    return if (light) Color(red = warn.red * 0.78f, green = warn.green * 0.78f, blue = warn.blue * 0.78f) else warn
}

/** A control with its long-press tooltip: its name in bold, then what it does (design/layout.md, Tooltips). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Tip(name: String, does: String, modifier: Modifier = Modifier, open: Boolean = false, content: @Composable () -> Unit) {
    TooltipBox(
        positionProvider = TooltipDefaults.rememberTooltipPositionProvider(),
        tooltip = {
            PlainTooltip(maxWidth = 300.dp) {
                Column(Modifier.padding(vertical = 2.dp)) {
                    Text(name, fontWeight = FontWeight.Bold)
                    Text(does)
                }
            }
        },
        state = rememberTooltipState(initialIsVisible = open, isPersistent = open),
        modifier = modifier,
    ) { content() }
}
