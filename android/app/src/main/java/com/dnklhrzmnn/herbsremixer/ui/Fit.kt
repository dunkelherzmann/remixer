package com.dnklhrzmnn.herbsremixer.ui

import androidx.compose.runtime.Composable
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
