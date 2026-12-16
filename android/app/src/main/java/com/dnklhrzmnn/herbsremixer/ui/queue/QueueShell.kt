package com.dnklhrzmnn.herbsremixer.ui.queue

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.Login
import androidx.compose.material.icons.automirrored.outlined.OpenInNew
import androidx.compose.material.icons.automirrored.outlined.PlaylistPlay
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.outlined.Check
import androidx.compose.material.icons.outlined.Checklist
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material.icons.outlined.Pause
import androidx.compose.material.icons.outlined.PlayArrow
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.ProvideTextStyle
import androidx.compose.material3.RadioButton
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.PopupPositionProvider
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.core.AudioFile
import com.dnklhrzmnn.herbsremixer.core.JobCard
import com.dnklhrzmnn.herbsremixer.core.JobKind
import com.dnklhrzmnn.herbsremixer.core.JobState
import com.dnklhrzmnn.herbsremixer.core.PickReason
import com.dnklhrzmnn.herbsremixer.core.QueueSection
import com.dnklhrzmnn.herbsremixer.core.QueueView
import com.dnklhrzmnn.herbsremixer.theme.Remixer
import com.dnklhrzmnn.herbsremixer.ui.importscreen.clock
import com.dnklhrzmnn.herbsremixer.ui.job.release.Covers
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.coroutines.CoroutineContext

/** What the Queue screen asks for; QueueScreen answers on the backend, the tests with a double. A failure is said by
 *  the answerer; the Booleans say whether the call worked (the screen then offers Undo). */
interface QueueActions {
    /** Opens the job's own screen. */
    fun open(id: ULong)
    fun pauseAll(): Boolean
    /** Undo after Pause All. */
    fun undoPauseAll()
    fun resumeAll()
    fun pause(id: ULong)
    fun resume(id: ULong)
    /** Cancel Job…, once its note's Undo is no longer offered. */
    fun cancel(id: ULong)
    fun remove(id: ULong)
    fun removeSelected(ids: List<ULong>) = ids.forEach { remove(it) }
    /** Move to Album…: the file into job [toJob], or a job of its own (null). */
    fun moveToAlbum(fileId: ULong, toJob: ULong?): Boolean
    /** Undo on Start's note ("4 jobs started"), shown here as Start opens the Queue. */
    fun undoStart()
    /** Start's note is gone: its Undo is no longer offered. */
    fun forgetStart()
}

/** The card's state in words, one state [34]: what waits for the user, what runs, what failed and why. */
@Composable
private fun JobCard.stateLine(queuePaused: Boolean): String {
    val off = paused || queuePaused
    return when (val s = state) {
        is JobState.NeedsYourPick -> when (val r = s.reason) {
            is PickReason.Release -> pluralStringResource(R.plurals.queue_pick_versions, r.candidates.toInt(), r.candidates.toInt())
            is PickReason.SplitPoints -> pluralStringResource(R.plurals.queue_split_check, r.toCheck.toInt(), r.toCheck.toInt())
            is PickReason.Unmatched -> pluralStringResource(R.plurals.queue_unmatched, r.tracks.toInt(), r.tracks.toInt())
        }
        is JobState.ReadyToWrite -> stringResource(R.string.queue_ready)
        is JobState.Fingerprinting -> stringResource(
            if (off) R.string.queue_paused_fingerprinting else R.string.queue_fingerprinting,
            s.progress.done.toInt(), s.progress.total.toInt(),
        )
        is JobState.Writing -> stringResource(
            if (off) R.string.queue_paused_writing else R.string.queue_writing, s.progress.done.toInt(), s.progress.total.toInt(),
        )
        is JobState.LookingUp -> stringResource(R.string.queue_looking_up).let { if (off) stringResource(R.string.queue_paused_state, it) else it }
        // While the whole queue is paused a queued job reads Waiting as before: the section, the top bar and Resume All say
        // the rest. Only a job paused on its own says so.
        is JobState.Waiting -> stringResource(R.string.queue_waiting).let { if (paused && !queuePaused) stringResource(R.string.queue_paused_state, it) else it }
        is JobState.Done -> stringResource(R.string.queue_done, s.folder)
        is JobState.Failed -> stringResource(R.string.queue_failed, s.cause, s.nextStep)
    }
}

private val JobCard.waits get() = state is JobState.NeedsYourPick || state is JobState.ReadyToWrite
private val JobCard.finished get() = state is JobState.Done || (state is JobState.Failed && !(state as JobState.Failed).retries)
private val JobCard.progress: Float? get() = when (val s = state) {
    is JobState.Fingerprinting -> s.progress.let { if (it.total == 0u) 0f else it.done.toFloat() / it.total.toFloat() }
    is JobState.Writing -> s.progress.let { if (it.total == 0u) 0f else it.done.toFloat() / it.total.toFloat() }
    else -> null
}

/** "Queen · 4 tracks" → ("Queen", "4 tracks"); a subtitle without an artist has none. */
private fun splitSubtitle(s: String): Pair<String?, String> {
    val i = s.lastIndexOf(" · ")
    return if (i < 0) null to s else s.substring(0, i) to s.substring(i + 3)
}

/**
 * Queue (§8, §10.5, design/batch.png and empty.png): one card per job under Waiting for you, Running (Paused while the
 * queue is), Next and Failed; Pause All / Resume All in the top bar with the note's Undo; a tap opens the job, a
 * long press offers Open, Pause / Resume, Cancel Job… (asks first; the note's Undo keeps the job) and, for a lone
 * track, Move to Album…. [lone] holds the file of each job that is one lone track.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun QueueShell(
    view: QueueView,
    lone: Map<ULong, AudioFile>,
    actions: QueueActions,
    startedCount: Int? = null,
    covers: Covers = Covers { null },
    work: CoroutineContext = Dispatchers.IO,
    menuOpenFor: ULong? = null,
    moveOpenFor: ULong? = null,
    askCancelFor: ULong? = null,
    selectOpen: Boolean = false,
    confirmOpen: Boolean = false,
) {
    val notes = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()
    val undo = stringResource(R.string.queue_undo)
    // Jobs whose Cancel Job… waits on its note: hidden now, cancelled once Undo is no longer offered.
    val hidden = remember { mutableStateListOf<ULong>() }
    var asking by remember { mutableStateOf(askCancelFor) }
    var moving by remember { mutableStateOf(moveOpenFor) }

    /** Shows [text] with Undo; [then] gets whether Undo was tapped, also when the note is cut short by leaving. */
    fun say(text: String, then: (Boolean) -> Unit) {
        scope.launch {
            notes.currentSnackbarData?.dismiss()
            var undone = false
            try {
                undone = notes.showSnackbar(text, actionLabel = undo, duration = SnackbarDuration.Short) == SnackbarResult.ActionPerformed
            } finally {
                then(undone)
            }
        }
    }

    val startedText = startedCount?.let { pluralStringResource(R.plurals.import_started, it, it) }
    LaunchedEffect(Unit) {
        startedText?.let { t -> say(t) { u -> if (u) actions.undoStart() else actions.forgetStart() } }
    }

    val groups = view.groups.map { g -> g.copy(jobs = g.jobs.filter { it.id !in hidden }) }.filter { it.jobs.isNotEmpty() }
    val cards = groups.flatMap { it.jobs }
    val eligible = cards.filterNot { it.state is JobState.Writing }
    fun snapshot() = eligible.associate { card ->
        card.id to (lone[card.id]?.name ?: "${card.title}\n${card.subtitle}")
    }
    var bulk by remember { mutableStateOf(if (selectOpen || confirmOpen) snapshot() else null) }
    val pausedNote = stringResource(R.string.queue_paused_note)
    val cancelledFmt = stringResource(R.string.queue_cancelled, "%s")
    val movedFmt = stringResource(R.string.queue_moved, "%s")

    ProvideTextStyle(Plain) {
    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Column(Modifier.fillMaxSize()) {
            TopBar(
                jobs = cards.size,
                canSelect = eligible.isNotEmpty(),
                onSelect = { bulk = snapshot() },
                waiting = cards.count { it.waits },
                paused = view.paused,
                canPause = view.paused || cards.any { !it.finished },
                onPauseAll = { if (actions.pauseAll()) say(pausedNote) { u -> if (u) actions.undoPauseAll() } },
                onResumeAll = actions::resumeAll,
            )
            Box(Modifier.weight(1f).fillMaxWidth()) {
                if (cards.isEmpty()) {
                    Empty()
                } else {
                    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(start = 16.dp, end = 16.dp, bottom = 16.dp)) {
                        groups.forEach { g ->
                            item(key = "h-${g.section}") { SectionHead(g.section, g.jobs.size, view.paused) }
                            items(g.jobs, key = { it.id.toLong() }) { card ->
                                Card(
                                    card, lone[card.id], view.paused, covers, work,
                                    menuOpen = card.id == menuOpenFor,
                                    onOpen = { actions.open(card.id) },
                                    onPause = { actions.pause(card.id) },
                                    onResume = { actions.resume(card.id) },
                                    onCancel = { asking = card.id },
                                    onMove = { moving = card.id },
                                )
                            }
                        }
                    }
                }
                SnackbarHost(notes, Modifier.align(Alignment.BottomCenter))
            }
        }
    }
    bulk?.let { labels ->
        BulkChoice(
            labels, originals = false, busy = false, onKeep = { bulk = null },
            onConfirm = { chosen ->
                bulk = null
                val current = eligible.mapTo(mutableSetOf()) { it.id }
                actions.removeSelected(chosen.filter { it in current })
            },
            initiallySelected = if (confirmOpen) labels.keys else emptySet(),
            initiallyConfirming = confirmOpen,
        )
    }
    asking?.let { id ->
        val card = view.groups.flatMap { it.jobs }.firstOrNull { it.id == id }
        if (card == null) asking = null
        else if (card.finished) {
            RemoveQuestion(card.title, onCancel = { asking = null }) {
                asking = null
                actions.remove(id)
            }
        } else CancelQuestion(card.title, onCancel = { asking = null }) {
            asking = null
            hidden += id
            say(cancelledFmt.replace("%s", card.title)) { u -> if (!u) actions.cancel(id); hidden -= id }
        }
    }
    moving?.let { id ->
        val file = lone[id]
        if (file == null) moving = null else {
            // The other albums that take tracks: jobs of tracks not yet finished.
            val albums = view.groups.flatMap { it.jobs }.filter { it.id != id && it.kind == JobKind.TAG_TRACKS && !it.finished && it.id !in hidden }
            MoveSheet(file, albums, onDismiss = { moving = null }) { to ->
                moving = null
                if (actions.moveToAlbum(file.id, to.id)) {
                    say(movedFmt.replace("%s", to.title)) { u -> if (u) actions.moveToAlbum(file.id, null) }
                }
            }
        }
    }
    }
}

private val Plain = TextStyle(letterSpacing = 0.sp)

/** Amber for words: the theme's #B06400 reaches only 4.5:1 on white, so light mode darkens it to 78% (as the Split
 *  step's does); dark mode's amber clears 7:1 as it is. */
@Composable
private fun warnText(): Color {
    val warn = Remixer.colors.warn
    val light = MaterialTheme.colorScheme.background.luminance() > 0.5f
    return if (light) Color(red = warn.red * 0.78f, green = warn.green * 0.78f, blue = warn.blue * 0.78f) else warn
}

// ---- tooltips

/** Places a tooltip under its control (over it at the foot), inside the screen 8 dp from either edge. */
@Composable
private fun rememberInScreen(): PopupPositionProvider {
    val margin = with(LocalDensity.current) { 8.dp.roundToPx() }
    return remember(margin) {
        object : PopupPositionProvider {
            override fun calculatePosition(
                anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize,
            ): IntOffset {
                val centred = anchorBounds.left + (anchorBounds.width - popupContentSize.width) / 2
                val x = centred.coerceAtMost(windowSize.width - margin - popupContentSize.width).coerceAtLeast(margin)
                val below = anchorBounds.bottom + margin / 2
                val y = if (below + popupContentSize.height <= windowSize.height) below
                else (anchorBounds.top - popupContentSize.height - margin / 2).coerceAtLeast(0)
                return IntOffset(x, y)
            }
        }
    }
}

/** A control with its long-press tooltip: its name in bold, then what it does (design/layout.md, Tooltips). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Tip(name: String, does: String, content: @Composable () -> Unit) {
    TooltipBox(
        positionProvider = rememberInScreen(),
        tooltip = {
            PlainTooltip(maxWidth = 300.dp) {
                Column(Modifier.padding(vertical = 2.dp)) {
                    Text(name, fontWeight = FontWeight.Bold)
                    Text(does)
                }
            }
        },
        state = rememberTooltipState(),
    ) { content() }
}

// ---- the top bar

@Composable
private fun TopBar(jobs: Int, canSelect: Boolean, onSelect: () -> Unit, waiting: Int, paused: Boolean, canPause: Boolean, onPauseAll: () -> Unit, onResumeAll: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    Row(
        Modifier.fillMaxWidth().statusBarsPadding().heightIn(min = 56.dp).padding(start = 16.dp, end = 8.dp, top = 4.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(stringResource(R.string.queue_title), fontSize = 20.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface)
            if (jobs > 0) {
                var line = pluralStringResource(R.plurals.queue_jobs, jobs, jobs)
                if (waiting > 0) line = stringResource(R.string.queue_and, line, pluralStringResource(R.plurals.queue_wait, waiting, waiting))
                if (paused) line = stringResource(R.string.queue_paused_line, line)
                Text(line, fontSize = 14.sp, color = scheme.onSurfaceVariant)
            }
        }
        if (canSelect) {
            Tip(stringResource(R.string.bulk_queue_title), stringResource(R.string.bulk_queue_body)) {
                Box(
                    Modifier.size(48.dp).clip(RoundedCornerShape(24.dp)).clickable(role = Role.Button, onClick = onSelect),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(Icons.Outlined.Checklist, stringResource(R.string.bulk_queue_title))
                }
            }
            if (canPause) Spacer(Modifier.width(8.dp))
        }
        if (jobs > 0 && canPause) {
            val name = stringResource(if (paused) R.string.queue_resume_all else R.string.queue_pause_all)
            val does = stringResource(if (paused) R.string.queue_resume_all_tip else R.string.queue_pause_all_tip)
            Tip(name, does) {
                Button(
                    onClick = if (paused) onResumeAll else onPauseAll,
                    modifier = Modifier.heightIn(min = 48.dp).semantics { contentDescription = "$name: $does" },
                    colors = ButtonDefaults.buttonColors(containerColor = scheme.surfaceVariant, contentColor = scheme.onSurface),
                    contentPadding = PaddingValues(start = 12.dp, end = 16.dp),
                ) {
                    Icon(if (paused) Icons.Filled.PlayArrow else Icons.Filled.Pause, null, Modifier.size(22.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(name, fontSize = 16.sp, fontWeight = FontWeight.Bold)
                }
            }
        }
    }
}

// ---- sections and cards

@Composable
private fun SectionHead(section: QueueSection, count: Int, paused: Boolean) {
    val words = when (section) {
        QueueSection.WAITING_FOR_YOU -> R.string.queue_sec_waiting
        QueueSection.RUNNING -> if (paused) R.string.queue_sec_paused else R.string.queue_sec_running
        QueueSection.NEXT -> R.string.queue_sec_next
        QueueSection.DONE -> R.string.queue_sec_done
    }
    Text(
        stringResource(words, count), fontSize = 15.sp, fontWeight = FontWeight.Bold,
        color = if (section == QueueSection.WAITING_FOR_YOU) warnText() else MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = Modifier.padding(top = 16.dp, bottom = 8.dp).semantics { heading() },
    )
}

/** One job [34]: cover, title, artist and what it is, one state; Pick… or Open when it waits for the user. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Card(
    card: JobCard, file: AudioFile?, queuePaused: Boolean, covers: Covers, work: CoroutineContext, menuOpen: Boolean,
    onOpen: () -> Unit, onPause: () -> Unit, onResume: () -> Unit, onCancel: () -> Unit, onMove: () -> Unit,
) {
    val scheme = MaterialTheme.colorScheme
    var menu by remember { mutableStateOf(menuOpen) }
    val title = if (file != null) pluralStringResource(R.plurals.job_tracks, 1, 1) else card.title
    val second = file?.let { stringResource(R.string.queue_and, it.name, clock(it.lengthMs)) } ?: card.subtitle
    val state = card.stateLine(queuePaused)
    val failed = card.state is JobState.Failed
    val said = stringResource(R.string.queue_card_label, listOf(title, second.replace(" · ", ", ")).joinToString(", "), state)
    val shape = RoundedCornerShape(12.dp)
    Box(Modifier.padding(bottom = 8.dp)) {
        Row(
            Modifier.fillMaxWidth().clip(shape)
                .border(1.dp, if (card.waits) Remixer.colors.warn else scheme.outlineVariant, shape)
                // The long-pressed card is tinted while its menu is open, so the menu reads as its own.
                .background(if (menu) Remixer.colors.band else Color.Transparent)
                .combinedClickable(onClick = onOpen, onLongClick = { menu = true })
                .semantics { contentDescription = said }
                .padding(start = 12.dp, end = 12.dp, top = 12.dp, bottom = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Cover(card.coverUrl, covers, work)
            Column(Modifier.weight(1f).padding(start = 14.dp)) {
                Text(title, fontSize = 17.sp, lineHeight = 22.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface)
                Text(second, fontSize = 14.sp, lineHeight = 20.sp, color = scheme.onSurfaceVariant, modifier = Modifier.padding(top = 2.dp))
                Text(
                    state, fontSize = 14.sp, lineHeight = 20.sp, modifier = Modifier.padding(top = 2.dp),
                    fontWeight = if (card.waits) FontWeight.Bold else FontWeight.Normal,
                    color = if (card.waits || failed) warnText() else scheme.onSurface,
                )
                card.progress?.let { f ->
                    LinearProgressIndicator(
                        progress = { f }, color = Remixer.colors.link, trackColor = scheme.surfaceVariant,
                        gapSize = 0.dp, drawStopIndicator = {},
                        modifier = Modifier.fillMaxWidth().padding(top = 8.dp, end = 8.dp).height(4.dp),
                    )
                }
            }
            if (card.waits) {
                val pick = card.state.let { it is JobState.NeedsYourPick && it.reason is PickReason.Release }
                val word = stringResource(if (pick) R.string.queue_pick else R.string.queue_open)
                val label = stringResource(if (pick) R.string.queue_pick_label else R.string.queue_open_label, title)
                val does = stringResource(if (pick) R.string.queue_pick_does else R.string.queue_open_does)
                Tip(label, does) { OutlinedButton(
                    onClick = onOpen,
                    modifier = Modifier.padding(start = 8.dp).heightIn(min = 48.dp).semantics { contentDescription = label },
                    border = BorderStroke(1.dp, scheme.outlineVariant),
                    contentPadding = PaddingValues(horizontal = 16.dp),
                ) { Text(word, fontSize = 16.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface) } }
            } else if (card.state is JobState.Done) {
                Icon(Icons.Outlined.Check, null, Modifier.padding(start = 8.dp).size(26.dp), tint = Remixer.colors.ok)
            }
        }
        DropdownMenu(
            expanded = menu, onDismissRequest = { menu = false }, offset = DpOffset(72.dp, 4.dp),
            modifier = Modifier.widthIn(min = 200.dp),
            containerColor = scheme.surfaceContainerLow,
            border = BorderStroke(1.dp, scheme.outlineVariant),
            shadowElevation = 6.dp,
        ) {
            @Composable
            fun item(words: Int, icon: androidx.compose.ui.graphics.vector.ImageVector, then: () -> Unit) = DropdownMenuItem(
                text = { Text(stringResource(words), fontSize = 16.sp) },
                leadingIcon = { Icon(icon, contentDescription = null) },
                onClick = { menu = false; then() },
            )
            item(R.string.queue_menu_open, Icons.AutoMirrored.Outlined.OpenInNew, onOpen)
            if (card.finished) {
                item(R.string.queue_menu_remove, Icons.Outlined.Close, onCancel)
            } else {
                // While the whole queue is paused, Resume All is the one way on: a job's own Pause or Resume would show nothing.
                if (!queuePaused) {
                    if (card.paused) item(R.string.queue_menu_resume, Icons.Outlined.PlayArrow, onResume)
                    else item(R.string.queue_menu_pause, Icons.Outlined.Pause, onPause)
                }
                item(R.string.queue_menu_cancel, Icons.Outlined.Close, onCancel)
                if (file != null && card.kind == JobKind.TAG_TRACKS) item(R.string.queue_menu_move, Icons.AutoMirrored.Outlined.Login, onMove)
            }
        }
    }
}

/** The release's cover; a disc on the theme's light blue while it loads or has none; a note before a release is known. */
@Composable
private fun Cover(url: String?, covers: Covers, work: CoroutineContext) {
    val shape = RoundedCornerShape(8.dp)
    val image by produceState<ImageBitmap?>(null, url) {
        value = url?.let { u -> runCatching { withContext(work) { covers.load(u) } }.getOrNull() }
    }
    val img = image
    val mod = Modifier.size(56.dp).clip(shape)
    when {
        img != null -> Image(img, null, mod, contentScale = ContentScale.Crop)
        url != null -> {
            val line = MaterialTheme.colorScheme.onSurfaceVariant
            Box(mod.background(Remixer.colors.band)) {
                Canvas(Modifier.fillMaxSize()) {
                    val w = size.minDimension
                    val stroke = Stroke(width = maxOf(1.5f, w / 30f))
                    val mid = Offset(size.width / 2, size.height / 2)
                    drawCircle(line, radius = w * 0.30f, center = mid, style = stroke)
                    drawCircle(line, radius = w * 0.08f, center = mid, style = stroke)
                }
            }
        }
        else -> Box(mod.background(MaterialTheme.colorScheme.surfaceVariant), contentAlignment = Alignment.Center) {
            Icon(Icons.Outlined.MusicNote, null, Modifier.size(32.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

// ---- empty

@Composable
private fun Empty() {
    val scheme = MaterialTheme.colorScheme
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Box(Modifier.size(64.dp).background(scheme.surfaceVariant, RoundedCornerShape(16.dp)), contentAlignment = Alignment.Center) {
            Icon(Icons.AutoMirrored.Outlined.PlaylistPlay, null, Modifier.size(36.dp), tint = scheme.onSurfaceVariant)
        }
        Text(
            stringResource(R.string.queue_empty_title), fontSize = 20.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface,
            modifier = Modifier.padding(top = 20.dp),
        )
        Text(
            stringResource(R.string.queue_empty_body), fontSize = 14.sp, lineHeight = 21.sp, textAlign = TextAlign.Center,
            color = scheme.onSurfaceVariant, modifier = Modifier.padding(top = 8.dp).widthIn(max = 300.dp),
        )
        Spacer(Modifier.height(48.dp))
    }
}

// ---- Cancel Job… and Move to Album…

@Composable
private fun RemoveQuestion(title: String, onCancel: () -> Unit, onRemove: () -> Unit) {
    QueueQuestion(onDismiss = onCancel) {
        Column(
            Modifier.verticalScroll(rememberScrollState()).padding(24.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(stringResource(R.string.queue_remove_title, title), style = MaterialTheme.typography.titleLarge)
            Text(stringResource(R.string.queue_remove_only),
                modifier = Modifier.padding(vertical = 8.dp))
            val size = Modifier.fillMaxWidth().heightIn(min = 48.dp)
            TextButton(onClick = onCancel, modifier = size) { Text(stringResource(R.string.queue_cancel_no)) }
            Button(onClick = onRemove, modifier = size) {
                Text(stringResource(R.string.queue_menu_remove))
            }
        }
    }
}

/** Cancel Job…: the question near the top, Cancel first, Cancel Job filled (as on the job's own screen). */
@Composable
private fun CancelQuestion(title: String, onCancel: () -> Unit, onConfirm: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    Dialog(onDismissRequest = onCancel, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Box(
            Modifier.fillMaxSize().clickable(remember { MutableInteractionSource() }, null, onClick = onCancel),
            contentAlignment = Alignment.TopCenter,
        ) {
            Surface(
                shape = RoundedCornerShape(28.dp),
                color = scheme.surfaceContainerHigh,
                modifier = Modifier.padding(start = 24.dp, end = 24.dp, top = 120.dp).fillMaxWidth()
                    .clickable(remember { MutableInteractionSource() }, null) {},
            ) {
                Column(Modifier.padding(start = 24.dp, end = 24.dp, top = 24.dp, bottom = 20.dp)) {
                    Text(stringResource(R.string.queue_cancel_title, title), fontSize = 22.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface)
                    Spacer(Modifier.height(14.dp))
                    Text(stringResource(R.string.queue_cancel_body), fontSize = 15.sp, lineHeight = 22.sp, color = scheme.onSurfaceVariant)
                    Spacer(Modifier.height(20.dp))
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                        TextButton(onClick = onCancel, modifier = Modifier.heightIn(min = 48.dp)) {
                            Text(stringResource(R.string.queue_cancel_no), fontWeight = FontWeight.Bold)
                        }
                        Button(onClick = onConfirm, modifier = Modifier.heightIn(min = 48.dp)) {
                            Text(stringResource(R.string.queue_cancel_yes), fontWeight = FontWeight.Bold)
                        }
                    }
                }
            }
        }
    }
}

/** Move to Album… [37]: the file, the other albums that take tracks, and On its own (where it is now). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun MoveSheet(file: AudioFile, albums: List<JobCard>, onDismiss: () -> Unit, onMove: (JobCard) -> Unit) {
    val scheme = MaterialTheme.colorScheme
    var picked by remember { mutableStateOf<ULong?>(null) }
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = scheme.background,
    ) {
        Column(Modifier.fillMaxWidth().navigationBarsPadding().padding(start = 16.dp, end = 16.dp, bottom = 16.dp)) {
            Text(stringResource(R.string.queue_move_title), fontSize = 22.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface)
            Text(file.name, fontSize = 14.sp, color = scheme.onSurfaceVariant, modifier = Modifier.padding(top = 4.dp, bottom = 8.dp))
            @Composable
            fun Choice(selected: Boolean, name: String, line: String, onPick: () -> Unit) {
                Row(
                    Modifier.fillMaxWidth().heightIn(min = 56.dp).selectable(selected, role = Role.RadioButton, onClick = onPick),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    RadioButton(selected, null, Modifier.size(48.dp))
                    Column(Modifier.padding(start = 4.dp)) {
                        Text(name, fontSize = 16.sp, color = scheme.onSurface)
                        Text(line, fontSize = 13.sp, color = scheme.onSurfaceVariant)
                    }
                }
            }
            albums.forEach { a ->
                val (artist, what) = splitSubtitle(a.subtitle)
                Choice(picked == a.id, artist?.let { stringResource(R.string.queue_and, a.title, it) } ?: a.title, what) { picked = a.id }
            }
            Choice(picked == null, stringResource(R.string.queue_own), stringResource(R.string.queue_own_line)) { picked = null }
            Row(Modifier.fillMaxWidth().padding(top = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                TextButton(onClick = onDismiss, modifier = Modifier.heightIn(min = 48.dp)) {
                    Text(stringResource(R.string.queue_cancel_no), fontWeight = FontWeight.Bold)
                }
                Button(
                    onClick = { albums.firstOrNull { it.id == picked }?.let(onMove) },
                    enabled = picked != null, modifier = Modifier.heightIn(min = 48.dp),
                ) { Text(stringResource(R.string.queue_move), fontWeight = FontWeight.Bold) }
            }
        }
    }
}
