package com.dnklhrzmnn.herbsremixer.ui.job.release

import com.dnklhrzmnn.herbsremixer.core.Candidate
import com.dnklhrzmnn.herbsremixer.core.CandidatesView
import com.dnklhrzmnn.herbsremixer.core.LengthPair
import com.dnklhrzmnn.herbsremixer.core.Version
import com.dnklhrzmnn.herbsremixer.ui.job.split.OFF_MS
import java.util.Locale
import kotlin.math.abs

/** The candidate whose release, or one of whose versions, is [id]; null when none is. */
fun holding(candidates: List<Candidate>, id: String?): Int? {
    id ?: return null
    return candidates.indexOfFirst { c -> c.release.id == id || c.versions.any { it.releaseId == id } }
        .takeIf { it >= 0 }
}

/** The release shown open at first: the one in use, else the best; null when there are none. */
fun opened(view: CandidatesView): Int? =
    holding(view.candidates, view.pickedReleaseId) ?: if (view.candidates.isEmpty()) null else 0

/** The version of [c] to select: the one in use when it is one of [c]'s, else [c]'s own release. */
fun versionPick(c: Candidate, picked: String?): String =
    if (picked != null && (c.release.id == picked || c.versions.any { it.releaseId == picked })) picked else c.release.id

/** MusicBrainz also uses non-ISO territories. Leave unknown codes out of the display. */
internal class CountryNames(private val locale: Locale, private val worldwide: String, private val europe: String) {
    operator fun invoke(code: String?): String? = when (val region = code?.uppercase(Locale.ROOT)) {
        null -> null
        "XW" -> worldwide
        "XE" -> europe
        else -> if (region.length == 2) {
            Locale.forLanguageTag("und-$region").getDisplayCountry(locale).takeUnless { it.isBlank() || it == region }
        } else null
    }
}

/** A version's radio row: "United Kingdom · 1977 · Warner Bros. K 56344" (its media goes at the right). */
internal fun versionLine(v: Version, countries: CountryNames): String {
    val label = listOfNotNull(real(v.label), real(v.catalogNumber)).joinToString(" ").ifEmpty { null }
    return listOfNotNull(countries(v.country), v.year?.toString(), label).joinToString(SEP, transform = ::unbroken)
}

/** A label or catalogue number, or null for MusicBrainz's placeholders "[no label]" and "[none]". */
private fun real(s: String?): String? = s?.takeUnless { it == "[no label]" || it == "[none]" }

/** Between the parts of a line ("1977 · 12″ Vinyl"): a line may break after the dot, never before it. */
const val SEP = "\u00a0· "

/** An item of a line never breaks across lines ("K 56344", "Digital Media"): its spaces don't break. */
fun unbroken(s: String): String = s.replace(' ', '\u00a0')

/** The big answer's version line before its track count: "United Kingdom · Warner Bros. K 56344 · 12″ Vinyl". */
internal fun pressing(c: Candidate, picked: String?, countries: CountryNames): String {
    val id = versionPick(c, picked)
    val v = c.versions.firstOrNull { it.releaseId == id }
    val r = c.release
    val country = countries(v?.country ?: r.country)
    val label = listOfNotNull(real(v?.label ?: r.label), real(v?.catalogNumber ?: r.catalogNumber)).joinToString(" ").ifEmpty { null }
    val media = (v?.media ?: r.media).ifEmpty { null }
    return listOfNotNull(country, label, media).joinToString(SEP, transform = ::unbroken)
}

/** How far the best release leads the next ("ahead by 25"), or null when there is no next. */
fun lead(candidates: List<Candidate>): Int? {
    if (candidates.size < 2) return null
    return candidates[0].score.toInt() - candidates[1].score.toInt()
}

/** Whether a score clears the best-match level (Settings): its figure is then tinted. */
fun clears(score: UByte, level: Int): Boolean = score.toInt() >= level

/** "12″ Vinyl · 11 tracks"; the media or the count alone when the other is unknown. [media] may be a whole line. */
fun mediaTracks(media: String, tracks: Int, count: (Int) -> String): String =
    (media.split(SEP).filter { it.isNotEmpty() } + listOfNotNull(if (tracks > 0) count(tracks) else null))
        .joinToString(SEP, transform = ::unbroken)

/** A row of Compare Lengths: a side's header, or a track with how far the file's piece is off (null: close). */
sealed interface CompareRow {
    data class Side(val name: String) : CompareRow
    data class Track(val pair: LengthPair, val off: Long?, val missing: Boolean) : CompareRow
}

/** The side letter of a vinyl number ("B" of "B3"), or null for plain numbers. */
private fun side(number: String): String? =
    number.takeWhile { it.isLetter() }.uppercase().ifEmpty { null }

/** Compare Lengths' rows: a header where a later side starts, each track off by more than 10 s marked. */
fun compareRows(pairs: List<LengthPair>): List<CompareRow> {
    val out = mutableListOf<CompareRow>()
    var last: String? = null
    pairs.forEachIndexed { i, p ->
        val s = side(p.number)
        if (i > 0 && s != null && s != last) out += CompareRow.Side(s)
        if (s != null) last = s
        val r = p.releaseMs?.toLong()
        val f = p.fileMs?.toLong()
        val off = if (r != null && f != null && abs(f - r) > OFF_MS) f - r else null
        out += CompareRow.Track(p, off, missing = r != null && f == null || r == null && f != null)
    }
    return out
}

/** How many of the release's tracks have a piece in the file within 10 s, of how many it has. */
fun close(pairs: List<LengthPair>): Pair<Int, Int> {
    val tracks = pairs.filter { it.releaseMs != null }
    val near = tracks.count { p ->
        val f = p.fileMs?.toLong() ?: return@count false
        abs(f - p.releaseMs!!.toLong()) <= OFF_MS
    }
    return near to tracks.size
}
