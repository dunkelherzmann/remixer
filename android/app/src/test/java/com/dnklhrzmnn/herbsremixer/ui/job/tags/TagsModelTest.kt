package com.dnklhrzmnn.herbsremixer.ui.job.tags

import com.dnklhrzmnn.herbsremixer.core.TagChange
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The Tags step's rules apart from the screen (R26). */
class TagsModelTest {
    private val p = RumoursTags.preview()

    @Test fun aFieldThatDoesntChangeIsNotShown() {
        val same = TagChange("Title", "Dreams", "Dreams")
        val changed = TagChange("Artist", null, "Fleetwood Mac")
        assertEquals(listOf(changed), changed(listOf(same, changed)))
    }

    @Test fun theMainFieldsComeFirstAndTheRestAreCounted() {
        val (first, rest) = split(RumoursTags.changes("Come Together", "come together"))
        assertEquals(listOf("Title", "Artist", "Album", "Track", "Date", "Cover"), first.map { it.field })
        assertEquals(11, rest.size)
        assertEquals("MusicBrainz IDs, label, ISRC", restNames(rest, 3))
    }

    @Test fun theUnmatchedAreCounted() {
        assertEquals(1, unmatched(p))
    }

    @Test fun aTrackNumberSaysItsPlace() {
        assertEquals(Place("A", 6), placeOf("A6"))
        assertEquals(Place("B", 12), placeOf("B12"))
        assertEquals(Place(null, 7), placeOf("7"))
        assertEquals(Place(null, 7), placeOf("2-07"))
        assertNull(placeOf("x"))
    }

    @Test fun ordinalsInEnglish() {
        assertEquals(listOf("1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd"),
            listOf(1, 2, 3, 4, 11, 12, 13, 21, 22).map { englishOrdinal(it) })
    }

    @Test fun matchToTrackListsEveryTrackWithWhatIsMatchedToIt() {
        val c = choices(p, RumoursTags.release(), index = 5)
        assertEquals(11, c.size)
        assertEquals("04 Don't Stop.mp3", c[3].matchedTo)
        assertNull(c[5].matchedTo)
        assertEquals(true, c[5].ownPlace)
        assertEquals(false, c[4].ownPlace)
        assertEquals("07 The Chain.mp3", c[6].matchedTo)
    }

    @Test fun matchToTrackOpensAtTheRowsOwnPlace() {
        assertEquals("A6", firstPick(p, RumoursTags.release(), 5))
        assertEquals("A2", firstPick(p, RumoursTags.release(), 1))
        // A place the release doesn't have: Leave Unmatched.
        val odd = p.copy(tracks = p.tracks.mapIndexed { i, t -> if (i == 5) t.copy(number = "C9") else t })
        assertNull(firstPick(odd, RumoursTags.release(), 5))
    }

    @Test fun theFlaggedSplitPointsAreNamedInWords() {
        assertEquals("3", numbers(listOf(3), " and "))
        assertEquals("3 and 5", numbers(listOf(3, 5), " and "))
        assertEquals("2, 3 and 5", numbers(listOf(2, 3, 5), " and "))
    }

    @Test fun lookingUpAndNotReachedCountAsStillLookingUp() {
        val tracks = RumoursTags.abbeyRoadLyrics().tracks
        assertEquals(LyricsCount(1, 2), lyricsCount(tracks))
        assertEquals(LyricsCount(0, 0), lyricsCount(RumoursTags.abbeyRoad().tracks))
        assertEquals(false, LyricsCount(0, 0).any)
    }

    @Test fun theChooserOpensOnTheChosenSongElseTheBestAndNoLyricsStaysNone() {
        val tracks = RumoursTags.abbeyRoadLyrics().tracks
        assertEquals(302uL, firstLyricsPick(tracks[2].lyrics!!))
        assertEquals(401uL, firstLyricsPick(tracks[3].lyrics!!))
        assertNull(firstLyricsPick(tracks[4].lyrics!!))
    }

    @Test fun lengthsCompareInRoundedSeconds() {
        assertEquals(0L, lengthDiff(185u, 184_600uL))
        assertEquals(14L, lengthDiff(199u, 185_000uL))
        assertEquals(-3L, lengthDiff(182u, 185_400uL))
    }
}
