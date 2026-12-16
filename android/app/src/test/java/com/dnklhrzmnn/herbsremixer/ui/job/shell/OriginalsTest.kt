package com.dnklhrzmnn.herbsremixer.ui.job.shell

import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.os.Bundle
import android.os.ParcelFileDescriptor
import android.provider.DocumentsContract
import com.dnklhrzmnn.herbsremixer.core.*
import java.io.File
import java.lang.reflect.Proxy
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowContentResolver

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class OriginalsTest {
    @Test fun failedWritesKeepTheirStateAndCompletedWritesForgetIt() {
        val context = RuntimeEnvironment.getApplication()
        var cleanups = 0
        var fail = true
        val backend = Proxy.newProxyInstance(BackendInterface::class.java.classLoader, arrayOf(BackendInterface::class.java)) { _, method, _ ->
            when (method.name.substringBefore('-')) {
                "write" -> { check(!fail); WriteOutcome(1uL, 2u, "Music") }
                "history" -> emptyList<HistoryEntry>()
                "forgetCompleted" -> { cleanups++; Unit }
                "added" -> emptyList<AddedItem>()
                "queuedFiles" -> emptyList<AudioFile>()
                else -> error(method.name)
            }
        } as BackendInterface
        val paths = OnPaths(context, backend)
        assertTrue(runCatching { paths.write(1uL, false) }.isFailure)
        assertEquals(0, cleanups)
        fail = false
        assertEquals(2u, paths.write(1uL, false).files)
        assertEquals(1, cleanups)
        val prefs = context.getSharedPreferences("original-documents", Context.MODE_PRIVATE)
        prefs.edit().putString("ask:2:7", "pending").apply()
        paths.write(2uL, false)
        assertEquals(1, cleanups)
        OnPaths(context, backend).cleanAfterRestart()
        assertFalse(prefs.contains("ask:2:7"))
        assertEquals(2, cleanups)
    }

    @Test fun cleanupCannotDiscardAnUncheckedRecordingWhileStartOwnsBothRows() {
        val context = RuntimeEnvironment.getApplication()
        val hints = Hints(null, null, null, null, null, emptyList(), null)
        val rows = listOf(1uL, 2uL).map { id ->
            val file = File(context.filesDir, "imports/$id/song.wav")
            file.parentFile!!.mkdirs()
            file.writeText("audio $id")
            val audio = AudioFile(id, file.path, file.name, FileKind.TRACK, 1000uL, hints)
            AddedItem(id, AddWay.TAG_TRACKS, file.name, AddedWhat.Tracks(1u), 1000uL, hints, listOf(audio))
        }
        val started = java.util.concurrent.CountDownLatch(1)
        val resume = java.util.concurrent.CountDownLatch(1)
        var visible = rows
        val backend = Proxy.newProxyInstance(BackendInterface::class.java.classLoader, arrayOf(BackendInterface::class.java)) { _, method, _ ->
            when (method.name.substringBefore('-')) {
                "startSelected" -> {
                    visible = emptyList()
                    started.countDown()
                    check(resume.await(10, java.util.concurrent.TimeUnit.SECONDS))
                    visible = rows.drop(1)
                    listOf(1uL)
                }
                "added" -> visible
                "queuedFiles" -> emptyList<AudioFile>()
                "cancelJob" -> Unit
                else -> error(method.name)
            }
        } as BackendInterface
        val paths = OnPaths(context, backend)
        val worker = java.util.concurrent.FutureTask { paths.startSelected(listOf(1uL)) }
        Thread(worker).start()
        try {
            assertTrue(started.await(5, java.util.concurrent.TimeUnit.SECONDS))
            paths.cancelJob(99uL)
            assertTrue(rows.all { File(it.files.single().uri).exists() })
        } finally {
            resume.countDown()
        }
        worker.get(5, java.util.concurrent.TimeUnit.SECONDS)
        assertEquals("audio 2", File(paths.added().single().files.single().uri).readText())
    }

    @Test fun cleanupUsesOneSnapshotWhenIdentificationSplitsAnAlbum() {
        val context = RuntimeEnvironment.getApplication()
        val hints = Hints(null, null, null, null, null, emptyList(), null)
        val prefs = context.getSharedPreferences("original-documents", Context.MODE_PRIVATE)
        val files = listOf(11uL, 12uL, 13uL).map { id ->
            val file = File(context.filesDir, "imports/$id/song.wav")
            file.parentFile!!.mkdirs()
            file.writeText("audio $id")
            prefs.edit().putString("source:$id", "hash content://test/$id").apply()
            AudioFile(id, file.path, file.name, FileKind.TRACK, 1000uL, hints)
        }
        var groups = listOf(files.take(2))
        var snapshots = 0
        val backend = Proxy.newProxyInstance(BackendInterface::class.java.classLoader, arrayOf(BackendInterface::class.java)) { _, method, _ ->
            when (method.name.substringBefore('-')) {
                "added" -> emptyList<AddedItem>()
                "queuedFiles" -> {
                    snapshots++
                    groups.flatten().also { groups = groups.flatten().map { listOf(it) } }
                }
                "cancelJob" -> Unit
                else -> error(method.name)
            }
        } as BackendInterface
        val paths = OnPaths(context, backend)
        paths.cancelJob(13uL)
        assertEquals(1, snapshots)
        assertEquals(2, groups.size)
        files.take(2).forEach {
            assertEquals("audio ${it.id}", File(it.uri).readText())
            assertEquals("content://test/${it.id}", paths.originals.documentUri(it.id))
        }
        assertFalse(File(files.last().uri).exists())
        assertNull(paths.originals.documentUri(13uL))
    }

    @Test fun unreadableTreeChildDoesNotHideItsReadableSibling() {
        val context = RuntimeEnvironment.getApplication()
        val tree = DocumentsContract.buildTreeDocumentUri("test.remixer.tree", "album")
        val audio = File(context.cacheDir, "song.wav").apply { writeText("good recording") }
        val provider = object : ContentProvider() {
            override fun onCreate() = true
            override fun query(uri: Uri, p: Array<out String>?, s: String?, a: Array<out String>?, o: String?) =
                android.database.MatrixCursor(p!!).apply {
                    if (uri.lastPathSegment == "children") {
                        addRow(arrayOf("denied", "blocked.wav", "audio/wav"))
                        addRow(arrayOf("readable", "song.wav", "audio/wav"))
                    } else addRow(arrayOf("Album"))
                }
            override fun getType(uri: Uri) = "audio/wav"
            override fun insert(uri: Uri, v: ContentValues?) = null
            override fun update(uri: Uri, v: ContentValues?, s: String?, a: Array<out String>?) = 0
            override fun delete(uri: Uri, s: String?, a: Array<out String>?) = error("unexpected delete")
            override fun openFile(u: Uri, mode: String): ParcelFileDescriptor {
                if (DocumentsContract.getDocumentId(u) == "denied") throw SecurityException("permission revoked")
                return ParcelFileDescriptor.open(audio, ParcelFileDescriptor.MODE_READ_ONLY)
            }
        }
        provider.attachInfo(context, android.content.pm.ProviderInfo().apply { authority = tree.authority; exported = true })
        ShadowContentResolver.registerProviderInternal(tree.authority!!, provider)
        var folder: File? = null
        val backend = Proxy.newProxyInstance(BackendInterface::class.java.classLoader, arrayOf(BackendInterface::class.java)) { _, m, args ->
            when (m.name.substringBefore('-')) {
                "add" -> {
                    folder = File((args!![0] as List<*>).single() as String)
                    emptyList<AddedItem>()
                }
                "takeImportWarnings" -> emptyList<String>()
                else -> error(m.name)
            }
        } as BackendInterface
        val paths = OnPaths(context, backend)
        paths.add(listOf(tree.toString()), AddWay.BATCH)
        val song = folder!!.listFiles()!!.single()
        assertEquals("song.wav", song.name)
        assertEquals("good recording", song.readText())
        assertEquals(listOf("blocked.wav"), paths.takeImportWarnings())
        assertTrue(paths.takeImportWarnings().isEmpty())
    }

    @Test fun onlyTheConfirmedUnchangedDocumentCanBeDeleted() {
        val context = RuntimeEnvironment.getApplication()
        val file = File(context.cacheDir, "source.wav").apply { writeText("original recording") }
        val copy = File(context.cacheDir, "copy.wav").apply { writeBytes(file.readBytes()) }
        val uri = DocumentsContract.buildDocumentUri("test.remixer.documents", "primary:First/source.wav")
        val otherUri = DocumentsContract.buildDocumentUri("test.remixer.documents", "primary:Second/source.wav")
        val other = File(context.cacheDir, "other.wav").apply { writeText("second source") }
        var intact = false
        var loseOutputOnOpen = false
        val provider = object : ContentProvider() {
            override fun onCreate() = true
            override fun query(uri: Uri, p: Array<out String>?, s: String?, a: Array<out String>?, o: String?) = null
            override fun getType(uri: Uri) = "audio/wav"
            override fun insert(uri: Uri, v: ContentValues?) = null
            override fun update(uri: Uri, v: ContentValues?, s: String?, a: Array<out String>?) = 0
            override fun delete(uri: Uri, s: String?, a: Array<out String>?) = error("unexpected general delete")
            override fun openFile(u: Uri, mode: String): ParcelFileDescriptor {
                check(u == uri && mode == "r")
                if (loseOutputOnOpen) intact = false
                return ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
            }
            override fun call(method: String, arg: String?, extras: Bundle?): Bundle {
                check(method == "android:deleteDocument")
                check(extras?.getParcelable("uri", Uri::class.java) == uri)
                check(file.delete())
                return Bundle()
            }
        }
        provider.attachInfo(context, android.content.pm.ProviderInfo().apply { authority = uri.authority; exported = true })
        ShadowContentResolver.registerProviderInternal(uri.authority!!, provider)
        val hints = Hints(null, null, null, null, null, emptyList(), null)
        val audio = AudioFile(7uL, copy.path, file.name, FileKind.TRACK, 1000uL, hints)
        var job = Job(1uL, JobKind.TAG_TRACKS, "A", "", listOf(audio), hints, JobState.Done("Music"),
            false, emptyList(), null, false, 0uL, null)
        var replaceDuringCheck = false
        var shareDuringCheck = false
        var shared = true
        val backend = Proxy.newProxyInstance(BackendInterface::class.java.classLoader, arrayOf(BackendInterface::class.java)) { _, m, _ ->
            when (m.name.substringBefore('-')) {
                "job" -> job
                "outputsIntact" -> {
                    if (shareDuringCheck) shared = true
                    if (replaceDuringCheck) file.writeText("a replacement during output verification")
                    intact
                }
                "added" -> emptyList<AddedItem>()
                "history" -> listOf(HistoryEntry(1uL, "A", "", Done.TaggedAsCopies(1u), 0uL, "Music", null))
                "queue" -> QueueView(if (shared) listOf(QueueGroup(QueueSection.NEXT,
                    listOf(JobCard(2uL, job.kind, "B", "", JobState.Waiting, false, null)))) else emptyList(), 0u, false)
                else -> error(m.name)
            }
        } as BackendInterface
        val prefs = context.getSharedPreferences("original-documents", Context.MODE_PRIVATE)
        prefs.edit().putString("source:7", "${fingerprint(file.inputStream())} $uri").commit()
        val originals = Originals(context, backend)
        val snapshot = originals.snapshot(1uL)
        // The same path is replaced and re-imported before completion. Dropping
        // the second import must never transfer its digest to the first job.
        val old = copy.readBytes()
        file.writeText("a later recording")
        copy.writeBytes(file.readBytes())
        prefs.edit().putString("source:8", "${fingerprint(file.inputStream())} $uri").commit()
        assertTrue(originals.snapshot(1uL).isEmpty())
        originals.completed(1uL, snapshot)
        originals.forget(setOf(7uL))
        assertFalse(prefs.contains("source:8"))
        intact = true
        shared = false
        assertTrue(runCatching { originals.delete("ask:1:7") }.isFailure)
        assertEquals("a later recording", file.readText())
        copy.writeBytes(old)
        file.writeBytes(old)
        shared = true
        intact = false
        val key = "ask:1:7"
        assertTrue(prefs.contains(key))
        assertTrue(file.exists())
        assertTrue(runCatching { originals.delete(key) }.isFailure)
        shared = false
        assertTrue(runCatching { originals.delete(key) }.isFailure)
        intact = true
        file.writeText("a different recording")
        assertTrue(runCatching { originals.delete(key) }.isFailure)
        assertTrue(file.exists())
        file.writeBytes(copy.readBytes())
        shareDuringCheck = true
        assertTrue(runCatching { originals.delete(key) }.isFailure)
        assertTrue(file.exists())
        shareDuringCheck = false
        shared = false
        replaceDuringCheck = true
        assertTrue(runCatching { originals.delete(key) }.isFailure)
        assertEquals("a replacement during output verification", file.readText())
        replaceDuringCheck = false
        file.writeBytes(copy.readBytes())
        val otherCopy = File(context.cacheDir, "other-copy.wav").apply { writeBytes(other.readBytes()) }
        job = job.copy(files = listOf(audio, audio.copy(id = 9uL, uri = otherCopy.path)))
        prefs.edit().putString("source:9", "${fingerprint(other.inputStream())} $otherUri").commit()
        originals.completed(1uL, originals.snapshot(1uL))
        val restarted = Originals(context, backend)
        assertTrue(restarted.promptLabel(key).endsWith("First/source.wav"))
        assertTrue(restarted.promptLabel("ask:1:9").endsWith("Second/source.wav"))
        loseOutputOnOpen = true
        assertTrue(runCatching { restarted.delete(key) }.isFailure)
        assertTrue(file.exists())
        assertFalse(intact)
        loseOutputOnOpen = false
        intact = true
        restarted.delete(key)
        assertEquals("second source", other.readText())
        assertFalse(file.exists())
        assertTrue(copy.exists())
    }
}
