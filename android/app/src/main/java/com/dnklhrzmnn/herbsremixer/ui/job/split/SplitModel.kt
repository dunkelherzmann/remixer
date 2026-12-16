package com.dnklhrzmnn.herbsremixer.ui.job.split

import com.dnklhrzmnn.herbsremixer.core.Segment
import com.dnklhrzmnn.herbsremixer.core.SplitPoint
import com.dnklhrzmnn.herbsremixer.core.SplitView
import kotlin.math.abs

/*
 * The Split step's arithmetic and figures, with no screen (§4, design/layout.md): times as the step writes them,
 * the track rows with their side headers, the zoomed strip's window and ticks, nudges and the selection.
 */

/** A length further than this from the release's stands out in the warning colour (§4). */
const val OFF_MS = 10_000L

/** The zoomed strip's span: ±6 s around the selected split point at first, 2 s to 2 min by pinching. */
const val STRIP_MS = 12_000L
const val MIN_SPAN_MS = 2_000L
const val MAX_SPAN_MS = 120_000L

/** Preview plays this long before and after the split point (§4). */
const val PREVIEW_MS = 2_000L

/** −0.1 s / +0.1 s. */
const val NUDGE_MS = 100L

/** How far Snap to Silence looks either side (spec §3.1): the strip shades it. */
const val SNAP_MS = 10_000L

/** "9:03.0": minutes, seconds and tenths; hours first past an hour. */
fun clock(ms: Long): String {
    val tenths = ms / 100
    val s = tenths / 10
    return "${hms(s)}.${tenths % 10}"
}

/** "3:44": a track's length, in whole seconds (rounded). */
fun length(ms: Long): String = hms((ms + 500) / 1000)

/** "9:03": a tick under the zoomed strip. */
fun tick(ms: Long): String = hms(ms / 1000)

private fun hms(s: Long): String {
    val h = s / 3600
    val m = s / 60 % 60
    val sec = s % 60
    return if (h > 0) "%d:%02d:%02d".format(h, m, sec) else "%d:%02d".format(m, sec)
}

/** How far the segment's length is from the release's (positive: longer), or null when it's close or unknown. */
fun offBy(segment: Segment): Long? {
    val release = segment.releaseLengthMs?.toLong() ?: return null
    val off = segment.lengthMs.toLong() - release
    return if (abs(off) > OFF_MS) off else null
}

/** A row under the strip: a side's header ("Side B", "Disc 2") or a track. */
sealed interface Row {
    data class Side(val disc: Boolean, val name: String) : Row
    data class Track(val index: Int, val segment: Segment, val off: Long?) : Row
}

/** The side a track number starts: its letter ("B1"), its disc ("2-1"), or else the [ordinal]th after the first. */
fun sideOf(number: String, ordinal: Int): Row.Side {
    val n = number.trim()
    if (n.firstOrNull()?.isLetter() == true) return Row.Side(false, n.first().uppercase())
    if ('-' in n) return Row.Side(true, n.substringBefore('-'))
    return Row.Side(false, ('A' + ordinal).toString())
}

/** The track rows, with a side's header before the track after each split point that starts a side. */
fun rows(view: SplitView): List<Row> {
    val out = mutableListOf<Row>()
    var sides = 0
    view.segments.forEachIndexed { i, seg ->
        if (i > 0 && view.points.getOrNull(i - 1)?.startsSide == true) out += sideOf(seg.number, ++sides)
        out += Row.Track(i, seg, offBy(seg))
    }
    return out
}

/** The strip's ticks: its left edge, then every [every] ms up to [to] (the mockup's 8:58, 9:01 … 9:10). */
fun ticks(from: Long, to: Long, every: Long): List<Long> {
    var t = from
    val out = mutableListOf<Long>()
    while (t <= to) { out += t; t += every }
    return out
}

/** The strip's window: [span] ms around [center], moved to stay inside the file. */
fun window(center: Long, span: Long, fileMs: Long): Pair<Long, Long> {
    if (span >= fileMs) return 0L to fileMs
    val from = (center - span / 2).coerceIn(0L, fileMs - span)
    return from to from + span
}

/** The span after a pinch by [factor] (over 1 zooms in). */
fun zoom(span: Long, factor: Float): Long =
    (span / factor.coerceAtLeast(0.001f)).toLong().coerceIn(MIN_SPAN_MS, MAX_SPAN_MS)

/** A split point moved by [delta], kept strictly inside the file. */
fun nudge(at: Long, delta: Long, fileMs: Long): Long = (at + delta).coerceIn(1L, fileMs - 1)

/** The split point nearest [at], if one is within [reach] ms. */
fun nearest(points: List<SplitPoint>, at: Long, reach: Long): SplitPoint? =
    points.minByOrNull { abs(it.atMs.toLong() - at) }?.takeIf { abs(it.atMs.toLong() - at) <= reach }

/** Where Add Split Point adds before the user places the playhead: the middle of the longest track. */
fun firstPlayhead(view: SplitView): Long {
    val longest = view.segments.maxByOrNull { it.lengthMs } ?: return view.lengthMs.toLong() / 2
    return longest.startMs.toLong() + longest.lengthMs.toLong() / 2
}

/** The numbers of the tracks either side of split point [index] ("A3" to "A4"). */
fun between(view: SplitView, index: Int): Pair<String, String>? {
    val a = view.segments.getOrNull(index) ?: return null
    val b = view.segments.getOrNull(index + 1) ?: return null
    return a.number to b.number
}

/** The selected point's place after a change: the same point if it's still there, else the nearest place left. */
fun keepSelection(view: SplitView, id: ULong?, was: Int): Int {
    if (view.points.isEmpty()) return -1
    val same = view.points.indexOfFirst { it.id == id }
    return if (same >= 0) same else was.coerceIn(0, view.points.size - 1)
}
