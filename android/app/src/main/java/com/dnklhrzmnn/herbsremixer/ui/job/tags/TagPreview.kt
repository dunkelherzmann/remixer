package com.dnklhrzmnn.herbsremixer.ui.job.tags

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ArrowDropDown
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material.icons.outlined.Sell
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.core.BackendException
import com.dnklhrzmnn.herbsremixer.core.CoverSize
import com.dnklhrzmnn.herbsremixer.core.TagChange
import com.dnklhrzmnn.herbsremixer.core.TagPreview
import com.dnklhrzmnn.herbsremixer.core.TagSet
import com.dnklhrzmnn.herbsremixer.core.Track
import com.dnklhrzmnn.herbsremixer.core.WriteOutcome
import com.dnklhrzmnn.herbsremixer.theme.Remixer
import com.dnklhrzmnn.herbsremixer.ui.job.release.Covers
import com.dnklhrzmnn.herbsremixer.ui.job.split.length
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.coroutines.CoroutineContext
import kotlin.coroutines.EmptyCoroutineContext
import com.dnklhrzmnn.herbsremixer.ui.failureText

private const val SEP = " · "
/** The field labels' column in an open row. */
private val LABEL = 84.dp

/**
 * The Tags step (§10.4, design/tag-preview.png) on [source]: the release with its cover and the cover size, the
 * folder the files go to, one row per track with the file name it gets (a tap opens its tags old → new), Unmatched
 * rows in amber with Match to Track…, and Split and Write Tags (a long file) or Write Tags (tracks) at the thumb.
 * With split points still flagged, it asks "Split anyway?" first; Check Split Point calls [onCheckSplitPoint].
 * [onWritten] runs after a write. [reads] counts the job's change events: each reads the preview again. Calls run on
 * [work]. With Look up lyrics on, each row has a lyrics line or pill, which opens the lyrics chooser
 * (design/lyrics/layout.md). [openRow], [moreOpen], [matchFor], [askOpen], [tipOpen] and [lyricsFor] (the chooser
 * open for that row) open the screen in that state for a picture.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TagPreview(
    source: TagsSource,
    covers: Covers = Covers { null },
    reads: Int = 0,
    work: CoroutineContext = EmptyCoroutineContext,
    onCheckSplitPoint: () -> Unit = {},
    onWritten: (WriteOutcome) -> Unit = {},
    openRow: Int? = null,
    moreOpen: Boolean = false,
    matchFor: Int? = null,
    askOpen: Boolean = false,
    tipOpen: Boolean = false,
    lyricsFor: Int? = null,
) {
    var view by remember { mutableStateOf(runCatching { source.preview() }) }
    val res = LocalContext.current.resources
    var release by remember { mutableStateOf(runCatching { source.releaseTracks() }.getOrDefault(emptyList())) }
    LaunchedEffect(source, reads) {
        if (reads == 0) return@LaunchedEffect
        runCatching { withContext(work) { source.preview() to runCatching { source.releaseTracks() }.getOrDefault(emptyList()) } }
            .onSuccess { (nv, tracks) -> view = Result.success(nv); release = tracks }
    }

    val p = view.getOrElse { e ->
        Box(Modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
            Text(stringResource(R.string.tags_cant_read, says(e, res)), color = MaterialTheme.colorScheme.error)
        }
        return
    }
    var open by remember { mutableStateOf(openRow) }
    var more by remember { mutableStateOf(if (moreOpen) openRow else null) }
    var matching by remember { mutableStateOf(matchFor) }
    var choosing by remember { mutableStateOf(lyricsFor) }
    // The flagged split points the question names, or null while it isn't asked.
    var asking by remember {
        mutableStateOf(if (askOpen) runCatching { source.flagged() }.getOrDefault(emptyList()) to p.splitPointsToCheck.toInt() else null)
    }
    var busy by remember { mutableStateOf(false) }
    val notes = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()

    fun say(text: String) = scope.launch {
        notes.currentSnackbarData?.dismiss()
        notes.showSnackbar(text, duration = SnackbarDuration.Short)
    }

    /** Runs [call] off the main thread, one at a time; shows its preview, or says why it was refused. */
    fun act(call: () -> TagPreview) {
        if (busy) return
        busy = true
        scope.launch {
            val r = runCatching { withContext(work) { call() } }
            r.exceptionOrNull()?.let { if (it is CancellationException) throw it }
            busy = false
            r.onSuccess { view = Result.success(it) }.onFailure { say(says(it, res)) }
        }
    }

    fun write(anyway: Boolean) {
        if (busy) return
        busy = true
        scope.launch {
            // Kept where the write runs: the job turns Done and its screen may close (cancelling this scope) before
            // the call returns, and the queue still needs to announce the destination.
            val r = runCatching { withContext(work) { source.write(anyway).also { TagsWritten.last = it } } }
            r.exceptionOrNull()?.let { if (it is CancellationException) throw it }
            busy = false
            r.onSuccess { done ->
                asking = null
                onWritten(done)
            }.onFailure { e ->
                if (e is BackendException.SplitPointsToCheck) {
                    val named = runCatching { withContext(work) { source.flagged() } }.getOrDefault(emptyList())
                    asking = named to e.count.toInt()
                } else {
                    asking = null
                    say(says(e, res))
                }
            }
        }
    }

    fun ask() {
        if (busy) return
        if (p.splits && p.splitPointsToCheck > 0u) {
            busy = true
            scope.launch {
                val named = runCatching { withContext(work) { source.flagged() } }.getOrDefault(emptyList())
                busy = false
                asking = named to p.splitPointsToCheck.toInt()
            }
        } else write(false)
    }

    Column(Modifier.fillMaxSize()) {
        Box(Modifier.weight(1f).fillMaxWidth()) {
            Rows(
                p, release.size, covers, work, open, more,
                onOpen = { i -> open = if (open == i) null else i; if (open != i) more = null },
                onMore = { more = it },
                onMatch = { matching = it },
                onLyrics = { choosing = it },
                onCover = { size -> act { source.setCoverSize(size) } },
                coverSize = remember(p.coverPx) { runCatching { source.coverSize() }.getOrNull() },
            )
            SnackbarHost(notes, Modifier.align(Alignment.BottomCenter)) { d ->
                Snackbar(Modifier.padding(horizontal = 12.dp, vertical = 2.dp), shape = RoundedCornerShape(12.dp)) {
                    Text(d.visuals.message)
                }
            }
        }
        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
        WriteBar(p.splits, busy, tipOpen) { ask() }
    }

    matching?.let { i ->
        val row = p.tracks.getOrNull(i)
        if (row == null) matching = null
        else MatchDialog(
            p, release, i, row,
            onCancel = { matching = null },
            onMatch = { number -> matching = null; act { source.matchTo(i, number) } },
        )
    }
    choosing?.let { i ->
        val row = p.tracks.getOrNull(i)
        val lyrics = row?.lyrics
        if (row == null || lyrics == null) choosing = null
        else LyricsSheet(
            row, lyrics,
            onCancel = { choosing = null },
            onUse = { song -> choosing = null; act { source.chooseLyrics(i, song) } },
        )
    }
    asking?.let { (named, count) ->
        SplitAnyway(
            named, count,
            onCancel = { asking = null },
            onCheck = { asking = null; onCheckSplitPoint() },
            onAnyway = { write(true) },
        )
    }
}

/** "Fleetwood Mac · 1977 · 12″ Vinyl" whose lines break only before a dot, never inside a part or after a dot. */
internal fun dotted(parts: List<String>): String =
    parts.filter { it.isNotBlank() }.joinToString(" ·\u00a0") { it.trim().replace(' ', '\u00a0') }

/** What a refusal says on the screen. */
internal fun says(e: Throwable, res: android.content.res.Resources): String = when (e) {
    is BackendException.NotFound -> res.getString(R.string.tags_gone)
    else -> failureText(e, res)
}

// ---- the list

@Composable
private fun Rows(
    p: TagPreview, releaseCount: Int, covers: Covers, work: CoroutineContext, open: Int?, more: Int?,
    onOpen: (Int) -> Unit, onMore: (Int) -> Unit, onMatch: (Int) -> Unit, onLyrics: (Int) -> Unit,
    onCover: (CoverSize) -> Unit, coverSize: CoverSize?,
) {
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 16.dp)) {
        item { Header(p, releaseCount, covers, work, coverSize, onCover) }
        item { Folder(p.folder) }
        itemsIndexed(p.tracks) { i, t ->
            val next = p.tracks.getOrNull(i + 1)
            when {
                t.unmatched -> UnmatchedRow(t) { onMatch(i) }
                else -> TrackRow(
                    t, open == i, more == i, onTap = { onOpen(i) }, onMore = { onMore(i) }, onMatch = { onMatch(i) },
                    onLyrics = { onLyrics(i) },
                    // No line between rows when either is a card.
                    line = open != i && open != i + 1 && next != null && !next.unmatched,
                )
            }
        }
    }
}

@Composable
private fun Header(p: TagPreview, releaseCount: Int, covers: Covers, work: CoroutineContext, size: CoverSize?, onCover: (CoverSize) -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val n = p.tracks.size
    val un = unmatched(p)
    val count = if (!p.splits && releaseCount > n) pluralStringResource(R.plurals.tags_tracks_of, releaseCount, n, releaseCount)
    else pluralStringResource(R.plurals.tags_tracks, n, n)
    val line = listOfNotNull(
        count,
        if (un > 0) stringResource(R.string.tags_unmatched_count, un) else null,
        if (p.splits) null else stringResource(if (p.inPlace) R.string.tags_in_place else R.string.tags_as_copies),
    ).let(::dotted)
    Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 16.dp, bottom = 8.dp)) {
        Cover(p, covers, work)
        Spacer(Modifier.width(16.dp))
        Column(Modifier.weight(1f)) {
            Text(p.album, fontSize = 22.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface, modifier = Modifier.semantics { heading() })
            Spacer(Modifier.height(4.dp))
            Text(dotted(p.subtitle.split(SEP)), fontSize = 15.sp, lineHeight = 21.sp, color = scheme.onSurfaceVariant)
            Text(line, fontSize = 15.sp, lineHeight = 21.sp, color = if (un > 0) warnText() else scheme.onSurfaceVariant)
            Spacer(Modifier.height(8.dp))
            CoverChip(p.coverPx, size, onCover)
        }
    }
}

@Composable
private fun Cover(p: TagPreview, covers: Covers, work: CoroutineContext) {
    val url = p.coverUrl
    val image by produceState<ImageBitmap?>(null, url) {
        value = url?.let { u -> runCatching { withContext(work) { covers.load(u) } }.getOrNull() }
    }
    val name = stringResource(R.string.tags_cover, p.album)
    val shape = RoundedCornerShape(10.dp)
    val img = image
    if (img != null) {
        Image(img, name, Modifier.size(92.dp).clip(shape), contentScale = ContentScale.Crop)
        return
    }
    val line = MaterialTheme.colorScheme.onSurfaceVariant
    Box(Modifier.size(92.dp).clip(shape).background(Remixer.colors.band).semantics { contentDescription = name }) {
        Canvas(Modifier.fillMaxSize()) {
            val w = this.size.minDimension
            val stroke = Stroke(width = maxOf(1.5f, w / 60f))
            val mid = Offset(this.size.width / 2, this.size.height / 2)
            drawCircle(line, radius = w * 0.30f, center = mid, style = stroke)
            drawCircle(line, radius = w * 0.08f, center = mid, style = stroke)
        }
    }
}

/** "Cover 500 px ▾": the cover art size, picked from a menu. */
@Composable
private fun CoverChip(px: UInt?, size: CoverSize?, onPick: (CoverSize) -> Unit) {
    val scheme = MaterialTheme.colorScheme
    var menu by remember { mutableStateOf(false) }
    val original = stringResource(R.string.tags_original)
    fun words(s: CoverSize) = when (s) {
        CoverSize.PX250 -> "250 px"; CoverSize.PX500 -> "500 px"; CoverSize.PX1200 -> "1200 px"; CoverSize.ORIGINAL -> original
    }
    val now = px?.let { stringResource(R.string.tags_px, it.toInt()) } ?: original
    val label = stringResource(R.string.tags_cover_size, now)
    val tip = stringResource(R.string.tags_cover_tip)
    Box {
        Tip(label, tip) {
            Row(
                Modifier.heightIn(min = 48.dp).clip(RoundedCornerShape(8.dp)).clickable(role = Role.DropdownList) { menu = true }
                    .semantics { contentDescription = "$label: $tip" },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    Modifier.clip(RoundedCornerShape(8.dp)).background(scheme.surfaceVariant).padding(start = 12.dp, end = 6.dp, top = 6.dp, bottom = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(label, fontSize = 15.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface)
                    Icon(Icons.Filled.ArrowDropDown, null, Modifier.size(20.dp), tint = scheme.onSurface)
                }
            }
        }
        DropdownMenu(menu, { menu = false }) {
            CoverSize.entries.forEach { s ->
                DropdownMenuItem(
                    text = { Text(words(s), fontWeight = if (s == size) FontWeight.Bold else FontWeight.Normal) },
                    onClick = { menu = false; if (s != size) onPick(s) },
                    modifier = Modifier.semantics { if (s == size) stateDescription = "✓" },
                )
            }
        }
    }
}

@Composable
private fun Folder(folder: String) {
    val scheme = MaterialTheme.colorScheme
    val tip = stringResource(R.string.tags_folder_tip)
    Tip(folder, tip) {
        Row(
            Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp)
                .semantics { contentDescription = "${folder}: $tip" },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(Icons.Outlined.Folder, null, Modifier.size(20.dp), tint = scheme.onSurfaceVariant)
            Spacer(Modifier.width(10.dp))
            Text(folder, fontSize = 15.sp, color = scheme.onSurfaceVariant)
        }
    }
}

/** The track's number in its grey box ("A1", "7"). */
@Composable
private fun Number(n: String) {
    Box(
        Modifier.widthIn(min = 36.dp).height(28.dp).clip(RoundedCornerShape(6.dp)).background(MaterialTheme.colorScheme.surfaceVariant)
            .padding(horizontal = 6.dp),
        contentAlignment = Alignment.Center,
    ) { Text(n, fontSize = 14.sp, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurface) }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun TrackRow(
    t: TagSet, open: Boolean, more: Boolean, onTap: () -> Unit, onMore: () -> Unit, onMatch: () -> Unit,
    onLyrics: () -> Unit, line: Boolean,
) {
    val scheme = MaterialTheme.colorScheme
    val lyrics = t.lyrics
    val pill = lyrics?.isPill() == true
    var menu by remember { mutableStateOf(false) }
    val len = length(t.lengthMs.toLong())
    val tip = stringResource(R.string.tags_row_tip)
    val card = if (open) Modifier.padding(horizontal = 12.dp, vertical = 4.dp).clip(RoundedCornerShape(16.dp))
        .border(BorderStroke(1.dp, scheme.outlineVariant), RoundedCornerShape(16.dp))
    else Modifier
    Column(card.fillMaxWidth()) {
        Box {
            Row(
                Modifier.fillMaxWidth()
                    .combinedClickable(onClickLabel = tip, onLongClick = { menu = true }, onClick = onTap)
                    .semantics { stateDescription = if (open) "▲" else "▼" }
                    .padding(start = if (open) 12.dp else 24.dp, end = if (open) 12.dp else 24.dp, top = 10.dp, bottom = if (pill) 2.dp else 10.dp),
                verticalAlignment = Alignment.Top,
            ) {
                Number(t.number)
                Spacer(Modifier.width(12.dp))
                Column(Modifier.weight(1f)) {
                    Text(t.title, fontSize = 17.sp, color = scheme.onSurface)
                    Text(t.fileName, fontSize = 14.sp, color = scheme.onSurfaceVariant)
                    if (lyrics != null && !pill) LyricsWords(lyrics)
                }
                Spacer(Modifier.width(8.dp))
                Text(len, fontSize = 15.sp, color = scheme.onSurfaceVariant)
            }
            DropdownMenu(menu, { menu = false }) {
                DropdownMenuItem(text = { Text(stringResource(R.string.tags_match)) }, onClick = { menu = false; onMatch() })
            }
        }
        if (lyrics != null && pill) {
            // Under the title, less the pill's own inset, so its icon lines up with the words of the other rows.
            LyricsPill(lyrics, start = if (open) 54.dp else 66.dp, onChoose = onLyrics)
            Spacer(Modifier.height(4.dp))
        }
        if (open) Changes(t.changes, more, onMore)
        if (line) HorizontalDivider(Modifier.padding(start = 72.dp, end = 24.dp), color = scheme.outlineVariant)
    }
}

/** The fields that change, old struck through → new in bold; the rest counted in one line that opens them all. */
@Composable
private fun Changes(changes: List<TagChange>, more: Boolean, onMore: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val (first, rest) = split(changes)
    val name = fieldName()
    Column(Modifier.fillMaxWidth().padding(start = 60.dp, end = 12.dp, bottom = 12.dp)) {
        if (first.isEmpty() && rest.isEmpty()) {
            Text(stringResource(R.string.tags_no_changes), fontSize = 15.sp, color = scheme.onSurfaceVariant)
            return
        }
        (if (more) first + rest else first).forEach { ChangeLine(it, name) }
        if (rest.isNotEmpty() && !more) {
            val tip = stringResource(R.string.tags_more_tip)
            val words = stringResource(R.string.tags_more, rest.size, restNames(rest, 3, name))
            Tip(words, tip) {
                Text(
                    words, fontSize = 15.sp, color = scheme.onSurfaceVariant,
                    modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp).clickable(onClickLabel = tip, role = Role.Button, onClick = onMore)
                        .semantics { contentDescription = "$words: $tip" }.padding(vertical = 12.dp),
                )
            }
        }
    }
}

@Composable
private fun ChangeLine(c: TagChange, name: (String) -> String) {
    val scheme = MaterialTheme.colorScheme
    val none = stringResource(R.string.tags_none)
    val faint = scheme.onSurfaceVariant
    val text = buildAnnotatedString {
        val old = c.old
        if (old == null) withStyle(SpanStyle(fontStyle = FontStyle.Italic, color = faint)) { append(none) }
        else withStyle(SpanStyle(textDecoration = TextDecoration.LineThrough, color = faint)) { append(old) }
        withStyle(SpanStyle(color = faint)) { append("  →  ") }
        withStyle(SpanStyle(fontWeight = FontWeight.Bold, color = scheme.onSurface)) { append(c.new ?: none) }
    }
    val field = name(c.field)
    val said = Modifier.fillMaxWidth().padding(vertical = 5.dp)
        .semantics(mergeDescendants = true) { contentDescription = "$field: ${c.old ?: none} → ${c.new ?: none}" }
    // A label wider than its column goes on its own line above old → new, never broken inside a word.
    val measure = rememberTextMeasurer()
    val fits = with(LocalDensity.current) {
        measure.measure(field, TextStyle(fontSize = 15.sp), softWrap = false).size.width <= (LABEL - 8.dp).roundToPx()
    }
    if (fits) Row(said) {
        Text(field, fontSize = 15.sp, color = faint, modifier = Modifier.width(LABEL))
        Text(text, fontSize = 15.sp, lineHeight = 20.sp, modifier = Modifier.weight(1f))
    } else Column(said) {
        Text(field, fontSize = 15.sp, color = faint)
        Text(text, fontSize = 15.sp, lineHeight = 20.sp, modifier = Modifier.padding(start = LABEL))
    }
}

/** The backend's field names (English) in the app's language; one it doesn't know stays as it is. */
@Composable
private fun fieldName(): (String) -> String {
    val res = LocalContext.current.resources
    return { f ->
        when (f) {
            "Title" -> R.string.tags_field_title; "Artist" -> R.string.tags_field_artist
            "Album" -> R.string.tags_field_album; "Track" -> R.string.tags_field_track
            "Disc" -> R.string.tags_field_disc; "Date" -> R.string.tags_field_date
            "Cover" -> R.string.tags_field_cover; "Label" -> R.string.tags_field_label
            "Genre" -> R.string.tags_field_genre; "Album artist" -> R.string.tags_field_album_artist
            "Original date" -> R.string.tags_field_original_date; "Catalogue number" -> R.string.tags_field_catalogue
            "Barcode" -> R.string.tags_field_barcode; "Media" -> R.string.tags_field_media
            "Release country" -> R.string.tags_field_country
            else -> null
        }?.let { res.getString(it) } ?: f
    }
}

/** An Unmatched row: amber card, not tagged from the release, its file name, Match to Track…. */
@Composable
private fun UnmatchedRow(t: TagSet, onMatch: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val warn = warnText()
    val shape = RoundedCornerShape(16.dp)
    val match = stringResource(R.string.tags_match)
    val tip = stringResource(R.string.tags_match_tip)
    Column(
        Modifier.padding(horizontal = 12.dp, vertical = 4.dp).fillMaxWidth().clip(shape)
            .background(Remixer.colors.warnBackground).border(BorderStroke(1.5.dp, Remixer.colors.warn), shape)
            .padding(start = 12.dp, end = 12.dp, top = 10.dp, bottom = 10.dp),
    ) {
        Row(verticalAlignment = Alignment.Top) {
            Number(t.number)
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Text(stringResource(R.string.tags_unmatched), fontSize = 17.sp, fontWeight = FontWeight.Bold, color = warn)
                Text(stringResource(R.string.tags_not_tagged), fontSize = 15.sp, color = scheme.onSurface)
                Text(t.fileName, fontSize = 14.sp, color = scheme.onSurfaceVariant)
            }
            Spacer(Modifier.width(8.dp))
            Text(length(t.lengthMs.toLong()), fontSize = 15.sp, fontWeight = FontWeight.Bold, color = warn)
        }
        Spacer(Modifier.height(6.dp))
        Box(Modifier.align(Alignment.End)) {
            Tip(match, tip) {
                OutlinedButton(
                    onMatch, Modifier.heightIn(min = 48.dp).semantics { contentDescription = "$match: $tip" },
                    border = BorderStroke(1.dp, scheme.outline),
                    contentPadding = PaddingValues(horizontal = 16.dp, vertical = 6.dp),
                ) { Text(match, fontSize = 16.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface) }
            }
        }
    }
}

@Composable
private fun WriteBar(splits: Boolean, busy: Boolean, tipOpen: Boolean, onWrite: () -> Unit) {
    val name = stringResource(if (splits) R.string.tags_split_write else R.string.tags_write)
    val tip = stringResource(if (splits) R.string.tags_split_write_tip else R.string.tags_write_tip)
    Box(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp)) {
        Tip(name, tip, open = tipOpen) {
            Button(
                onWrite, Modifier.fillMaxWidth().heightIn(min = 52.dp).semantics { contentDescription = "$name: $tip" },
                enabled = !busy,
                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
            ) {
                Icon(Icons.Outlined.Sell, null, Modifier.size(20.dp))
                Spacer(Modifier.width(8.dp))
                Text(if (busy) stringResource(R.string.tags_writing) else name, fontSize = 17.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center)
            }
        }
    }
}

// ---- Match to Track…

@Composable
private fun MatchDialog(p: TagPreview, release: List<Track>, index: Int, row: TagSet, onCancel: () -> Unit, onMatch: (String?) -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val list = remember(p, release, index) { choices(p, release, index) }
    var picked by remember(index) { mutableStateOf(if (row.unmatched) firstPick(p, release, index) else row.number.takeIf { n -> release.any { it.number == n } }) }
    val at = list.indexOfFirst { it.track.number == picked }
    val state = rememberLazyListState(initialFirstVisibleItemIndex = maxOf(0, at - 2))
    val sub = if (row.unmatched) stringResource(R.string.tags_match_weak) else stringResource(R.string.tags_match_now, "${row.number} ${row.title}")
    TopDialog(onCancel) {
        Column(Modifier.padding(start = 24.dp, end = 24.dp, top = 24.dp)) {
            Text(
                stringResource(R.string.tags_match_title, row.number, length(row.lengthMs.toLong())),
                fontSize = 22.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface, modifier = Modifier.semantics { heading() },
            )
            Spacer(Modifier.height(10.dp))
            Text(sub, fontSize = 15.sp, lineHeight = 21.sp, color = scheme.onSurfaceVariant)
            Spacer(Modifier.height(12.dp))
        }
        HorizontalDivider(color = scheme.outlineVariant)
        if (list.isEmpty()) Text(
            stringResource(R.string.tags_no_release), fontSize = 15.sp, color = scheme.onSurfaceVariant,
            modifier = Modifier.padding(24.dp),
        )
        val bar = scheme.onSurfaceVariant.copy(alpha = 0.5f)
        LazyColumn(Modifier.weight(1f, fill = false).drawWithContent {
            drawContent()
            // A scroll bar at the list's right edge while it doesn't all fit.
            val info = state.layoutInfo
            val shown = info.visibleItemsInfo.size
            val total = info.totalItemsCount
            if (total > 0 && shown < total) {
                val h = size.height * shown / total
                val top = (size.height - h) * state.firstVisibleItemIndex / maxOf(1, total - shown)
                drawRoundRect(bar, Offset(size.width - 10.dp.toPx(), minOf(top, size.height - h)),
                    androidx.compose.ui.geometry.Size(4.dp.toPx(), h), androidx.compose.ui.geometry.CornerRadius(2.dp.toPx()))
            }
        }, state = state) {
            itemsIndexed(list) { _, c ->
                val t = c.track
                val under = when {
                    c.ownPlace -> placeWords(t.number)?.let { stringResource(R.string.tags_own_place, it) }
                    c.matchedTo != null -> stringResource(R.string.tags_matched_to, c.matchedTo)
                    else -> null
                }
                Choice("${t.number} ${t.title}$SEP${length(t.lengthMs.toLong())}", under, picked == t.number) { picked = t.number }
            }
        }
        HorizontalDivider(color = scheme.outlineVariant)
        Choice(stringResource(R.string.tags_leave), stringResource(R.string.tags_leave_sub), picked == null) { picked = null }
        Row(
            Modifier.fillMaxWidth().padding(start = 24.dp, end = 24.dp, top = 8.dp, bottom = 20.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
        ) {
            TextButton(onCancel, Modifier.heightIn(min = 48.dp)) { Text(stringResource(R.string.tags_cancel), fontSize = 16.sp, fontWeight = FontWeight.Bold) }
            Button({ onMatch(picked) }, Modifier.heightIn(min = 48.dp)) { Text(stringResource(R.string.tags_match_button), fontSize = 16.sp, fontWeight = FontWeight.Bold) }
        }
    }
}

/** "the 6th on side A", "the 7th track" (Spanish: "la 6.ª de la cara A"). */
@Composable
private fun placeWords(number: String): String? {
    val place = placeOf(number) ?: return null
    val es = LocalContext.current.resources.configuration.locales[0].language == "es"
    val nth = if (es) "${place.nth}.ª" else englishOrdinal(place.nth)
    return place.side?.let { stringResource(R.string.tags_place_side, nth, it) } ?: stringResource(R.string.tags_place, nth)
}

@Composable
private fun Choice(text: String, under: String?, selected: Boolean, onPick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    Row(
        Modifier.fillMaxWidth().selectable(selected, role = Role.RadioButton, onClick = onPick)
            .padding(start = 12.dp, end = 24.dp, top = 6.dp, bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        RadioButton(selected, null, Modifier.size(48.dp))
        Column(Modifier.weight(1f)) {
            Text(text, fontSize = 17.sp, color = scheme.onSurface)
            under?.let { Text(it, fontSize = 14.sp, color = scheme.onSurfaceVariant) }
        }
    }
}

// ---- Split anyway?

@Composable
private fun SplitAnyway(named: List<Int>, count: Int, onCancel: () -> Unit, onCheck: () -> Unit, onAnyway: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val n = maxOf(1, count)
    val body = if (named.isEmpty()) stringResource(R.string.tags_ask_body_unnamed)
    else pluralStringResource(R.plurals.tags_ask_body, named.size, numbers(named, stringResource(R.string.tags_and)))
    TopDialog(onCancel) {
        Column(Modifier.padding(start = 24.dp, end = 24.dp, top = 24.dp, bottom = 20.dp)) {
            Text(
                pluralStringResource(R.plurals.tags_ask_title, n, n), fontSize = 22.sp, lineHeight = 30.sp,
                fontWeight = FontWeight.Bold, color = scheme.onSurface, modifier = Modifier.semantics { heading() },
            )
            Spacer(Modifier.height(14.dp))
            Text(body, fontSize = 15.sp, lineHeight = 22.sp, color = scheme.onSurfaceVariant)
            Spacer(Modifier.height(16.dp))
            // Three buttons don't fit one row: they stack at the right, in reading order, Split Anyway filled.
            Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(8.dp)) {
                TextButton(onCancel, Modifier.heightIn(min = 48.dp)) { Text(stringResource(R.string.tags_cancel), fontSize = 16.sp, fontWeight = FontWeight.Bold) }
                TextButton(onCheck, Modifier.heightIn(min = 48.dp)) { Text(stringResource(R.string.tags_check), fontSize = 16.sp, fontWeight = FontWeight.Bold) }
                Button(onAnyway, Modifier.heightIn(min = 48.dp)) { Text(stringResource(R.string.tags_split_anyway), fontSize = 16.sp, fontWeight = FontWeight.Bold) }
            }
        }
    }
}

/** A dialog near the top of the screen (design/layout.md, Dialogs), as the job's frame draws its own. */
@Composable
private fun TopDialog(onDismiss: () -> Unit, content: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit) {
    Dialog(onDismissRequest = onDismiss, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Box(
            Modifier.fillMaxSize().clickable(remember { MutableInteractionSource() }, null, onClick = onDismiss),
            contentAlignment = Alignment.TopCenter,
        ) {
            Surface(
                shape = RoundedCornerShape(28.dp),
                color = MaterialTheme.colorScheme.surfaceContainerHigh,
                modifier = Modifier.padding(start = 24.dp, end = 24.dp, top = 104.dp, bottom = 120.dp).fillMaxWidth()
                    .clickable(remember { MutableInteractionSource() }, null) {},
            ) { Column(content = content) }
        }
    }
}

// ---- tooltips and colours

/** Small amber text: the theme's warning colour, darkened in light mode for 4.5:1 (as R24's and R25's). */
@Composable
internal fun warnText(): Color {
    val warn = Remixer.colors.warn
    val light = MaterialTheme.colorScheme.background.luminance() > 0.5f
    return if (light) Color(red = warn.red * 0.78f, green = warn.green * 0.78f, blue = warn.blue * 0.78f) else warn
}

/** A control with its long-press tooltip: its name in bold, then what it does (design/layout.md, Tooltips). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun Tip(name: String, does: String, open: Boolean = false, content: @Composable () -> Unit) {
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
    ) { content() }
}
