package com.dnklhrzmnn.herbsremixer.ui.importscreen

import com.dnklhrzmnn.herbsremixer.core.AddWay
import com.dnklhrzmnn.herbsremixer.core.AddedItem
import com.dnklhrzmnn.herbsremixer.core.AddedWhat
import com.dnklhrzmnn.herbsremixer.core.AudioFile
import com.dnklhrzmnn.herbsremixer.core.BackendInterface
import com.dnklhrzmnn.herbsremixer.core.FileKind
import com.dnklhrzmnn.herbsremixer.core.Hints
import com.dnklhrzmnn.herbsremixer.core.Job
import com.dnklhrzmnn.herbsremixer.core.JobCard
import com.dnklhrzmnn.herbsremixer.core.JobKind
import com.dnklhrzmnn.herbsremixer.core.JobState
import com.dnklhrzmnn.herbsremixer.core.QueueGroup
import com.dnklhrzmnn.herbsremixer.core.QueueSection
import com.dnklhrzmnn.herbsremixer.core.QueueView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.lang.reflect.Proxy

/**
 * ImportWork on a stand-in for the core's Backend (the native one can't load on the JVM): Undo after Remove, Clear All
 * and Start puts back exactly what was picked, all or nothing, and every failure is returned rather than lost.
 */
class ImportWorkTest {
    /** A backend that keeps the Import list; a batch reads as files found in the folder it was given. */
    internal class Core {
        val added = mutableListOf<AddedItem>()
        val adds = mutableListOf<Pair<List<String>, AddWay>>()
        val cancelled = mutableListOf<ULong>()
        val jobs = mutableMapOf<ULong, List<AudioFile>>()
        var next = 1uL
        var failAdd = 0      // the next add() fails once this many more have succeeded, if > 0 when counted down to 1
        var failStart = false
        var failCancel = false
        var rowsPerBatch = 1
        var folders = listOf(1, 2, 3)
        var whileStarting: () -> Unit = {}
        var afterRemoval: () -> Unit = {}
        var beforeAdd: () -> Unit = {}
        var onCancel: (ULong) -> Unit = {}

        private val hints = Hints(null, null, null, null, null, emptyList(), null)

        fun add(uris: List<String>, way: AddWay): List<AddedItem> {
            beforeAdd()
            if (failAdd == 1) throw IllegalStateException("permission revoked")
            if (failAdd > 1) failAdd--
            adds += uris to way
            val id = next++
            val tree = way == AddWay.BATCH && !uris.first().endsWith(".mp3")
            val files = if (tree) {
                folders.map { AudioFile(next++, "${uris[0]}/sub$it/t.mp3", "t.mp3", FileKind.TRACK, 1000uL, hints) }
            } else uris.map { AudioFile(next++, it, it.substringAfterLast('/'), FileKind.TRACK, 1000uL, hints) }
            val what = if (way == AddWay.BATCH) AddedWhat.Batch(3u, 0u, 3u) else AddedWhat.Tracks(files.size.toUInt())
            val item = AddedItem(id, way, uris[0].substringAfterLast('/'), what, 3000uL, hints, files)
            val items = listOf(item) + (2..rowsPerBatch).map { item.copy(id = next++) }.takeIf { tree }.orEmpty()
            added += items
            return items
        }

        val backend: BackendInterface = Proxy.newProxyInstance(
            BackendInterface::class.java.classLoader, arrayOf(BackendInterface::class.java),
        ) { _, m, args ->
            // Methods that take a ULong are name-mangled on the JVM (removeAdded-VKZWuLQ) and get it as a long.
            @Suppress("UNCHECKED_CAST")
            when (m.name.substringBefore('-')) {
                "added" -> added.toList()
                "add" -> add(args[0] as List<String>, args[1] as AddWay)
                "removeAdded" -> {
                    val id = (args[0] as Long).toULong()
                    if (!added.removeIf { it.id == id }) throw IllegalStateException("File not found")
                    afterRemoval()
                }
                "clearAdded" -> { added.clear(); afterRemoval() }
                "startSelected" -> {
                    val ids = args[0] as List<ULong>
                    val original = added.removeAt(0)
                    whileStarting()
                    jobs[123uL] = original.files.filter { it.id in ids }
                    added.add(0, original.copy(files = original.files.filterNot { it.id in ids }))
                    listOf(123uL)
                }
                "start" -> {
                    if (failStart) throw IllegalStateException("cannot read Side A.mp3")
                    val ids = added.map { (it.id + 100uL).also { id -> jobs[id] = it.files } }
                    added.clear()
                    ids
                }
                "queue" -> QueueView(listOf(QueueGroup(QueueSection.NEXT, jobs.keys.map {
                    JobCard(it, JobKind.TAG_TRACKS, "Album", "", JobState.Waiting, false, null)
                })), 0u, false)
                "job" -> {
                    val id = (args[0] as Long).toULong()
                    Job(id, JobKind.TAG_TRACKS, "Album", "", jobs.getValue(id), hints, JobState.Waiting,
                        false, emptyList(), null, false, 0uL, null)
                }
                "cancelJob" -> {
                    if (failCancel) throw IllegalStateException("Job is writing")
                    val id = (args[0] as Long).toULong()
                    jobs.remove(id)
                    cancelled += id
                    onCancel(id)
                    Unit
                }
                "toString" -> "Core"
                "hashCode" -> 0
                else -> error("not in this test: ${m.name}")
            }
        } as BackendInterface
    }

    @Test fun removeAndClearUndoPreserveOmittedDocumentsAfterFailedAndReorderedScans() {
        for (clear in listOf(false, true)) {
            val core = Core()
            val work = ImportWork(core.backend)
            val row = work.add(listOf("album"), AddWay.BATCH).getOrThrow().single()
            work.exclusions.value = longArrayOf(row.files.first().id.toLong())
            if (clear) work.clearAll().getOrThrow() else work.remove(row).getOrThrow()
            core.folders = listOf(1, 2)
            assertTrue(work.undoRemove().isFailure)
            core.folders = listOf(3, 2, 1)
            work.undoRemove().getOrThrow()
            val files = work.added().single().files
            assertEquals(listOf(files.last().id.toLong()), work.exclusions.value.toList())
            work.start(files.map { it.id }).getOrThrow()
            assertEquals(files.take(2), core.jobs[123uL])
        }
    }

    @Test fun undoRestoresOnlyTheUncheckedOccurrenceOfARepeatedSong() {
        val work = ImportWork(Core().backend)
        val row = work.add(listOf("a", "a", "b"), AddWay.TAG_TRACKS).getOrThrow().single()
        work.exclusions.value = longArrayOf(row.files[1].id.toLong())
        work.remove(row).getOrThrow()
        work.undoRemove().getOrThrow()
        assertEquals(listOf(work.added().single().files[1].id.toLong()), work.exclusions.value.toList())
    }

    @Test fun undoPartialStartFollowsBothAlbumsAfterGroupingAndLeavesOtherJobsAlone() {
        val core = Core()
        val work = ImportWork(core.backend)
        val names = listOf("A/1.mp3", "A/2.mp3", "B/1.mp3", "B/2.mp3", "loose.mp3")
        val files = work.add(names, AddWay.TAG_TRACKS).getOrThrow().single().files
        work.start(files.take(4).map { it.id }).getOrThrow()
        core.jobs[123uL] = files.take(2)
        core.jobs[124uL] = files.slice(2..3)
        // The same song from a different pick has a different identity.
        core.jobs[125uL] = listOf(files.first().copy(id = 900uL))
        work.undoStart().getOrThrow()
        assertEquals(listOf(123uL, 124uL), core.cancelled)
        assertEquals(setOf(125uL), core.jobs.keys)
        assertEquals(listOf(files.last()), core.added.first().files)
        assertEquals(names.sorted(), core.added.flatMap { it.files }.map { it.uri }.sorted())
    }

    @Test fun undoFollowsAnAlbumSplitThatLandsAfterTheQueueWasRead() {
        val core = Core()
        val work = ImportWork(core.backend)
        val files = work.add(listOf("A/1.mp3", "A/2.mp3", "B/1.mp3", "B/2.mp3"), AddWay.TAG_TRACKS).getOrThrow().single().files
        work.start(files.map { it.id }).getOrThrow()
        core.jobs.clear()
        core.jobs[123uL] = files.take(2)
        // Identification splits off the second album just as Undo cancels the first one.
        core.onCancel = { if (it == 123uL) core.jobs[124uL] = files.drop(2) }
        work.undoStart().getOrThrow()
        assertEquals(listOf(123uL, 124uL), core.cancelled)
        assertTrue(core.jobs.isEmpty())
    }

    @Test fun undoDoesNotCancelAJobContainingUnrelatedTracks() {
        val core = Core()
        val work = ImportWork(core.backend)
        val files = work.add(listOf("a", "b"), AddWay.TAG_TRACKS).getOrThrow().single().files
        work.start(listOf(files.first().id)).getOrThrow()
        core.jobs[123uL] = listOf(files.first(), files.last().copy(id = 900uL))
        assertTrue(work.undoStart().isFailure)
        assertTrue(core.cancelled.isEmpty())
    }

    @Test fun undoPartialStartDoesNotDuplicateUncheckedFilesOrReopenTheWholeTree() {
        val core = Core()
        val work = ImportWork(core.backend)
        val mixed = work.add(listOf("a", "b", "c"), AddWay.TAG_TRACKS).getOrThrow().single()
        work.start(listOf(mixed.files[1].id)).getOrThrow()
        assertEquals(listOf("a", "c"), core.added.single().files.map { it.uri })
        work.undoStart().getOrThrow()
        assertEquals(listOf("b"), core.adds.last().first)
        assertEquals(listOf(123uL), core.cancelled)
        work.clearAll().getOrThrow()
        work.undoRemove().getOrThrow()
        assertEquals(listOf("a", "b", "c"), core.added.flatMap { it.files }.map { it.uri }.sorted())
    }

    @Test fun undoAfterClearAllAddsBackTheFolderThatWasPicked() {
        val core = Core()
        val work = ImportWork(core.backend)
        work.add(listOf("content://tree/Music%2FTo%20sort"), AddWay.BATCH).getOrThrow()
        work.add(listOf("content://doc/track07.mp3"), AddWay.TAG_TRACKS).getOrThrow()
        assertTrue(work.clearAll().isSuccess)
        assertTrue(core.added.isEmpty())
        assertTrue(work.undoRemove().isSuccess)
        // The folder itself, not the files found in it: the batch comes back as it was (3 folders).
        assertEquals(listOf("content://tree/Music%2FTo%20sort") to AddWay.BATCH, core.adds[2])
        assertEquals(listOf("content://doc/track07.mp3") to AddWay.TAG_TRACKS, core.adds[3])
        assertEquals(AddedWhat.Batch(3u, 0u, 3u), core.added[0].what)
        assertEquals(2, core.added.size)
    }

    @Test fun undoThatFailsHalfWayLeavesNothingHalfBackAndSaysWhy() {
        val core = Core()
        val work = ImportWork(core.backend)
        work.add(listOf("content://doc/a.mp3"), AddWay.TAG_TRACKS).getOrThrow()
        work.add(listOf("content://doc/b.mp3"), AddWay.TAG_TRACKS).getOrThrow()
        work.clearAll().getOrThrow()
        core.failAdd = 2   // the first add back works, the second fails
        val r = work.undoRemove()
        assertEquals("permission revoked", r.exceptionOrNull()?.message)
        assertTrue("the one put back is taken off again", core.added.isEmpty())
        core.failAdd = 0
        assertTrue("Undo can be tried again", work.undoRemove().isSuccess)
        assertEquals(2, core.added.size)
    }

    @Test fun undoAfterRemovePutsTheOneRowBack() {
        val core = Core()
        val work = ImportWork(core.backend)
        val a = work.add(listOf("content://doc/a.mp3"), AddWay.TAG_TRACKS).getOrThrow()[0]
        work.add(listOf("content://doc/b.mp3"), AddWay.TAG_TRACKS).getOrThrow()
        assertTrue(work.remove(a).isSuccess)
        assertEquals(1, core.added.size)
        work.undoRemove().getOrThrow()
        assertEquals(listOf("content://doc/a.mp3"), core.added.last().files.map { it.uri })
    }

    @Test fun aFailedRemoveOrClearIsReturnedAndOffersNothingToUndo() {
        val core = Core()
        val work = ImportWork(core.backend)
        val a = work.add(listOf("content://doc/a.mp3"), AddWay.TAG_TRACKS).getOrThrow()[0]
        core.added.clear()
        assertEquals("File not found", work.remove(a).exceptionOrNull()?.message)
        work.undoRemove().getOrThrow()
        assertTrue("nothing was taken, so nothing comes back", core.added.isEmpty())
    }

    @Test fun aFailedStartIsReturnedAndKeepsTheFiles() {
        val core = Core()
        val work = ImportWork(core.backend)
        work.add(listOf("content://doc/a.mp3"), AddWay.TAG_TRACKS).getOrThrow()
        core.failStart = true
        assertEquals("cannot read Side A.mp3", work.start().exceptionOrNull()?.message)
        assertNull(work.startedCount)
        assertEquals(1, core.added.size)
    }

    @Test fun undoAfterStartPutsTheFilesBackThenCancelsTheJobs() {
        val core = Core()
        val work = ImportWork(core.backend)
        work.add(listOf("content://tree/Albums"), AddWay.BATCH).getOrThrow()
        val jobs = work.start().getOrThrow()
        assertEquals(1, work.startedCount)
        work.undoStart().getOrThrow()
        assertEquals(jobs, core.cancelled)
        assertEquals(listOf("content://tree/Albums") to AddWay.BATCH, core.adds.last())
        assertNull(work.startedCount)
    }

    @Test fun aSecondStartThatMadeNothingKeepsTheFirstsUndo() {
        val core = Core()
        val work = ImportWork(core.backend)
        work.add(listOf("content://doc/a.mp3"), AddWay.TAG_TRACKS).getOrThrow()
        work.start().getOrThrow()
        assertTrue(work.start().getOrThrow().isEmpty())
        assertEquals(1, work.startedCount)
        work.undoStart().getOrThrow()
        assertEquals(1, core.added.size)
    }

    @Test fun aJobThatCannotBeCancelledIsSaid() {
        val core = Core()
        val work = ImportWork(core.backend)
        work.add(listOf("content://doc/a.mp3"), AddWay.TAG_TRACKS).getOrThrow()
        work.start().getOrThrow()
        core.failCancel = true
        assertEquals("Job is writing", work.undoStart().exceptionOrNull()?.message)
    }

    @Test fun aFolderThatMadeSeveralRowsIsAddedBackOnce() {
        val core = Core().also { it.rowsPerBatch = 2 }
        val work = ImportWork(core.backend)
        assertEquals(2, work.add(listOf("content://tree/Albums"), AddWay.BATCH).getOrThrow().size)
        work.clearAll().getOrThrow()
        work.undoRemove().getOrThrow()
        assertEquals(2, core.adds.size)
        assertEquals(listOf("content://tree/Albums") to AddWay.BATCH, core.adds[1])
        assertEquals(2, core.added.size)
    }

    @Test fun removingOneRowOfAFolderBringsBackOnlyThatRow() {
        val core = Core().also { it.rowsPerBatch = 2 }
        val work = ImportWork(core.backend)
        val rows = work.add(listOf("content://tree/Albums"), AddWay.BATCH).getOrThrow()
        work.remove(rows[1]).getOrThrow()
        work.undoRemove().getOrThrow()
        assertEquals("the folder isn't picked again", listOf("content://tree/Albums/sub1/t.mp3", "content://tree/Albums/sub2/t.mp3",
            "content://tree/Albums/sub3/t.mp3"), core.adds.last().first)
        assertEquals(2, core.adds.size)
    }

    @Test fun theSameFilePickedTwiceComesBackTwice() {
        val core = Core()
        val work = ImportWork(core.backend)
        work.add(listOf("content://doc/a.mp3"), AddWay.TAG_TRACKS).getOrThrow()
        work.add(listOf("content://doc/a.mp3"), AddWay.TAG_TRACKS).getOrThrow()
        work.clearAll().getOrThrow()
        work.undoRemove().getOrThrow()
        assertEquals(2, core.added.size)
    }

    @Test fun undoRemoveAndClearRejectMissingOrReplacedTracksAndAllowRetry() {
        for (clear in listOf(false, true)) {
            val core = Core()
            val work = ImportWork(core.backend)
            val row = work.add(listOf("content://tree/Albums"), AddWay.BATCH).getOrThrow().single()
            if (clear) work.clearAll().getOrThrow() else work.remove(row).getOrThrow()
            for (changed in listOf(listOf(1, 2), listOf(1, 2, 4))) {
                core.folders = changed
                assertTrue(work.undoRemove().isFailure)
                assertTrue(core.added.isEmpty())
            }
            core.folders = listOf(1, 2, 3)
            work.undoRemove().getOrThrow()
            assertEquals(row.files.map { it.uri }, core.added.single().files.map { it.uri })
        }
    }

    @Test fun staleSnackbarCannotClaimANewerRemoval() {
        val work = ImportWork(Core().backend)
        val a = work.add(listOf("a"), AddWay.TAG_TRACKS).getOrThrow().single()
        work.add(listOf("b"), AddWay.TAG_TRACKS).getOrThrow()
        val first = work.remove(a).getOrThrow()
        val second = work.clearAll().getOrThrow()
        assertNull(work.claimUndoRemove(first))
        checkNotNull(work.claimUndoRemove(second))().getOrThrow()
        assertEquals("b", work.added().single().files.single().uri)
    }

    @Test fun staleClearAndRemoveCannotDiscardTheUncheckedCopyDuringPartialStart() {
        val core = Core()
        val work = ImportWork(core.backend)
        val copy = java.io.File.createTempFile("unchecked", ".mp3")
        val resume = java.util.concurrent.CountDownLatch(1)
        val paused = java.util.concurrent.CountDownLatch(1)
        val pool = java.util.concurrent.Executors.newFixedThreadPool(3)
        try {
            copy.writeText("audio")
            val rows = work.add(listOf("selected.mp3", copy.path), AddWay.TAG_TRACKS).getOrThrow()
            val files = rows.single().files
            work.exclusions.value = longArrayOf(files.last().id.toLong())
            core.afterRemoval = { if (core.added.isEmpty()) copy.delete() }
            core.whileStarting = {
                paused.countDown()
                check(resume.await(5, java.util.concurrent.TimeUnit.SECONDS))
            }
            val start = pool.submit<Boolean> { work.start(listOf(files.first().id)).isSuccess }
            assertTrue(paused.await(5, java.util.concurrent.TimeUnit.SECONDS))
            assertTrue(core.added.isEmpty())
            val requested = java.util.concurrent.CountDownLatch(2)
            val clear = pool.submit<Boolean> { requested.countDown(); work.clearAll(rows).isFailure }
            val remove = pool.submit<Boolean> { requested.countDown(); work.remove(rows.single()).isFailure }
            assertTrue(requested.await(5, java.util.concurrent.TimeUnit.SECONDS))
            resume.countDown()
            for (result in listOf(start, clear, remove)) assertTrue(result.get(5, java.util.concurrent.TimeUnit.SECONDS))
            val restored = work.added().single().files.single()
            assertEquals(files.last(), restored)
            assertEquals(listOf(restored.id.toLong()), work.exclusions.value.toList())
            assertEquals("audio", java.io.File(restored.uri).readText())
            assertNull(work.claimUndoRemove())
        } finally {
            resume.countDown()
            pool.shutdownNow()
            copy.delete()
        }
    }

    @Test fun slowUndoCannotReplaceANewerRemoval() {
        val core = Core()
        val work = ImportWork(core.backend)
        val old = work.add(listOf("content://tree/Albums"), AddWay.BATCH).getOrThrow().single()
        val newer = work.add(listOf("song.mp3"), AddWay.TAG_TRACKS).getOrThrow().single()
        work.remove(old).getOrThrow()
        val began = java.util.concurrent.CountDownLatch(1)
        val resume = java.util.concurrent.CountDownLatch(1)
        core.beforeAdd = {
            began.countDown()
            check(resume.await(5, java.util.concurrent.TimeUnit.SECONDS))
        }
        core.folders = listOf(1, 2)
        val action = checkNotNull(work.claimUndoRemove())
        assertNull(work.claimUndoRemove())
        assertEquals(1L, began.count)
        val task = java.util.concurrent.FutureTask<Boolean> { action().isFailure }
        Thread(task).start()
        try {
            assertTrue(began.await(5, java.util.concurrent.TimeUnit.SECONDS))
            work.remove(newer).getOrThrow()
        } finally {
            resume.countDown()
        }
        assertTrue(task.get(5, java.util.concurrent.TimeUnit.SECONDS))
        work.undoRemove().getOrThrow()
        assertEquals("song.mp3", core.added.single().files.single().uri)
    }

    @Test fun changedFolderCannotReplaceAStartedTrackEvenWhenTheCountMatches() {
        val core = Core()
        val work = ImportWork(core.backend)
        work.add(listOf("content://tree/Albums"), AddWay.BATCH).getOrThrow()
        val jobs = work.start().getOrThrow()
        for (changed in listOf(listOf(1, 2), listOf(1, 2, 4), listOf(1, 2, 3, 4))) {
            core.folders = changed
            assertTrue(work.undoStart().isFailure)
            assertTrue(core.added.isEmpty())
            assertTrue(core.cancelled.isEmpty())
            assertEquals(jobs, core.jobs.keys.toList())
        }
        core.folders = listOf(3, 1, 2)
        val undo = checkNotNull(work.claimUndoStart())
        assertNull(work.claimUndoStart())
        assertTrue(core.added.isEmpty())
        undo().getOrThrow()
        assertEquals(jobs, core.cancelled)
        assertEquals(1, core.added.size)
    }

    @Test fun undoAfterStartThatCannotAddBackKeepsTheJobs() {
        val core = Core()
        val work = ImportWork(core.backend)
        work.add(listOf("content://doc/a.mp3"), AddWay.TAG_TRACKS).getOrThrow()
        work.start().getOrThrow()
        core.failAdd = 1
        assertTrue(work.undoStart().isFailure)
        assertTrue("no job is cancelled while its files aren't back", core.cancelled.isEmpty())
        assertEquals(1, work.startedCount)
    }
}
