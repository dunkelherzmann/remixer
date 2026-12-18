package com.dnklhrzmnn.herbsremixer.ui.job.manual

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.BorderStroke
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
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.outlined.ArrowDropDown
import androidx.compose.material.icons.outlined.Check
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.core.CoverSize
import com.dnklhrzmnn.herbsremixer.core.DraftField
import com.dnklhrzmnn.herbsremixer.core.Edition
import com.dnklhrzmnn.herbsremixer.core.EditionTrack
import com.dnklhrzmnn.herbsremixer.core.ManualSong
import com.dnklhrzmnn.herbsremixer.core.Song
import com.dnklhrzmnn.herbsremixer.core.TrackPair
import com.dnklhrzmnn.herbsremixer.core.TrackRef
import com.dnklhrzmnn.herbsremixer.theme.Remixer
import com.dnklhrzmnn.herbsremixer.ui.failureText
import com.dnklhrzmnn.herbsremixer.ui.wholeDpHeight
import com.dnklhrzmnn.herbsremixer.ui.wholeDpChip
import com.dnklhrzmnn.herbsremixer.ui.importscreen.clock
import kotlinx.coroutines.launch
import com.dnklhrzmnn.herbsremixer.ui.ButtonPair

// ---- pieces the three screens share

/** A search's or an edition's failure, with what to do next. */
fun troubleText(e: Throwable, link: Boolean, res: android.content.res.Resources, retrying: Boolean = true): String = when (troubleOf(e, link)) {
    Trouble.OFFLINE -> res.getString(R.string.manual_offline)
    Trouble.WIFI_ONLY -> res.getString(R.string.manual_wifi_only)
    Trouble.BUSY -> res.getString(if (retrying) R.string.manual_mb_busy else R.string.manual_mb_busy_stopped)
    Trouble.LATE -> res.getString(R.string.manual_late)
    Trouble.BAD_LINK -> res.getString(R.string.manual_bad_link)
    Trouble.NO_RELEASE -> res.getString(R.string.manual_no_release)
    Trouble.OTHER -> failureText(e, res)
}

@Composable
private fun ScreenTop(title: String, subtitle: String, onBack: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    Row(
        Modifier.fillMaxWidth().statusBarsPadding().heightIn(min = 56.dp).padding(horizontal = 4.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconButton(onClick = onBack, modifier = Modifier.size(48.dp)) {
            Icon(Icons.AutoMirrored.Outlined.ArrowBack, stringResource(R.string.job_back))
        }
        Column(Modifier.weight(1f).padding(start = 4.dp)) {
            Text(title, fontSize = 20.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
            // Tabular figures: a count that ticks up keeps the line's width.
            Text(subtitle, fontSize = 14.sp, color = scheme.onSurfaceVariant, maxLines = 2, overflow = TextOverflow.Ellipsis,
                style = androidx.compose.ui.text.TextStyle(fontFeatureSettings = "tnum"))
        }
    }
}

/** Cancel and the screen's own action, at the thumb; [note] above them says what failed, with Try Again. */
@Composable
private fun ThumbBar(
    cancelTip: String, ok: String, okTip: String, okEnabled: Boolean, onCancel: () -> Unit, onOk: () -> Unit,
    note: String? = null, onRetry: (() -> Unit)? = null,
) {
    val scheme = MaterialTheme.colorScheme
    HorizontalDivider(color = scheme.outlineVariant)
    note?.let {
        Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp, top = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(it, Modifier.weight(1f), fontSize = 14.sp, fontWeight = FontWeight.Bold, color = Remixer.colors.warn)
            onRetry?.let { r ->
                val again = stringResource(R.string.manual_try_again)
                val againTip = stringResource(R.string.manual_try_again_tip)
                TextButton(onClick = r, modifier = Modifier.heightIn(min = 48.dp).semantics { contentDescription = "$again: $againTip" }) {
                    Text(again, fontWeight = FontWeight.Bold)
                }
            }
        }
    }
    val cancel = stringResource(R.string.manual_cancel)
    Box(Modifier.fillMaxWidth().navigationBarsPadding().heightIn(min = 64.dp).padding(horizontal = 16.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center) {
        ButtonPair(cancel, ok, icon = true, first = { m ->
            FilledTonalButton(onClick = onCancel, modifier = m.heightIn(min = 48.dp).semantics { contentDescription = "$cancel: $cancelTip" }) {
                Text(cancel, fontSize = 16.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center)
            }
        }, main = { m, icon ->
            Button(onClick = onOk, enabled = okEnabled, modifier = m.heightIn(min = 48.dp).semantics { contentDescription = "$ok: $okTip" },
                colors = ButtonDefaults.buttonColors(disabledContentColor = MaterialTheme.colorScheme.onSurfaceVariant)) {
                if (icon) { Icon(Icons.Outlined.Check, null, Modifier.size(20.dp)); Spacer(Modifier.width(8.dp)) }
                Text(ok, fontSize = 16.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center)
            }
        })
    }
}

/** The submitted terms in one line; ✎ opens them again. */
@Composable
private fun FoldedTerms(line: String, onEdit: () -> Unit) = Column {
    val scheme = MaterialTheme.colorScheme
    val edit = stringResource(R.string.manual_edit_terms)
    val tip = stringResource(R.string.manual_edit_terms_tip)
    Row(
        Modifier.fillMaxWidth().background(scheme.surfaceContainer).heightIn(min = 48.dp).clickable(onClick = onEdit)
            .padding(start = 16.dp, end = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(Icons.Outlined.Search, null, Modifier.size(20.dp), tint = scheme.onSurfaceVariant)
        Text(line, Modifier.weight(1f).padding(start = 12.dp), fontSize = 15.sp, color = scheme.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
        IconButton(onClick = onEdit, modifier = Modifier.size(48.dp)) { Icon(Icons.Outlined.Edit, "$edit: $tip") }
    }
    HorizontalDivider(color = scheme.outlineVariant)
}

@Composable
private fun ThumbBox(thumb: Thumb?, size: Dp, description: String? = null) {
    val scheme = MaterialTheme.colorScheme
    val shape = RoundedCornerShape(8.dp)
    Box(Modifier.size(size).clip(shape).background(scheme.surfaceVariant).border(1.dp, scheme.outlineVariant, shape)) {
        if (thumb is Thumb.Got) Image(thumb.image, description, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        // As on Search Cover's cards: an edition without a front cover says so in its box.
        if (thumb == Thumb.None) Text(stringResource(R.string.manual_no_picture), Modifier.align(Alignment.Center).padding(4.dp),
            fontSize = 11.sp, lineHeight = 13.sp, fontStyle = FontStyle.Italic, textAlign = TextAlign.Center, color = scheme.onSurfaceVariant)
    }
}

private const val SEP = " · "

@Composable
private fun barcode(e: Edition) = e.barcode?.takeIf { it.isNotBlank() }?.let { stringResource(R.string.manual_barcode, it) }
    ?: stringResource(R.string.manual_no_barcode)

@Composable
private fun discsTracks(discs: Int, tracks: Int) =
    pluralStringResource(R.plurals.manual_discs, discs, discs) + SEP + pluralStringResource(R.plurals.manual_track_count, tracks, tracks)

/** Country, year, format, then label and catalogue number: the edition's bar line. */
private fun editionFacts(e: Edition) = listOfNotNull(
    e.country, e.year?.toString(), e.format,
    listOfNotNull(e.label, e.catalogNumber).joinToString(" ").ifEmpty { null },
).joinToString(SEP)

// ---- Search MusicBrainz: the terms, then the results

/** Search MusicBrainz (layout.md, Android 11-12; frames 6-7). */
@Composable
internal fun SearchScreen(
    model: SearchModel, subtitle: String, onBack: () -> Unit, onOpen: (String) -> Unit, onSearched: () -> Unit = {},
) {
    val scheme = MaterialTheme.colorScheme
    val res = LocalContext.current.resources
    val list = rememberLazyListState()
    val scope = rememberCoroutineScope()
    BackHandler { onBack() }
    val folded by remember { derivedStateOf { list.firstVisibleItemIndex > 0 } }
    Surface(Modifier.fillMaxSize(), color = scheme.background) {
        Column(Modifier.fillMaxSize().imePadding()) {
            ScreenTop(stringResource(R.string.manual_search), subtitle, onBack)
            Box(Modifier.weight(1f).fillMaxWidth()) {
                LazyColumn(Modifier.fillMaxSize(), state = list, contentPadding = PaddingValues(bottom = 16.dp)) {
                    item(key = "terms") { Terms(model) { model.search(onLink = onOpen) { onSearched() } } }
                    item(key = "count") { CountLine(model) }
                    items(model.shown(), key = { h -> when (h) { is Hit.Ed -> "e:" + h.e.id; is Hit.Rec -> "s:" + h.s.recordingId } }) { h ->
                        when (h) {
                            is Hit.Ed -> {
                                LaunchedEffect(h.e.id) { model.thumb(h.e.id) }
                                EditionCard(h.e, model.thumbs[h.e.id], selected = h.e.id == model.opened) { onOpen(h.e.id) }
                            }
                            is Hit.Rec -> SongCard(h.s, onOpen)
                        }
                    }
                }
                if (folded) Column(Modifier.background(scheme.background)) {
                    FoldedTerms(model.termsLine()) { scope.launch { list.animateScrollToItem(0) } }
                    CountLine(model)
                }
            }
            if (model.total > 0) {
                HorizontalDivider(color = scheme.outlineVariant)
                val previous = stringResource(R.string.manual_previous)
                val next = stringResource(R.string.manual_next_page)
                Box(Modifier.fillMaxWidth().navigationBarsPadding().heightIn(min = 64.dp).padding(horizontal = 16.dp, vertical = 8.dp),
                    contentAlignment = Alignment.Center) {
                    ButtonPair(previous, next, icon = false, first = { m ->
                        OutlinedButton(onClick = { model.goTo(model.page - 1); scope.launch { list.scrollToItem(1) } },
                            enabled = model.page > 0 && !model.busy, modifier = m.heightIn(min = 48.dp),
                            colors = ButtonDefaults.outlinedButtonColors(disabledContentColor = scheme.onSurfaceVariant)) {
                            Text(previous, fontSize = 16.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center)
                        }
                    }, main = { m, _ ->
                        FilledTonalButton(onClick = { model.goTo(model.page + 1); scope.launch { list.scrollToItem(1) } },
                            enabled = model.page + 1 < model.pages() && !model.busy, modifier = m.heightIn(min = 48.dp),
                            colors = ButtonDefaults.filledTonalButtonColors(disabledContentColor = scheme.onSurfaceVariant)) {
                            Text(next, fontSize = 16.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center)
                        }
                    })
                }
            }
        }
    }
}

/** "23 releases · page 1 of 3", what is busy, or what failed. */
@Composable
private fun CountLine(model: SearchModel) {
    val scheme = MaterialTheme.colorScheme
    val res = LocalContext.current.resources
    val q = model.submitted
    val failure = model.failure
    val line = when {
        model.busy -> stringResource(R.string.manual_searching)
        failure != null -> troubleText(failure, q?.link?.isNotEmpty() == true, res, model.retrying)
        q == null -> null
        model.total == 0 -> stringResource(R.string.manual_no_results, model.termsLine())
        else -> {
            val found = if (q.song.isNotEmpty()) pluralStringResource(R.plurals.manual_songs_found, model.total, model.total)
                else pluralStringResource(R.plurals.manual_releases, model.total, model.total)
            found + SEP + stringResource(R.string.manual_page, model.page + 1, model.pages())
        }
    } ?: return
    val bad = failure != null || (q != null && !model.busy && model.total == 0)
    Text(line, Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, top = 10.dp, bottom = 6.dp), fontSize = 14.sp,
        color = if (bad) Remixer.colors.warn else scheme.onSurfaceVariant, fontWeight = if (bad) FontWeight.Bold else FontWeight.Normal)
    if (!model.busy && failure is Late) TryAgain(Modifier.padding(start = 8.dp)) { model.tryAgain() }
}

@Composable
private fun TryAgain(modifier: Modifier, onClick: () -> Unit) {
    val label = stringResource(R.string.manual_try_again)
    val tip = stringResource(R.string.manual_ask_again_tip)
    TextButton(onClick = onClick, modifier = modifier.heightIn(min = 48.dp).semantics { contentDescription = "$label: $tip" }) {
        Text(label, fontWeight = FontWeight.Bold)
    }
}

@Composable
private fun Terms(model: SearchModel, onSearch: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val go = KeyboardActions(onSearch = { if (model.canSearch()) onSearch() })
    val keys = KeyboardOptions(imeAction = ImeAction.Search)
    val optional: @Composable () -> Unit = { Text(stringResource(R.string.manual_optional), fontStyle = FontStyle.Italic, color = scheme.onSurfaceVariant) }
    // Two across; one per line when large text would cut the values short.
    val stacked = androidx.compose.ui.platform.LocalDensity.current.fontScale > 1.15f
    @Composable
    fun Pair(first: @Composable (Modifier) -> Unit, second: @Composable (Modifier) -> Unit) =
        if (stacked) Column(verticalArrangement = Arrangement.spacedBy(8.dp)) { first(Modifier.fillMaxWidth().wholeDpHeight()); second(Modifier.fillMaxWidth().wholeDpHeight()) }
        else androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxWidth()) {
            // The first field in whole dp, so the 8 dp gap stays exact; the second takes the rest.
            val half = kotlin.math.floor(((maxWidth - 8.dp) / 2).value).dp
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) { first(Modifier.width(half)); second(Modifier.weight(1f)) }
        }
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp)) {
        Pair({ m ->
            OutlinedTextField(model.artist, { model.artist = it }, m, label = { Text(stringResource(R.string.manual_artist), maxLines = 1) },
                singleLine = true, keyboardOptions = keys, keyboardActions = go)
        }, { m ->
            OutlinedTextField(model.album, { model.album = it }, m, label = { Text(stringResource(R.string.manual_album), maxLines = 1) },
                singleLine = true, keyboardOptions = keys, keyboardActions = go)
        })
        Spacer(Modifier.size(8.dp))
        OutlinedTextField(model.song, { model.song = it }, Modifier.fillMaxWidth().wholeDpHeight(),
            label = { Text(stringResource(R.string.manual_song_title), maxLines = 1, overflow = TextOverflow.Ellipsis) },
            placeholder = optional, singleLine = true, keyboardOptions = keys, keyboardActions = go)
        Spacer(Modifier.size(8.dp))
        // A pasted link is long: a row of its own, wrapping to three lines rather than hide either end (Enter still searches).
        OutlinedTextField(model.code, { model.code = it.replace("\n", "") }, Modifier.fillMaxWidth().wholeDpHeight(),
            label = { Text(stringResource(R.string.manual_code), maxLines = 1, overflow = TextOverflow.Ellipsis) },
            placeholder = optional, singleLine = false, maxLines = 3, keyboardOptions = keys, keyboardActions = go)
        Text(stringResource(R.string.manual_link_line), Modifier.padding(start = 4.dp, top = 8.dp, bottom = 8.dp), fontSize = 13.sp, color = scheme.onSurfaceVariant)
        Button(onClick = onSearch, enabled = model.canSearch(), modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
            colors = ButtonDefaults.buttonColors(disabledContentColor = scheme.onSurfaceVariant)) {
            Icon(Icons.Outlined.Search, null, Modifier.size(20.dp))
            Spacer(Modifier.width(8.dp))
            Text(stringResource(R.string.manual_search_button), fontSize = 16.sp, fontWeight = FontWeight.Bold)
        }
    }
}

/** One edition with the desktop's columns as lines; "No barcode" where it has none. */
@Composable
private fun EditionCard(e: Edition, thumb: Thumb?, selected: Boolean, onOpen: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val shape = RoundedCornerShape(14.dp)
    val tip = stringResource(R.string.manual_open_edition) + ": " + stringResource(R.string.manual_open_edition_tip)
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp).clip(shape)
            .background(if (selected) scheme.secondaryContainer else scheme.surfaceContainerLow)
            .border(if (selected) 1.5.dp else 0.8.dp, if (selected) scheme.primary else scheme.outlineVariant, shape)
            .clickable(onClickLabel = tip, onClick = onOpen).padding(12.dp),
    ) {
        ThumbBox(thumb, 48.dp)
        Column(Modifier.weight(1f).padding(start = 12.dp)) {
            Text(e.title, fontSize = 16.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis)
            val dim = Modifier.padding(top = 1.dp)
            Text(listOfNotNull(e.artist.ifEmpty { null }, e.year?.toString(), e.country).joinToString(SEP), dim, fontSize = 14.sp, color = scheme.onSurfaceVariant)
            Text(listOfNotNull(e.format, e.label, e.catalogNumber ?: stringResource(R.string.manual_no_number)).joinToString(SEP), dim,
                fontSize = 14.sp, color = scheme.onSurfaceVariant)
            Text(barcode(e), dim, fontSize = 14.sp, color = scheme.onSurfaceVariant)
            Text(discsTracks(e.discs.toInt(), e.tracks.toInt()), dim, fontSize = 14.sp, color = scheme.onSurfaceVariant)
        }
    }
}

/** A song-title result: the recording, then each edition it is on; a tap opens that edition. */
@Composable
private fun SongCard(s: Song, onOpen: (String) -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val shape = RoundedCornerShape(14.dp)
    val tip = stringResource(R.string.manual_open_edition) + ": " + stringResource(R.string.manual_open_edition_tip)
    Column(
        Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp).clip(shape).background(scheme.surfaceContainerLow)
            .border(0.8.dp, scheme.outlineVariant, shape).padding(vertical = 8.dp),
    ) {
        Text(listOfNotNull(s.title, s.artist.ifEmpty { null }, s.lengthMs?.let { clock(it) }).joinToString(SEP),
            Modifier.padding(horizontal = 12.dp), fontSize = 16.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface)
        s.appearances.forEach { a ->
            Column(Modifier.fillMaxWidth().clickable(onClickLabel = tip) { onOpen(a.releaseId) }.heightIn(min = 48.dp).padding(horizontal = 12.dp, vertical = 6.dp)) {
                Text(listOfNotNull(a.releaseTitle, a.year?.toString(), a.country, a.format).joinToString(SEP), fontSize = 14.sp, color = scheme.onSurface)
                Text(stringResource(R.string.manual_on_disc, a.disc.toInt(), a.number), fontSize = 13.sp, color = scheme.onSurfaceVariant)
            }
        }
    }
}

// ---- the edition: its tracks paired with my songs, then Import

/** A line of the edition's list: a release track (with the song paired to it, if any), or a song with no track. */
private sealed interface Line {
    data class Track(val disc: Int, val discs: Int, val t: EditionTrack, val pair: TrackPair?) : Line
    data class Lone(val pair: TrackPair) : Line
    data class Disc(val n: Int, val title: String?) : Line
}

/** Release order, with each song that has no track kept in place: after the track the song before it is paired with. */
private fun lines(v: com.dnklhrzmnn.herbsremixer.core.EditionView, pairs: List<TrackPair>): List<Line> {
    val byTrack = pairs.filter { it.track != null }.associateBy { it.track!!.id }
    val after = mutableMapOf<String?, MutableList<TrackPair>>()
    var anchor: String? = null
    for (p in pairs) {
        if (p.track != null) anchor = p.track!!.id else after.getOrPut(anchor) { mutableListOf() } += p
    }
    val out = mutableListOf<Line>()
    after[null]?.forEach { out += Line.Lone(it) }
    // A song with no track waits past the tracks with no song that follow its place (mockup frame 9: track 9, then
    // track09.flac), and goes in before the next paired track.
    val waiting = mutableListOf<TrackPair>()
    for (d in v.discs) {
        if (v.discs.size > 1) out += Line.Disc(d.position.toInt(), d.title)
        for (t in d.tracks) {
            val pair = byTrack[t.id]
            if (pair != null) { waiting.forEach { out += Line.Lone(it) }; waiting.clear() }
            out += Line.Track(d.position.toInt(), v.discs.size, t, pair)
            after[t.id]?.let { waiting += it }
        }
    }
    waiting.forEach { out += Line.Lone(it) }
    return out
}

/** The edition (layout.md, Android 13-15; frames 8-9). */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun EditionScreen(
    model: SearchModel, songs: List<ManualSong>, onBack: () -> Unit, onCancel: () -> Unit, onApply: () -> Unit,
) {
    val scheme = MaterialTheme.colorScheme
    val res = LocalContext.current.resources
    BackHandler { onBack() }
    val v = model.edition
    val pairing = model.pairing
    var pickFor by remember { mutableStateOf<ManualSong?>(null) }
    var songFor by remember { mutableStateOf<Line.Track?>(null) }
    var showing by remember { mutableStateOf(false) }
    fun song(p: TrackPair?) = p?.let { pp -> songs.firstOrNull { it.source == pp.source } }
    Surface(Modifier.fillMaxSize(), color = scheme.background) {
        Column(Modifier.fillMaxSize()) {
            // While its tracklist loads, the bar already names the edition from its results card.
            val e0 = v?.edition ?: model.hits.firstNotNullOfOrNull { (it as? Hit.Ed)?.e?.takeIf { e -> e.id == model.opened } }
            ScreenTop(e0?.title ?: stringResource(R.string.manual_search), e0?.let { editionFacts(it) } ?: model.termsLine(), onBack)
            LazyColumn(Modifier.weight(1f).fillMaxWidth(), contentPadding = PaddingValues(bottom = 16.dp)) {
                if (v == null || pairing == null) {
                    item(key = "loading") {
                        val f = model.editionFailure
                        // Nothing retries an edition: a busy MusicBrainz is worded without a promise, with Try Again.
                        Text(if (f != null) troubleText(f, true, res, retrying = false) else stringResource(R.string.manual_loading_tracklist),
                            Modifier.padding(20.dp), fontSize = 15.sp, color = if (f != null) Remixer.colors.warn else scheme.onSurfaceVariant)
                        if (f is Late || (f != null && troubleOf(f, true) == Trouble.BUSY)) TryAgain(Modifier.padding(start = 8.dp)) { model.opened?.let(model::open) }
                    }
                } else {
                    val e = v.edition
                    item(key = "head") {
                        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                            val thumb = model.thumbs[e.id]
                            ThumbBox(thumb, 60.dp, stringResource(R.string.manual_cover))
                            Column(Modifier.padding(start = 14.dp)) {
                                Text(listOfNotNull(e.artist.ifEmpty { null }, discsTracks(e.discs.toInt(), e.tracks.toInt())).joinToString(SEP),
                                    fontSize = 15.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface)
                                Text(barcode(e), fontSize = 14.sp, color = scheme.onSurfaceVariant)
                                if (thumb == Thumb.None) Text(stringResource(R.string.manual_no_front_line), fontSize = 14.sp, color = scheme.onSurfaceVariant)
                            }
                        }
                        HorizontalDivider(color = scheme.outlineVariant)
                        val paired = pairing.pairs.count { it.track != null }
                        Text(stringResource(R.string.manual_paired, paired, pairing.pairs.size),
                            Modifier.padding(start = 20.dp, end = 20.dp, top = 12.dp, bottom = 4.dp), fontSize = 14.sp,
                            fontWeight = FontWeight.Bold, color = scheme.onSurfaceVariant)
                    }
                    val all = lines(v, pairing.pairs)
                    items(all.size, key = { i ->
                        when (val l = all[i]) { is Line.Track -> "t:" + l.t.id; is Line.Lone -> "l:" + l.pair.source; is Line.Disc -> "d:${l.n}" }
                    }) { i ->
                        when (val l = all[i]) {
                            is Line.Disc -> Text(listOfNotNull(stringResource(R.string.manual_disc_n, l.n), l.title).joinToString(SEP),
                                Modifier.padding(start = 20.dp, top = 12.dp, bottom = 4.dp), fontSize = 14.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface)
                            is Line.Track -> {
                                val s = song(l.pair)
                                if (s == null) Unpaired("${l.t.number} ${l.t.title}" + (l.t.lengthMs?.let { SEP + clock(it) } ?: ""),
                                    stringResource(R.string.manual_no_song), stringResource(R.string.manual_pair_song),
                                    stringResource(R.string.manual_pair_song_tip)) { songFor = l }
                                else PairedRow(l, s) { pickFor = s }
                            }
                            is Line.Lone -> song(l.pair)?.let { s ->
                                Unpaired("${s.fileName}$SEP${clock(s.lengthMs)}", stringResource(R.string.manual_no_track),
                                    stringResource(R.string.manual_pair_track), stringResource(R.string.manual_pair_track_tip)) { pickFor = s }
                            }
                        }
                    }
                    item(key = "import") { ImportChips(model) { showing = true } }
                }
            }
            ThumbBar(stringResource(R.string.manual_search_cancel_tip), stringResource(R.string.manual_apply),
                stringResource(R.string.manual_import_apply_tip), okEnabled = model.imported != null, onCancel = onCancel, onOk = onApply)
        }
    }
    val tracks = v?.discs?.flatMap { d -> d.tracks.map { d.position.toInt() to it } }.orEmpty()
    pickFor?.let { s ->
        Choose(stringResource(R.string.manual_pair_track_title, s.fileName), onDismiss = { pickFor = null },
            choices = tracks.map { (d, t) ->
                (if (v!!.discs.size > 1) "$d-" else "") + "${t.number} ${t.title}" + (t.lengthMs?.let { SEP + clock(it) } ?: "")
            } + stringResource(R.string.manual_no_track_choice),
        ) { i ->
            pickFor = null
            val tr = tracks.getOrNull(i)?.let { (d, t) -> TrackRef(d.toUInt(), t.position, t.id) }
            model.pair(s.source, tr)
        }
    }
    songFor?.let { l ->
        Choose(stringResource(R.string.manual_pair_song_title, "${l.t.number} ${l.t.title}"), onDismiss = { songFor = null },
            choices = songs.map { "${it.fileName}$SEP${clock(it.lengthMs)}" },
        ) { i ->
            songFor = null
            model.pair(songs[i].source, TrackRef(l.disc.toUInt(), l.t.position, l.t.id))
        }
    }
    if (showing) model.imported?.let { imp ->
        AlertDialog(
            onDismissRequest = { showing = false },
            title = { Text(stringResource(R.string.manual_replaced_title)) },
            text = {
                Column(Modifier.verticalScroll(rememberScrollState())) {
                    imp.replaced.forEach { r ->
                        val where = r.row?.let { row -> songs.firstOrNull { it.source == row }?.fileName }
                        Text(listOfNotNull(where, fieldName(r.field)).joinToString(SEP), fontSize = 14.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface)
                        Text(stringResource(R.string.manual_replaced_line, r.typed ?: "", r.imported), fontSize = 14.sp,
                            color = scheme.onSurfaceVariant, modifier = Modifier.padding(bottom = 8.dp))
                    }
                }
            },
            confirmButton = { TextButton(onClick = { showing = false }, modifier = Modifier.heightIn(min = 48.dp)) { Text(stringResource(R.string.manual_close)) } },
        )
    }
}

@Composable
private fun fieldName(f: DraftField): String = stringResource(when (f) {
    DraftField.ALBUM -> R.string.manual_album; DraftField.ALBUM_ARTIST -> R.string.manual_album_artist
    DraftField.ARTIST -> R.string.manual_artist; DraftField.DATE -> R.string.manual_year; DraftField.GENRE -> R.string.manual_genre
    DraftField.DISC -> R.string.manual_disc_number; DraftField.DISC_TOTAL -> R.string.manual_disc_count
    DraftField.TRACK_TOTAL -> R.string.manual_tracks_on_disc; DraftField.TITLE -> R.string.manual_title_field
    DraftField.TRACK -> R.string.manual_no
})

/** A track and the song paired with it; a tap pairs another track with the song, or none. */
@Composable
private fun PairedRow(l: Line.Track, s: ManualSong, onTap: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val warn = Remixer.colors.warn
    val off = l.pair?.takeIf { it.questionable }?.lengthGapMs?.let { gap ->
        val secs = -gap / 1000
        (if (secs >= 0) "+" else "−") + "${kotlin.math.abs(secs)} s"
    }
    Row(
        Modifier.fillMaxWidth().clickable(onClickLabel = stringResource(R.string.manual_pair_track) + ": " + stringResource(R.string.manual_pair_track_tip), onClick = onTap)
            .heightIn(min = 56.dp).padding(start = 16.dp, end = 20.dp, top = 6.dp, bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.widthIn(min = 36.dp).clip(RoundedCornerShape(6.dp)).background(scheme.surfaceVariant).padding(horizontal = 6.dp, vertical = 3.dp),
            contentAlignment = Alignment.Center) {
            Text(l.t.number, fontSize = 14.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface)
        }
        Column(Modifier.weight(1f).padding(start = 12.dp)) {
            Text(l.t.title, fontSize = 16.sp, color = scheme.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis)
            Text("↳ " + s.fileName, fontSize = 13.sp, color = if (off != null) warn else scheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Column(Modifier.padding(start = 8.dp), horizontalAlignment = Alignment.End) {
            Text(l.t.lengthMs?.let { clock(it) } ?: "", fontSize = 14.sp, color = scheme.onSurfaceVariant)
            Text(listOfNotNull(clock(s.lengthMs), off).joinToString(" "), fontSize = 13.sp,
                color = if (off != null) warn else scheme.onSurfaceVariant, fontWeight = if (off != null) FontWeight.Bold else FontWeight.Normal)
        }
    }
}

/** A track with no song, or a song with no track: amber, in place, with the button that pairs it. */
@Composable
private fun Unpaired(title: String, line: String, button: String, tip: String, onPair: () -> Unit) {
    val c = Remixer.colors
    val scheme = MaterialTheme.colorScheme
    val shape = RoundedCornerShape(10.dp)
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp).clip(shape).background(c.warnBackground)
            .border(1.dp, c.warn, shape).padding(start = 14.dp, end = 8.dp, top = 6.dp, bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(title, fontSize = 15.sp, fontWeight = FontWeight.Bold, color = c.warn, maxLines = 2, overflow = TextOverflow.Ellipsis)
            Text(line, fontSize = 13.sp, color = scheme.onSurfaceVariant)
        }
        // Pair Song… and Pair Track… share one width so the buttons line up down the list.
        val measurer = androidx.compose.ui.text.rememberTextMeasurer()
        val labels = listOf(stringResource(R.string.manual_pair_song), stringResource(R.string.manual_pair_track))
        val style = androidx.compose.ui.text.TextStyle(fontWeight = FontWeight.Bold).merge(MaterialTheme.typography.labelLarge)
        val widest = with(androidx.compose.ui.platform.LocalDensity.current) {
            labels.maxOf { measurer.measure(it, style, maxLines = 1).size.width }.toDp()
        }
        OutlinedButton(onClick = onPair, modifier = Modifier.padding(start = 8.dp).heightIn(min = 48.dp).widthIn(min = widest + 56.dp)
            .semantics { contentDescription = "$button: $tip" },
            colors = androidx.compose.material3.ButtonDefaults.outlinedButtonColors(containerColor = scheme.background)) {
            Text(button, fontWeight = FontWeight.Bold, color = scheme.onSurface)
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ImportChips(model: SearchModel, onShow: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 16.dp)) {
        Text(stringResource(R.string.manual_import), Modifier.padding(start = 4.dp, bottom = 4.dp), fontSize = 14.sp,
            fontWeight = FontWeight.Bold, color = scheme.onSurfaceVariant)
        // Each chip's layout is its 48 dp touch area: 8 dp between rows keeps the touch areas apart.
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for (chip in Chip.entries) {
                val on = chip in model.chips
                FilterChip(
                    selected = on, onClick = { model.toggle(chip) },
                    label = { Text(stringResource(chipName(chip)), fontSize = 14.sp, fontWeight = if (on) FontWeight.Bold else FontWeight.Normal) },
                    leadingIcon = if (on) { { Icon(Icons.Outlined.Check, null, Modifier.size(18.dp)) } } else null,
                    modifier = Modifier.wholeDpChip(),
                )
            }
        }
        val n = model.imported?.replaced?.size ?: 0
        if (n > 0) Row(Modifier.fillMaxWidth().padding(start = 4.dp, top = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            val kinds = model.imported!!.replaced.map { it.field }.distinct()
            Text(pluralStringResource(if (kinds.size == 1) replacesOf(kinds[0]) else R.plurals.manual_replaces, n, n), Modifier.weight(1f), fontSize = 14.sp,
                fontWeight = FontWeight.Bold, color = Remixer.colors.warn)
            TextButton(onClick = onShow, modifier = Modifier.heightIn(min = 48.dp)) { Text(stringResource(R.string.manual_show), fontWeight = FontWeight.Bold) }
        }
    }
}

/** "Replaces 3 titles you typed": the field when only one kind is replaced. */
private fun replacesOf(f: DraftField) = when (f) {
    DraftField.ALBUM -> R.plurals.manual_replaces_album; DraftField.ALBUM_ARTIST -> R.plurals.manual_replaces_album_artist
    DraftField.ARTIST -> R.plurals.manual_replaces_artist; DraftField.DATE -> R.plurals.manual_replaces_year
    DraftField.GENRE -> R.plurals.manual_replaces_genre; DraftField.DISC -> R.plurals.manual_replaces_disc
    DraftField.DISC_TOTAL -> R.plurals.manual_replaces_disc_count; DraftField.TRACK_TOTAL -> R.plurals.manual_replaces_track_count
    DraftField.TITLE -> R.plurals.manual_replaces_title; DraftField.TRACK -> R.plurals.manual_replaces_number
}

private fun chipName(c: Chip) = when (c) {
    Chip.ALBUM -> R.string.manual_album; Chip.ALBUM_ARTIST -> R.string.manual_album_artist
    Chip.TRACK_ARTIST -> R.string.manual_track_artist; Chip.YEAR -> R.string.manual_year; Chip.GENRE -> R.string.manual_genre
    Chip.TITLES -> R.string.manual_titles; Chip.NUMBERS -> R.string.manual_numbers; Chip.DISCS -> R.string.manual_discs_chip
    Chip.COVER -> R.string.manual_cover_chip
}

/** A list to pick one from. */
@Composable
private fun Choose(title: String, choices: List<String>, onDismiss: () -> Unit, onPick: (Int) -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                choices.forEachIndexed { i, c ->
                    Text(c, Modifier.fillMaxWidth().clickable { onPick(i) }.heightIn(min = 48.dp).padding(vertical = 12.dp), fontSize = 15.sp)
                }
            }
        },
        confirmButton = { TextButton(onClick = onDismiss, modifier = Modifier.heightIn(min = 48.dp)) { Text(stringResource(R.string.manual_cancel)) } },
    )
}

// ---- Search Cover

/** What Search Cover shows for the draft's own cover. */
data class CurrentCover(val picture: ImageBitmap?, val line: String, val facts: String?)

/** Search Cover (layout.md, Android 16-19; frame 10). */
@Composable
internal fun CoverScreen(
    model: SearchModel, current: CurrentCover, onBack: () -> Unit, onEditTerms: () -> Unit, onUse: () -> Unit, onRetry: () -> Unit,
    coverList: androidx.compose.foundation.lazy.LazyListState = rememberLazyListState(),
) {
    val scheme = MaterialTheme.colorScheme
    BackHandler { onBack() }
    LaunchedEffect(Unit) { model.readCoverSize() }
    val editions = model.coverEditions()
    // Every edition on the page is asked at once, so the count doesn't depend on which cards are drawn yet.
    LaunchedEffect(editions.map { it.id }) { editions.forEach { model.thumb(it.id) } }
    val answered = editions.count { model.thumbs[it.id].let { t -> t != null && t != Thumb.Loading } }
    val fronts = editions.count { model.thumbs[it.id] is Thumb.Got }
    // A failed download isn't a front cover, but it isn't "none" either: name it, so the count isn't read as the rest having none.
    val failed = editions.count { model.thumbs[it.id] == Thumb.Failed }
    val subtitle = pluralStringResource(R.plurals.manual_editions, editions.size, editions.size) + SEP +
        if (answered < editions.size) stringResource(R.string.manual_checking_covers, answered, editions.size)
        else pluralStringResource(R.plurals.manual_with_front, fronts, fronts) +
            (if (failed > 0) SEP + pluralStringResource(R.plurals.manual_covers_failed, failed, failed) else "")
    Surface(Modifier.fillMaxSize(), color = scheme.background) {
        Column(Modifier.fillMaxSize()) {
            ScreenTop(stringResource(R.string.manual_search_cover), subtitle, onBack)
            FoldedTerms(model.termsLine(), onEditTerms)
            // Two cards a row, each row as tall as its tallest card, so the radios and texts line up.
            val cards: List<@Composable (Modifier) -> Unit> = listOf<@Composable (Modifier) -> Unit>({ m ->
                CoverCard(m, stringResource(R.string.manual_current_cover), current.line, current.facts, current.picture?.let { Thumb.Got(it) } ?: Thumb.None,
                    picked = model.coverPick == null, enabled = true) { model.coverPick = null }
            }) + editions.map { e ->
                { m: Modifier ->
                    LaunchedEffect(e.id) { model.thumb(e.id) }
                    val t = model.thumbs[e.id]
                    CoverCard(m, listOfNotNull(e.country, e.year?.toString(), e.format).joinToString(" "), stringResource(R.string.manual_caa),
                        if (t == Thumb.None) stringResource(R.string.manual_no_front) else null, t,
                        picked = model.coverPick == e.id, enabled = t is Thumb.Got) { model.coverPick = e.id }
                }
            }
            val rows = cards.chunked(2)
            LazyColumn(Modifier.weight(1f).fillMaxWidth(), state = coverList,
                contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 10.dp, bottom = 16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp)) {
                items(rows.size) { i ->
                    Row(Modifier.fillMaxWidth().height(IntrinsicSize.Max), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        rows[i].forEach { card -> card(Modifier.weight(1f).fillMaxHeight()) }
                        if (rows[i].size == 1) Spacer(Modifier.weight(1f))
                    }
                }
                item(key = "size") { EmbedAt(model) }
            }
            ThumbBar(stringResource(R.string.manual_cover_cancel_tip), stringResource(R.string.manual_use_cover),
                stringResource(R.string.manual_use_cover_tip), okEnabled = !model.taking, onCancel = onBack, onOk = onUse,
                note = if (model.takeFailed) stringResource(R.string.manual_cover_kept) else null, onRetry = if (model.takeFailed) onRetry else null)
        }
    }
}

@Composable
private fun CoverCard(
    modifier: Modifier, title: String, source: String, line: String?, thumb: Thumb?, picked: Boolean, enabled: Boolean, onPick: () -> Unit,
) {
    val scheme = MaterialTheme.colorScheme
    val shape = RoundedCornerShape(14.dp)
    Column(
        modifier.clip(shape).background(if (picked) scheme.secondaryContainer else scheme.surfaceContainerLow)
            .border(if (picked) 2.dp else 0.8.dp, if (picked) scheme.primary else scheme.outlineVariant, shape)
            .selectable(picked, enabled = enabled, role = Role.RadioButton, onClick = onPick).padding(12.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        val box = RoundedCornerShape(8.dp)
        val pending = thumb == null || thumb == Thumb.Loading
        // A pending tile is a well (the page's own background in dark, a grey in light) with a small spinner.
        val dark = scheme.background.luminance() < 0.5f
        val fill = if (!pending) scheme.surfaceVariant else if (dark) scheme.background else scheme.surfaceContainerHighest
        val loading = stringResource(R.string.manual_loading_cover)
        Box(Modifier.size(104.dp).clip(box).background(fill).border(1.dp, if (pending) scheme.outline else scheme.outlineVariant, box)
            .then(if (pending) Modifier.semantics { contentDescription = loading } else Modifier), contentAlignment = Alignment.Center) {
            when (thumb) {
                is Thumb.Got -> Image(thumb.image, title, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
                Thumb.None -> Text(stringResource(R.string.manual_no_picture), fontSize = 13.sp, fontStyle = FontStyle.Italic, color = scheme.onSurfaceVariant)
                Thumb.Failed -> Text(stringResource(R.string.manual_download_failed), Modifier.padding(6.dp), fontSize = 13.sp,
                    textAlign = TextAlign.Center, fontWeight = FontWeight.Bold, color = Remixer.colors.warn)
                // A ring (its track) with the arc moving round it, so a still frame still reads as loading.
                else -> androidx.compose.material3.CircularProgressIndicator(Modifier.align(Alignment.Center).size(28.dp), strokeWidth = 3.dp,
                    trackColor = scheme.outline)
            }
        }
        Spacer(Modifier.size(8.dp))
        // The radio sits level with the title's first line, however many lines the title takes.
        var firstLine by remember { mutableStateOf(0.dp) }
        val density = androidx.compose.ui.platform.LocalDensity.current
        val radio = 24.dp
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.Top) {
            Text(title, Modifier.weight(1f).padding(top = maxOf(0.dp, (radio - firstLine) / 2)), fontSize = 15.sp, fontWeight = FontWeight.Bold,
                color = scheme.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis,
                onTextLayout = { firstLine = with(density) { it.getLineBottom(0).toDp() } })
            Spacer(Modifier.width(8.dp))
            Box(Modifier.padding(top = maxOf(0.dp, (firstLine - radio) / 2)).size(radio), contentAlignment = Alignment.Center) {
                RadioButton(selected = picked, onClick = null, enabled = enabled)
            }
        }
        Text(source, Modifier.fillMaxWidth(), fontSize = 13.sp, color = scheme.onSurfaceVariant)
        line?.let {
            val none = !enabled
            Text(it, Modifier.fillMaxWidth(), fontSize = 13.sp, color = if (none) Remixer.colors.warn else scheme.onSurfaceVariant,
                fontWeight = if (none) FontWeight.Bold else FontWeight.Normal)
        }
    }
}

private fun px(s: CoverSize): Int? = when (s) { CoverSize.PX250 -> 250; CoverSize.PX500 -> 500; CoverSize.PX1200 -> 1200; CoverSize.ORIGINAL -> null }

@Composable
private fun sizeName(s: CoverSize) = px(s)?.let { stringResource(R.string.tags_px, it) } ?: stringResource(R.string.tags_original)

/** Embed at: Settings' cover art size, and what it does to the picked picture. */
@Composable
private fun EmbedAt(model: SearchModel) {
    val scheme = MaterialTheme.colorScheme
    val size = model.coverSize ?: return
    var open by remember { mutableStateOf(false) }
    Row(Modifier.fillMaxWidth().padding(top = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(stringResource(R.string.manual_embed_at), fontSize = 15.sp, color = scheme.onSurfaceVariant)
        Spacer(Modifier.width(10.dp))
        Box {
            val tip = stringResource(R.string.tags_cover_tip)
            val said = sizeName(size)
            FilledTonalButton(onClick = { open = true }, modifier = Modifier.heightIn(min = 48.dp).semantics { contentDescription = "$said: $tip" },
                contentPadding = PaddingValues(start = 14.dp, end = 8.dp)) {
                Text(sizeName(size), fontSize = 15.sp)
                Icon(Icons.Outlined.ArrowDropDown, null)
            }
            DropdownMenu(open, onDismissRequest = { open = false }, containerColor = scheme.surfaceContainerLow,
                border = BorderStroke(1.dp, scheme.outlineVariant)) {
                for (s in CoverSize.entries) DropdownMenuItem(
                    text = { Text(sizeName(s), fontSize = 16.sp) },
                    leadingIcon = { if (s == size) Icon(Icons.Outlined.Check, null) else Spacer(Modifier.size(24.dp)) },
                    modifier = Modifier.heightIn(min = 48.dp),
                    onClick = { open = false; model.setSize(s) },
                )
            }
        }
        Spacer(Modifier.width(10.dp))
        Text(px(size)?.let { stringResource(R.string.manual_scaled, it) } ?: stringResource(R.string.manual_as_is),
            Modifier.weight(1f), fontSize = 14.sp, color = scheme.onSurfaceVariant)
    }
}

