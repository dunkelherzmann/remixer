package com.dnklhrzmnn.herbsremixer.ui.job.manual

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import com.dnklhrzmnn.herbsremixer.core.CoverEdit
import com.dnklhrzmnn.herbsremixer.core.CoverSize
import com.dnklhrzmnn.herbsremixer.core.DraftField
import com.dnklhrzmnn.herbsremixer.core.Edition
import com.dnklhrzmnn.herbsremixer.core.EditionDisc
import com.dnklhrzmnn.herbsremixer.core.EditionTrack
import com.dnklhrzmnn.herbsremixer.core.EditionView
import com.dnklhrzmnn.herbsremixer.core.ImportFields
import com.dnklhrzmnn.herbsremixer.core.Imported
import com.dnklhrzmnn.herbsremixer.core.Page
import com.dnklhrzmnn.herbsremixer.core.PairReason
import com.dnklhrzmnn.herbsremixer.core.Query
import com.dnklhrzmnn.herbsremixer.core.Replaced
import com.dnklhrzmnn.herbsremixer.core.TrackPair
import com.dnklhrzmnn.herbsremixer.core.TrackPairing
import com.dnklhrzmnn.herbsremixer.core.TrackRef
import com.dnklhrzmnn.herbsremixer.core.CoverFacts
import com.dnklhrzmnn.herbsremixer.core.CurrentTags
import com.dnklhrzmnn.herbsremixer.core.FieldEdit
import com.dnklhrzmnn.herbsremixer.core.ManualDraft
import com.dnklhrzmnn.herbsremixer.core.ManualSong
import com.dnklhrzmnn.herbsremixer.core.ManualValues
import com.dnklhrzmnn.herbsremixer.core.RowSource
import java.io.ByteArrayOutputStream

/** design/manual-tagging/android.png's made-up album: 12 songs, No. 5 used twice, track 9 without a title. */
object Tidewater {
    private val SONGS = listOf(
        Triple("Salt Road", "01 salt road.flac", 222), Triple("Harbour Lights", "02 harbour lights.flac", 245),
        Triple("The Long Shoal", "track03.flac", 311), Triple("Kestrel", "04 kestrel.flac", 208),
        Triple("Low Water", "05 low water.flac", 287), Triple("Paper Boats", "06 paper boats.flac", 236),
        Triple("Northern Shelf", "07 northern shelf.flac", 260), Triple("Fogbound", "08 fogbound.flac", 362),
        Triple(null, "track09.flac", 178), Triple("Weatherglass", "10 weatherglass.flac", 251),
        Triple("Tern", "11 tern.flac", 199), Triple("Slack Tide", "12 slack tide.flac", 333),
    )
    private val NUMBERS = listOf(1, 2, 3, 4, 5, 5, 7, 8, 9, 10, 11, 12)
    private fun artist(i: Int) = when (i) { 3, 7 -> "Mara Lind & Oskar Vey"; 10 -> "Oskar Vey"; else -> "Mara Lind" }
    val COVER = CoverFacts("JPEG", 600u, 600u, 48_213uL)

    val values = ManualValues(
        SONGS.mapIndexed { i, (title, file, secs) ->
            ManualSong(
                RowSource.File(i.toULong() + 1u), i.toULong() + 1u, file, (secs * 1000).toULong(),
                CurrentTags(
                    title = title, artist = artist(i), album = "Tidewater", albumArtist = if (i < 10) "Mara Lind" else null,
                    date = "2019", genre = "Folk", track = NUMBERS[i].toUInt(), trackTotal = 12u, disc = 1u, discTotal = 1u,
                ),
                if (title == null) file.substringBefore('.') else null,
                if (i < 10) COVER else null,
            )
        },
        null,
    )

    /** The form's frame: Album typed, Genre removed. */
    val draft: ManualDraft = emptyDraft().let { d ->
        d.copy(shared = d.shared.with(Shared.ALBUM, FieldEdit.Set("Tidewater Songs")).with(Shared.GENRE, FieldEdit.Remove))
    }

    /** A 600 × 600 JPEG in sea colours. */
    fun picture(color: Int = Color.rgb(0x3f, 0x6e, 0x8c)): ByteArray {
        val b = Bitmap.createBitmap(600, 600, Bitmap.Config.ARGB_8888)
        Canvas(b).apply {
            drawColor(color)
            drawRect(0f, 380f, 600f, 600f, android.graphics.Paint().apply { this.color = Color.rgb(0xd8, 0xc8, 0x9a) })
        }
        return ByteArrayOutputStream().also { b.compress(Bitmap.CompressFormat.JPEG, 90, it) }.toByteArray()
    }

    private fun ed(id: String, title: String, artist: String, year: Int, country: String, format: String, label: String?,
                   cat: String?, barcode: String?, discs: Int, tracks: Int) = Edition(
        id = id, title = title, artist = artist, year = year.toUShort(), date = "$year", country = country, format = format,
        label = label, catalogNumber = cat, barcode = barcode, discs = discs.toUInt(), tracks = tracks.toUInt(), status = "Official",
        kind = "Album", releaseGroupId = "tidewater-group", score = 100u,
    )

    /** android.png frame 7's six editions, then 17 more: 23 releases, three pages of 10. */
    val EDITIONS: List<Edition> = listOf(
        ed("tw-no-cd", "Tidewater Songs", "Mara Lind", 2019, "NO", "CD", "Fjordlyd", "FJ-112", "0701234567891", 1, 12),
        ed("tw-xe-dig", "Tidewater Songs", "Mara Lind", 2019, "XE", "Digital Media", "Fjordlyd", null, null, 1, 12),
        ed("tw-de-vinyl", "Tidewater Songs", "Mara Lind", 2020, "DE", "2×12\" Vinyl", "Kaimauer", "KM-07", "4012345678906", 2, 13),
        ed("tw-live", "Tidewater (Live)", "Mara Lind", 2021, "NO", "CD", "Fjordlyd", "FJ-131", "0701234567990", 1, 9),
        ed("tw-sessions", "Tidewater Sessions", "Mara Lind Trio", 2016, "SE", "CD", "Strand", "STR 4", null, 1, 7),
        ed("tide-water", "Tide Water", "Marlin Day", 2008, "US", "CD", "Lowtide", "LT-22", "0098765432112", 1, 11),
    ) + (1..17).map { i -> ed("more-$i", "Tidewater Songs", "Mara Lind", 2019 + i % 4, "XW", "Digital Media", "Fjordlyd", null, null, 1, 12) }

    /** android.png frame 8: the CD's tracks; track 9 has no song and track09.flac no track. */
    private val TRACKS = listOf(
        "Salt Road" to 222, "Harbour Lights" to 245, "The Long Shoal" to 297, "Kestrel" to 208, "Low Water" to 287,
        "Paper Boats" to 236, "Northern Shelf" to 260, "Fogbound" to 362, "Driftwood" to 200, "Ebb" to 251,
        "Lantern Hill" to 199, "Tidewater" to 333,
    )

    val EDITION = EditionView(
        EDITIONS[0],
        listOf(EditionDisc(1u, "CD", null, TRACKS.mapIndexed { i, (t, secs) ->
            EditionTrack("cd-track-${i + 1}", "rec-${i + 1}", (i + 1).toUInt(), "${i + 1}", t, "Mara Lind", (secs * 1000).toULong())
        })),
        listOf("Folk"),
        TrackPairing(emptyList(), emptyList()),
    )

    fun ref(i: Int) = TrackRef(1u, (i + 1).toUInt(), "cd-track-${i + 1}")

    fun firstPairing(): TrackPairing = TrackPairing(
        values.songs.mapIndexed { i, s ->
            if (i == 8) TrackPair(s.source, null, PairReason.UNMATCHED, null, false)
            else {
                val gap = (TRACKS[i].second * 1000L) - s.lengthMs.toLong()
                TrackPair(s.source, ref(i), PairReason.NUMBER, gap, kotlin.math.abs(gap) > 3000)
            }
        },
        listOf(ref(8)),
    )

    /** A source that keeps what it is given, as the backend keeps the job's draft. */
    class Source(var draft: ManualDraft = Tidewater.draft, val long: Boolean = false) : ManualSource {
        val saves = mutableListOf<ManualDraft>()
        val picks = mutableListOf<ByteArray>()
        var picked: ByteArray? = null
        override fun open() = draft to values()
        override fun values() = values.copy(pickedCover = if (picked != null) COVER else null)
        override fun save(draft: ManualDraft) { saves += draft; this.draft = draft }
        override fun cover(file: ULong?) = if (file == null) picked else picture()
        override fun pick(picture: ByteArray) { picks += picture; picked = picture; draft = draft.copy(cover = CoverEdit.PICKED) }
        override fun longFile() = long

        val queries = mutableListOf<Pair<Query, UInt>>()
        var pairing = firstPairing()
        /** Thumbnails that fail to download, and whether taking a cover fails. */
        var failThumbs = setOf<String>()
        var failTake = false
        var size = CoverSize.PX500
        val taken = mutableListOf<String>()
        /** What the next search throws (offline, MusicBrainz busy), and whether it finds nothing. */
        var searchError: Throwable? = null
        var nothing = false
        /** How many answers come back late (null, as after an autosave), and the results per reply. */
        var lateSearches = 0
        var lateEditions = 0
        var pageSize = 25
        override fun search(query: Query, offset: UInt): Page? {
            queries += query to offset
            searchError?.let { throw it }
            if (lateSearches > 0) { lateSearches--; return null }
            val found = when {
                nothing -> emptyList()
                // As the core: a link that isn't a release is refused; a well-formed one MusicBrainz lacks is not found.
                query.link.isNotEmpty() -> EDITIONS.filter { query.link.contains(it.id) }.ifEmpty {
                    if (Regex("musicbrainz\\.org/release/[0-9a-f-]{36}").containsMatchIn(query.link))
                        throw com.dnklhrzmnn.herbsremixer.core.BackendException.NotFound("Release")
                    throw com.dnklhrzmnn.herbsremixer.core.BackendException.Invalid(
                        com.dnklhrzmnn.herbsremixer.core.InvalidCode.Other, "Not a MusicBrainz release link or ID: ${query.link}")
                }
                else -> EDITIONS
            }
            return Page(found.drop(offset.toInt()).take(pageSize), emptyList(), found.size.toUInt(), offset)
        }
        var editionError: Throwable? = null
        override fun edition(releaseId: String) = if (editionError != null) throw editionError!! else if (lateEditions > 0) { lateEditions--; null } else
            EDITION.copy(edition = EDITIONS.first { it.id == releaseId }, pairing = pairing)
        override fun pair(row: RowSource, track: TrackRef?): TrackPairing {
            val pairs = pairing.pairs.map { p ->
                when {
                    p.source == row -> p.copy(track = track, reason = PairReason.CHOSEN, lengthGapMs = null, questionable = false)
                    track != null && p.track == track -> p.copy(track = null, reason = PairReason.UNMATCHED, lengthGapMs = null, questionable = false)
                    else -> p
                }
            }
            val used = pairs.mapNotNull { it.track }.toSet()
            pairing = TrackPairing(pairs, (0 until 12).map { ref(it) }.filter { it !in used })
            return pairing
        }
        override fun import(fields: ImportFields): Imported {
            var d = draft
            val e = EDITIONS[0]
            if (fields.album) d = d.copy(shared = d.shared.with(Shared.ALBUM, FieldEdit.Set(e.title)))
            if (fields.albumArtist) d = d.copy(shared = d.shared.with(Shared.ALBUM_ARTIST, FieldEdit.Set(e.artist)))
            if (fields.date) d = d.copy(shared = d.shared.with(Shared.DATE, FieldEdit.Set("2019")))
            val replaced = mutableListOf<Replaced>()
            if (fields.titles) {
                for (p in pairing.pairs) {
                    val t = p.track ?: continue
                    val s = values.songs.first { it.source == p.source }
                    d = setTitle(d, s, TRACKS[t.position.toInt() - 1].first)
                }
                // The three titles typed by hand in frame 9's story.
                for (i in 0 until 3) replaced += Replaced(values.songs[i].source, DraftField.TITLE, "typed ${i + 1}", TRACKS[i].first)
            }
            return Imported(d, replaced)
        }
        override fun coverThumbnail(releaseId: String): ByteArray? = when {
            releaseId in failThumbs -> throw java.io.IOException("timed out")
            releaseId == "tw-xe-dig" -> null
            releaseId == "tw-de-vinyl" -> picture(Color.rgb(0x8c, 0x4f, 0x3f))
            else -> picture(Color.rgb(0x2f, 0x5e, 0x7c))
        }
        override fun takeCover(releaseId: String): Boolean {
            if (failTake) return false
            taken += releaseId
            pick(picture(Color.rgb(0x2f, 0x5e, 0x7c)))
            return true
        }
        override fun coverSize() = size
        override fun setCoverSize(size: CoverSize) { this.size = size }
    }
}

/** Runs work at once, as the editor's tests need, until [hold]: then it keeps it waiting, for a busy picture. */
class Gate : kotlinx.coroutines.CoroutineDispatcher() {
    var hold = false
    /** How many more pieces of work run before the gate holds the rest (a fixed state for pictures). */
    var allow = Int.MAX_VALUE
    override fun dispatch(context: kotlin.coroutines.CoroutineContext, block: Runnable) {
        if (hold || allow <= 0) return
        allow--
        block.run()
    }
}
