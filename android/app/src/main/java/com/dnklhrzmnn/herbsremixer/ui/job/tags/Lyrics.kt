package com.dnklhrzmnn.herbsremixer.ui.job.tags

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Check
import androidx.compose.material.icons.outlined.ChevronRight
import androidx.compose.material.icons.outlined.CloudOff
import androidx.compose.material.icons.outlined.Lyrics
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.material3.LocalTextStyle
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.core.LyricsChoice
import com.dnklhrzmnn.herbsremixer.core.LyricsKind
import com.dnklhrzmnn.herbsremixer.core.LyricsView
import com.dnklhrzmnn.herbsremixer.core.TagSet
import com.dnklhrzmnn.herbsremixer.theme.Remixer
import com.dnklhrzmnn.herbsremixer.ui.job.split.length
import kotlin.math.absoluteValue

// Lyrics from LRCLIB on the Tags step (design/lyrics/layout.md, Android rows 2-11).

/** The states that open the chooser: a pill under the track rather than a line of words. */
internal fun LyricsView.isPill() = kind == LyricsKind.CHOOSE || kind == LyricsKind.CHOSEN || kind == LyricsKind.NO_LYRICS

/** The job's top bar on the Tags step while any track is unsettled: "1 waits for lyrics · 2 still looking up". */
@Composable
fun lyricsLine(c: LyricsCount): String {
    // Each part keeps its words together, so large text wraps the line only at the " · " between them.
    fun whole(s: String) = s.replace(' ', '\u00A0')
    val waits = if (c.waits > 0) whole(pluralStringResource(R.plurals.tags_lyrics_waits, c.waits, c.waits)) else null
    val looking = if (c.looking > 0) whole(stringResource(R.string.tags_lyrics_still_looking, c.looking)) else null
    return if (waits != null && looking != null) stringResource(R.string.tags_lyrics_both, waits, looking)
    else waits ?: looking.orEmpty()
}

/**
 * A settled state under the file name (rows 2, 5, 11): a small icon and the words, grey but for Lyrics found. Looking
 * up has a spinner and LRCLIB not reached a static cloud-off icon in place of the lyrics icon.
 */
@Composable
internal fun LyricsWords(view: LyricsView) {
    val scheme = MaterialTheme.colorScheme
    val words = when (view.kind) {
        LyricsKind.LOOKING -> R.string.tags_lyrics_looking
        LyricsKind.FOUND -> R.string.tags_lyrics_found
        LyricsKind.KEPT -> R.string.tags_lyrics_kept
        LyricsKind.INSTRUMENTAL -> R.string.tags_lyrics_instrumental
        LyricsKind.NOT_FOUND -> R.string.tags_lyrics_not_found
        LyricsKind.UNREACHABLE -> R.string.tags_lyrics_unreachable
        else -> return
    }
    val ink = if (view.kind == LyricsKind.FOUND) scheme.onSurface else scheme.onSurfaceVariant
    Row(Modifier.padding(top = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(18.dp), contentAlignment = Alignment.Center) {
            when (view.kind) {
                LyricsKind.LOOKING -> CircularProgressIndicator(
                    Modifier.size(14.dp), color = scheme.onSurfaceVariant, strokeWidth = 2.dp,
                    trackColor = scheme.outlineVariant,
                )
                LyricsKind.UNREACHABLE -> Icon(Icons.Outlined.CloudOff, null, Modifier.size(18.dp), tint = ink)
                else -> Icon(Icons.Outlined.Lyrics, null, Modifier.size(18.dp), tint = ink)
            }
        }
        Spacer(Modifier.width(8.dp))
        Text(stringResource(words), fontSize = 14.sp, lineHeight = 19.sp, color = ink)
    }
}

/**
 * Choose lyrics (2 songs) in an amber outlined pill, Lyrics chosen and No lyrics (your choice) in tonal ones (rows 3,
 * 4): 36 dp tall, in a 48 dp touch band as wide as the row, [start] from its left edge. A tap opens the chooser; a long
 * press shows what it does.
 */
@Composable
internal fun LyricsPill(view: LyricsView, start: Dp, onChoose: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val n = view.songs.size
    val (label, tip) = when (view.kind) {
        LyricsKind.CHOOSE -> pluralStringResource(R.plurals.tags_lyrics_choose, n, n) to stringResource(R.string.tags_lyrics_choose_tip)
        LyricsKind.CHOSEN -> stringResource(R.string.tags_lyrics_chosen) to stringResource(R.string.tags_lyrics_chosen_tip)
        else -> stringResource(R.string.tags_lyrics_none_chosen) to stringResource(R.string.tags_lyrics_none_chosen_tip)
    }
    val warn = view.kind == LyricsKind.CHOOSE
    val ink = if (warn) warnText() else scheme.onSurface
    val shape = RoundedCornerShape(18.dp)
    Tip(label, tip) {
        Box(
            Modifier.fillMaxWidth().heightIn(min = 48.dp)
                .clickable(onClickLabel = tip, role = Role.Button, onClick = onChoose)
                .semantics { contentDescription = "$label: $tip" }
                .padding(start = start, end = 24.dp),
            contentAlignment = Alignment.CenterStart,
        ) {
            Row(
                Modifier.heightIn(min = 36.dp).clip(shape)
                    .background(if (warn) Remixer.colors.warnBackground else scheme.surfaceContainerHighest)
                    .then(if (warn) Modifier.border(BorderStroke(1.dp, Remixer.colors.warn), shape) else Modifier)
                    .padding(start = 12.dp, end = 8.dp, top = 4.dp, bottom = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(Icons.Outlined.Lyrics, null, Modifier.size(18.dp), tint = ink)
                Spacer(Modifier.width(8.dp))
                Text(label, fontSize = 14.sp, fontWeight = FontWeight.Bold, color = ink)
                Spacer(Modifier.width(2.dp))
                Icon(Icons.Outlined.ChevronRight, null, Modifier.size(20.dp), tint = ink)
            }
        }
    }
}

/**
 * The chooser (rows 6-9), a bottom sheet: "Choose lyrics", the track and its own length, one radio card per LRCLIB
 * song best first (the whole card is the target), No lyrics last, then Cancel and Use at the thumb. It opens on the
 * song chosen before, else the best; Use answers [onUse] with the song, or null for No lyrics.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun LyricsSheet(row: TagSet, view: LyricsView, onCancel: () -> Unit, onUse: (ULong?) -> Unit) {
    val scheme = MaterialTheme.colorScheme
    var pick by remember(row.number) { mutableStateOf(firstLyricsPick(view)) }
    ModalBottomSheet(
        onDismissRequest = onCancel,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = scheme.surfaceContainerHigh,
    ) {
        Column(Modifier.fillMaxWidth()) {
            Column(Modifier.padding(start = 20.dp, end = 20.dp, bottom = 12.dp)) {
                Text(
                    stringResource(R.string.tags_lyrics_title), fontSize = 22.sp, fontWeight = FontWeight.Bold,
                    color = scheme.onSurface, modifier = Modifier.semantics { heading() },
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    stringResource(R.string.tags_lyrics_track, row.title, length(row.lengthMs.toLong())),
                    fontSize = 14.sp, lineHeight = 20.sp, color = scheme.onSurfaceVariant,
                )
            }
            Column(
                Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).selectableGroup()
                    .padding(horizontal = 12.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                view.songs.forEach { s -> SongCard(s, row.lengthMs, pick == s.id) { pick = s.id } }
                Card(pick == null, { pick = null }) {
                    Text(stringResource(R.string.tags_lyrics_no), fontSize = 16.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface)
                    Text(stringResource(R.string.tags_lyrics_no_sub), fontSize = 14.sp, lineHeight = 20.sp, color = scheme.onSurfaceVariant)
                }
            }
            Bar(onCancel) { onUse(pick) }
        }
    }
}

/** One radio card: selected in the accent's tint with an accent border; a tap anywhere on it selects it. */
@Composable
private fun Card(selected: Boolean, onPick: () -> Unit, content: @Composable () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val shape = RoundedCornerShape(14.dp)
    Row(
        Modifier.fillMaxWidth().clip(shape)
            .background(if (selected) scheme.primaryContainer else Color.Transparent)
            .border(BorderStroke(if (selected) 1.5.dp else 1.dp, if (selected) Remixer.colors.link else scheme.outlineVariant), shape)
            .selectable(selected, role = Role.RadioButton, onClick = onPick)
            .padding(start = 4.dp, end = 16.dp, top = 4.dp, bottom = 12.dp),
        verticalAlignment = Alignment.Top,
    ) {
        RadioButton(selected, null, Modifier.size(48.dp))
        Column(Modifier.weight(1f).padding(top = 12.dp)) { content() }
    }
}

/** A song: its title and length, artist · album, its length against the track's, and its first two lines. */
@Composable
private fun SongCard(s: LyricsChoice, trackMs: ULong, selected: Boolean, onPick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val diff = lengthDiff(s.durationS, trackMs)
    val warn = warnText()
    val note = when {
        diff == 0L -> stringResource(R.string.tags_lyrics_same)
        diff > 0 -> stringResource(R.string.tags_lyrics_longer, diff.absoluteValue)
        else -> stringResource(R.string.tags_lyrics_shorter, diff.absoluteValue)
    }
    val off = diff != 0L
    Card(selected, onPick) {
        Row(verticalAlignment = Alignment.Top) {
            Text(s.title, fontSize = 16.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface, modifier = Modifier.weight(1f))
            Spacer(Modifier.width(8.dp))
            Text(
                length(s.durationS.toLong() * 1000), fontSize = 16.sp, fontWeight = FontWeight.Bold,
                color = if (off) warn else scheme.onSurface,
            )
        }
        Text(
            listOfNotNull(s.artist, s.album).filter { it.isNotBlank() }.joinToString(" · "),
            fontSize = 14.sp, lineHeight = 20.sp, color = if (selected) scheme.onSurface else scheme.onSurfaceVariant,
        )
        Text(
            note, fontSize = 14.sp, lineHeight = 20.sp, fontWeight = if (off) FontWeight.Bold else FontWeight.Normal,
            color = if (off) warn else if (selected) scheme.onSurface else scheme.onSurfaceVariant,
        )
        val lines = s.preview.lines().filter { it.isNotBlank() }.take(2)
        if (lines.isNotEmpty()) {
            Row(Modifier.padding(top = 8.dp).height(IntrinsicSize.Min)) {
                Box(
                    Modifier.width(2.dp).fillMaxHeight().clip(RoundedCornerShape(1.dp))
                        .background(if (selected) Remixer.colors.link else scheme.outlineVariant),
                )
                Spacer(Modifier.width(10.dp))
                Column {
                    lines.forEach {
                        Text(
                            // Each line wraps rather than ending in "…": at large text the words still read whole.
                            it, fontSize = 14.sp, lineHeight = 20.sp, fontStyle = FontStyle.Italic, color = scheme.onSurface,
                            // Balanced breaks: a wrapped line never leaves one short word alone.
                            style = LocalTextStyle.current.copy(lineBreak = LineBreak.Paragraph),
                        )
                    }
                }
            }
        }
    }
}

/** Cancel (tonal, as wide as its word) and Use (filled, the rest) at the thumb (row 9). */
@Composable
private fun Bar(onCancel: () -> Unit, onUse: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val cancel = stringResource(R.string.tags_cancel)
    val cancelTip = stringResource(R.string.tags_lyrics_cancel_tip)
    val use = stringResource(R.string.tags_lyrics_use)
    val useTip = stringResource(R.string.tags_lyrics_use_tip)
    // The dark sheet and the screens' tonal buttons share #3c4043, so on the sheet Cancel takes a fill of its own.
    val dark = scheme.background.luminance() < 0.5f
    val tonal = if (dark) Color(0xFF4A4E52) else scheme.surfaceContainerHighest
    Row(
        Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        Tip(cancel, cancelTip) {
            FilledTonalButton(
                onCancel, Modifier.heightIn(min = 48.dp).semantics { contentDescription = "$cancel: $cancelTip" },
                colors = ButtonDefaults.filledTonalButtonColors(containerColor = tonal, contentColor = scheme.onSurface),
            ) { Text(cancel, fontSize = 16.sp, fontWeight = FontWeight.Bold) }
        }
        Box(Modifier.weight(1f)) {
            Tip(use, useTip) {
                Button(onUse, Modifier.fillMaxWidth().heightIn(min = 48.dp).semantics { contentDescription = "$use: $useTip" }) {
                    Icon(Icons.Outlined.Check, null, Modifier.size(20.dp))
                    Spacer(Modifier.width(8.dp))
                    Text(use, fontSize = 16.sp, fontWeight = FontWeight.Bold)
                }
            }
        }
    }
}
