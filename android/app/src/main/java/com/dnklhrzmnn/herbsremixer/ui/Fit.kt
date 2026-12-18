package com.dnklhrzmnn.herbsremixer.ui

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.sp
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Dp

/**
 * Whether each label fits one line in its width (minus [extra] for padding and an icon) at [style]: a bar puts its
 * buttons side by side only then, and stacks them full width otherwise (large text, long translations).
 */
@Composable
fun fitsOneLine(labels: List<Pair<String, Dp>>, style: TextStyle, extra: List<Dp>): Boolean {
    val measurer = rememberTextMeasurer()
    val density = LocalDensity.current
    return labels.withIndex().all { (i, l) ->
        val room = with(density) { (l.second - extra[i]).toPx() }
        measurer.measure(l.first, style, maxLines = 1, softWrap = false).size.width <= room
    }
}

/** Rounds a part's height up to whole dp (larger text gives fractional heights), so the gap below it reads as set. */
fun Modifier.wholeDpHeight(): Modifier = layout { m, c ->
    // The part itself grows to whole dp (not a margin after it), so its own bounds end on a whole dp too.
    val natural = m.minIntrinsicHeight(if (c.hasBoundedWidth) c.maxWidth else Int.MAX_VALUE)
    val h = kotlin.math.ceil(kotlin.math.ceil(natural / density) * density).toInt().coerceIn(c.minHeight, c.maxHeight)
    val p = m.measure(c.copy(minHeight = maxOf(c.minHeight, h)))
    layout(p.width, p.height) { p.place(0, 0) }
}

/** Rounds a part's width up to whole dp, so a row of them keeps its spacing exact (a chip's text width is fractional). */
fun Modifier.wholeDpChip(): Modifier = layout { m, c ->
    val natural = m.maxIntrinsicWidth(if (c.hasBoundedHeight) c.maxHeight else Int.MAX_VALUE)
    val w = kotlin.math.ceil(kotlin.math.ceil(natural / density) * density).toInt().coerceIn(c.minWidth, c.maxWidth)
    val p = m.measure(c.copy(minWidth = w, maxWidth = w))
    layout(w, p.height) { p.place(0, 0) }
}

/**
 * A bar of two buttons whose labels are never cut: side by side (the main one with its icon when [icon] and it fits),
 * else stacked full width with the main button on top. [first] is the secondary button, [main] the main one; each gets
 * its modifier, and [main] whether to draw its icon.
 */
@Composable
fun ButtonPair(
    firstLabel: String, mainLabel: String, icon: Boolean,
    first: @Composable (Modifier) -> Unit, main: @Composable (Modifier, Boolean) -> Unit,
) = androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxWidth()) {
    val style = TextStyle(fontSize = 16.sp, fontWeight = androidx.compose.ui.text.font.FontWeight.Bold)
    val full = maxWidth
    val share = (full - 8.dp) / 2
    val pad = 48.dp // a button's own padding, 24 dp a side
    val withIcon = icon && fitsOneLine(listOf(firstLabel to share, mainLabel to share), style, listOf(pad, pad + 28.dp))
    val plain = withIcon || fitsOneLine(listOf(firstLabel to share, mainLabel to share), style, listOf(pad, pad))
    if (plain) androidx.compose.foundation.layout.Row(horizontalArrangement = androidx.compose.foundation.layout.Arrangement.spacedBy(8.dp),
        verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
        first(Modifier.weight(1f))
        main(Modifier.weight(1f), withIcon)
    } else androidx.compose.foundation.layout.Column(verticalArrangement = androidx.compose.foundation.layout.Arrangement.spacedBy(8.dp)) {
        main(Modifier.fillMaxWidth(), icon && fitsOneLine(listOf(mainLabel to full), style, listOf(pad + 28.dp)))
        first(Modifier.fillMaxWidth())
    }
}
