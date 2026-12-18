package com.dnklhrzmnn.herbsremixer.ui.job.manual

import com.dnklhrzmnn.herbsremixer.core.CoverEdit
import com.dnklhrzmnn.herbsremixer.core.FieldEdit
import com.dnklhrzmnn.herbsremixer.core.RowSource
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Edit Tags' rules on Tidewater (layout.md, Android 3-10), apart from the screen. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class ManualModelTest {
    private val songs = Tidewater.values.songs
    private val none = emptyDraft()

    @Test fun aFieldShowsTheCommonValueOrVariesWithCountsMostFirst() {
        val year = fieldView(none, songs, Shared.DATE)
        assertEquals("2019", year.common)
        assertFalse(year.varies)
        val artist = fieldView(none, songs, Shared.ARTIST)
        assertTrue(artist.varies)
        assertEquals(listOf("Mara Lind" to 9, "Mara Lind & Oskar Vey" to 2, "Oskar Vey" to 1), artist.values)
        // Two songs have no album artist: that varies too.
        assertTrue(fieldView(none, songs, Shared.ALBUM_ARTIST).varies)
    }

    @Test fun typingTheCommonValueOrNothingKeeps() {
        val year = fieldView(none, songs, Shared.DATE)
        assertEquals(FieldEdit.Keep, typedShared(year, "2019"))
        assertEquals(FieldEdit.Keep, typedShared(year, " "))
        assertEquals(FieldEdit.Set("2020"), typedShared(year, "2020"))
    }

    @Test fun untickingLeavesSongsOutAndTheLastTickStays() {
        var d = tick(none, songs, 2uL, false)
        assertEquals(11, ticked(d, songs).size)
        d = tick(d, songs, 2uL, true)
        assertEquals(emptyList<ULong>(), d.selection)
        val one = songs.drop(1).fold(none) { acc, s -> tick(acc, songs, s.fileId, false) }
        assertEquals(listOf(1uL), one.selection)
        assertEquals(one, tick(one, songs, 1uL, false))
        // Only the ticked songs count.
        assertEquals("Mara Lind", fieldView(one, songs, Shared.ARTIST).common)
    }

    @Test fun moveKeepsNumbersAndNumberFromNumbersInTheShownOrder() {
        val moved = move(none, songs, 5, -1)
        assertEquals(listOf("Salt Road", "Harbour Lights", "The Long Shoal", "Kestrel", "Paper Boats", "Low Water"),
            ordered(moved, songs).take(6).map { title(moved, it) })
        assertEquals("5", number(moved, ordered(moved, songs)[4]))
        val numbered = numberFrom(moved, songs, 1)
        assertEquals((1..12).map { "$it" }, ordered(numbered, songs).map { number(numbered, it) })
        // A song whose number is already right keeps its own.
        assertEquals(FieldEdit.Keep, rowOf(numbered, RowSource.File(1uL)).track)
    }

    @Test fun numberFromStartsAgainOnEachDisc() {
        var d = none
        for (s in songs.drop(6)) d = setDisc(d, s, "2")
        d = numberFrom(d, songs, 1)
        assertEquals((1..6).map { "$it" } + (1..6).map { "$it" }, ordered(d, songs).map { number(d, it) })
    }

    @Test fun warningsNameTheNumberUsedTwiceTheUntitledRowAndALowCount() {
        assertEquals(Warnings(listOf(5), listOf(9), null), warnings(none, songs))
        val low = none.copy(shared = none.shared.with(Shared.TRACK_TOTAL, FieldEdit.Set("10")))
        assertEquals(12, warnings(low, songs).countBelow)
        val fixed = setTitle(setNumber(none, songs[5], "6"), songs[8], "Undertow")
        assertFalse(warnings(fixed, songs).any)
    }

    @Test fun aSongsOwnArtistShowsGreyAndATypedOneDoesNot() {
        assertEquals("Mara Lind" to true, artist(none, songs[0]))
        assertEquals("Guest" to false, artist(setArtist(none, songs[0], "Guest"), songs[0]))
        val shared = none.copy(shared = none.shared.with(Shared.ARTIST, FieldEdit.Set("Mara Lind")))
        assertEquals("Mara Lind" to false, artist(shared, songs[3]))
    }

    @Test fun rowsKeepWhatTheSongHasAndSetOnlyWhatChanges() {
        assertEquals(FieldEdit.Keep, rowOf(setTitle(none, songs[0], "Salt Road"), songs[0].source).title)
        assertEquals(FieldEdit.Set("Salt Roads"), rowOf(setTitle(none, songs[0], "Salt Roads"), songs[0].source).title)
        assertEquals(FieldEdit.Keep, rowOf(setNumber(none, songs[0], "1"), songs[0].source).track)
        assertEquals("track09", songs[8].suggestedTitle)
    }

    @Test fun applyCountsTheSongsItChanges() {
        assertEquals(0, changes(none, songs))
        assertEquals(1, changes(setTitle(none, songs[8], "Undertow"), songs))
        assertEquals(12, changes(none.copy(cover = CoverEdit.REMOVE), songs))
        assertEquals(12, changes(Tidewater.draft, songs))
    }

    @Test fun theDraftSurvivesAsText() {
        val d = move(setArtist(tick(Tidewater.draft, songs, 3uL, false), songs[1], "Guest"), songs, 2, 1)
            .copy(cover = CoverEdit.PICKED)
        assertEquals(d, decode(encode(d)))
        val segments = none.copy(rows = listOf(rowOf(none, RowSource.Segment(0uL)), rowOf(none, RowSource.Segment(42uL))))
        assertEquals(segments, decode(encode(segments)))
    }
}
