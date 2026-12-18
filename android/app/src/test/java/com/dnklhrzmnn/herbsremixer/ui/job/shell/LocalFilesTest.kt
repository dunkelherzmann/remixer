package com.dnklhrzmnn.herbsremixer.ui.job.shell

import android.content.ContentProvider
import android.content.ContentValues
import android.net.Uri
import android.os.Environment
import android.os.ParcelFileDescriptor
import android.provider.DocumentsContract
import java.io.File
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowContentResolver

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class LocalFilesTest {
    private val authority = "com.android.externalstorage.documents"

    /** A folder in shared storage whose [listed] songs the provider shows; [onDisk] are those the app may list by path. */
    private fun pick(folder: String, listed: List<String>, onDisk: List<String>): String {
        val context = RuntimeEnvironment.getApplication()
        val dir = File(Environment.getExternalStorageDirectory(), folder).apply { mkdirs() }
        onDisk.forEach { File(dir, it).writeText("path $it") }
        val top = "primary:$folder"
        val provider = object : ContentProvider() {
            override fun onCreate() = true
            override fun query(uri: Uri, p: Array<out String>?, s: String?, a: Array<out String>?, o: String?) =
                android.database.MatrixCursor(p!!).apply {
                    if (uri.lastPathSegment == "children") listed.forEach { addRow(arrayOf("$top/$it", it, "audio/mpeg")) }
                    else addRow(arrayOf(folder.substringAfterLast('/')))
                }
            override fun getType(uri: Uri) = "audio/mpeg"
            override fun insert(uri: Uri, v: ContentValues?) = null
            override fun update(uri: Uri, v: ContentValues?, s: String?, a: Array<out String>?) = 0
            override fun delete(uri: Uri, s: String?, a: Array<out String>?) = error("unexpected delete")
            override fun openFile(u: Uri, mode: String): ParcelFileDescriptor {
                val name = DocumentsContract.getDocumentId(u).substringAfterLast('/')
                val f = File(context.cacheDir, name).apply { writeText("provider $name") }
                return ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY)
            }
        }
        provider.attachInfo(context, android.content.pm.ProviderInfo().apply { this.authority = this@LocalFilesTest.authority; exported = true })
        ShadowContentResolver.registerProviderInternal(authority, provider)
        return LocalFiles(context).path(DocumentsContract.buildTreeDocumentUri(authority, top).toString())
    }

    // Without a media permission, Android lists only the app's own files in a shared folder, so a folder of songs
    // another app (or adb) put there looks empty by path; the provider still shows them all.
    @Test fun aSharedFolderWhoseSongsThePathHidesIsCopied() {
        val path = pick("Music/hidden", listed = listOf("a.mp3", "b.mp3", "c.mp3"), onDisk = emptyList())
        val songs = File(path).listFiles()!!.map { it.name }.sorted()
        assertEquals(listOf("a.mp3", "b.mp3", "c.mp3"), songs)
        assertEquals("provider a.mp3", File(path, "a.mp3").readText())
    }

    // RC2's re-check: three picked songs read "1797529613371-0/slip-02_1000000.mp3" (the copy's own folder) and
    // sorted by that number.
    @Test fun aCopiedSongShowsItsOwnName() {
        val files = "/data/user/0/com.dnklhrzmnn.herbsremixer/files/imports"
        assertEquals("slip-02_1000000.mp3", LocalFiles.shown("$files/1797529613371-0/slip-02_1000000.mp3"))
        assertEquals("CD 1/01 a.mp3", LocalFiles.shown("$files/1797529613371-0/Album/CD 1/01 a.mp3"))
        assertEquals("The Slip/01.mp3", LocalFiles.shown("/storage/emulated/0/Music/The Slip/01.mp3"))
    }

    @Test fun songsSortByTheirName() {
        val files = "/data/user/0/com.dnklhrzmnn.herbsremixer/files/imports"
        val picked = listOf("$files/1797529613371-0/slip-02.mp3", "$files/1797529613421-0/Slip-03.mp3",
            "$files/1797529613453-0/slip-01.mp3")
        assertEquals(listOf("slip-01.mp3", "slip-02.mp3", "Slip-03.mp3"),
            picked.sortedWith(LocalFiles.BY_NAME).map { LocalFiles.shown(it) })
    }

    @Test fun aSharedFolderReadableByPathIsUsedInPlace() {
        val path = pick("Music/mine", listed = listOf("a.mp3", "b.mp3"), onDisk = listOf("a.mp3", "b.mp3"))
        assertEquals(File(Environment.getExternalStorageDirectory(), "Music/mine").path, path)
    }

    // A cover or a note another app left there is hidden by path too, but no song is: the folder is still read in place.
    @Test fun aHiddenPictureBesideReadableSongsDoesNotForceACopy() {
        val path = pick("Music/covered", listed = listOf("a.mp3", "cover.jpg", "notes.txt"), onDisk = listOf("a.mp3"))
        assertEquals(File(Environment.getExternalStorageDirectory(), "Music/covered").path, path)
    }

    // A crafted document ID such as "..:data/data/<app>" would read the app's own files by path through /storage/..;
    // only a real volume name is read by path.
    @Test fun onlyAPlainVolumeNameIsReadByPath() {
        listOf("primary", "1A2B-3C4D").forEach { assertTrue(it, LocalFiles.isVolume(it)) }
        listOf("..", "", "a/b", "../data", "emulated/0").forEach { assertFalse(it, LocalFiles.isVolume(it)) }
    }
}
