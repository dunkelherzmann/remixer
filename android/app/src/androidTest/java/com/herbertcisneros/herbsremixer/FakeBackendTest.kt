package com.herbertcisneros.herbsremixer

import androidx.test.ext.junit.runners.AndroidJUnit4
import com.herbertcisneros.herbsremixer.core.BackendException
import com.herbertcisneros.herbsremixer.core.QueueSection
import com.herbertcisneros.herbsremixer.core.defaultSettings
import com.herbertcisneros.herbsremixer.core.fakeBackend
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The Kotlin bindings reach the Rust core: the fake backend answers from Kotlin with the mockups' sample data.
 * Runs on the phone, since the core library is built for arm64 only.
 */
@RunWith(AndroidJUnit4::class)
class FakeBackendTest {
    private val backend = fakeBackend()

    @Test fun queueShowsTheSampleJobs() {
        val queue = backend.queue()
        assertEquals(2u, queue.waitingForYou)
        assertFalse(queue.paused)
        val first = queue.groups.first()
        assertEquals(QueueSection.WAITING_FOR_YOU, first.section)
        assertEquals(listOf("Kind of Blue", "Rumours"), first.jobs.map { it.title })
    }

    @Test fun rumoursHasTenSplitPointsOneToCheck() {
        val split = backend.split(2uL)
        assertEquals(10, split.points.size)
        assertEquals(11, split.segments.size)
        assertEquals(1, split.points.count { it.check })
        assertTrue(split.points[2].check)
        assertTrue(split.points[5].startsSide)
    }

    @Test fun writeWithPointsToCheckAsksFirst() {
        try {
            backend.write(2uL, false)
            fail("write went ahead with a split point still to check")
        } catch (e: BackendException.SplitPointsToCheck) {
            assertEquals(1u, e.count)
        }
    }

    @Test fun missingJobIsNotFound() {
        try {
            backend.job(999uL)
            fail("job 999 should not exist")
        } catch (e: BackendException.NotFound) {
            // expected
        }
    }

    @Test fun defaultSettingsMatchTheSpec() {
        val settings = defaultSettings()
        assertEquals(settings, backend.settings())
        assertEquals("Music", settings.outputFolder)
        assertFalse(settings.clickRemoval)
        assertEquals(85.toUByte(), settings.bestMatchLevel)
        assertEquals(10.toUByte(), settings.bestMatchLead)
        assertEquals(60.toUByte(), settings.matchThreshold)
    }
}
