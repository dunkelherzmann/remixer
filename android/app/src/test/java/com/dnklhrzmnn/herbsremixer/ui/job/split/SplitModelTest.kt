package com.dnklhrzmnn.herbsremixer.ui.job.split

import com.dnklhrzmnn.herbsremixer.core.Segment
import com.dnklhrzmnn.herbsremixer.core.SplitPoint
import com.dnklhrzmnn.herbsremixer.core.SplitView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The Split step's arithmetic and words, with no screen (§4, design/layout.md). */
class SplitModelTest {
    private fun seg(n: String, start: Long, len: Long, rel: Long? = null) =
        Segment(n, "T $n", start.toULong(), len.toULong(), rel?.toULong())

    private fun pt(id: Int, at: Long, check: Boolean = false, side: Boolean = false) =
        SplitPoint(id.toULong(), at.toULong(), check, side)

    private val view = SplitView(
        lengthMs = 600_000uL,
        points = listOf(pt(1, 100_000), pt(2, 250_000, side = true), pt(3, 400_000, check = true)),
        segments = listOf(
            seg("A1", 0, 100_000, 100_000), seg("A2", 100_000, 150_000, 120_000),
            seg("B1", 250_000, 150_000, 151_000), seg("B2", 400_000, 200_000),
        ),
        canUndo = false, canRedo = false,
    )

    @Test fun clockShowsTenths() {
        assertEquals("9:03.0", clock(543_000))
        assertEquals("0:00.4", clock(449))
        assertEquals("1:02:03.4", clock(3_723_400))
    }

    @Test fun lengthsAndTicksInWholeSeconds() {
        assertEquals("3:44", length(224_400))
        assertEquals("39:54", length(2_394_000))
        assertEquals("1:02:03", length(3_723_000))
        assertEquals("9:03", tick(543_000))
    }

    @Test fun aLengthIsOffBeyondTenSeconds() {
        assertNull(offBy(seg("A1", 0, 100_000, 109_999)))
        assertEquals(24_000L, offBy(seg("A6", 0, 224_000, 200_000)))
        assertEquals(-30_000L, offBy(seg("A2", 0, 120_000, 150_000)))
        assertNull(offBy(seg("B2", 0, 120_000, null)))
    }

    @Test fun rowsPutASideHeaderWhereASideStarts() {
        val r = rows(view)
        assertEquals(listOf("A1", "A2", "Side B", "B1", "B2"), r.map {
            when (it) { is Row.Side -> "Side ${it.name}"; is Row.Track -> it.segment.number }
        })
        assertEquals(30_000L, (r[1] as Row.Track).off)
    }

    @Test fun sideLabelsFollowTheNumbers() {
        assertEquals(Row.Side(false, "B"), sideOf("B1", 1))
        assertEquals(Row.Side(false, "C"), sideOf("c1", 1))
        assertEquals(Row.Side(true, "2"), sideOf("2-1", 1))
        assertEquals(Row.Side(false, "B"), sideOf("7", 1))
        assertEquals(Row.Side(false, "C"), sideOf("12", 2))
    }

    @Test fun ticksEveryThreeSecondsFromTheLeftEdge() {
        assertEquals(listOf(537_000L, 540_000L, 543_000L, 546_000L, 549_000L), ticks(537_000, 549_000, 3_000))
        assertEquals(listOf(1_500L, 4_500L), ticks(1_500, 7_000, 3_000))
    }

    @Test fun windowStaysInsideTheFile() {
        assertEquals(0L to 12_000L, window(2_000, 12_000, 600_000))
        assertEquals(588_000L to 600_000L, window(599_000, 12_000, 600_000))
        assertEquals(537_000L to 549_000L, window(543_000, 12_000, 600_000))
        assertEquals(0L to 5_000L, window(2_000, 12_000, 5_000))
    }

    @Test fun zoomIsClampedBetweenTwoSecondsAndTwoMinutes() {
        assertEquals(2_000L, zoom(12_000, 10f))
        assertEquals(120_000L, zoom(12_000, 0.01f))
        assertEquals(6_000L, zoom(12_000, 2f))
    }

    @Test fun nudgeStaysInsideTheFile() {
        assertEquals(400_100L, nudge(400_000, 100, 600_000))
        assertEquals(1L, nudge(50, -100, 600_000))
        assertEquals(599_999L, nudge(599_950, 100, 600_000))
    }

    @Test fun nearestPointWithinReach() {
        assertEquals(2uL, nearest(view.points, 252_000, 5_000)?.id)
        assertNull(nearest(view.points, 180_000, 5_000))
    }

    @Test fun thePlayheadStartsInTheLongestTrack() {
        assertEquals(500_000L, firstPlayhead(view))
        assertEquals(300_000L, firstPlayhead(view.copy(points = emptyList(), segments = emptyList())))
    }

    @Test fun eachPointSitsBetweenTwoTracks() {
        assertEquals("A2" to "B1", between(view, 1))
        assertNull(between(view.copy(segments = emptyList()), 1))
    }

    @Test fun theSelectionFollowsItsPointThroughChanges() {
        val moved = view.copy(points = listOf(pt(1, 100_000), pt(3, 200_000, check = true), pt(2, 250_000)))
        assertEquals(1, keepSelection(moved, 3uL, 2))
        assertEquals(1, keepSelection(view.copy(points = view.points.take(2)), 3uL, 2))
        assertEquals(-1, keepSelection(view.copy(points = emptyList()), 3uL, 2))
    }
}
