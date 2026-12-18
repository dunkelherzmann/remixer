package com.dnklhrzmnn.herbsremixer.ui.job.manual

import android.graphics.BitmapFactory
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import com.dnklhrzmnn.herbsremixer.core.CoverSize
import com.dnklhrzmnn.herbsremixer.core.Edition
import com.dnklhrzmnn.herbsremixer.core.EditionView
import com.dnklhrzmnn.herbsremixer.core.ImportFields
import com.dnklhrzmnn.herbsremixer.core.Imported
import com.dnklhrzmnn.herbsremixer.core.ManualDraft
import com.dnklhrzmnn.herbsremixer.core.ManualSong
import com.dnklhrzmnn.herbsremixer.core.Page
import com.dnklhrzmnn.herbsremixer.core.Query
import com.dnklhrzmnn.herbsremixer.core.RowSource
import com.dnklhrzmnn.herbsremixer.core.Song
import com.dnklhrzmnn.herbsremixer.core.TrackPairing
import com.dnklhrzmnn.herbsremixer.core.TrackRef
import com.dnklhrzmnn.herbsremixer.core.BackendException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.coroutines.CoroutineContext

/** Which of Edit Tags' screens shows: the editor, or Search MusicBrainz, an edition, or Search Cover over it. */
enum class ManualView { FORM, SEARCH, EDITION, COVER }

/** One result: an edition, or a song with the editions it is on (a song-title search). */
sealed interface Hit {
    data class Ed(val e: Edition) : Hit
    data class Rec(val s: Song) : Hit
}

/** A front cover's thumbnail as it loads. */
sealed interface Thumb {
    data object Loading : Thumb
    data object None : Thumb
    data object Failed : Thumb
    data class Got(val image: ImageBitmap) : Thumb
}

/** The Import chips (layout.md, Android 14). */
enum class Chip { ALBUM, ALBUM_ARTIST, TRACK_ARTIST, YEAR, GENRE, TITLES, NUMBERS, DISCS, COVER }

/** Genre and Cover start unticked, as on the desktop. */
val FIRST_CHIPS = Chip.entries.toSet() - Chip.GENRE - Chip.COVER

/** Results per screen page, as the desktop's; the core answers 25 at a time. */
const val SCREEN_PAGE = 10

/** A MusicBrainz release link or a bare release ID opens that edition; anything else is a barcode. */
private val RELEASE_ID = Regex("[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}")

fun isReleaseLink(text: String) = text.contains("musicbrainz.org", ignoreCase = true) || RELEASE_ID.containsMatchIn(text)

fun Set<Chip>.fields() = ImportFields(
    album = Chip.ALBUM in this, albumArtist = Chip.ALBUM_ARTIST in this, date = Chip.YEAR in this,
    genre = Chip.GENRE in this, discs = Chip.DISCS in this, trackTotal = Chip.NUMBERS in this,
    titles = Chip.TITLES in this, numbers = Chip.NUMBERS in this, artists = Chip.TRACK_ARTIST in this,
)

/**
 * Search MusicBrainz and Search Cover for one Edit Tags session: the terms, the results, the edition opened and how
 * the songs pair with it, and the covers. Every call runs on [work]; an answer for an older search is dropped.
 * [onFailure] says what failed in a call that has no place of its own on screen.
 */
class SearchModel(
    private val source: ManualSource,
    private val work: CoroutineContext,
    private val scope: CoroutineScope,
    private val onFailure: (Throwable) -> Unit,
) {
    var artist by mutableStateOf("")
    var album by mutableStateOf("")
    var song by mutableStateOf("")
    var code by mutableStateOf("")
    /** The terms last sent; null before the first search. */
    var submitted by mutableStateOf<Query?>(null)
        private set
    val hits = mutableStateListOf<Hit>()
    var total by mutableIntStateOf(0)
        private set
    var page by mutableIntStateOf(0)
        private set
    var busy by mutableStateOf(false)
        private set
    var failure by mutableStateOf<Throwable?>(null)
        private set
    private var generation = 0

    /** The edition opened last (also the selected result card). */
    var opened by mutableStateOf<String?>(null)
        private set
    var edition by mutableStateOf<EditionView?>(null)
        private set
    var pairing by mutableStateOf<TrackPairing?>(null)
        private set
    var editionFailure by mutableStateOf<Throwable?>(null)
        private set
    var chips by mutableStateOf(FIRST_CHIPS)
        private set
    var imported by mutableStateOf<Imported?>(null)
        private set

    val thumbs = mutableStateMapOf<String, Thumb>()
    /** The picked cover in Search Cover: an edition's ID, or null for the current cover. */
    var coverPick by mutableStateOf<String?>(null)
    var coverSize by mutableStateOf<CoverSize?>(null)
        private set
    var taking by mutableStateOf(false)
    var takeFailed by mutableStateOf(false)
    /** Search Cover's ✎ opened the terms: a search goes back to the covers. */
    var forCover by mutableStateOf(false)

    /** Artist and Album from the draft, once, unless something was typed or searched already. */
    fun fill(draft: ManualDraft, songs: List<ManualSong>) {
        if (submitted != null || listOf(artist, album, song, code).any { it.isNotBlank() }) return
        // Where the songs differ, the value most of them have.
        fun value(f: Shared) = fieldView(draft, songs, f).let { v -> v.edit.text() ?: v.old }
        artist = value(Shared.ALBUM_ARTIST) ?: value(Shared.ARTIST).orEmpty()
        album = value(Shared.ALBUM).orEmpty()
    }

    fun canSearch() = !busy && listOf(artist, album, song, code).any { it.isNotBlank() }

    /** The terms as one line: "Mara Lind · Tidewater Songs". */
    fun termsLine(): String = (submitted?.let { listOf(it.artist, it.album, it.song, it.barcode, it.link) }
        ?: listOf(artist, album, song, code)).map { it.trim() }.filter { it.isNotEmpty() }.joinToString(" · ")

    /** Sends the terms; a release link that finds its edition opens it through [onLink]. */
    fun search(onLink: (String) -> Unit = {}, onDone: () -> Unit = {}) {
        val c = code.trim()
        val link = isReleaseLink(c)
        val q = Query(artist.trim(), album.trim(), song.trim(), if (link) "" else c, if (link) c else "")
        send(q, onLink, onDone)
    }

    /** A busy MusicBrainz is asked again in [RETRY_MS]; leaving the search (or a new search) stops that. */
    var retrying by mutableStateOf(false)
        private set
    private var again: () -> Unit = {}

    private fun send(q: Query, onLink: (String) -> Unit, onDone: () -> Unit) {
        val g = ++generation
        again = { send(q, onLink, onDone) }
        submitted = q; hits.clear(); total = 0; page = 0; failure = null; busy = true; retrying = false
        scope.launch {
            // A late answer (an autosave made the search stale) is asked for once more, then offered as Try Again.
            var r = withContext(work) { runCatching { source.search(q, 0u) } }
            if (g != generation) return@launch
            if (r.getOrNull() == null && r.isSuccess) {
                r = withContext(work) { runCatching { source.search(q, 0u) ?: throw Late() } }
                if (g != generation) return@launch
            }
            busy = false
            r.onSuccess { p ->
                if (p == null) return@onSuccess
                add(p)
                onDone()
                if (q.link.isNotEmpty() && p.editions.size == 1) onLink(p.editions[0].id)
            }.onFailure { failure = it }
            // The core gave up on a busy MusicBrainz; this screen tries again while nothing newer was asked.
            val e = r.exceptionOrNull() ?: return@launch
            if (troubleOf(e, q.link.isNotEmpty()) == Trouble.BUSY) {
                retrying = true
                delay(RETRY_MS)
                if (g == generation && retrying) send(q, onLink, onDone)
            }
        }
    }

    /** Try Again after a late answer: the same search once more. */
    fun tryAgain() = again()

    /** The search screen was left: a waiting retry is dropped (Search starts a new one). */
    fun stopRetry() {
        if (retrying) { retrying = false; generation++ }
    }

    private fun add(p: Page) {
        hits += p.editions.map { Hit.Ed(it) } + p.songs.map { Hit.Rec(it) }
        total = p.total.toInt()
    }

    fun pages() = maxOf(1, (total + SCREEN_PAGE - 1) / SCREEN_PAGE)

    fun shown(): List<Hit> = hits.drop(page * SCREEN_PAGE).take(SCREEN_PAGE)

    /** Shows screen page [n], asking for more results when the loaded ones end before it does. */
    fun goTo(n: Int) {
        val q = submitted ?: return
        if (n < 0 || n >= pages()) return
        val before = page
        page = n
        val need = minOf(total, (n + 1) * SCREEN_PAGE)
        if (hits.size >= need) return
        val g = ++generation
        busy = true; failure = null
        scope.launch {
            while (hits.size < need) {
                val offset = hits.size.toUInt()
                val r = withContext(work) { runCatching { source.search(q, offset) } }
                if (g != generation) return@launch
                // A failed page goes back to the one before, so Next asks for it again.
                val p = r.getOrElse { failure = it; page = before; break } ?: break
                if (p.editions.isEmpty() && p.songs.isEmpty()) break
                add(p)
            }
            // A late or empty answer brought too few: the page before stays shown, and Next asks again.
            if (hits.size < need) page = before
            busy = false
        }
    }

    /** Opens an edition: its tracks and the suggested pairing. */
    fun open(releaseId: String) {
        opened = releaseId
        edition = null; pairing = null; imported = null; editionFailure = null; chips = FIRST_CHIPS
        scope.launch {
            var r = withContext(work) { runCatching { source.edition(releaseId) } }
            if (opened != releaseId) return@launch
            if (r.isSuccess && r.getOrNull() == null) {
                r = withContext(work) { runCatching { source.edition(releaseId) ?: throw Late() } }
                if (opened != releaseId) return@launch
            }
            r.onSuccess { v ->
                if (v == null) return@onSuccess
                edition = v; pairing = v.pairing
                preview()
            }.onFailure { editionFailure = it }
        }
        thumb(releaseId)
    }

    fun pair(row: RowSource, track: TrackRef?) {
        scope.launch {
            withContext(work) { runCatching { source.pair(row, track) } }
                .onSuccess { pairing = it; preview() }.onFailure(onFailure)
        }
    }

    fun toggle(chip: Chip) {
        chips = if (chip in chips) chips - chip else chips + chip
        preview()
    }

    /** What Apply would put in, so the typed values it replaces can be counted before it is pressed. */
    private fun preview() {
        val asked = chips
        scope.launch {
            withContext(work) { runCatching { source.import(asked.fields()) } }
                .onSuccess { if (asked == chips) imported = it }
        }
    }

    /** Loads an edition's front cover thumbnail once (again after a failure). */
    fun thumb(releaseId: String) {
        val now = thumbs[releaseId]
        if (now != null && now != Thumb.Failed) return
        thumbs[releaseId] = Thumb.Loading
        scope.launch {
            thumbs[releaseId] = withContext(work) {
                runCatching { source.coverThumbnail(releaseId) }.fold(
                    onSuccess = { b ->
                        if (b == null) Thumb.None
                        else BitmapFactory.decodeByteArray(b, 0, b.size)?.asImageBitmap()?.let { Thumb.Got(it) } ?: Thumb.Failed
                    },
                    onFailure = { Thumb.Failed },
                )
            }
        }
    }

    /** The editions Search Cover offers: those on the results page in sight. */
    fun coverEditions(): List<Edition> = shown().mapNotNull { (it as? Hit.Ed)?.e }

    fun readCoverSize() {
        if (coverSize != null) return
        scope.launch { withContext(work) { runCatching { source.coverSize() } }.onSuccess { coverSize = it } }
    }

    fun setSize(size: CoverSize) {
        coverSize = size
        scope.launch { withContext(work) { runCatching { source.setCoverSize(size) } }.onFailure(onFailure) }
    }
}

const val RETRY_MS = 10_000L

/** What went wrong with a search or an edition, in the terms the screen words it. */
enum class Trouble { OFFLINE, WIFI_ONLY, BUSY, BAD_LINK, NO_RELEASE, LATE, OTHER }

/** An answer that came back late twice (a newer change made it stale): the screen offers Try Again. */
class Late : Exception("late")

/**
 * The core says why in its own English words (net/mod.rs NetError, musicbrainz BadLink); ManualEditorTest's failure tests use them.
 * [link]: the terms were a release link, so a refusal or an unknown release is about that link.
 */
fun troubleOf(e: Throwable, link: Boolean): Trouble = when {
    e is Late -> Trouble.LATE
    e is BackendException.Io && e.reason.startsWith("No network") -> Trouble.OFFLINE
    e is BackendException.Io && e.reason.startsWith("No Wi-Fi") -> Trouble.WIFI_ONLY
    e is BackendException.Io && e.reason.contains("isn't answering") -> Trouble.BUSY
    e is BackendException.Invalid && e.reason.startsWith("Not a MusicBrainz release link") -> Trouble.BAD_LINK
    e is BackendException.NotFound && link -> Trouble.NO_RELEASE
    else -> Trouble.OTHER
}
