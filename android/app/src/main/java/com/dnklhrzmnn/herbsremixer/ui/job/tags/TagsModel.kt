package com.dnklhrzmnn.herbsremixer.ui.job.tags

import com.dnklhrzmnn.herbsremixer.core.LyricsKind
import com.dnklhrzmnn.herbsremixer.core.LyricsView
import com.dnklhrzmnn.herbsremixer.core.TagChange
import com.dnklhrzmnn.herbsremixer.core.TagPreview
import com.dnklhrzmnn.herbsremixer.core.TagSet
import com.dnklhrzmnn.herbsremixer.core.Track

/** The fields a track's row shows first when it opens (design/layout.md, Tags step 4); the rest are counted. */
val FIRST_FIELDS = listOf("Title", "Artist", "Album", "Track", "Date", "Cover")

/** Only the fields that change: one whose old value is the new one says nothing. */
fun changed(changes: List<TagChange>): List<TagChange> = changes.filter { it.old != it.new }

/** The changed fields shown first, in the backend's order, and the rest ("and 11 more…"). */
fun split(changes: List<TagChange>): Pair<List<TagChange>, List<TagChange>> =
    changed(changes).partition { it.field in FIRST_FIELDS }

/** "MusicBrainz IDs, label, ISRC": the first [n] of [rest] in running text (a plain word in lower case). */
fun restNames(rest: List<TagChange>, n: Int, name: (String) -> String = { it }): String =
    rest.take(n).joinToString(", ") { c ->
        val w = name(c.field)
        if (w.drop(1).none { it.isUpperCase() }) w.replaceFirstChar { it.lowercaseChar() } else w
    }

fun unmatched(p: TagPreview): Int = p.tracks.count { it.unmatched }

/** Where a track sits on the release: side [side] ("A"), [nth] on it (or on its disc). */
data class Place(val side: String?, val nth: Int)

/** "A6" → side A, 6th; "7" → 7th; "2-07" (disc 2) → 7th. Null when the number says no place. */
fun placeOf(number: String): Place? {
    Regex("^([A-Za-z])(\\d+)$").find(number.trim())?.let { m ->
        return Place(m.groupValues[1].uppercase(), m.groupValues[2].toInt())
    }
    Regex("^(?:\\d+-)?(\\d+)$").find(number.trim())?.let { m -> return Place(null, m.groupValues[1].toInt()) }
    return null
}

fun englishOrdinal(n: Int): String {
    val end = if (n % 100 in 11..13) "th" else when (n % 10) { 1 -> "st"; 2 -> "nd"; 3 -> "rd"; else -> "th" }
    return "$n$end"
}

/** One line of Match to Track…: a release's track, the file already matched to it, and whether it is the row's place. */
data class Choice(val track: Track, val matchedTo: String?, val ownPlace: Boolean)

/** Match to Track… for the file at [index]: every track of [release] in its order. */
fun choices(p: TagPreview, release: List<Track>, index: Int): List<Choice> {
    val row = p.tracks.getOrNull(index)
    return release.map { t ->
        val by = p.tracks.firstOrNull { !it.unmatched && it.number == t.number }
        Choice(t, by?.fileName, row != null && row.unmatched && row.number == t.number)
    }
}

/** The track Match to Track… opens with picked: the row's own place, or null (Leave Unmatched) if the release lacks it. */
fun firstPick(p: TagPreview, release: List<Track>, index: Int): String? {
    val row = p.tracks.getOrNull(index) ?: return null
    return release.firstOrNull { it.number == row.number }?.number
}

/** "3", "3 and 5", "2, 3 and 5": the flagged split points by number. */
fun numbers(ns: List<Int>, and: String): String = when (ns.size) {
    0 -> ""
    1 -> "${ns[0]}"
    else -> ns.dropLast(1).joinToString(", ") + and + ns.last()
}

// ---- lyrics from LRCLIB (design/lyrics/layout.md, Android)

/** The tracks still unsettled: those waiting for a lyrics choice, and those still looking up (a spinner, or LRCLIB
 *  not reached: the core is still trying both). The job's top bar counts them on the Tags step (row 10). */
data class LyricsCount(val waits: Int, val looking: Int) {
    val any get() = waits + looking > 0
}

fun lyricsCount(tracks: List<TagSet>): LyricsCount {
    val kinds = tracks.mapNotNull { it.lyrics?.kind }
    return LyricsCount(
        kinds.count { it == LyricsKind.CHOOSE },
        kinds.count { it == LyricsKind.LOOKING || it == LyricsKind.UNREACHABLE },
    )
}

/** The song the chooser opens on: the one chosen before, else LRCLIB's best (the first); null after No lyrics. */
fun firstLyricsPick(view: LyricsView): ULong? =
    if (view.kind == LyricsKind.NO_LYRICS) null else view.chosen ?: view.songs.firstOrNull()?.id

/** A song's length against the track's in whole seconds: 0 the same, above 0 longer, below 0 shorter. */
fun lengthDiff(songS: UInt, trackMs: ULong): Long = songS.toLong() - ((trackMs.toLong() + 500) / 1000)
