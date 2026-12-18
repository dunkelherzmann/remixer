package com.dnklhrzmnn.herbsremixer.ui.job.manual

import com.dnklhrzmnn.herbsremixer.core.CoverEdit
import com.dnklhrzmnn.herbsremixer.core.CurrentTags
import com.dnklhrzmnn.herbsremixer.core.FieldEdit
import com.dnklhrzmnn.herbsremixer.core.IdsEdit
import com.dnklhrzmnn.herbsremixer.core.ManualDraft
import com.dnklhrzmnn.herbsremixer.core.ManualRow
import com.dnklhrzmnn.herbsremixer.core.ManualSong
import com.dnklhrzmnn.herbsremixer.core.RowSource
import com.dnklhrzmnn.herbsremixer.core.SharedFields
import org.json.JSONArray
import org.json.JSONObject

/** Edit Tags' shared fields (design/manual-tagging/layout.md, Android 3-6), in the form's order. */
enum class Shared { ALBUM, ALBUM_ARTIST, ARTIST, DATE, GENRE, DISC, DISC_TOTAL, TRACK_TOTAL }

/** A field typed as a number: the keyboard shows digits. */
val Shared.numeric get() = this == Shared.DISC || this == Shared.DISC_TOTAL || this == Shared.TRACK_TOTAL

fun SharedFields.of(f: Shared): FieldEdit = when (f) {
    Shared.ALBUM -> album; Shared.ALBUM_ARTIST -> albumArtist; Shared.ARTIST -> artist; Shared.DATE -> date
    Shared.GENRE -> genre; Shared.DISC -> disc; Shared.DISC_TOTAL -> discTotal; Shared.TRACK_TOTAL -> trackTotal
}

fun SharedFields.with(f: Shared, e: FieldEdit): SharedFields = when (f) {
    Shared.ALBUM -> copy(album = e); Shared.ALBUM_ARTIST -> copy(albumArtist = e); Shared.ARTIST -> copy(artist = e)
    Shared.DATE -> copy(date = e); Shared.GENRE -> copy(genre = e); Shared.DISC -> copy(disc = e)
    Shared.DISC_TOTAL -> copy(discTotal = e); Shared.TRACK_TOTAL -> copy(trackTotal = e)
}

/** A song's value for [f] before the draft; blank counts as none. */
fun CurrentTags.of(f: Shared): String? = when (f) {
    Shared.ALBUM -> album; Shared.ALBUM_ARTIST -> albumArtist; Shared.ARTIST -> artist; Shared.DATE -> date
    Shared.GENRE -> genre; Shared.DISC -> disc?.toString(); Shared.DISC_TOTAL -> discTotal?.toString()
    Shared.TRACK_TOTAL -> trackTotal?.toString()
}?.takeIf { it.isNotBlank() }

fun keep(): FieldEdit = FieldEdit.Keep
fun FieldEdit.text(): String? = (this as? FieldEdit.Set)?.v1

fun emptyShared() = SharedFields(keep(), keep(), keep(), keep(), keep(), keep(), keep(), keep())

fun emptyDraft() = ManualDraft(emptyList(), emptyShared(), emptyList(), CoverEdit.KEEP, IdsEdit.KEEP)

/** The songs the shared fields apply to: those of the ticked files (all when none is ticked). */
fun ticked(draft: ManualDraft, songs: List<ManualSong>): List<ManualSong> =
    if (draft.selection.isEmpty()) songs else songs.filter { it.fileId in draft.selection }

/** The ticked files, in the songs' order: every file when the draft names none. */
fun tickedFiles(draft: ManualDraft, songs: List<ManualSong>): List<ULong> =
    songs.map { it.fileId }.distinct().filter { draft.selection.isEmpty() || it in draft.selection }

/** Ticks [file] in or out; ticking every file stores none (all), and the last tick can't be taken out. */
fun tick(draft: ManualDraft, songs: List<ManualSong>, file: ULong, on: Boolean): ManualDraft {
    val all = songs.map { it.fileId }.distinct()
    val now = tickedFiles(draft, songs).toMutableSet()
    if (on) now += file else now -= file
    if (now.isEmpty()) return draft
    return draft.copy(selection = if (now.containsAll(all)) emptyList() else all.filter { it in now })
}

/** What a shared field shows over the ticked songs: their values with counts, most first. */
data class FieldView(val edit: FieldEdit, val common: String?, val values: List<Pair<String, Int>>, val songs: Int) {
    /** The songs differ (one value missing counts): Keep keeps each song's own. */
    val varies get() = common == null && values.isNotEmpty()
    /** The value that Keep shows, struck through by Remove. */
    val old get() = common ?: values.firstOrNull()?.first
}

fun fieldView(draft: ManualDraft, songs: List<ManualSong>, f: Shared): FieldView {
    val on = ticked(draft, songs)
    // A long file's parts share one file: its value counts once per part, as the rows show it.
    val vals = on.map { it.tags.of(f) }
    val counted = vals.filterNotNull().groupingBy { it }.eachCount().toList().sortedByDescending { it.second }
    val common = vals.distinct().singleOrNull()
    return FieldView(draft.shared.of(f), common, counted, on.size)
}

/** What typing [typed] in a shared field makes: blank or the common value is Keep, anything else sets it. */
fun typedShared(view: FieldView, typed: String): FieldEdit = when {
    typed.isBlank() -> keep()
    view.common != null && typed == view.common -> keep()
    else -> FieldEdit.Set(typed)
}

// ---- rows

fun rowOf(draft: ManualDraft, source: RowSource): ManualRow =
    draft.rows.firstOrNull { it.source == source } ?: ManualRow(source, keep(), keep(), keep(), keep())

/** [row] in the draft, in its place (a new one at the end). */
fun withRow(draft: ManualDraft, row: ManualRow): ManualDraft {
    val i = draft.rows.indexOfFirst { it.source == row.source }
    return draft.copy(rows = if (i < 0) draft.rows + row else draft.rows.toMutableList().also { it[i] = row })
}

/** The songs in the order the rows show them: the draft's rows first in their order, then the rest as read. */
fun ordered(draft: ManualDraft, songs: List<ManualSong>): List<ManualSong> {
    val at = draft.rows.withIndex().associate { (i, r) -> r.source to i }
    return songs.withIndex().sortedBy { (i, s) -> at[s.source] ?: (draft.rows.size + i) }.map { it.value }
}

/** Every song with a row, in the shown order: Move Up and Move Down keep the order in the draft. */
private fun allRows(draft: ManualDraft, songs: List<ManualSong>): ManualDraft =
    draft.copy(rows = ordered(draft, songs).map { rowOf(draft, it.source) })

/** Moves the song at [index] (in the shown order) by [by] places; numbers stay as they are. */
fun move(draft: ManualDraft, songs: List<ManualSong>, index: Int, by: Int): ManualDraft {
    val full = allRows(draft, songs)
    val to = index + by
    if (index !in full.rows.indices || to !in full.rows.indices) return draft
    val rows = full.rows.toMutableList()
    rows.add(to, rows.removeAt(index))
    return full.copy(rows = rows)
}

/** The row's title as the editor shows it: typed, removed (empty) or the song's own. */
fun title(draft: ManualDraft, s: ManualSong): String = when (val t = rowOf(draft, s.source).title) {
    is FieldEdit.Set -> t.v1
    FieldEdit.Remove -> ""
    FieldEdit.Keep -> s.tags.title.orEmpty()
}

fun number(draft: ManualDraft, s: ManualSong): String = when (val t = rowOf(draft, s.source).track) {
    is FieldEdit.Set -> t.v1
    FieldEdit.Remove -> ""
    FieldEdit.Keep -> s.tags.track?.toString().orEmpty()
}

/** The row's disc: its own, else the album's, else the song's. */
fun disc(draft: ManualDraft, s: ManualSong): String {
    rowOf(draft, s.source).disc.text()?.let { return it }
    return when (val d = draft.shared.disc) {
        is FieldEdit.Set -> d.v1
        FieldEdit.Remove -> ""
        FieldEdit.Keep -> s.tags.disc?.toString().orEmpty()
    }
}

/** The row's artist and whether it is the song's own, shown in grey (an approved decision, as on the desktop). */
fun artist(draft: ManualDraft, s: ManualSong): Pair<String, Boolean> {
    rowOf(draft, s.source).artist.text()?.let { return it to false }
    return when (val a = draft.shared.artist) {
        is FieldEdit.Set -> a.v1 to false
        FieldEdit.Remove -> "" to false
        FieldEdit.Keep -> s.tags.artist.orEmpty() to true
    }
}

/** A row's typed value: the song's own (or blank) is Keep, anything else sets it. */
fun typedRow(own: String?, typed: String): FieldEdit =
    if (typed.isBlank() || typed == own.orEmpty()) keep() else FieldEdit.Set(typed.trim())

fun setTitle(d: ManualDraft, s: ManualSong, v: String) = withRow(d, rowOf(d, s.source).copy(title = typedRow(s.tags.title, v)))
fun setNumber(d: ManualDraft, s: ManualSong, v: String) =
    withRow(d, rowOf(d, s.source).copy(track = typedRow(s.tags.track?.toString(), v.filter(Char::isDigit))))
fun setDisc(d: ManualDraft, s: ManualSong, v: String) =
    withRow(d, rowOf(d, s.source).copy(disc = typedRow(disc(d.copy(rows = emptyList()), s), v.filter(Char::isDigit))))
fun setArtist(d: ManualDraft, s: ManualSong, v: String) =
    withRow(d, rowOf(d, s.source).copy(artist = if (v.isBlank()) keep() else FieldEdit.Set(v.trim())))

/** Number from…: numbers the rows in the shown order from [start], starting again at [start] on each disc. */
fun numberFrom(draft: ManualDraft, songs: List<ManualSong>, start: Int): ManualDraft {
    var d = allRows(draft, songs)
    val next = mutableMapOf<String, Int>()
    for (s in ordered(d, songs)) {
        val key = disc(d, s)
        val n = next[key] ?: start
        next[key] = n + 1
        d = withRow(d, rowOf(d, s.source).copy(track = if (n.toString() == s.tags.track?.toString()) keep() else FieldEdit.Set(n.toString())))
    }
    return d
}

// ---- warnings (layout.md, Android 10): they never block Apply

data class Warnings(val twice: List<Int>, val untitled: List<Int>, val countBelow: Int?) {
    val any get() = twice.isNotEmpty() || untitled.isNotEmpty() || countBelow != null
}

/** Numbers used twice on a disc, rows (1 = first shown) without a title, and the highest number above Tracks on disc. */
fun warnings(draft: ManualDraft, songs: List<ManualSong>): Warnings {
    val shown = ordered(draft, songs)
    val numbered = shown.mapNotNull { s -> number(draft, s).toIntOrNull()?.let { (disc(draft, s) to it) } }
    val twice = numbered.groupingBy { it }.eachCount().filter { it.value > 1 }.keys.map { it.second }.distinct().sorted()
    val untitled = shown.withIndex().filter { title(draft, it.value).isBlank() }.map { it.index + 1 }
    val total = draft.shared.trackTotal.text()?.toIntOrNull()
    val highest = numbered.maxOfOrNull { it.second }
    return Warnings(twice, untitled, if (total != null && highest != null && highest > total) highest else null)
}

/** How many songs Apply changes: those whose row has an edit, or all ticked ones when a shared field or the cover does. */
fun changes(draft: ManualDraft, songs: List<ManualSong>): Int {
    val on = ticked(draft, songs)
    val sharedEdits = Shared.entries.any { !draft.shared.of(it).isKeep() } || draft.cover != CoverEdit.KEEP
    if (sharedEdits) return on.size
    return on.count { s ->
        val r = rowOf(draft, s.source)
        !r.title.isKeep() || !r.track.isKeep() || !r.artist.isKeep() || !r.disc.isKeep()
    }
}

fun FieldEdit.isKeep() = this is FieldEdit.Keep

// ---- the draft as text, so Cancel's starting point survives rotation and the process being stopped

private fun FieldEdit.code(): Any = when (this) {
    FieldEdit.Keep -> "k"
    FieldEdit.Remove -> "r"
    is FieldEdit.Set -> JSONObject().put("s", v1)
}

private fun fieldOf(o: Any?): FieldEdit = when (o) {
    "r" -> FieldEdit.Remove
    is JSONObject -> FieldEdit.Set(o.getString("s"))
    else -> FieldEdit.Keep
}

fun encode(d: ManualDraft): String = JSONObject()
    .put("sel", JSONArray(d.selection.map { it.toString() }))
    .put("sh", JSONArray(Shared.entries.map { d.shared.of(it).code() }))
    .put("rows", JSONArray(d.rows.map { r ->
        val (k, id) = when (val s = r.source) { is RowSource.File -> "f" to s.v1; is RowSource.Segment -> "s" to s.v1 }
        JSONArray(listOf(k, id.toString(), r.title.code(), r.track.code(), r.artist.code(), r.disc.code()))
    }))
    .put("cover", d.cover.name).put("ids", d.ids.name).toString()

fun decode(text: String): ManualDraft {
    val o = JSONObject(text)
    val sel = o.getJSONArray("sel").let { a -> List(a.length()) { a.getString(it).toULong() } }
    val sh = o.getJSONArray("sh")
    var shared = emptyShared()
    Shared.entries.forEachIndexed { i, f -> shared = shared.with(f, fieldOf(sh.get(i))) }
    val rows = o.getJSONArray("rows").let { a ->
        List(a.length()) { i ->
            val r = a.getJSONArray(i)
            val id = r.getString(1).toULong()
            val src = if (r.getString(0) == "f") RowSource.File(id) else RowSource.Segment(id)
            ManualRow(src, fieldOf(r.get(2)), fieldOf(r.get(3)), fieldOf(r.get(4)), fieldOf(r.get(5)))
        }
    }
    return ManualDraft(sel, shared, rows, CoverEdit.valueOf(o.getString("cover")), IdsEdit.valueOf(o.getString("ids")))
}
