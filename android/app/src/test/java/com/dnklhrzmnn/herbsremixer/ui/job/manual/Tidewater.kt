package com.dnklhrzmnn.herbsremixer.ui.job.manual

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import com.dnklhrzmnn.herbsremixer.core.CoverEdit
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
    }
}
