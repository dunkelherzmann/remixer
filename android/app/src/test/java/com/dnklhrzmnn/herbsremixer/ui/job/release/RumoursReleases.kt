package com.dnklhrzmnn.herbsremixer.ui.job.release

import com.dnklhrzmnn.herbsremixer.core.Candidate
import com.dnklhrzmnn.herbsremixer.core.CandidatesView
import com.dnklhrzmnn.herbsremixer.core.Guess
import com.dnklhrzmnn.herbsremixer.core.HintSource
import com.dnklhrzmnn.herbsremixer.core.Hints
import com.dnklhrzmnn.herbsremixer.core.LengthPair
import com.dnklhrzmnn.herbsremixer.core.MediaHint
import com.dnklhrzmnn.herbsremixer.core.Release
import com.dnklhrzmnn.herbsremixer.core.Track
import com.dnklhrzmnn.herbsremixer.core.Version

/** design/candidates.png's Rumours: the four releases, the best one's four versions, A6 24 s longer in the file. */
object RumoursReleases {
    /** Number, title, the release's length and the file's, in seconds. */
    val TRACKS = listOf(
        listOf("A1", "Second Hand News", 163, 163), listOf("A2", "Dreams", 254, 254),
        listOf("A3", "Never Going Back Again", 122, 122), listOf("A4", "Don't Stop", 191, 191),
        listOf("A5", "Go Your Own Way", 218, 218), listOf("A6", "Songbird", 200, 224),
        listOf("B1", "The Chain", 270, 270), listOf("B2", "You Make Loving Fun", 211, 211),
        listOf("B3", "I Don't Want to Know", 195, 195), listOf("B4", "Oh Daddy", 234, 234),
        listOf("B5", "Gold Dust Woman", 291, 291),
    )

    private fun tracks(id: String, n: Int) = (0 until n).map { i ->
        val t = TRACKS.getOrNull(i)
        Track(
            "$id-$i", "rec-$i", t?.get(0) as String? ?: "${i + 1}", t?.get(1) as String? ?: "Track ${i + 1}",
            "Fleetwood Mac", ((t?.get(2) as Int?) ?: 200).toULong() * 1000uL, 1u,
        )
    }

    private fun release(id: String, title: String, year: Int, media: String, n: Int) = Release(
        id, "group-$id", title, "Fleetwood Mac", year.toUShort(), null, null, null, null, null, media, tracks(id, n), null,
    )

    private fun version(id: String, country: String, year: Int, cat: String, media: String) =
        Version(id, country, year.toUShort(), "Warner Bros.", cat, null, media)

    val BEST = Candidate(
        release("rumours-gb-1977", "Rumours", 1977, "12″ Vinyl", 11).copy(
            country = "GB", label = "Warner Bros.", catalogNumber = "K 56344",
        ),
        96u,
        listOf(
            version("rumours-gb-1977", "GB", 1977, "K 56344", "12″ Vinyl"),
            version("rumours-us-1977", "US", 1977, "BSK 3010", "12″ Vinyl"),
            version("rumours-de-1977", "DE", 1977, "WB 56 344", "12″ Vinyl"),
            version("rumours-us-1987", "US", 1987, "3010-2", "CD"),
        ),
    )
    val CANDIDATES = listOf(
        BEST,
        Candidate(release("rumours-deluxe-2013", "Rumours (Super Deluxe)", 2013, "3 CD + DVD + 12″", 38), 71u, emptyList()),
        Candidate(release("greatest-hits-1988", "Greatest Hits", 1988, "CD", 16), 34u, emptyList()),
        Candidate(release("dreams-1977", "Dreams", 1977, "7″ single", 2), 22u, emptyList()),
    )

    val HINTS = Hints(
        Guess("Fleetwood Mac", 90u), Guess("Rumours", 90u), 1977u, MediaHint.VINYL, null, emptyList(), HintSource.FILE_NAME,
    )

    fun view(picked: String? = "rumours-gb-1977", auto: Boolean = true, list: List<Candidate> = CANDIDATES) =
        CandidatesView(HINTS, list, picked, auto)

    /** Compare Lengths for any of Rumours' versions: the file's 11 pieces beside the release's tracks. */
    val LENGTHS = TRACKS.map { t ->
        LengthPair(t[0] as String, t[1] as String, (t[2] as Int).toULong() * 1000uL, (t[3] as Int).toULong() * 1000uL)
    }
}
