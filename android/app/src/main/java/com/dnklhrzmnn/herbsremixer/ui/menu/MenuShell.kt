package com.dnklhrzmnn.herbsremixer.ui.menu

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.automirrored.outlined.HelpOutline
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material.icons.outlined.PowerSettingsNew
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.dnklhrzmnn.herbsremixer.R

/** One item of the ☰ sheet, in design/menu.png's order. */
enum class MenuItem { SETTINGS, HELP, ABOUT, QUIT }

/** What covers the screen after an item: a dialog, Help, or nothing. */
sealed interface MenuAsk {
    /** [left] is null when the queue couldn't be counted: Quit still asks. */
    data class Quit(val left: JobsLeft?) : MenuAsk
    data object About : MenuAsk
    data object Help : MenuAsk
}

/** A dialog as text, so it survives rotation and the process being stopped (rememberSaveable). */
fun MenuAsk.key(): String = when (this) {
    is MenuAsk.Quit -> left?.let { "quit:${it.left}:${it.waiting}" } ?: "quit"
    MenuAsk.About -> "about"
    MenuAsk.Help -> "help"
}

fun menuAskOf(key: String): MenuAsk? = when {
    key == "quit" -> MenuAsk.Quit(null)
    key.startsWith("quit:") -> key.split(':').let { MenuAsk.Quit(JobsLeft(it[1].toInt(), it[2].toInt())) }
    key == "about" -> MenuAsk.About
    key == "help" -> MenuAsk.Help
    else -> null
}

private val Groups = listOf(
    listOf(MenuItem.SETTINGS),
    listOf(MenuItem.HELP, MenuItem.ABOUT),
    listOf(MenuItem.QUIT),
)

private fun MenuItem.word(): Int = when (this) {
    MenuItem.SETTINGS -> R.string.menu_settings
    MenuItem.HELP -> R.string.menu_help; MenuItem.ABOUT -> R.string.menu_about; MenuItem.QUIT -> R.string.menu_quit
}

private fun MenuItem.glyph(): ImageVector = when (this) {
    MenuItem.SETTINGS -> Icons.Outlined.Settings
    MenuItem.HELP -> Icons.AutoMirrored.Outlined.HelpOutline; MenuItem.ABOUT -> Icons.Outlined.Info
    MenuItem.QUIT -> Icons.Outlined.PowerSettingsNew
}

/**
 * The ☰ sheet (design/menu.png): over the screen in sight, above the navigation bar, which stays. A tap outside it
 * or Back closes it.
 */
@Composable
fun MenuSheet(onItem: (MenuItem) -> Unit, onDismiss: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    BackHandler(onBack = onDismiss)
    Box(
        Modifier.fillMaxSize().background(scheme.scrim.copy(alpha = 0.32f))
            .clickable(remember { MutableInteractionSource() }, null, onClick = onDismiss),
        contentAlignment = Alignment.BottomCenter,
    ) {
        Surface(
            shape = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp),
            color = scheme.surfaceContainerLow,
            modifier = Modifier.fillMaxWidth().clickable(remember { MutableInteractionSource() }, null) {},
        ) {
            Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = 8.dp)) {
                Box(Modifier.fillMaxWidth().padding(top = 10.dp), contentAlignment = Alignment.Center) {
                    Box(Modifier.size(32.dp, 4.dp).clip(RoundedCornerShape(2.dp)).background(scheme.onSurfaceVariant.copy(alpha = 0.4f)))
                }
                Text(
                    stringResource(R.string.menu_title), fontSize = 22.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface,
                    modifier = Modifier.padding(start = 24.dp, top = 18.dp, bottom = 8.dp).semantics { heading() },
                )
                Groups.forEachIndexed { i, group ->
                    if (i > 0) HorizontalDivider(Modifier.padding(horizontal = 18.dp, vertical = 4.dp), color = scheme.outlineVariant)
                    group.forEach { item -> SheetRow(item) { onItem(item) } }
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SheetRow(item: MenuItem, onClick: () -> Unit) {
    val word = stringResource(item.word())
    TooltipBox(
        positionProvider = TooltipDefaults.rememberPlainTooltipPositionProvider(),
        tooltip = { PlainTooltip { Text(word) } },
        state = rememberTooltipState(),
    ) {
        Row(
            Modifier.fillMaxWidth().heightIn(min = 56.dp).clickable(onClick = onClick).padding(horizontal = 24.dp)
                .semantics { role = Role.Button },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(item.glyph(), contentDescription = null, tint = MaterialTheme.colorScheme.onSurface)
            Spacer(Modifier.width(20.dp))
            Text(word, fontSize = 17.sp, color = MaterialTheme.colorScheme.onSurface)
        }
    }
}

/** A dialog near the top over the screen in sight, as every question in the app (design/layout.md, Dialogs). */
@Composable
private fun TopDialog(onDismiss: () -> Unit, content: @Composable () -> Unit) {
    Dialog(onDismissRequest = onDismiss, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Box(
            Modifier.fillMaxSize().clickable(remember { MutableInteractionSource() }, null, onClick = onDismiss),
            contentAlignment = Alignment.TopCenter,
        ) {
            Surface(
                shape = RoundedCornerShape(28.dp),
                color = MaterialTheme.colorScheme.surfaceContainerHigh,
                modifier = Modifier.padding(start = 24.dp, end = 24.dp, top = 104.dp).fillMaxWidth()
                    .clickable(remember { MutableInteractionSource() }, null) {},
            ) { content() }
        }
    }
}

/** A question: title, what happens, then Cancel first and the deed (design/menu.png, Quit with jobs left). */
@Composable
fun MenuQuestion(title: String, body: String, cancel: String, deed: String, onCancel: () -> Unit, onConfirm: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    TopDialog(onCancel) {
        Column(Modifier.padding(start = 24.dp, end = 24.dp, top = 24.dp, bottom = 20.dp)) {
            Text(title, fontSize = 22.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface)
            Spacer(Modifier.height(14.dp))
            Text(body, fontSize = 15.sp, lineHeight = 22.sp, color = scheme.onSurfaceVariant)
            Spacer(Modifier.height(20.dp))
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                TextButton(onClick = onCancel, modifier = Modifier.heightIn(min = 48.dp)) {
                    Text(cancel, fontWeight = FontWeight.Bold)
                }
                Button(onClick = onConfirm, modifier = Modifier.heightIn(min = 48.dp)) {
                    Text(deed, fontWeight = FontWeight.Bold)
                }
            }
        }
    }
}

/** Quit with jobs left: counts every unfinished job and those that wait for the user. */
@Composable
fun QuitQuestion(left: JobsLeft?, onCancel: () -> Unit, onQuit: () -> Unit) {
    val body = when {
        left == null || left.waiting == 0 -> stringResource(R.string.menu_quit_body_none)
        left.left == 1 -> stringResource(R.string.menu_quit_one_waiting)
        else -> pluralStringResource(R.plurals.menu_quit_waiting, left.waiting, left.waiting)
    }
    MenuQuestion(
        if (left == null) stringResource(R.string.menu_quit_title_unknown) else pluralStringResource(R.plurals.menu_quit_title, left.left, left.left), body,
        stringResource(R.string.menu_cancel), stringResource(R.string.menu_quit_do), onCancel, onQuit,
    )
}

/**
 * About Herb's Remixer (design/about.png): the icon, the name, the version scripts/version.sh gave the build, the
 * line, the author, the repo's link (opens the browser) and one Close.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AboutDialog(version: String, code: String, onLink: () -> Unit, onClose: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    TopDialog(onClose) {
        Column(
            Modifier.fillMaxWidth().padding(start = 24.dp, end = 24.dp, top = 24.dp, bottom = 20.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            AppIcon()
            Spacer(Modifier.height(24.dp))
            Text(stringResource(R.string.app_name), fontSize = 22.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center, color = scheme.onSurface)
            Spacer(Modifier.height(10.dp))
            Text(stringResource(R.string.menu_about_version, version, code), fontSize = 15.sp, textAlign = TextAlign.Center, color = scheme.onSurfaceVariant)
            Spacer(Modifier.height(14.dp))
            Text(stringResource(R.string.menu_about_line), fontSize = 16.sp, textAlign = TextAlign.Center, color = scheme.onSurface)
            Spacer(Modifier.height(14.dp))
            Text(stringResource(R.string.menu_about_by), fontSize = 15.sp, textAlign = TextAlign.Center, color = scheme.onSurfaceVariant)
            val link = stringResource(R.string.menu_about_link)
            val tip = stringResource(R.string.menu_about_link_tip)
            TooltipBox(
                positionProvider = TooltipDefaults.rememberPlainTooltipPositionProvider(),
                tooltip = {
                    PlainTooltip {
                        Column(Modifier.padding(vertical = 2.dp)) { Text(link, fontWeight = FontWeight.Bold); Text(tip) }
                    }
                },
                state = rememberTooltipState(),
            ) {
                Text(
                    link, fontSize = 15.sp, textAlign = TextAlign.Center, color = scheme.primary,
                    modifier = Modifier.heightIn(min = 48.dp).clickable(onClick = onLink).padding(horizontal = 8.dp, vertical = 14.dp)
                        .semantics { role = Role.Button; contentDescription = "$link: $tip" },
                )
            }
            Spacer(Modifier.height(16.dp))
            Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.CenterEnd) {
                Button(onClick = onClose, modifier = Modifier.heightIn(min = 48.dp)) {
                    Text(stringResource(R.string.menu_close), fontWeight = FontWeight.Bold)
                }
            }
        }
    }
}

/** The launcher icon's two layers (icon/adaptive-*.svg), cut to a rounded square as the mockup draws it. */
@Composable
private fun AppIcon(modifier: Modifier = Modifier) {
    val label = stringResource(R.string.menu_about_icon)
    Box(
        modifier.size(96.dp).clip(RoundedCornerShape(24.dp)).semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        // An adaptive layer is 108 units with the 72 in the middle in sight: 96 dp in sight is 144 dp a layer.
        Image(painterResource(R.drawable.ic_launcher_background), null, Modifier.requiredSize(144.dp))
        Image(painterResource(R.drawable.ic_launcher_foreground), null, Modifier.requiredSize(144.dp))
    }
}

/** A crash last time: its kept report offered to share; Not Now first (as Cancel is) keeps it for the next start. */
@Composable
fun CrashOffer(onLater: () -> Unit, onShare: () -> Unit) {
    MenuQuestion(
        stringResource(R.string.menu_crash_title), stringResource(R.string.menu_crash_body),
        stringResource(R.string.menu_crash_later), stringResource(R.string.menu_crash_share), onLater, onShare,
    )
}

/** Help: HELP.md (menu_help_text) as a full screen with ← back. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HelpScreen(onBack: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val blocks = helpBlocks(stringResource(R.string.menu_help_text))
    val back = stringResource(R.string.menu_help_back)
    val backTip = stringResource(R.string.menu_help_back_tip)
    Dialog(onDismissRequest = onBack, properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
        Surface(Modifier.fillMaxSize(), color = scheme.background) {
            Column(Modifier.fillMaxSize()) {
                // The top bar as in Settings: under the status bar, 64 high, the ← at 4 from the edge.
                Row(Modifier.fillMaxWidth().statusBarsPadding().heightIn(min = 64.dp).padding(horizontal = 4.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                    TooltipBox(
                        positionProvider = TooltipDefaults.rememberPlainTooltipPositionProvider(),
                        tooltip = {
                            PlainTooltip { Column(Modifier.padding(vertical = 2.dp)) { Text(back, fontWeight = FontWeight.Bold); Text(backTip) } }
                        },
                        state = rememberTooltipState(),
                    ) {
                        IconButton(onClick = onBack, modifier = Modifier.size(48.dp).semantics { contentDescription = "$back: $backTip" }) {
                            Icon(Icons.AutoMirrored.Outlined.ArrowBack, contentDescription = null, tint = scheme.onSurface)
                        }
                    }
                    val title = (blocks.firstOrNull() as? HelpBlock.Title)?.text.orEmpty()
                    Text(title, fontSize = 22.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface,
                        modifier = Modifier.padding(start = 8.dp).semantics { heading() })
                }
                Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).navigationBarsPadding().padding(start = 20.dp, end = 20.dp, bottom = 32.dp)) {
                    blocks.forEach { b ->
                        when (b) {
                            is HelpBlock.Title -> Unit
                            is HelpBlock.Heading -> Text(
                                b.text, fontSize = 18.sp, fontWeight = FontWeight.Bold, color = scheme.onSurface,
                                modifier = Modifier.padding(top = 20.dp, bottom = 6.dp).semantics { heading() },
                            )
                            is HelpBlock.Para -> Text(rich(b.text), fontSize = 15.sp, lineHeight = 22.sp, color = scheme.onSurface,
                                modifier = Modifier.padding(vertical = 6.dp))
                            is HelpBlock.Item -> Row(Modifier.padding(vertical = 4.dp)) {
                                Text("•", fontSize = 15.sp, lineHeight = 22.sp, color = scheme.onSurfaceVariant, modifier = Modifier.width(18.dp))
                                Text(rich(b.text), fontSize = 15.sp, lineHeight = 22.sp, color = scheme.onSurface)
                            }
                        }
                    }
                }
            }
        }
    }
}

private fun rich(text: String) = buildAnnotatedString {
    boldRuns(text).forEach { (s, bold) -> if (bold) withStyle(SpanStyle(fontWeight = FontWeight.Bold)) { append(s) } else append(s) }
}
