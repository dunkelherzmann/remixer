package com.dnklhrzmnn.herbsremixer.ui.job.tags

import com.dnklhrzmnn.herbsremixer.core.TagChange
import com.dnklhrzmnn.herbsremixer.core.TagPreview
import com.dnklhrzmnn.herbsremixer.core.TagSet
import com.dnklhrzmnn.herbsremixer.core.Track

/** design/tag-preview.png's samples: Rumours as one long file (A6 Unmatched) and 6 single tracks of Abbey Road. */
object RumoursTags {
    /** Number, title, the file's length in seconds. */
    private val RUMOURS = listOf(
        Triple("A1", "Second Hand News", 163), Triple("A2", "Dreams", 254),
        Triple("A3", "Never Going Back Again", 122), Triple("A4", "Don't Stop", 191),
        Triple("A5", "Go Your Own Way", 218), Triple("A6", "Songbird", 224),
        Triple("B1", "The Chain", 270), Triple("B2", "You Make Loving Fun", 211),
        Triple("B3", "I Don't Want to Know", 195), Triple("B4", "Oh Daddy", 234),
        Triple("B5", "Gold Dust Woman", 291),
    )
    private val RELEASE_S = listOf(163, 254, 122, 191, 218, 200, 270, 211, 195, 234, 291)

    /** A track's 17 changes: the six shown first, then MusicBrainz IDs, label, ISRC and the rest. */
    fun changes(title: String, old: String? = null, artist: String = "Fleetwood Mac", album: String = "Rumours",
                track: String = "1 of 11", date: String = "1977-02-04"): List<TagChange> = listOf(
        TagChange("Title", old, title), TagChange("Artist", null, artist), TagChange("Album", null, album),
        TagChange("Track", null, track), TagChange("Date", null, date),
        TagChange("Cover", null, "500 px, from the release"),
        TagChange("MusicBrainz IDs", null, "6 IDs"), TagChange("Label", null, "Warner Bros."),
        TagChange("ISRC", null, "USWB10000001"), TagChange("Album artist", null, artist),
        TagChange("Disc", null, "1 of 1"), TagChange("Original date", null, "1977"),
        TagChange("Catalogue number", null, "K 56344"), TagChange("Barcode", null, "075992731324"),
        TagChange("Media", null, "12″ Vinyl"), TagChange("Release country", null, "GB"),
        TagChange("Genre", null, "Rock"),
    )

    fun preview(toCheck: Int = 1): TagPreview = TagPreview(
        album = "Rumours", subtitle = "Fleetwood Mac · 1977 · GB · 12″ Vinyl",
        folder = "Music/Fleetwood Mac/Rumours (1977)/", coverUrl = null, coverPx = 500u,
        tracks = RUMOURS.mapIndexed { i, (n, t, s) ->
            val un = n == "A6"
            val title = if (un) "Track 6" else t
            TagSet(
                n, title, s.toULong() * 1000uL, "%02d %s.mp3".format(i + 1, title), un,
                if (un) emptyList() else changes(t, track = "${i + 1} of 11"),
            )
        },
        splitPointsToCheck = toCheck.toUInt(), splits = true, inPlace = false,
    )

    fun release(): List<Track> = RUMOURS.mapIndexed { i, (n, t, _) ->
        Track("t$i", "r$i", n, t, "Fleetwood Mac", RELEASE_S[i].toULong() * 1000uL, 1u)
    }

    private val BEATLES = listOf(
        Triple("1", "Come Together", 260), Triple("2", "Something", 183), Triple("3", "Maxwell's Silver Hammer", 207),
        Triple("7", "Here Comes the Sun", 185), Triple("10", "Sun King", 146), Triple("17", "Her Majesty", 23),
    )

    fun abbeyRoad(): TagPreview = TagPreview(
        album = "Abbey Road", subtitle = "The Beatles · 1969 · GB · 12″ Vinyl",
        folder = "Music/The Beatles/Abbey Road (1969)/", coverUrl = null, coverPx = 500u,
        tracks = BEATLES.map { (n, t, s) ->
            val c = changes(t, artist = "The Beatles", album = "Abbey Road", track = "$n of 17", date = "1969-09-26")
            val first = n == "1"
            TagSet(
                n, t, s.toULong() * 1000uL, "%02d %s.mp3".format(n.toInt(), t), false,
                if (!first) c else c.mapIndexed { i, ch ->
                    when (i) {
                        0 -> ch.copy(old = "come together"); 1 -> ch.copy(old = "Beatles")
                        3 -> ch.copy(old = "01"); 4 -> ch.copy(old = "2009"); else -> ch
                    }
                },
            )
        },
        splitPointsToCheck = 0u, splits = false, inPlace = false,
    )

    fun abbeyRoadRelease(): List<Track> = (1..17).map { i ->
        val t = BEATLES.firstOrNull { it.first == "$i" }
        Track("b$i", "rb$i", "$i", t?.second ?: "Track $i", "The Beatles", ((t?.third ?: 180).toULong()) * 1000uL, 1u)
    }
}
