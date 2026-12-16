package com.dnklhrzmnn.herbsremixer.ui.menu

import com.dnklhrzmnn.herbsremixer.core.BackendInterface
import com.dnklhrzmnn.herbsremixer.core.JobCard
import com.dnklhrzmnn.herbsremixer.core.JobKind
import com.dnklhrzmnn.herbsremixer.core.JobState
import com.dnklhrzmnn.herbsremixer.core.PickReason
import com.dnklhrzmnn.herbsremixer.core.QueueGroup
import com.dnklhrzmnn.herbsremixer.core.QueueSection
import com.dnklhrzmnn.herbsremixer.core.QueueView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.lang.reflect.Proxy
import java.nio.file.Files

/** MenuWork on a stand-in Backend (Quit's counts), Help's Markdown, crash reports. */
class MenuWorkTest {
    private fun card(id: Int, state: JobState) = JobCard(id.toULong(), JobKind.TAG_TRACKS, "J$id", "", state, false, null)

    /** design/menu.png's queue: 2 wait, 1 runs, 2 next, 1 done: "Quit with 5 jobs left?", "2 of them wait for you". */
    private val queue = QueueView(
        listOf(
            QueueGroup(QueueSection.WAITING_FOR_YOU, listOf(card(1, JobState.NeedsYourPick(PickReason.Release(3u))), card(2, JobState.NeedsYourPick(PickReason.SplitPoints(1u))))),
            QueueGroup(QueueSection.RUNNING, listOf(card(3, JobState.Waiting))),
            QueueGroup(QueueSection.NEXT, listOf(card(4, JobState.Waiting), card(5, JobState.Waiting))),
            QueueGroup(QueueSection.DONE, listOf(card(6, JobState.Waiting))),
        ),
        2u, false,
    )
    private val backend: BackendInterface = Proxy.newProxyInstance(
        BackendInterface::class.java.classLoader, arrayOf(BackendInterface::class.java),
    ) { _, m, _ ->
        val name = m.name.substringBefore('-')
        when (name) {
            "queue" -> queue
            else -> throw UnsupportedOperationException(m.name)
        }
    } as BackendInterface

    @Test fun quitCountsEveryUnfinishedJobAndThoseThatWait() {
        assertEquals(JobsLeft(5, 2), MenuWork(backend).jobsLeft())
        assertEquals(JobsLeft(0, 0), jobsLeft(QueueView(listOf(QueueGroup(QueueSection.DONE, listOf(card(1, JobState.Waiting)))), 0u, false)))
    }

    @Test fun everyDialogSurvivesAsText() {
        listOf(MenuAsk.Quit(JobsLeft(5, 2)), MenuAsk.Quit(null), MenuAsk.About, MenuAsk.Help)
            .forEach { assertEquals(it, menuAskOf(it.key())) }
        assertNull(menuAskOf("nothing"))
    }

    @Test fun helpReadsTitleHeadingsItemsAndParagraphs() {
        val md = "# Help\n\nOne line\nwrapped.\n\n## Add\n\n- **Split**: one\n  more.\n- Tag.\n\nEnd."
        assertEquals(
            listOf(
                HelpBlock.Title("Help"), HelpBlock.Para("One line wrapped."), HelpBlock.Heading("Add"),
                HelpBlock.Item("**Split**: one more."), HelpBlock.Item("Tag."), HelpBlock.Para("End."),
            ),
            helpBlocks(md),
        )
        assertEquals(listOf("Split" to true, ": one" to false), boldRuns("**Split**: one"))
    }

    @Test fun helpMdHasNoMarkupHelpCannotDraw() {
        val md = File("../../HELP.md").readText()
        md.lines().forEach { line ->
            val t = line.trim()
            assertTrue("unsupported: $line", !t.startsWith("###") && !t.startsWith("* ") && !t.startsWith("1.") && !t.contains("](") && !t.contains('`'))
        }
        assertTrue(helpBlocks(md).first() is HelpBlock.Title)
    }

    @Test fun aCrashIsKeptUntilSharedOrDeleted() {
        val dir = Files.createTempDirectory("crash").toFile()
        try {
            val reports = CrashReports(dir)
            assertNull(reports.newest())
            reports.record("main", IllegalStateException("first"), 1_000, "0.1.0")
            reports.record("main", IllegalStateException("second"), 2_000, "0.1.0")
            val text = reports.newest()!!
            assertTrue(text, text.startsWith("Herb's Remixer 0.1.0\n") && text.contains("second") && !text.contains("first"))
            reports.clear()
            assertNull(reports.newest())
        } finally { dir.deleteRecursively() }
    }
}
