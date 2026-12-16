package com.dnklhrzmnn.herbsremixer.ui.queue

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
import org.junit.Assert.assertTrue
import org.junit.Test
import java.lang.reflect.Proxy

/**
 * QueueWork on a stand-in for the core's Backend: Undo after Pause All leaves the jobs paused one by one as they were,
 * a lone track's card gets its file, and every failure comes back rather than being lost.
 */
class QueueWorkTest {
    private class Core {
        val hints = Hints(null, null, null, null, null, emptyList(), null)
        val jobs = mutableListOf<Job>()
        var pausedAll = false
        val log = mutableListOf<String>()
        var fail: String? = null

        fun job(id: Long, kind: JobKind, files: Int, state: JobState = JobState.Waiting, paused: Boolean = false) {
            val fs = (1..files).map { AudioFile((id * 10 + it).toULong(), "content://t$id-$it", "t$id-$it.mp3", FileKind.TRACK, 238_000uL, hints) }
            jobs += Job(id.toULong(), kind, "Job $id", "", fs, hints, state, paused, emptyList(), null, false, 0uL, null)
        }

        fun view() = QueueView(
            listOf(QueueGroup(QueueSection.NEXT, jobs.map { JobCard(it.id, it.kind, it.title, it.subtitle, it.state, it.paused || pausedAll, null) })),
            0u, pausedAll,
        )

        private fun find(a: Array<Any?>) = jobs.indexOfFirst { it.id == (a[0] as Long).toULong() }.also {
            if (it < 0) throw IllegalStateException("Job not found")
        }

        val backend: BackendInterface = Proxy.newProxyInstance(
            BackendInterface::class.java.classLoader, arrayOf(BackendInterface::class.java),
        ) { _, m, args ->
            val name = m.name.substringBefore('-')
            fail?.let { if (name != "queue" && name != "job") throw IllegalStateException(it) }
            when (name) {
                "queue" -> view()
                "job" -> jobs[find(args)].let { it.copy(paused = it.paused || pausedAll) }
                "pauseAll" -> { log += "pauseAll"; pausedAll = true; Unit }
                "resumeAll" -> { log += "resumeAll"; pausedAll = false; jobs.replaceAll { it.copy(paused = false) }; Unit }
                "pauseJob" -> { val i = find(args); log += "pause ${jobs[i].id}"; jobs[i] = jobs[i].copy(paused = true); Unit }
                "resumeJob" -> { val i = find(args); log += "resume ${jobs[i].id}"; jobs[i] = jobs[i].copy(paused = false); Unit }
                "cancelJob" -> { val i = find(args); log += "cancel ${jobs[i].id}"; jobs.removeAt(i); Unit }
                "moveToAlbum" -> {
                    // A nullable ULong comes boxed as ULong; the ULong returned goes back as a long.
                    val to = args[1] as ULong?
                    log += "move ${(args[0] as Long).toULong()} to $to"
                    (to ?: 99uL).toLong()
                }
                "toString" -> "Core"
                "hashCode" -> 0
                else -> error("not in this test: ${m.name}")
            }
        } as BackendInterface
    }

    @Test fun undoAfterPauseAllKeepsTheJobsPausedOneByOne() {
        val core = Core().apply {
            job(1, JobKind.TAG_TRACKS, 3)
            job(2, JobKind.TAG_TRACKS, 2, paused = true)
            job(3, JobKind.SPLIT_LONG_FILE, 1, JobState.Done("Music/Blue"))
        }
        val work = QueueWork(core.backend)
        assertEquals(listOf(1uL, 2uL), work.view().groups.flatMap { it.jobs }.map { it.id }.sorted())
        work.pauseAll().getOrThrow()
        assertTrue(work.view().paused)
        work.undoPauseAll().getOrThrow()
        assertEquals(listOf("pauseAll", "resumeAll", "pause 2"), core.log)
        assertEquals(listOf(false, true, false), core.jobs.map { it.paused })
    }

    @Test fun aSecondPauseAllKeepsWhatTheFirstSaw() {
        val core = Core().apply { job(1, JobKind.TAG_TRACKS, 3, paused = true); job(2, JobKind.TAG_TRACKS, 1) }
        val work = QueueWork(core.backend)
        work.pauseAll().getOrThrow()
        work.pauseAll().getOrThrow() // every card reads paused now: it must not count them as paused one by one
        work.undoPauseAll().getOrThrow()
        assertEquals(listOf(true, false), core.jobs.map { it.paused })
    }

    @Test fun aLoneTracksCardGetsItsFile() {
        val core = Core().apply {
            job(1, JobKind.TAG_TRACKS, 1)
            job(2, JobKind.TAG_TRACKS, 4)
            job(3, JobKind.SPLIT_LONG_FILE, 1)
        }
        val lone = QueueWork(core.backend).lone(core.view())
        assertEquals(setOf(1uL), lone.keys)
        assertEquals("t1-1.mp3", lone[1uL]?.name)
    }

    @Test fun aJobGoneBetweenReadsIsLeftOut() {
        val core = Core().apply { job(1, JobKind.TAG_TRACKS, 1) }
        val view = core.view()
        core.jobs.clear()
        assertEquals(emptyMap<ULong, AudioFile>(), QueueWork(core.backend).lone(view))
    }

    @Test fun callsPassThroughAndFailuresComeBack() {
        val core = Core().apply { job(1, JobKind.TAG_TRACKS, 1); job(2, JobKind.TAG_TRACKS, 2) }
        val work = QueueWork(core.backend)
        work.pause(1uL).getOrThrow()
        work.resume(1uL).getOrThrow()
        assertEquals(2uL, work.moveToAlbum(11uL, 2uL).getOrThrow())
        assertEquals(99uL, work.moveToAlbum(11uL, null).getOrThrow())
        work.cancel(2uL).getOrThrow()
        work.resumeAll().getOrThrow()
        assertEquals(listOf("pause 1", "resume 1", "move 11 to 2", "move 11 to null", "cancel 2", "resumeAll"), core.log)
        core.fail = "No network"
        assertEquals("No network", work.pauseAll().exceptionOrNull()?.message)
        assertEquals("No network", work.cancel(1uL).exceptionOrNull()?.message)
    }
}
