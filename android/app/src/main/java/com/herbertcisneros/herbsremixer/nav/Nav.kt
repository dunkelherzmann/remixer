package com.herbertcisneros.herbsremixer.nav

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.PlaylistPlay
import androidx.compose.material.icons.outlined.SaveAlt
import androidx.compose.material.icons.outlined.History
import androidx.compose.material.icons.outlined.Menu
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBarItemColors
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.rememberTooltipState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.SnapshotStateList
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.res.stringResource
import com.herbertcisneros.herbsremixer.R
import com.herbertcisneros.herbsremixer.ui.history.HistoryScreen
import com.herbertcisneros.herbsremixer.ui.importscreen.ImportScreen
import com.herbertcisneros.herbsremixer.ui.job.shell.JobScreen
import com.herbertcisneros.herbsremixer.ui.menu.MainMenu
import com.herbertcisneros.herbsremixer.ui.queue.QueueScreen
import com.herbertcisneros.herbsremixer.ui.settings.SettingsScreen
import com.herbertcisneros.herbsremixer.ui.trash.TrashScreen

/** Where the app can be (design/layout.md, How you get around). */
sealed interface Dest {
    /** The three main screens in the bottom bar. */
    data object Import : Dest
    data object Queue : Dest
    data object History : Dest
    /** Full screens with ← (no bottom bar): a job, and Settings and Trash from ☰. */
    data class Job(val jobId: String) : Dest
    data object Settings : Dest
    data object Trash : Dest
}

/** What a screen uses to move around: open a screen, or go back (←, the system's Back). */
interface Navigator {
    fun open(dest: Dest)
    fun back()
}

private fun Dest.key(): String = when (this) {
    Dest.Import -> "import"; Dest.Queue -> "queue"; Dest.History -> "history"
    Dest.Settings -> "settings"; Dest.Trash -> "trash"; is Dest.Job -> "job:$jobId"
}

private fun destOf(key: String): Dest = when {
    key.startsWith("job:") -> Dest.Job(key.removePrefix("job:"))
    else -> mapOf("import" to Dest.Import, "queue" to Dest.Queue, "history" to Dest.History,
        "settings" to Dest.Settings, "trash" to Dest.Trash)[key] ?: Dest.Import
}

private val StackSaver = listSaver<SnapshotStateList<Dest>, String>(
    save = { stack -> stack.map { it.key() } },
    restore = { keys -> mutableStateListOf(*keys.map(::destOf).toTypedArray()) },
)

private data class Tab(val dest: Dest, val label: Int, val tip: Int, val icon: ImageVector)

private val Tabs = listOf(
    Tab(Dest.Import, R.string.nav_import, R.string.nav_import_tip, Icons.Outlined.SaveAlt),
    Tab(Dest.Queue, R.string.nav_queue, R.string.nav_queue_tip, Icons.AutoMirrored.Outlined.PlaylistPlay),
    Tab(Dest.History, R.string.nav_history, R.string.nav_history_tip, Icons.Outlined.History),
)

/**
 * The app: a stack of screens. The bottom bar (Import, Queue, History, then ☰ Menu) shows on the three main screens;
 * a job, Settings and Trash cover it with their own ←. The app opens on Import. The stack survives rotation and
 * the process being stopped (rememberSaveable).
 */
@Composable
fun RemixerApp() {
    val stack = rememberSaveable(saver = StackSaver) { mutableStateListOf<Dest>(Dest.Import) }
    var menuOpen by rememberSaveable { mutableStateOf(false) }
    val nav = remember(stack) {
        object : Navigator {
            override fun open(dest: Dest) {
                if (dest is Dest.Import || dest is Dest.Queue || dest is Dest.History) {
                    stack.clear(); stack.add(dest)
                } else {
                    stack.add(dest)
                }
            }
            override fun back() { if (stack.size > 1) stack.removeAt(stack.lastIndex) }
        }
    }
    val top = stack.last()
    BackHandler(enabled = stack.size > 1) { nav.back() }
    val main = top is Dest.Import || top is Dest.Queue || top is Dest.History
    Scaffold(
        bottomBar = {
            if (main) BottomBar(top, onTab = { nav.open(it) }, onMenu = { menuOpen = true })
        },
    ) { padding ->
        Box(Modifier.fillMaxSize().padding(padding)) {
            when (top) {
                Dest.Import -> ImportScreen(nav)
                Dest.Queue -> QueueScreen(nav)
                Dest.History -> HistoryScreen(nav)
                Dest.Settings -> SettingsScreen(nav)
                Dest.Trash -> TrashScreen(nav)
                is Dest.Job -> JobScreen(top.jobId, nav)
            }
        }
    }
    if (menuOpen) MainMenu(nav, onDismiss = { menuOpen = false })
}

/** Material lays its items out for an 80 dp bar; in 64 they sit high, so they move down to centre the pill and label. */
private val ItemShift = 6.dp

/** Android's bottom navigation bar, flat on the background as the Files app's bars are; ☰ is its last item. */
@Composable
private fun BottomBar(current: Dest, onTab: (Dest) -> Unit, onMenu: () -> Unit) {
    // design/layout.md 'Sizes': the bar is 64 high above the gesture bar; the item in sight has a bold label in the
    // text colour, the others a regular one in the secondary colour.
    val scheme = MaterialTheme.colorScheme
    val colors = NavigationBarItemDefaults.colors(
        indicatorColor = scheme.secondaryContainer,
        selectedTextColor = scheme.onSurface,
        unselectedTextColor = scheme.onSurfaceVariant,
    )
    val gesture = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    NavigationBar(containerColor = scheme.background, modifier = Modifier.height(64.dp + gesture)) {
        Tabs.forEach { tab ->
            val selected = current == tab.dest
            BarItem(stringResource(tab.label), stringResource(tab.tip), tab.icon, selected, colors) { onTab(tab.dest) }
        }
        BarItem(stringResource(R.string.nav_menu), stringResource(R.string.nav_menu_tip), Icons.Outlined.Menu, false, colors, onMenu)
    }
}

/** One item of the bar; a long press shows its tooltip (its name, then what it holds), as every control's does. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun RowScope.BarItem(
    label: String,
    tip: String,
    icon: ImageVector,
    selected: Boolean,
    colors: NavigationBarItemColors,
    onClick: () -> Unit,
) {
    // TooltipBox passes no weight on to the bar's row: the Box holds it, and the inner Row gives the item its scope.
    Box(Modifier.weight(1f).fillMaxHeight()) {
        TooltipBox(
            positionProvider = TooltipDefaults.rememberPlainTooltipPositionProvider(),
            tooltip = {
                PlainTooltip {
                    Column(Modifier.padding(vertical = 2.dp)) {
                        Text(label, fontWeight = FontWeight.Bold)
                        Text(tip)
                    }
                }
            },
            state = rememberTooltipState(),
        ) {
            Row(Modifier.fillMaxSize()) {
                NavigationBarItem(
                    selected = selected,
                    modifier = Modifier.padding(top = ItemShift),
                    onClick = onClick,
                    icon = { Icon(icon, contentDescription = null) },
                    label = { Text(label, fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal) },
                    colors = colors,
                )
            }
        }
    }
}
