package com.dnklhrzmnn.herbsremixer.ui.job.split

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowLeft
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Stop
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material.icons.outlined.GraphicEq
import androidx.compose.material.icons.outlined.Tune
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
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.Slider
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PointMode
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalViewConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.core.BackendException
import com.dnklhrzmnn.herbsremixer.core.SplitView
import com.dnklhrzmnn.herbsremixer.core.Waveform
import com.dnklhrzmnn.herbsremixer.theme.Remixer
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.coroutines.CoroutineContext
import kotlin.coroutines.EmptyCoroutineContext
import kotlin.math.abs
import kotlin.math.roundToInt

/** What the strip is centred on: a split point (by its place in the list) or a place the user tapped. */
private sealed interface Focus {
    data class Point(val index: Int) : Focus
    data class Place(val ms: Long) : Focus
}

/** The steps the ticks under the strip may take: the smallest that gives four or fewer gaps. */
private val TICK_STEPS = longArrayOf(1_000, 2_000, 3_000, 5_000, 10_000, 15_000, 30_000, 60_000)

/**
 * The Split step (§4, design/waveform.png, layout.md [12–21]): the whole file with its numbered split points, the
 * zoomed strip around the selected one, the split point line with ‹ ›, −0.1 s, Play and +0.1 s, the track rows and
 * the split tools at the foot. It changes the split points through [source] and plays through [previewer]; [reads]
 * goes up when the backend reports a change to the job (the frame's Undo, say), and the step reads it again.
 * [work] runs the slow calls (the waveform's peaks, Detect Silence); the tests run them in place. The start-state
 * parameters open a menu, the sheet or a tooltip for a picture without a touch.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SplitEditor(
    source: SplitSource,
    previewer: Previewer,
    reads: Int = 0,
    work: CoroutineContext = EmptyCoroutineContext,
    menuOpen: Boolean = false,
    detectOpen: Boolean = false,
    firstRow: Int = 0,
    tipForRow: Int? = null,
) {
    var view by remember { mutableStateOf(runCatching { source.split() }) }
    val v = view.getOrElse { e ->
        Box(Modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
            Text(stringResource(R.string.split_cant_read, says(e, LocalContext.current.resources)), color = MaterialTheme.colorScheme.error)
        }
        return
    }
    val first = remember { v.points.indexOfFirst { it.check }.let { if (it >= 0) it else 0 } }
    var focus by remember { mutableStateOf<Focus>(if (v.points.isEmpty()) Focus.Place(firstPlayhead(v)) else Focus.Point(first)) }
    var place by remember { mutableLongStateOf(firstPlayhead(v)) }
    // Until the user taps a place, Add Split Point adds in the middle of the longest track as it is now.
    var placed by remember { mutableStateOf(false) }
    var span by remember { mutableLongStateOf(STRIP_MS) }
    var center by remember { mutableLongStateOf(focusMs(v, focus, place)) }
    var dragAt by remember { mutableStateOf<Long?>(null) }
    var playing by remember { mutableStateOf<Long?>(null) }
    var menu by remember { mutableStateOf(menuOpen) }
    var detect by remember { mutableStateOf(detectOpen) }
    val notes = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()
    val rowsState = rememberLazyListState(initialFirstVisibleItemIndex = firstRow)

    val sel = (focus as? Focus.Point)?.index?.takeIf { it in v.points.indices }
    val selPoint = sel?.let { v.points[it] }
    // A change from elsewhere (the frame's Undo and Redo): read again, keeping the selection on the same split point.
    LaunchedEffect(reads) {
        if (reads == 0) return@LaunchedEffect
        val nv = runCatching { source.split() }
        // Not the step's own change (that view is shown already): a note's Undo would now undo something else.
        if (nv.getOrNull() != view.getOrNull()) notes.currentSnackbarData?.dismiss()
        view = nv
        val now = nv.getOrNull() ?: return@LaunchedEffect
        if (focus is Focus.Point) {
            val i = keepSelection(now, selPoint?.id, sel ?: 0)
            focus = if (i >= 0) Focus.Point(i) else Focus.Place(place)
            center = focusMs(now, focus, place)
        }
    }
    val res = LocalContext.current.resources
    val undoWord = stringResource(R.string.split_undo)
    val cantPlay = stringResource(R.string.split_cant_play)

    fun select(f: Focus, on: SplitView = v) {
        focus = f
        // The playhead shows only while a place is selected: Add Split Point uses it only then.
        if (f is Focus.Place) { place = f.ms; placed = true } else placed = false
        center = focusMs(on, f, place)
    }

    /** Takes a change's new view, keeps the selection on its point, and says what happened with Undo beside it. */
    fun apply(
        selectId: ULong?, note: ((SplitView) -> String?)?,
        pick: (SplitView) -> Int = { nv -> keepSelection(nv, selectId, sel ?: 0) },
        undoSteps: () -> Int = { 1 },
        change: () -> SplitView,
    ) {
        val before = v
        val r = runCatching(change)
        r.onSuccess { nv ->
            // A note's Undo names the change it follows: any later change takes the note away.
            notes.currentSnackbarData?.dismiss()
            view = Result.success(nv)
            val i = pick(nv)
            select(if (i >= 0) Focus.Point(i) else Focus.Place(place), nv)
            val text = note?.invoke(nv)
            if (text != null) scope.launch {
                notes.currentSnackbarData?.dismiss()
                val res = notes.showSnackbar(text, actionLabel = undoWord, duration = SnackbarDuration.Short)
                // Only while nothing has changed since: otherwise it would take back a different change.
                if (res == SnackbarResult.ActionPerformed) runCatching {
                    var u = source.split()
                    if (u == nv) repeat(undoSteps()) { u = source.undo() }
                    u
                }.onSuccess { u ->
                    view = Result.success(u)
                    val j = keepSelection(u, selectId, sel ?: 0)
                    select(if (j >= 0) Focus.Point(j) else Focus.Place(place), u)
                }
            }
        }
        r.onFailure { e ->
            view = Result.success(before)
            scope.launch {
                notes.currentSnackbarData?.dismiss()
                notes.showSnackbar(says(e, res), duration = SnackbarDuration.Short)
            }
        }
    }

    fun preview() {
        if (playing != null) { previewer.stop(); return }
        val at = dragAt ?: focusMs(v, focus, place)
        val from = (at - PREVIEW_MS).coerceAtLeast(0)
        val to = (at + PREVIEW_MS).coerceAtMost(v.lengthMs.toLong())
        playing = from
        previewer.play(from, to, at = { playing = it }) { failed ->
            playing = null
            if (failed) scope.launch { notes.showSnackbar(cantPlay, duration = SnackbarDuration.Short) }
        }
    }


    val ops = object : PointOps {
        override fun previewIt() = preview()
        override fun snap() {
            val p = selPoint ?: return
            val n = (sel ?: 0) + 1
            apply(p.id, { nv ->
                val now = nv.points.firstOrNull { it.id == p.id } ?: return@apply null
                val moved = (abs(now.atMs.toLong() - p.atMs.toLong()) + 50) / 100
                res.getString(R.string.split_snapped, n, "%d%s%d".format(moved / 10, decimal(res), moved % 10))
            }) { source.snap(p.id) }
        }
        override fun remove() {
            val p = selPoint ?: return
            val n = (sel ?: 0) + 1
            apply(null, { res.getString(R.string.split_removed, n) }) { source.remove(p.id) }
        }
        override fun side() {
            val p = selPoint ?: return
            val n = (sel ?: 0) + 1
            val on = !p.startsSide
            apply(p.id, { res.getString(if (on) R.string.split_side_on else R.string.split_side_off, n) }) {
                source.sideStart(p.id, on)
            }
        }
    }

    Column(Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
            Spacer(Modifier.height(10.dp))
            Overview(v, source, work, sel, dragAt, center, span, onTap = { t ->
                val near = nearestIndex(v, t)
                select(if (near != null) Focus.Point(near) else Focus.Place(t))
            }, onLong = { t ->
                nearestIndex(v, t)?.let { select(Focus.Point(it)); menu = true }
            })
            Box {
                Strip(
                    v, source, work, sel, dragAt, center, span, playing, place.takeIf { focus is Focus.Place },
                    onTap = { t, reach ->
                        val p = nearest(v.points, t, reach)
                        select(if (p != null) Focus.Point(v.points.indexOf(p)) else Focus.Place(t))
                    },
                    onLong = { t, reach ->
                        nearest(v.points, t, reach)?.let { select(Focus.Point(v.points.indexOf(it))); menu = true }
                    },
                    onDrag = { dragAt = it?.let { t -> nudge(t, 0, v.lengthMs.toLong()) } },
                    onDrop = { t -> selPoint?.let { p -> apply(p.id, null) { source.move(p.id, nudge(t, 0, v.lengthMs.toLong())) } }; dragAt = null },
                    onPan = { d -> center = (center + d).coerceIn(0, v.lengthMs.toLong()) },
                    onZoom = { f -> span = zoom(span, f) },
                    onCheck = { selPoint?.let { p -> apply(p.id, { res.getString(R.string.split_checked, (sel ?: 0) + 1) }) { source.checked(p.id) } } },
                )
                PointMenu(menu && selPoint != null, selPoint?.startsSide == true, ops) { menu = false }
            }
            PointLine(v, focus, sel, dragAt, place,
                onPrev = { prevPoint(v, focus, place)?.let { select(Focus.Point(it)) } },
                onNext = { nextPoint(v, focus, place)?.let { select(Focus.Point(it)) } })
            NudgeRow(selPoint != null, playing != null,
                onMinus = { selPoint?.let { p -> apply(p.id, null) { source.move(p.id, nudge(p.atMs.toLong(), -NUDGE_MS, v.lengthMs.toLong())) } } },
                onPlay = { preview() },
                onPlus = { selPoint?.let { p -> apply(p.id, null) { source.move(p.id, nudge(p.atMs.toLong(), NUDGE_MS, v.lengthMs.toLong())) } } })
            Spacer(Modifier.height(8.dp))
        }
        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
        Box(Modifier.weight(1f).fillMaxWidth()) {
            TrackRows(v, rowsState, tipForRow) { i -> if (v.points.isNotEmpty()) select(Focus.Point((i - 1).coerceIn(0, v.points.size - 1))) }
            // Snackbar keeps a 12 dp margin of its own: the note rests just above the tools.
            SnackbarHost(notes, Modifier.align(Alignment.BottomCenter).padding(bottom = 0.dp)) { d ->
                Snackbar(
                    modifier = Modifier.padding(start = 12.dp, end = 12.dp, bottom = 2.dp),
                    shape = RoundedCornerShape(12.dp),
                    action = d.visuals.actionLabel?.let { label ->
                        { TextButton({ d.performAction() }) { Text(label, color = Remixer.colors.snackbarAction, fontWeight = FontWeight.Bold) } }
                    },
                ) { Text(d.visuals.message) }
            }
        }
        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
        Tools(
            point = sel?.let { it + 1 },
            onAdd = {
                val at = if (placed) place else firstPlayhead(v)
                placed = false
                // The new point is selected: the one now nearest the playhead.
                apply(null, { res.getString(R.string.split_added, clock(at)) }, pick = { nv ->
                    nearest(nv.points, at, Long.MAX_VALUE)?.let { nv.points.indexOf(it) } ?: -1
                }) { source.add(at) }
            },
            onRemove = { ops.remove() },
            onSnap = { ops.snap() },
            onDetect = { detect = true },
        )
    }

    if (detect) {
        val defaults = remember(source) { runCatching { source.silenceDefaults() }.getOrDefault(-50 to 1_500L) }
        DetectSheet(v, defaults, onClose = { detect = false }) { db, ms, tracks ->
            detect = false
            scope.launch {
                val r = runCatching { withContext(work) { source.detect(db, ms, tracks) } }
                apply(
                    null, { nv -> res.getQuantityString(R.plurals.split_detected, nv.points.size, nv.points.size) },
                    undoSteps = { r.getOrNull()?.steps ?: 0 },
                ) { r.getOrThrow().view }
            }
        }
    }
}

/** What a refusal says: the backend's reason, not the binding's "reason=…". */
internal fun says(e: Throwable, res: android.content.res.Resources): String = when (e) {
    is BackendException.Invalid -> e.reason
    is BackendException.Io -> e.reason
    is BackendException.NotFound -> res.getString(R.string.split_gone)
    is BackendException.SplitPointsToCheck -> res.getQuantityString(R.plurals.split_to_check, e.count.toInt(), e.count.toInt())
    else -> e.message ?: e.toString()
}

/** The decimal mark of the screen's language ("1.2 s", "1,2 s"). */
private fun decimal(res: android.content.res.Resources): String =
    java.text.DecimalFormatSymbols.getInstance(res.configuration.locales[0]).decimalSeparator.toString()

private interface PointOps {
    fun previewIt()
    fun snap()
    fun remove()
    fun side()
}

private fun focusMs(v: SplitView, f: Focus, place: Long): Long = when (f) {
    is Focus.Point -> v.points.getOrNull(f.index)?.atMs?.toLong() ?: place
    is Focus.Place -> f.ms
}

private fun nearestIndex(v: SplitView, t: Long): Int? {
    val reach = (v.lengthMs.toLong() / 40).coerceAtLeast(1)
    return nearest(v.points, t, reach)?.let { v.points.indexOf(it) }
}

private fun prevPoint(v: SplitView, f: Focus, place: Long): Int? = when (f) {
    is Focus.Point -> (f.index - 1).takeIf { it >= 0 }
    is Focus.Place -> v.points.indexOfLast { it.atMs.toLong() < place }.takeIf { it >= 0 }
}

private fun nextPoint(v: SplitView, f: Focus, place: Long): Int? = when (f) {
    is Focus.Point -> (f.index + 1).takeIf { it < v.points.size }
    is Focus.Place -> v.points.indexOfFirst { it.atMs.toLong() > place }.takeIf { it >= 0 }
}

// ---- the whole file

@Composable
private fun Overview(
    v: SplitView, source: SplitSource, work: CoroutineContext, sel: Int?, dragAt: Long?, center: Long, span: Long,
    onTap: (Long) -> Unit, onLong: (Long) -> Unit,
) {
    val scheme = MaterialTheme.colorScheme
    val rc = Remixer.colors
    val len = v.lengthMs.toLong().coerceAtLeast(1)
    val label = stringResource(R.string.split_overview_label, length(len), v.points.size)
    val tip = stringResource(R.string.split_overview_tip)
    Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp)) {
        Text(stringResource(R.string.split_whole_file), style = MaterialTheme.typography.bodySmall.copy(fontSize = 13.sp), color = scheme.onSurfaceVariant, modifier = Modifier.weight(1f))
        Text(length(len), style = MaterialTheme.typography.bodySmall.copy(fontSize = 13.sp), color = scheme.onSurfaceVariant)
    }
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val buckets = (maxWidth.value / 1.5f).toInt().coerceIn(32, 2_000)
        var wave by remember { mutableStateOf<Waveform?>(null) }
        LaunchedEffect(len, buckets) {
            wave = runCatching { withContext(work) { source.waveform(0, len, buckets) } }.getOrNull() ?: wave
        }
        val padPx = with(LocalDensity.current) { 6.dp.toPx() }
        val measurer = rememberTextMeasurer()
        val sideNames = sideNames(v)
        // The numbers stay inside their circles: sized with them, not with the font scale.
        val numberStyle = TextStyle(fontSize = with(LocalDensity.current) { 11.dp.toSp() }, fontWeight = FontWeight.Medium)
        val sideStyle = TextStyle(fontSize = 12.sp, color = scheme.onSurfaceVariant)
        Canvas(
            Modifier.fillMaxWidth().height(92.dp)
                .semantics { contentDescription = "$label: $tip" }
                .pointerInput(v, len) {
                    detectTapGestures(
                        onTap = { o -> onTap(timeAt(o.x, padPx, size.width.toFloat(), len)) },
                        onLongPress = { o -> onLong(timeAt(o.x, padPx, size.width.toFloat(), len)) },
                    )
                },
        ) {
            val pad = 6.dp.toPx()
            val w = size.width - 2 * pad
            fun x(t: Long) = pad + w * t.toFloat() / len
            val top = 28.dp.toPx()
            val h = 44.dp.toPx()
            // The zoomed stretch, bracketed.
            val (a, b) = window(center, span, len)
            val selColor = if (sel != null && v.points[sel].check) rc.warn else rc.link
            val bx = x(a) - 2.dp.toPx()
            val bw = (x(b) - x(a)).coerceAtLeast(2.dp.toPx()) + 4.dp.toPx()
            drawRoundRect(rc.band, Offset(bx, top - 2.dp.toPx()), Size(bw, h + 4.dp.toPx()), CornerRadius(3.dp.toPx()))
            drawRoundRect(selColor, Offset(bx, top - 2.dp.toPx()), Size(bw, h + 4.dp.toPx()), CornerRadius(3.dp.toPx()), style = Stroke(1.5.dp.toPx()))
            wave?.let { drawPeaks(it, pad, top, w, h, rc.wave, 0.75.dp.toPx()) }
            // The split points, numbered; a number that would overlap the one before it goes up a level.
            var lastX = -1e9f
            var lastUp = true
            val r = 9.dp.toPx()
            v.points.forEachIndexed { i, p ->
                val t = if (i == sel && dragAt != null) dragAt else p.atMs.toLong()
                val px = x(t)
                val strong = p.startsSide
                val lineColor = if (strong) scheme.onSurface else scheme.onSurfaceVariant
                drawLine(lineColor, Offset(px, top), Offset(px, top + h), if (strong) 2.5.dp.toPx() else 1.dp.toPx())
                val up = px - lastX < 2 * r + 2.dp.toPx() && !lastUp
                lastX = px; lastUp = up
                val cy = if (up) top - r - 13.dp.toPx() else top - r - 3.dp.toPx()
                val ring = when {
                    p.check -> rc.warn
                    i == sel -> rc.link
                    strong -> scheme.onSurface
                    else -> scheme.onSurfaceVariant
                }
                if (i == sel) drawCircle(ring, r, Offset(px, cy)) else {
                    drawCircle(scheme.background, r, Offset(px, cy))
                    drawCircle(ring, r - 0.6.dp.toPx(), Offset(px, cy), style = Stroke(if (strong || p.check) 2.dp.toPx() else 1.2.dp.toPx()))
                }
                val txt = measurer.measure("${i + 1}", numberStyle.copy(color = if (i == sel) scheme.background else ring, fontWeight = if (strong || i == sel) FontWeight.Bold else FontWeight.Medium))
                drawText(txt, topLeft = Offset(px - txt.size.width / 2f, cy - txt.size.height / 2f))
                if (strong) sideNames[i]?.let { (before, after) ->
                    val tb = measurer.measure(before, sideStyle)
                    val ta = measurer.measure(after, sideStyle.copy(color = scheme.onSurface, fontWeight = FontWeight.Bold))
                    val y = top + h + 4.dp.toPx()
                    drawText(tb, topLeft = Offset(px - 4.dp.toPx() - tb.size.width, y))
                    drawText(ta, topLeft = Offset(px + 4.dp.toPx(), y))
                }
            }
        }
    }
}

/** For each split point that starts a side, the names either side of it ("Side A" to "Side B"). */
@Composable
private fun sideNames(v: SplitView): Map<Int, Pair<String, String>> {
    val sideFmt = stringResource(R.string.split_side, "%s")
    val discFmt = stringResource(R.string.split_disc, "%s")
    fun name(s: Row.Side) = (if (s.disc) discFmt else sideFmt).format(s.name)
    val out = mutableMapOf<Int, Pair<String, String>>()
    var ordinal = 0
    var before = v.segments.firstOrNull()?.let { name(sideOf(it.number, 0)) } ?: sideFmt.format("A")
    v.points.forEachIndexed { i, p ->
        if (p.startsSide) {
            val next = v.segments.getOrNull(i + 1)?.let { name(sideOf(it.number, ++ordinal)) } ?: sideFmt.format('A' + ordinal)
            out[i] = before to next
            before = next
        }
    }
    return out
}

private fun timeAt(x: Float, pad: Float, width: Float, len: Long): Long =
    ((x - pad) / (width - 2 * pad).coerceAtLeast(1f) * len).toLong().coerceIn(0, len)

/** The peaks as mirrored bars, one per bucket, in one draw call. */
private fun DrawScope.drawPeaks(wave: Waveform, left: Float, top: Float, width: Float, height: Float, color: Color, stroke: Float, from: Long = wave.fromMs.toLong(), to: Long = wave.toMs.toLong()) {
    val n = wave.peaks.size
    if (n == 0) return
    val wFrom = wave.fromMs.toLong()
    val wSpan = (wave.toMs.toLong() - wFrom).coerceAtLeast(1)
    val span = (to - from).coerceAtLeast(1)
    val mid = top + height / 2
    val pts = ArrayList<Offset>(n * 2)
    for (i in 0 until n) {
        val t = wFrom + wSpan * (2 * i + 1) / (2 * n)
        if (t < from || t > to) continue
        val x = left + width * (t - from).toFloat() / span
        val amp = ((wave.peaks[i].toInt() and 0xFF) / 255f * height / 2).coerceAtLeast(0.5f)
        pts += Offset(x, mid - amp); pts += Offset(x, mid + amp)
    }
    drawPoints(pts, PointMode.Lines, color, strokeWidth = stroke, cap = StrokeCap.Butt)
}

// ---- the zoomed strip

@Composable
private fun Strip(
    v: SplitView, source: SplitSource, work: CoroutineContext, sel: Int?, dragAt: Long?, center: Long, span: Long,
    playing: Long?, playhead: Long?,
    onTap: (Long, Long) -> Unit, onLong: (Long, Long) -> Unit, onDrag: (Long?) -> Unit, onDrop: (Long) -> Unit,
    onPan: (Long) -> Unit, onZoom: (Float) -> Unit, onCheck: () -> Unit,
) {
    val scheme = MaterialTheme.colorScheme
    val rc = Remixer.colors
    val len = v.lengthMs.toLong().coerceAtLeast(1)
    val (a, b) = window(center, span, len)
    val selPoint = sel?.let { v.points[it] }
    val at = selPoint?.let { dragAt ?: it.atMs.toLong() }
    val color = if (selPoint?.check == true) rc.warn else rc.link
    // The peaks of three windows' worth around it, so scrolling and dragging draw without asking again.
    val chunk = (a / span.coerceAtLeast(1))
    var wave by remember { mutableStateOf<Waveform?>(null) }
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val buckets = (maxWidth.value / 2f).toInt().coerceIn(16, 1_000) * 3
        LaunchedEffect(v.lengthMs, span, chunk, buckets) {
            val from = ((chunk - 1) * span).coerceAtLeast(0)
            val to = ((chunk + 2) * span).coerceAtMost(len)
            if (to > from) wave = runCatching { withContext(work) { source.waveform(from, to, buckets) } }.getOrNull() ?: wave
        }
        val widthPx = with(LocalDensity.current) { maxWidth.toPx() }
        fun xOf(t: Long) = widthPx * (t - a).toFloat() / (b - a).coerceAtLeast(1)
        Column {
            // The handle's number over the line, and Check Split Point beside a flagged one.
            Box(Modifier.fillMaxWidth().height(40.dp)) {
                if (selPoint != null && at != null && at in a..b) {
                    val hx = with(LocalDensity.current) { xOf(at).toDp() }
                    Box(
                        Modifier.offset(x = hx - 14.dp, y = 6.dp).size(28.dp)
                            .then(if (selPoint.check) Modifier.background(scheme.background, CircleShape).border(2.5.dp, color, CircleShape) else Modifier.background(color, CircleShape)),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text("${sel + 1}", fontWeight = FontWeight.Bold, fontSize = 15.sp, color = if (selPoint.check) color else scheme.background)
                    }
                    if (selPoint.check) {
                        // Right of the handle, or left of it when large text leaves too little room on the right.
                        val gapPx = with(LocalDensity.current) { 20.dp.roundToPx() }
                        val hxPx = with(LocalDensity.current) { hx.roundToPx() }
                        Box(Modifier.fillMaxWidth().layout { m, c ->
                            // Never wider than the roomier side: large text shrinks to fit rather than cover the handle.
                            val room = maxOf(c.maxWidth - hxPx - gapPx, hxPx - gapPx).coerceAtLeast(0)
                            val p = m.measure(c.copy(minWidth = 0, maxWidth = room))
                            val right = hxPx + gapPx
                            val x = (if (right + p.width <= c.maxWidth) right else hxPx - gapPx - p.width)
                                .coerceIn(0, (c.maxWidth - p.width).coerceAtLeast(0))
                            layout(c.maxWidth, p.height) { p.place(x, with(this@layout) { (-4).dp.roundToPx() }) }
                        }) {
                        Tip(stringResource(R.string.split_check), stringResource(R.string.split_check_tip)) {
                            Row(
                                // A 48 dp touch area around the 32 dp chip.
                                Modifier.clickable(role = Role.Button, onClickLabel = stringResource(R.string.split_check_tip), indication = null, interactionSource = null) { onCheck() }
                                    .padding(vertical = 8.dp)
                                    .height(32.dp).background(rc.warnBackground, RoundedCornerShape(16.dp))
                                    .border(1.dp, rc.warn, RoundedCornerShape(16.dp))
                                    .padding(horizontal = 10.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Icon(Icons.Filled.Warning, null, Modifier.size(15.dp), tint = warnText())
                                Spacer(Modifier.width(5.dp))
                                androidx.compose.foundation.text.BasicText(
                                    stringResource(R.string.split_check), maxLines = 1,
                                    style = TextStyle(color = warnText(), fontWeight = FontWeight.Bold),
                                    autoSize = androidx.compose.foundation.text.TextAutoSize.StepBased(minFontSize = 9.sp, maxFontSize = 14.sp),
                                )
                            }
                        }
                        }
                    }
                }
            }
            val label = stringResource(R.string.split_strip_label, clock(a), clock(b))
            val tip = stringResource(R.string.split_strip_tip)
            val slop = LocalViewConfiguration.current.touchSlop
            val reachPx = with(LocalDensity.current) { 24.dp.toPx() }
            // The gestures read the latest window and handle: keying them on these would restart a drag every frame.
            val geo by rememberUpdatedState(Triple(a, b, at))
            val calls by rememberUpdatedState(StripCalls(onTap, onLong, onDrag, onDrop, onPan, onZoom))
            fun tAt(x: Float) = geo.let { (a, b) -> (a + (x / widthPx * (b - a))).toLong() }
            fun reachMs() = geo.let { (a, b) -> (reachPx / widthPx * (b - a)).toLong() }
            Canvas(
                Modifier.fillMaxWidth().height(96.dp).clip(RoundedCornerShape(8.dp))
                    .semantics { contentDescription = "$label: $tip" }
                    .pointerInput(widthPx) {
                        detectTapGestures(
                            onTap = { o -> calls.tap(tAt(o.x), reachMs()) },
                            onLongPress = { o -> calls.long(tAt(o.x), reachMs()) },
                        )
                    }
                    .pointerInput(widthPx) {
                        awaitEachGesture {
                            val down = awaitFirstDown(requireUnconsumed = false)
                            val (a, b, at) = geo
                            val onHandle = at != null && abs(down.position.x - widthPx * (at - a).toFloat() / (b - a).coerceAtLeast(1)) <= reachPx
                            if (onHandle) {
                                // Drag the handle: past the touch slop, follow the finger, then drop.
                                var moved = 0f
                                var last = at!!
                                var dragging = false
                                horizontalDrag(down.id) { c ->
                                    moved += c.position.x - c.previousPosition.x
                                    if (!dragging && abs(moved) > slop) dragging = true
                                    if (dragging) {
                                        last = (at + moved / widthPx * (b - a)).toLong()
                                        calls.drag(last)
                                        c.consume()
                                    }
                                }
                                if (dragging) calls.drop(last) else calls.drag(null)
                            } else {
                                // Scroll with one finger, zoom with two.
                                var pastSlop = false
                                var travel = Offset.Zero
                                var zoomAll = 1f
                                do {
                                    val e = awaitPointerEvent()
                                    if (e.changes.any { it.isConsumed }) break
                                    val z = e.calculateZoom()
                                    val pan = e.calculatePan()
                                    if (!pastSlop) {
                                        zoomAll *= z; travel += pan
                                        val spread = abs(1 - zoomAll) * size.width / 2
                                        if (spread > slop || abs(travel.x) > slop) pastSlop = true
                                    }
                                    if (pastSlop) {
                                        val (ga, gb) = geo
                                        if (z != 1f) calls.zoom(z)
                                        if (pan.x != 0f) calls.pan(-(pan.x / widthPx * (gb - ga)).toLong())
                                        e.changes.forEach { if (it.positionChanged()) it.consume() }
                                    }
                                } while (e.changes.any { it.pressed })
                            }
                        }
                    },
            ) {
                val w = size.width
                val h = size.height
                fun x(t: Long) = w * (t - a).toFloat() / (b - a).coerceAtLeast(1)
                drawRoundRect(scheme.surfaceVariant, Offset.Zero, size, CornerRadius(8.dp.toPx()))
                if (at != null) {
                    // The ±10 s Snap to Silence searches, shaded.
                    val s = x(at - SNAP_MS).coerceIn(0f, w)
                    val e = x(at + SNAP_MS).coerceIn(0f, w)
                    if (e > s) drawRect(rc.band, Offset(s, 0f), Size(e - s, h))
                }
                wave?.let { drawPeaks(it, 0f, 6.dp.toPx(), w, h - 12.dp.toPx(), rc.wave, 1.4.dp.toPx(), a, b) }
                v.points.forEachIndexed { i, p ->
                    if (i == sel) return@forEachIndexed
                    val t = p.atMs.toLong()
                    if (t in a..b) drawLine(scheme.onSurfaceVariant, Offset(x(t), 0f), Offset(x(t), h), 1.dp.toPx())
                }
                playhead?.takeIf { it in a..b }?.let { drawLine(scheme.onSurface, Offset(x(it), 0f), Offset(x(it), h), 1.5.dp.toPx()) }
                playing?.takeIf { it in a..b }?.let { drawLine(rc.ok, Offset(x(it), 0f), Offset(x(it), h), 2.dp.toPx()) }
                if (at != null && at in a..b) drawLine(color, Offset(x(at), -40.dp.toPx() + 34.dp.toPx()), Offset(x(at), h), 2.5.dp.toPx())
            }
            Ticks(a, b)
        }
    }
}

/** The strip's callbacks, held as one updated state for its gestures. */
private class StripCalls(
    val tap: (Long, Long) -> Unit, val long: (Long, Long) -> Unit, val drag: (Long?) -> Unit, val drop: (Long) -> Unit,
    val pan: (Long) -> Unit, val zoom: (Float) -> Unit,
)

@Composable
private fun Ticks(a: Long, b: Long) {
    val scheme = MaterialTheme.colorScheme
    val every = TICK_STEPS.firstOrNull { (b - a) / it <= 4 } ?: 60_000L
    val measurer = rememberTextMeasurer()
    val style = TextStyle(fontSize = 12.sp, color = scheme.onSurfaceVariant)
    Canvas(Modifier.fillMaxWidth().height(24.dp)) {
        val w = size.width
        ticks(a, b, every).forEach { t ->
            val x = w * (t - a).toFloat() / (b - a).coerceAtLeast(1)
            drawLine(scheme.outline, Offset(x, 0f), Offset(x, 4.dp.toPx()), 1.dp.toPx())
            val txt = measurer.measure(tick(t), style)
            val left = (x - txt.size.width / 2f).coerceIn(-0f, w - txt.size.width)
            drawText(txt, topLeft = Offset(left, 6.dp.toPx()))
        }
    }
}

// ---- the split point line and the nudge row

@Composable
private fun PointLine(v: SplitView, focus: Focus, sel: Int?, dragAt: Long?, place: Long, onPrev: () -> Unit, onNext: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val rc = Remixer.colors
    val p = sel?.let { v.points[it] }
    val (title, line, warn) = when {
        p != null -> Triple(
            stringResource(R.string.split_point_title, sel + 1, clock(dragAt ?: p.atMs.toLong())),
            if (p.check) stringResource(R.string.split_no_silence)
            else between(v, sel)?.let { (x, y) -> stringResource(R.string.split_between, x, y) }.orEmpty(),
            p.check,
        )
        v.points.isEmpty() && focus !is Focus.Place -> Triple(stringResource(R.string.split_none_title), stringResource(R.string.split_none_line), false)
        else -> Triple(stringResource(R.string.split_place_title, clock(place)), stringResource(R.string.split_place_line), false)
    }
    Row(Modifier.fillMaxWidth().heightIn(min = 52.dp), verticalAlignment = Alignment.CenterVertically) {
        StepButton(Icons.AutoMirrored.Filled.KeyboardArrowLeft, stringResource(R.string.split_prev), stringResource(R.string.split_prev_tip), prevPoint(v, focus, place) != null, onPrev)
        Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
            Text(title, fontWeight = FontWeight.Bold, fontSize = 17.sp, textAlign = TextAlign.Center, color = scheme.onSurface)
            Text(line, fontSize = 14.sp, textAlign = TextAlign.Center, color = if (warn) warnText() else scheme.onSurfaceVariant)
        }
        StepButton(Icons.AutoMirrored.Filled.KeyboardArrowRight, stringResource(R.string.split_next), stringResource(R.string.split_next_tip), nextPoint(v, focus, place) != null, onNext)
    }
}

@Composable
private fun StepButton(icon: ImageVector, name: String, does: String, enabled: Boolean, onClick: () -> Unit) {
    Tip(name, does) {
        IconButton(onClick = onClick, enabled = enabled, modifier = Modifier.size(48.dp)) {
            Icon(icon, stringResource(R.string.split_label, name, does), Modifier.size(30.dp))
        }
    }
}

@Composable
private fun NudgeRow(canNudge: Boolean, playing: Boolean, onMinus: () -> Unit, onPlay: () -> Unit, onPlus: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    Row(Modifier.fillMaxWidth().padding(top = 2.dp), horizontalArrangement = Arrangement.SpaceEvenly, verticalAlignment = Alignment.CenterVertically) {
        val minus = stringResource(R.string.split_minus_name)
        val minusTip = stringResource(R.string.split_minus_tip)
        Tip(minus, minusTip) {
            OutlinedButton(onMinus, enabled = canNudge, modifier = Modifier.width(80.dp).height(40.dp).semantics { contentDescription = "$minus: $minusTip" }, contentPadding = androidx.compose.foundation.layout.PaddingValues(0.dp)) {
                Text(stringResource(R.string.split_minus), fontWeight = FontWeight.Bold, fontSize = 15.sp, maxLines = 1)
            }
        }
        val name = stringResource(if (playing) R.string.split_stop else R.string.split_play)
        val does = stringResource(if (playing) R.string.split_stop_tip else R.string.split_play_tip)
        Tip(name, does) {
            Surface(
                onClick = onPlay, shape = CircleShape, color = scheme.primary, contentColor = scheme.onPrimary,
                modifier = Modifier.size(52.dp).semantics { contentDescription = "$name: $does" },
            ) {
                Box(contentAlignment = Alignment.Center) {
                    Icon(if (playing) Icons.Filled.Stop else Icons.Filled.PlayArrow, null, Modifier.size(30.dp))
                }
            }
        }
        val plus = stringResource(R.string.split_plus_name)
        val plusTip = stringResource(R.string.split_plus_tip)
        Tip(plus, plusTip) {
            OutlinedButton(onPlus, enabled = canNudge, modifier = Modifier.width(80.dp).height(40.dp).semantics { contentDescription = "$plus: $plusTip" }, contentPadding = androidx.compose.foundation.layout.PaddingValues(0.dp)) {
                Text(stringResource(R.string.split_plus), fontWeight = FontWeight.Bold, fontSize = 15.sp, maxLines = 1)
            }
        }
    }
}

// ---- the long-press menu on a split point

@Composable
private fun PointMenu(open: Boolean, startsSide: Boolean, ops: PointOps, close: () -> Unit) {
    Box(Modifier.fillMaxWidth().padding(start = 120.dp)) {
        // Edged and raised as the job's ⋮ menu and Import's row menu, so it reads as a menu over the strip.
        DropdownMenu(
            open, onDismissRequest = close, offset = androidx.compose.ui.unit.DpOffset(0.dp, 40.dp),
            containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
            border = androidx.compose.foundation.BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
            shadowElevation = 6.dp,
        ) {
            DropdownMenuItem({ Text(stringResource(R.string.split_preview)) }, { close(); ops.previewIt() }, leadingIcon = { Icon(Icons.Filled.PlayArrow, null) })
            DropdownMenuItem({ Text(stringResource(R.string.split_snap)) }, { close(); ops.snap() }, leadingIcon = { Icon(Icons.Outlined.GraphicEq, null) })
            DropdownMenuItem(
                { Text(stringResource(R.string.split_side_here)) }, { close(); ops.side() },
                leadingIcon = { if (startsSide) Icon(Icons.Filled.Check, null) else Spacer(Modifier.size(24.dp)) },
                modifier = Modifier.semantics { this.stateDescription(startsSide) },
            )
            DropdownMenuItem({ Text(stringResource(R.string.split_remove)) }, { close(); ops.remove() }, leadingIcon = { Icon(SplitGlyphs.Remove, null) })
        }
    }
}

private fun androidx.compose.ui.semantics.SemanticsPropertyReceiver.stateDescription(on: Boolean) {
    toggleableState = androidx.compose.ui.state.ToggleableState(on)
}

// ---- the track rows

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun TrackRows(v: SplitView, state: androidx.compose.foundation.lazy.LazyListState, tipForRow: Int?, onRow: (Int) -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val rc = Remixer.colors
    val rows = rows(v)
    val sideFmt = stringResource(R.string.split_side, "%s")
    val discFmt = stringResource(R.string.split_disc, "%s")
    LazyColumn(state = state, modifier = Modifier.fillMaxSize(), contentPadding = androidx.compose.foundation.layout.PaddingValues(vertical = 4.dp, horizontal = 16.dp)) {
        itemsIndexed(rows, key = { i, r -> if (r is Row.Track) "t${r.index}" else "s$i" }) { _, r ->
            when (r) {
                is Row.Side -> Row(Modifier.fillMaxWidth().height(48.dp).padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text((if (r.disc) discFmt else sideFmt).format(r.name), fontWeight = FontWeight.Bold, fontSize = 15.sp, color = scheme.onSurfaceVariant)
                    Spacer(Modifier.width(16.dp))
                    HorizontalDivider(Modifier.weight(1f), color = scheme.outlineVariant)
                }
                is Row.Track -> TrackRow(r, rc, tipOpen = r.index == tipForRow) { onRow(r.index) }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun TrackRow(r: Row.Track, rc: com.dnklhrzmnn.herbsremixer.theme.RemixerColors, tipOpen: Boolean, onClick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val s = r.segment
    val len = length(s.lengthMs.toLong())
    val rel = s.releaseLengthMs?.toLong()
    val head = stringResource(R.string.split_row_line, s.number, s.title, len)
    val tail = when {
        rel == null -> stringResource(R.string.split_row_none)
        r.off != null && r.off > 0 -> stringResource(R.string.split_row_longer, length(rel), stringResource(R.string.split_seconds, (abs(r.off) + 500) / 1000))
        r.off != null -> stringResource(R.string.split_row_shorter, length(rel), stringResource(R.string.split_seconds, (abs(r.off) + 500) / 1000))
        else -> stringResource(R.string.split_row_same, length(rel))
    }
    val talk = if (r.off != null) stringResource(R.string.split_row_off_label, s.number, s.title, len, tail)
    else stringResource(R.string.split_row_label, s.number, s.title, len)
    Row(
            Modifier.fillMaxWidth().heightIn(min = 52.dp).clickable(onClickLabel = null) { onClick() }
                .semantics(mergeDescendants = true) { contentDescription = talk }
                .padding(horizontal = 0.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.widthIn(min = 32.dp).height(28.dp).background(scheme.surfaceVariant, RoundedCornerShape(6.dp)).padding(horizontal = 6.dp), contentAlignment = Alignment.Center) {
                Text(s.number, fontWeight = FontWeight.Bold, fontSize = 14.sp, color = scheme.onSurface)
            }
            Spacer(Modifier.width(14.dp))
            Text(s.title, fontSize = 17.sp, color = scheme.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
            // The length, with its long-press tooltip giving the file's and the release's figures (§4).
            TooltipBox(
                positionProvider = TooltipDefaults.rememberTooltipPositionProvider(),
                tooltip = {
                    PlainTooltip(maxWidth = 300.dp) {
                        Column(Modifier.padding(vertical = 2.dp)) {
                            Text(head, fontWeight = FontWeight.Bold)
                            Text(tail)
                        }
                    }
                },
                state = rememberTooltipState(initialIsVisible = tipOpen, isPersistent = tipOpen),
            ) {
                Row(Modifier.heightIn(min = 48.dp).padding(start = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                    if (r.off != null) {
                        Icon(Icons.Filled.Warning, null, Modifier.size(18.dp), tint = rc.warn)
                        Spacer(Modifier.width(16.dp))
                    }
                    Text(len, fontSize = 17.sp, color = if (r.off != null) rc.warn else scheme.onSurfaceVariant, fontWeight = if (r.off != null) FontWeight.Bold else FontWeight.Normal)
                }
            }
    }
}

// ---- the split tools at the foot

@Composable
private fun Tools(point: Int?, onAdd: () -> Unit, onRemove: () -> Unit, onSnap: () -> Unit, onDetect: () -> Unit) {
    val first = stringResource(R.string.split_pick_first)
    Row(Modifier.fillMaxWidth().navigationBarsPadding().heightIn(min = 64.dp).padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Tool(SplitGlyphs.Add, R.string.split_add, R.string.split_add_word, stringResource(R.string.split_add_tip), true, onAdd)
        Tool(SplitGlyphs.Remove, R.string.split_remove, R.string.split_remove_word, point?.let { stringResource(R.string.split_remove_tip, it) } ?: first, point != null, onRemove)
        Tool(Icons.Outlined.GraphicEq, R.string.split_snap, R.string.split_snap_word, point?.let { stringResource(R.string.split_snap_tip, it) } ?: first, point != null, onSnap)
        Tool(Icons.Outlined.Tune, R.string.split_detect, R.string.split_detect_word, stringResource(R.string.split_detect_tip), true, onDetect)
    }
}

@Composable
private fun androidx.compose.foundation.layout.RowScope.Tool(icon: ImageVector, name: Int, word: Int, t: String, enabled: Boolean, onClick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val n = stringResource(name)
    val tint = if (enabled) scheme.onSurface else scheme.onSurface.copy(alpha = 0.38f)
    Box(Modifier.weight(1f)) {
        Tip(n, t, Modifier.fillMaxWidth()) {
            Column(
                Modifier.fillMaxWidth().clickable(enabled = enabled, role = Role.Button) { onClick() }
                    .semantics { contentDescription = "$n: $t" }.padding(vertical = 6.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Icon(icon, null, Modifier.size(24.dp), tint = tint)
                Text(stringResource(word), fontSize = 13.sp, lineHeight = 15.sp, textAlign = TextAlign.Center, color = tint, maxLines = 2)
            }
        }
    }
}

/** The tools' glyphs the icon set lacks: a split line with + or − beside it (design/waveform.png [16]). */
private object SplitGlyphs {
    private fun glyph(name: String, plus: Boolean) = ImageVector.Builder(name, 24.dp, 24.dp, 24f, 24f).path(
        fill = androidx.compose.ui.graphics.SolidColor(Color.Black),
    ) {
        moveTo(5f, 3f); lineTo(7f, 3f); lineTo(7f, 21f); lineTo(5f, 21f); close()
        moveTo(10f, 11f); lineTo(20f, 11f); lineTo(20f, 13f); lineTo(10f, 13f); close()
        if (plus) { moveTo(14f, 7f); lineTo(16f, 7f); lineTo(16f, 17f); lineTo(14f, 17f); close() }
    }.build()

    val Add = glyph("SplitAdd", true)
    val Remove = glyph("SplitRemove", false)
}

// ---- Detect Silence…

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DetectSheet(v: SplitView, defaults: Pair<Int, Long>, onClose: () -> Unit, onDetect: (Int, Long, Int?) -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val state = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val fromRelease = v.segments.isNotEmpty() && v.segments.all { it.releaseLengthMs != null }
    var db by remember { mutableFloatStateOf(defaults.first.toFloat().coerceIn(-70f, -30f)) }
    var secs by remember { mutableFloatStateOf((defaults.second / 100f).roundToInt() / 10f) }
    var tracks by remember { mutableStateOf(if (fromRelease) v.segments.size.toString() else "") }
    ModalBottomSheet(onDismissRequest = onClose, sheetState = state, containerColor = scheme.background) {
        Column(Modifier.fillMaxWidth().padding(horizontal = 24.dp).padding(bottom = 16.dp)) {
            Text(stringResource(R.string.split_detect_title), fontSize = 22.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface)
            Text(stringResource(R.string.split_detect_line), fontSize = 14.sp, color = scheme.onSurfaceVariant)
            Spacer(Modifier.height(16.dp))
            SliderRow(stringResource(R.string.split_threshold), stringResource(R.string.split_db, signed(db.roundToInt())), db, -70f..-30f, 0, stringResource(R.string.split_db, signed(-70)), stringResource(R.string.split_db, signed(-30))) { db = it.roundToInt().toFloat() }
            Spacer(Modifier.height(8.dp))
            val one = "%.1f"
            SliderRow(stringResource(R.string.split_duration), stringResource(R.string.split_duration_value, one.format(secs)), secs, 0.5f..5f, 0, stringResource(R.string.split_duration_value, one.format(0.5f)), stringResource(R.string.split_seconds, 5)) { secs = (it * 10).roundToInt() / 10f }
            Spacer(Modifier.height(12.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(stringResource(R.string.split_tracks), fontSize = 16.sp, color = scheme.onSurface)
                    Text(stringResource(if (fromRelease) R.string.split_tracks_release else R.string.split_tracks_typed), fontSize = 13.sp, color = scheme.onSurfaceVariant)
                }
                OutlinedTextField(
                    tracks, { s -> tracks = s.filter { it.isDigit() }.take(3) },
                    label = { Text(stringResource(R.string.split_tracks_field)) },
                    singleLine = true, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    textStyle = TextStyle(textAlign = TextAlign.End, fontSize = 17.sp, color = scheme.onSurface),
                    modifier = Modifier.width(104.dp),
                )
            }
            Spacer(Modifier.height(20.dp))
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End, verticalAlignment = Alignment.CenterVertically) {
                TextButton(onClose) { Text(stringResource(R.string.split_cancel), fontSize = 16.sp, fontWeight = FontWeight.Bold) }
                Spacer(Modifier.width(8.dp))
                Button({ onDetect(db.roundToInt(), (secs * 1000).roundToInt().toLong(), tracks.toIntOrNull()) }, Modifier.height(44.dp)) {
                    Text(stringResource(R.string.split_detect_again), fontSize = 16.sp, fontWeight = FontWeight.Bold)
                }
            }
        }
    }
}

/** A figure with a real minus sign ("−50"), as the mockups write it. */
private fun signed(n: Int): String = if (n < 0) "−${-n}" else "$n"

@Composable
private fun SliderRow(name: String, value: String, at: Float, range: ClosedFloatingPointRange<Float>, steps: Int, low: String, high: String, onChange: (Float) -> Unit) {
    val scheme = MaterialTheme.colorScheme
    Row {
        Text(name, fontSize = 16.sp, color = scheme.onSurface, modifier = Modifier.weight(1f))
        Text(value, fontSize = 16.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface)
    }
    // A thin track and a round thumb, as the mockup draws them; the value snaps in onChange, so no tick dots.
    val st = remember(range) { androidx.compose.material3.SliderState(at, trackRange = range) }
    Slider(
        st, onValueChange = { onChange(it); st.value = it },
        modifier = Modifier.semantics { contentDescription = name },
        thumb = { Box(Modifier.size(22.dp).background(scheme.primary, CircleShape)) },
        track = { s ->
            androidx.compose.material3.SliderDefaults.Track(
                sliderState = s, modifier = Modifier.height(4.dp), thumbTrackGapSize = 0.dp, drawStopIndicator = null,
            )
        },
    )
    Row {
        Text(low, fontSize = 12.sp, color = scheme.onSurfaceVariant, modifier = Modifier.weight(1f))
        Text(high, fontSize = 12.sp, color = scheme.onSurfaceVariant)
    }
}

// ---- tooltips

/**
 * Small amber text: the theme's warning colour, darkened in light mode, where #B06400 reaches only 4.5:1 on white
 * and 4:1 on the chip's #FCEFDC (dark mode's amber clears 6:1 on both).
 */
@Composable
private fun warnText(): Color {
    val warn = Remixer.colors.warn
    val light = MaterialTheme.colorScheme.background.luminance() > 0.5f
    return if (light) Color(red = warn.red * 0.78f, green = warn.green * 0.78f, blue = warn.blue * 0.78f) else warn
}

/** A control with its long-press tooltip: its name in bold, then what it does (design/layout.md, Tooltips). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Tip(name: String, does: String, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    TooltipBox(
        positionProvider = TooltipDefaults.rememberTooltipPositionProvider(),
        tooltip = {
            PlainTooltip(maxWidth = 300.dp) {
                Column(Modifier.padding(vertical = 2.dp)) {
                    Text(name, fontWeight = FontWeight.Bold)
                    Text(does)
                }
            }
        },
        state = rememberTooltipState(),
        modifier = modifier,
    ) { content() }
}
