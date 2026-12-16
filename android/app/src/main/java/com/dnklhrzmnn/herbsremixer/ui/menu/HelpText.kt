package com.dnklhrzmnn.herbsremixer.ui.menu

/** One block of Help's text: the little Markdown HELP.md uses (# title, ## heading, - item, paragraphs, **bold**). */
sealed interface HelpBlock {
    data class Title(val text: String) : HelpBlock
    data class Heading(val text: String) : HelpBlock
    data class Item(val text: String) : HelpBlock
    data class Para(val text: String) : HelpBlock
}

/** Splits [md] into blocks; a paragraph's or an item's wrapped lines join with a space. */
fun helpBlocks(md: String): List<HelpBlock> {
    val out = mutableListOf<HelpBlock>()
    var open: StringBuilder? = null
    var item = false
    fun flush() {
        open?.let { out += if (item) HelpBlock.Item(it.toString()) else HelpBlock.Para(it.toString()) }
        open = null
    }
    for (raw in md.lines()) {
        val line = raw.trim()
        when {
            line.isEmpty() -> flush()
            line.startsWith("## ") -> { flush(); out += HelpBlock.Heading(line.removePrefix("## ")) }
            line.startsWith("# ") -> { flush(); out += HelpBlock.Title(line.removePrefix("# ")) }
            line.startsWith("- ") -> { flush(); item = true; open = StringBuilder(line.removePrefix("- ")) }
            open != null -> open!!.append(' ').append(line)
            else -> { item = false; open = StringBuilder(line) }
        }
    }
    flush()
    return out
}

/** The text's **bold** runs: pairs of (text, bold) in order. */
fun boldRuns(text: String): List<Pair<String, Boolean>> =
    text.split("**").mapIndexed { i, s -> s to (i % 2 == 1) }.filter { it.first.isNotEmpty() }
