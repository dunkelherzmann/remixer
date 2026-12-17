package com.dnklhrzmnn.herbsremixer.ui.job.release

import com.dnklhrzmnn.herbsremixer.core.LengthPair
import com.dnklhrzmnn.herbsremixer.ui.job.release.RumoursReleases.CANDIDATES
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The Release step's choices and words, with no screen (§5.3, §10.3, design/layout.md). */
class ReleaseModelTest {
    private val countries = CountryNames(java.util.Locale.ENGLISH, "Worldwide", "Europe")

    @Test fun musicBrainzTerritoriesAndCountriesUseTheAppLanguage() {
        assertEquals("Worldwide", countries("XW"))
        assertEquals("Europe", countries("XE"))
        assertNull(countries(null))
        val spanish = CountryNames(java.util.Locale.forLanguageTag("es"), "Todo el mundo", "Europa")
        assertEquals("Todo el mundo", spanish("XW"))
        assertEquals("Alemania", spanish("DE"))
    }

    @Test fun theCandidateHoldingAReleaseIsFoundByItsOwnIdOrAVersions() {
        assertEquals(0, holding(CANDIDATES, "rumours-gb-1977"))
        assertEquals(0, holding(CANDIDATES, "rumours-us-1987"))
        assertEquals(2, holding(CANDIDATES, "greatest-hits-1988"))
        assertNull(holding(CANDIDATES, "elsewhere"))
        assertNull(holding(CANDIDATES, null))
    }

    @Test fun theOpenReleaseIsThePickedOneElseTheBest() {
        assertEquals(0, opened(RumoursReleases.view(picked = "rumours-de-1977")))
        assertEquals(1, opened(RumoursReleases.view(picked = "rumours-deluxe-2013")))
        assertEquals(0, opened(RumoursReleases.view(picked = null)))
        assertNull(opened(RumoursReleases.view(picked = null, list = emptyList())))
    }

    @Test fun theVersionPickedIsTheOneInUseElseTheReleasesOwn() {
        val best = CANDIDATES[0]
        assertEquals("rumours-us-1977", versionPick(best, "rumours-us-1977"))
        assertEquals("rumours-gb-1977", versionPick(best, "greatest-hits-1988"))
        assertEquals("rumours-gb-1977", versionPick(best, null))
        assertEquals("dreams-1977", versionPick(CANDIDATES[3], null))
    }

    @Test fun aVersionsLineHasCountryYearLabelAndCatalogueNumber() {
        assertEquals("United\u00a0Kingdom\u00a0· 1977\u00a0· Warner\u00a0Bros.\u00a0K\u00a056344", versionLine(CANDIDATES[0].versions[0], countries))
        assertEquals(
            "1987", versionLine(CANDIDATES[0].versions[3].copy(country = null, label = null, catalogNumber = null), countries),
        )
        assertEquals("United\u00a0States\u00a0· Warner\u00a0Bros.", versionLine(CANDIDATES[0].versions[1].copy(year = null, catalogNumber = null), countries))
    }

    @Test fun theBigAnswersLineNamesThePickedVersion() {
        assertEquals("United\u00a0Kingdom\u00a0· Warner\u00a0Bros.\u00a0K\u00a056344\u00a0· 12″\u00a0Vinyl", pressing(CANDIDATES[0], "rumours-gb-1977", countries))
        assertEquals("United\u00a0States\u00a0· Warner\u00a0Bros.\u00a03010-2\u00a0· CD", pressing(CANDIDATES[0], "rumours-us-1987", countries))
        assertEquals("CD", pressing(CANDIDATES[2], null, countries))
    }

    @Test fun musicBrainzPlaceholderLabelsAreLeftOut() {
        val v = CANDIDATES[0].versions[0]
        assertEquals("United Kingdom · 1977", versionLine(v.copy(label = "[no label]", catalogNumber = "[none]"), countries))
        assertEquals("United Kingdom · 1977 · K 56344", versionLine(v.copy(label = "[no label]"), countries))
        assertEquals("United Kingdom · 1977 · Warner Bros.", versionLine(v.copy(catalogNumber = "[none]"), countries))
        val c = CANDIDATES[0].copy(versions = listOf(v.copy(label = "[no label]", catalogNumber = "[none]")))
        assertEquals("United Kingdom · 12″ Vinyl", pressing(c, v.releaseId, countries))
    }

    @Test fun theLeadIsOverTheNextRelease() {
        assertEquals(25, lead(CANDIDATES))
        assertNull(lead(CANDIDATES.take(1)))
    }

    @Test fun aScoreClearsTheAutoPickLevel() {
        assertEquals(true, clears(96u, 85))
        assertEquals(true, clears(85u, 85))
        assertEquals(false, clears(71u, 85))
    }

    @Test fun compareRowsMarkWhatIsOffAndWhereSideBStarts() {
        val rows = compareRows(RumoursReleases.LENGTHS)
        val tracks = rows.filterIsInstance<CompareRow.Track>()
        assertEquals(11, tracks.size)
        assertEquals(listOf(24_000L), tracks.mapNotNull { it.off })
        assertEquals(listOf("B"), rows.filterIsInstance<CompareRow.Side>().map { it.name })
        assertEquals(CompareRow.Side("B"), rows[6])
    }

    @Test fun aTrackTheFileHasNoPieceForIsOff() {
        val rows = compareRows(
            listOf(LengthPair("1", "One", 100_000uL, 101_000uL), LengthPair("2", "Two", 200_000uL, null)),
        ).filterIsInstance<CompareRow.Track>()
        assertEquals(listOf(null, null), rows.map { it.off })
        assertEquals(listOf(false, true), rows.map { it.missing })
    }

    @Test fun closeLengthsAreCountedOverTheReleasesTracks() {
        assertEquals(10 to 11, close(RumoursReleases.LENGTHS))
        assertEquals(
            1 to 2, close(listOf(LengthPair("1", "a", 1_000uL, 1_000uL), LengthPair("2", "b", 1_000uL, null))),
        )
        assertEquals(0 to 0, close(emptyList()))
    }

    /** A line breaks only between its items ("Digital Media" stays whole: bugs.md, Release breaks before a dot). */
    @Test fun mediaWordsFollowTheMockup() {
        assertEquals("12″\u00a0Vinyl\u00a0· 11\u00a0tracks", mediaTracks("12″ Vinyl", 11) { n -> "$n tracks" })
        assertEquals("CD", mediaTracks("CD", 0) { n -> "$n tracks" })
        assertEquals("1\u00a0track", mediaTracks("", 1) { n -> if (n == 1) "1 track" else "$n tracks" })
    }
}
