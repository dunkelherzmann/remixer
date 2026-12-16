package com.dnklhrzmnn.herbsremixer.ui.job.split

import com.dnklhrzmnn.herbsremixer.core.BackendInterface
import com.dnklhrzmnn.herbsremixer.core.SplitPoint
import com.dnklhrzmnn.herbsremixer.core.SplitView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test
import java.lang.reflect.Proxy

/**
 * BackendSource on a stand-in for the core's Backend (the native one can't load on the JVM): Detect Silence… is two
 * backend changes, gaps then track count, and is done whole or not at all, with the Undo steps it took.
 */
class BackendSourceTest {
    private class Core(var refuseCount: Boolean = false) {
        var points = listOf(pt(1, 100_000), pt(2, 200_000), pt(3, 300_000))
        val undos = ArrayDeque<List<SplitPoint>>()
        val log = mutableListOf<String>()

        fun view() = SplitView(400_000uL, points, emptyList(), undos.isNotEmpty(), false)
        fun change(to: List<SplitPoint>): SplitView {
            if (to != points) { undos.addLast(points); points = to }
            return view()
        }

        val backend: BackendInterface = Proxy.newProxyInstance(
            BackendInterface::class.java.classLoader, arrayOf(BackendInterface::class.java),
        ) { _, m, args ->
            // Methods that take a ULong are name-mangled on the JVM and get it as a long.
            when (m.name.substringBefore('-')) {
                "split" -> view()
                "detectSilence" -> { log += "detect"; change(listOf(pt(9, 150_000))) }
                "setTrackCount" -> {
                    log += "count ${args[1]}"
                    // A checked BackendException from a Proxy comes out wrapped (the interface declares none): an
                    // unchecked one stands in for the refusal.
                    if (refuseCount) throw IllegalStateException("Only 2 tracks found: add the missing split points by hand")
                    change(points + pt(10, 350_000))
                }
                "undoSplit" -> { log += "undo"; undos.removeLastOrNull()?.let { points = it }; view() }
                else -> error("not expected: ${m.name}")
            }
        } as BackendInterface
    }

    private companion object {
        fun pt(id: Int, at: Long) = SplitPoint(id.toULong(), at.toULong(), false, false)
    }

    @Test fun gapsAloneAreOneStep() {
        val core = Core()
        val d = BackendSource(core.backend, 7uL).detect(-50, 1_500, null)
        assertEquals(1, d.steps)
        assertEquals(listOf(150_000uL), d.view.points.map { it.atMs })
    }

    @Test fun gapsAndATrackCountAreTwoSteps() {
        val core = Core()
        val d = BackendSource(core.backend, 7uL).detect(-50, 1_500, 3)
        assertEquals(2, d.steps)
        assertEquals(listOf(150_000uL, 350_000uL), d.view.points.map { it.atMs })
    }

    @Test fun aRefusedTrackCountTakesTheGapsBack() {
        val core = Core(refuseCount = true)
        val before = core.points
        val e = assertThrows(IllegalStateException::class.java) {
            BackendSource(core.backend, 7uL).detect(-50, 1_500, 11)
        }
        assertEquals("Only 2 tracks found: add the missing split points by hand", e.message)
        assertEquals(before, core.points)
        assertEquals(listOf("detect", "count 11", "undo"), core.log)
    }
}
