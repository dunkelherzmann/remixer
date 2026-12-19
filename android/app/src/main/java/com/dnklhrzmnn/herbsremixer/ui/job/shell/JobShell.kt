package com.dnklhrzmnn.herbsremixer.ui.job.shell

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.automirrored.outlined.HelpOutline
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.draw.scale
import androidx.compose.material.icons.outlined.Replay
import androidx.compose.material.icons.automirrored.outlined.FormatListBulleted
import androidx.compose.material.icons.outlined.Check
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.ContentCopy
import androidx.compose.material.icons.outlined.Description
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material.icons.outlined.MoreVert
import androidx.compose.material.icons.outlined.Pause
import androidx.compose.material.icons.outlined.PlayArrow
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.DialogProperties
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.theme.Remixer
import com.dnklhrzmnn.herbsremixer.ui.failureText
import com.dnklhrzmnn.herbsremixer.ui.job.tags.LyricsCount
import com.dnklhrzmnn.herbsremixer.ui.job.tags.lyricsLine

/** A job's steps (§10): Split (the waveform), Release (the candidates) and Tags (the tag preview). */
enum class JobStep { Split, Release, Tags }

/**
 * What the frame shows of a job: its title and the facts its state line is made of. [toCheck] counts the flagged
 * split points (a long file's line, and the amber dot on Split); [failed] is the cause and next step of a failed job.
 * [lyrics] counts the tracks whose lyrics aren't settled yet, which the Tags step's line says instead (lookup on).
 */
data class JobFrame(
    val title: String,
    val subtitle: String,
    val longFile: Boolean,
    val toCheck: Int,
    val paused: Boolean,
    val failed: String?,
    val canUndo: Boolean,
    val canRedo: Boolean,
    val tracklistOnly: Boolean,
    val hasRelease: Boolean = false,
    val lyrics: LyricsCount = LyricsCount(0, 0),
) {
    fun initialStep(cue: Boolean) =
        if (longFile && (cue || tracklistOnly)) JobStep.Split else JobStep.Release

    /** Release · Split · Tags for a long file, Release · Tags for tracks (design/layout.md). */
    fun steps(): List<JobStep> =
        if (longFile) listOf(JobStep.Release, JobStep.Split, JobStep.Tags) else listOf(JobStep.Release, JobStep.Tags)
}

/** What the frame's controls do; JobScreen does them on the backend, the tests record them. */
interface JobActions : ExportActions {
    fun back()
    fun undo()
    fun redo()
    fun pause()
    fun resume()
    fun cancel()
    fun tracklist(): String
    fun cue(): String
    fun setTracklistOnly(on: Boolean)
    /** Edit Tags for this job's songs (design/manual-tagging/layout.md, Android 1). */
    fun editTags() {}
    /** Search MusicBrainz for this job's songs (layout.md, Android 1 and 11). */
    fun searchMusicBrainz() {}
}

/** The mounted release picker may need a decision before leaving via Next or a step label. */
internal class ReleaseAdvance {
    var beforeLeaving: ((needsRelease: Boolean, go: () -> Unit) -> Unit)? = null
}

internal val LocalReleaseAdvance = staticCompositionLocalOf<ReleaseAdvance?> { null }

private enum class Open { None, CancelQuestion, Help, Tracklist, Cue }

/**
 * A job's full screen (§10, design/layout.md): the top bar (←, title and state line, Undo and Redo on the Split
 * step, ⋮), the step switch, and the step's own screen from [content]. ⋮ holds Edit Tags, Export Tracklist… and Export Cue
 * Sheet… (long files), Pause or Resume This Job, Cancel Job… (asks first) and Help.
 */
@Composable
fun JobShell(
    frame: JobFrame,
    step: JobStep,
    onStep: (JobStep) -> Unit,
    actions: JobActions,
    content: @Composable (JobStep) -> Unit,
) {
    var open by rememberSaveable { mutableStateOf(Open.None) }
    val steps = frame.steps()
    val at = if (step in steps) step else steps.first()
    val release = remember { ReleaseAdvance() }
    var prompt by remember(at, frame.hasRelease, frame.tracklistOnly) { mutableStateOf(false) }
    fun go(target: JobStep) {
        if (target == at) return
        val guard = release.beforeLeaving
        if (at == JobStep.Release && guard != null) {
            guard(target == JobStep.Tags && !(frame.longFile && frame.tracklistOnly)) { onStep(target) }
        } else if (at == JobStep.Split && target == JobStep.Tags && !frame.tracklistOnly && !frame.hasRelease) {
            prompt = true
        } else onStep(target)
    }
    // A Surface, so the bar's icons take onSurface (light on the dark theme) rather than black.
    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Column(Modifier.fillMaxSize()) {
            TopBar(frame, at, actions) { open = it }
            StepSwitch(steps, at, frame.toCheck > 0, ::go)
            val index = steps.indexOf(at)
            // Next ends on the step switch's 16 dp margin; Previous, a text button, keeps 12 so its word lines up.
            Row(Modifier.fillMaxWidth().padding(start = 12.dp, end = 16.dp).padding(top = 8.dp).heightIn(min = 48.dp),
                horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                TextButton(modifier = Modifier.heightIn(min = 48.dp), onClick = { if (index == 0) actions.back() else onStep(steps[index - 1]) }) {
                    Text(stringResource(if (index == 0) R.string.nav_queue else R.string.job_previous))
                }
                Text(stringResource(R.string.job_progress, index + 1, steps.size))
                if (index < steps.lastIndex) {
                    val next = steps[index + 1]
                    Button(modifier = Modifier.heightIn(min = 48.dp), onClick = { go(next) }) {
                        Text(stringResource(if (next == JobStep.Split) R.string.job_next_split else R.string.job_next_tags))
                    }
                } else {
                    Spacer(Modifier.width(64.dp))
                }
            }
            if (prompt) {
                TextButton(onClick = { go(JobStep.Release) }, modifier = Modifier.padding(vertical = 8.dp).fillMaxWidth().heightIn(min = 48.dp)) {
                    Text(stringResource(R.string.tags_no_release))
                }
            }
            CompositionLocalProvider(LocalReleaseAdvance provides release) {
                Box(Modifier.weight(1f).fillMaxWidth()) { content(at) }
            }
        }
    }
    when (open) {
        Open.None -> Unit
        Open.CancelQuestion -> CancelQuestion(frame.title, onCancel = { open = Open.None }) {
            open = Open.None
            actions.cancel()
        }
        Open.Help -> HelpDialog { open = Open.None }
        Open.Tracklist, Open.Cue -> {
            val tracklist = open == Open.Tracklist
            ExportSheet(
                tracklist, frame.title, { if (tracklist) actions.tracklist() else actions.cue() }, actions,
                tracklistOnly = frame.tracklistOnly, onTracklistOnly = actions::setTracklistOnly,
            ) { open = Open.None }
        }
    }
}

/**
 * The line under the title, the same on every step: the split points to check, the tracks, or why it stopped. On the
 * Tags step, while any track's lyrics are unsettled, it counts them instead (design/lyrics/layout.md, Android row 10).
 */
@Composable
private fun JobFrame.line(step: JobStep): String {
    failed?.let { return it }
    if (step == JobStep.Tags && lyrics.any) return lyricsLine(lyrics)
    val base = when {
        !longFile -> subtitle
        toCheck > 0 -> pluralStringResource(R.plurals.job_to_check, toCheck, toCheck)
        else -> stringResource(R.string.job_all_checked)
    }
    return if (paused) stringResource(R.string.job_paused_line, base) else base
}

/**
 * Places a tooltip under its control and inside the screen, 8 dp from either edge: the ← at the screen's edge would
 * otherwise push a centred tooltip half off it (design/top-tooltips.png starts it at the left margin).
 */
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

@Composable
private fun BarIcon(icon: ImageVector, name: String, does: String, enabled: Boolean = true, mirror: Boolean = false, onClick: () -> Unit) {
    Tip(name, does) {
        IconButton(onClick = onClick, enabled = enabled, modifier = Modifier.size(48.dp)) {
            Icon(icon, contentDescription = stringResource(R.string.job_label, name, does),
                modifier = if (mirror) Modifier.scale(-1f, 1f) else Modifier)
        }
    }
}

@Composable
private fun TopBar(frame: JobFrame, step: JobStep, actions: JobActions, show: (Open) -> Unit) {
    val scheme = MaterialTheme.colorScheme
    Row(
        Modifier.fillMaxWidth().statusBarsPadding().heightIn(min = 56.dp).padding(horizontal = 4.dp, vertical = 4.dp),
        // Top, not centred: when large text wraps the line under the title, ← and the actions stay by the title.
        verticalAlignment = Alignment.Top,
    ) {
        BarIcon(Icons.AutoMirrored.Outlined.ArrowBack, stringResource(R.string.job_back), stringResource(R.string.job_back_tip)) {
            actions.back()
        }
        Column(Modifier.weight(1f).padding(start = 4.dp)) {
            Text(
                frame.title, fontSize = 20.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface,
                maxLines = 1, overflow = TextOverflow.Ellipsis,
            )
            Text(
                frame.line(step), fontSize = 14.sp, lineHeight = 18.sp, color = scheme.onSurfaceVariant,
                maxLines = 2, overflow = TextOverflow.Ellipsis,
            )
        }
        if (step == JobStep.Split) {
            val undo = stringResource(R.string.job_undo)
            val redo = stringResource(R.string.job_redo)
            BarIcon(
                Icons.Outlined.Replay, undo,
                stringResource(if (frame.canUndo) R.string.job_undo_tip else R.string.job_undo_none), frame.canUndo,
            ) { actions.undo() }
            Spacer(Modifier.width(8.dp))
            BarIcon(
                Icons.Outlined.Replay, redo,
                stringResource(if (frame.canRedo) R.string.job_redo_tip else R.string.job_redo_none), frame.canRedo, mirror = true,
            ) { actions.redo() }
            Spacer(Modifier.width(8.dp))
        }
        var menu by remember { mutableStateOf(false) }
        Box {
            BarIcon(Icons.Outlined.MoreVert, stringResource(R.string.job_menu), stringResource(R.string.job_menu_tip)) {
                menu = true
            }
            JobMenu(menu, frame, onDismiss = { menu = false }) { what ->
                menu = false
                when (what) {
                    Item.EditTags -> actions.editTags()
                    Item.Search -> actions.searchMusicBrainz()
                    Item.Tracklist -> show(Open.Tracklist)
                    Item.Cue -> show(Open.Cue)
                    Item.Pause -> if (frame.paused) actions.resume() else actions.pause()
                    Item.Cancel -> show(Open.CancelQuestion)
                    Item.Help -> show(Open.Help)
                }
            }
        }
    }
}

private enum class Item { EditTags, Search, Tracklist, Cue, Pause, Cancel, Help }

/** ⋮ on a job's screen [18]: what acts on this job only. */
@Composable
private fun JobMenu(expanded: Boolean, frame: JobFrame, onDismiss: () -> Unit, pick: (Item) -> Unit) {
    DropdownMenu(
        expanded = expanded, onDismissRequest = onDismiss, modifier = Modifier.widthIn(min = 220.dp),
        containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
        shadowElevation = 6.dp,
    ) {
        @Composable
        fun row(item: Item, icon: ImageVector, words: Int) = DropdownMenuItem(
            text = { Text(stringResource(words), fontSize = 16.sp) },
            leadingIcon = { Icon(icon, contentDescription = null) },
            onClick = { pick(item) },
        )
        row(Item.EditTags, Icons.Outlined.Edit, R.string.manual_title)
        row(Item.Search, Icons.Outlined.Search, R.string.manual_search)
        HorizontalDivider()
        if (frame.longFile) {
            row(Item.Tracklist, Icons.AutoMirrored.Outlined.FormatListBulleted, R.string.job_export_tracklist)
            row(Item.Cue, Icons.Outlined.Description, R.string.job_export_cue)
            HorizontalDivider()
        }
        if (frame.paused) row(Item.Pause, Icons.Outlined.PlayArrow, R.string.job_resume)
        else row(Item.Pause, Icons.Outlined.Pause, R.string.job_pause)
        row(Item.Cancel, Icons.Outlined.Close, R.string.job_cancel_job_dots)
        HorizontalDivider()
        row(Item.Help, Icons.AutoMirrored.Outlined.HelpOutline, R.string.job_help)
    }
}

/**
 * The step switch [11] under the top bar: a 40 dp outlined pill split into the steps, the selected one tinted with ✓
 * and bold, an amber dot on Split while a split point is flagged. Each step is touched over 48 dp (4 above and below
 * the outline), which Material's SegmentedButton doesn't allow, hence drawn here.
 */
@Composable
private fun StepSwitch(steps: List<JobStep>, at: JobStep, flagged: Boolean, onStep: (JobStep) -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val pill = RoundedCornerShape(50)
    Box(Modifier.fillMaxWidth().padding(horizontal = 16.dp).heightIn(min = 48.dp), contentAlignment = Alignment.Center) {
        Box(Modifier.fillMaxWidth().heightIn(min = 40.dp).border(1.dp, scheme.outline, pill))
        Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).selectableGroup()) {
            steps.forEachIndexed { i, s ->
                val name = stringResource(
                    when (s) {
                        JobStep.Split -> R.string.job_step_split
                        JobStep.Release -> R.string.job_step_release
                        JobStep.Tags -> R.string.job_step_tags
                    },
                )
                val label = if (s == JobStep.Split && flagged) stringResource(R.string.job_step_split_flagged)
                else stringResource(R.string.job_step_label, name)
                val selected = s == at
                val shape = when (i) {
                    0 -> RoundedCornerShape(topStartPercent = 50, bottomStartPercent = 50)
                    steps.lastIndex -> RoundedCornerShape(topEndPercent = 50, bottomEndPercent = 50)
                    else -> RoundedCornerShape(0)
                }
                Box(
                    Modifier.weight(1f).heightIn(min = 48.dp)
                        .selectable(selected, role = Role.RadioButton) { onStep(s) }
                        .semantics { contentDescription = label },
                    contentAlignment = Alignment.Center,
                ) {
                    Row(
                        Modifier.fillMaxWidth().heightIn(min = 40.dp).padding(vertical = 0.5.dp)
                            .then(if (selected) Modifier.background(scheme.secondaryContainer, shape) else Modifier),
                        horizontalArrangement = Arrangement.Center,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        if (selected) {
                            Icon(Icons.Outlined.Check, null, Modifier.size(18.dp), tint = scheme.onSecondaryContainer)
                            Spacer(Modifier.width(6.dp))
                        }
                        Text(
                            name, fontSize = 15.sp, fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal,
                            color = if (selected) scheme.onSecondaryContainer else scheme.onSurface,
                        )
                        if (s == JobStep.Split && flagged) {
                            Spacer(Modifier.width(5.dp))
                            Box(Modifier.padding(bottom = 8.dp).size(7.dp).background(Remixer.colors.warn, CircleShape))
                        }
                    }
                    if (i > 0) {
                        Box(Modifier.align(Alignment.CenterStart).width(1.dp).height(40.dp).background(scheme.outline))
                    }
                }
            }
        }
    }
}

/** A dialog near the top of the screen (design/layout.md, Dialogs), its buttons at the right, Cancel first. */
@Composable
private fun TopDialog(onDismiss: () -> Unit, title: String, body: String, buttons: @Composable () -> Unit) {
    Dialog(onDismissRequest = onDismiss, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Box(
            Modifier.fillMaxSize().clickable(remember { MutableInteractionSource() }, null, onClick = onDismiss),
            contentAlignment = Alignment.TopCenter,
        ) {
            Surface(
                shape = RoundedCornerShape(28.dp),
                color = MaterialTheme.colorScheme.surfaceContainerHigh,
                modifier = Modifier.padding(start = 24.dp, end = 24.dp, top = 120.dp).fillMaxWidth()
                    .clickable(remember { MutableInteractionSource() }, null) {},
            ) {
                Column(Modifier.padding(start = 24.dp, end = 24.dp, top = 24.dp, bottom = 20.dp)) {
                    Text(title, fontSize = 22.sp, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurface)
                    Spacer(Modifier.height(14.dp))
                    Text(body, fontSize = 15.sp, lineHeight = 22.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Spacer(Modifier.height(20.dp))
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                        buttons()
                    }
                }
            }
        }
    }
}

/** Cancel Job…: the question first (Cancel first, Cancel Job filled). */
@Composable
private fun CancelQuestion(title: String, onCancel: () -> Unit, onConfirm: () -> Unit) {
    TopDialog(onCancel, stringResource(R.string.job_cancel_title, title), stringResource(R.string.job_cancel_body)) {
        TextButton(onClick = onCancel, modifier = Modifier.heightIn(min = 48.dp)) { Text(stringResource(R.string.job_cancel), fontWeight = FontWeight.Bold) }
        Button(onClick = onConfirm, modifier = Modifier.heightIn(min = 48.dp)) { Text(stringResource(R.string.job_cancel_job), fontWeight = FontWeight.Bold) }
    }
}

/** Help: what a job's steps do, one Close. */
@Composable
private fun HelpDialog(onClose: () -> Unit) {
    TopDialog(onClose, stringResource(R.string.job_help_title), stringResource(R.string.job_help_body)) {
        TextButton(onClick = onClose, modifier = Modifier.heightIn(min = 48.dp)) { Text(stringResource(R.string.job_close), fontWeight = FontWeight.Bold) }
    }
}

/** A file name from the job's title: characters Files refuses become spaces. */
internal fun fileName(title: String, ext: String): String =
    title.replace(Regex("[\\\\/:*?\"<>|]"), " ").trim().ifEmpty { "Job" } + ext

/** The sheet's buttons: three side by side on a 360 dp phone. */
private val Tight = PaddingValues(horizontal = 14.dp)

/** The lines the sheet shows before "… N more". */
private const val SHOWN = 8

/**
 * ⋮ ▸ Export Tracklist… or Export Cue Sheet… [38] (design/sheets.png), and History's Export Cue Sheet…: the file's
 * name (from [jobTitle]) and what it holds, its first lines, Tracklist only (tracklists), then Copy, Share… and Save
 * to Files…. [make] gives the text.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun ExportSheet(
    tracklist: Boolean,
    jobTitle: String,
    make: () -> String,
    actions: ExportActions,
    tracklistOnly: Boolean = false,
    onTracklistOnly: (Boolean) -> Unit = {},
    onDismiss: () -> Unit,
) {
    val scheme = MaterialTheme.colorScheme
    val made = remember(tracklist) { runCatching { make() } }
    val text = made.getOrDefault("")
    val ok = made.isSuccess
    val lines = text.trimEnd('\n').lines().filter { it.isNotEmpty() }
    val name = fileName(jobTitle, if (tracklist) ".txt" else ".cue")
    val title = stringResource(if (tracklist) R.string.job_tracklist_title else R.string.job_cue_title)
    val what = if (tracklist) {
        val n = pluralStringResource(R.plurals.job_lines, lines.size, lines.size)
        if (lines.any { it.endsWith(" Unknown") }) stringResource(R.string.job_tracklist_unknown, name, n)
        else stringResource(R.string.job_two, name, n)
    } else {
        val tracks = lines.count { it.trimStart().startsWith("TRACK ") }
        stringResource(R.string.job_two, name, pluralStringResource(R.plurals.job_tracks, tracks, tracks))
    }
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = scheme.surfaceContainerLow,
    ) {
        Column(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, bottom = 16.dp)) {
            Text(title, fontSize = 22.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface, modifier = Modifier.padding(horizontal = 8.dp))
            Text(what, fontSize = 13.sp, lineHeight = 18.sp, color = scheme.onSurfaceVariant, modifier = Modifier.padding(start = 8.dp, end = 8.dp, top = 4.dp, bottom = 14.dp))
            Surface(
                shape = RoundedCornerShape(8.dp), color = scheme.surfaceContainerHighest.copy(alpha = 0.5f),
                border = BorderStroke(1.dp, scheme.outlineVariant), modifier = Modifier.fillMaxWidth(),
            ) {
                Column(Modifier.padding(horizontal = 12.dp, vertical = 10.dp)) {
                    lines.take(SHOWN).forEach { ln ->
                        Text(
                            ln, fontSize = 14.sp, lineHeight = 24.sp,
                            color = if (tracklist && ln.endsWith(" Unknown")) scheme.onSurfaceVariant else scheme.onSurface,
                        )
                    }
                    if (!ok) {
                        val why = made.exceptionOrNull()?.let { failureText(it, LocalContext.current.resources) }.orEmpty()
                        Text(stringResource(R.string.job_export_failed, why), fontSize = 14.sp, color = scheme.error)
                    }
                    if (lines.size > SHOWN) {
                        Text(stringResource(R.string.job_more, lines.size - SHOWN), fontSize = 13.sp, lineHeight = 24.sp, color = scheme.onSurfaceVariant)
                    }
                }
            }
            if (tracklist) {
                val only = stringResource(R.string.job_tracklist_only)
                Row(
                    Modifier.fillMaxWidth().padding(top = 8.dp).height(52.dp)
                        .toggleable(tracklistOnly, role = Role.Switch) { onTracklistOnly(it) }
                        .padding(horizontal = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(only, fontSize = 15.sp, color = scheme.onSurface, modifier = Modifier.weight(1f))
                    Switch(checked = tracklistOnly, onCheckedChange = null)
                }
            } else {
                Spacer(Modifier.height(16.dp))
            }
            val copy = @Composable { m: Modifier ->
                OutlinedButton(onClick = { actions.copy(text) }, m.height(48.dp), enabled = ok, contentPadding = Tight) {
                    Icon(Icons.Outlined.ContentCopy, null, Modifier.size(18.dp)); Spacer(Modifier.width(6.dp))
                    Text(stringResource(R.string.job_copy), fontWeight = FontWeight.Bold)
                }
            }
            val share = @Composable { m: Modifier ->
                OutlinedButton(onClick = { actions.share(name, text) }, m.height(48.dp), enabled = ok, contentPadding = Tight) {
                    Icon(Icons.Outlined.Share, null, Modifier.size(18.dp)); Spacer(Modifier.width(6.dp))
                    Text(stringResource(R.string.job_share), fontWeight = FontWeight.Bold)
                }
            }
            val save = @Composable { m: Modifier ->
                Button(onClick = { actions.saveToFiles(name, text) }, m.height(48.dp), enabled = ok, contentPadding = Tight) {
                    Icon(Icons.Outlined.Folder, null, Modifier.size(18.dp)); Spacer(Modifier.width(6.dp))
                    Text(stringResource(R.string.job_save), fontWeight = FontWeight.Bold, maxLines = 1)
                }
            }
            // The filled button takes the rest of the row (design/layout.md, Sizes); with large text the three
            // don't fit on one row, so Copy and Share… share one and Save to Files… gets its own.
            if (LocalDensity.current.fontScale <= 1.15f) {
                Row(Modifier.fillMaxWidth().padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    copy(Modifier); share(Modifier); save(Modifier.weight(1f))
                }
            } else {
                Column(Modifier.fillMaxWidth().padding(top = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        copy(Modifier.weight(1f)); share(Modifier.weight(1f))
                    }
                    save(Modifier.fillMaxWidth())
                }
            }
        }
    }
}
