package com.dnklhrzmnn.herbsremixer.nav

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.PlaylistPlay
import androidx.compose.material.icons.outlined.SaveAlt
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
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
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
import com.dnklhrzmnn.herbsremixer.R
import com.dnklhrzmnn.herbsremixer.service.AppLinks
import com.dnklhrzmnn.herbsremixer.ui.importscreen.ImportScreen
import com.dnklhrzmnn.herbsremixer.ui.job.manual.ManualScreen
import com.dnklhrzmnn.herbsremixer.ui.job.shell.JobScreen
import com.dnklhrzmnn.herbsremixer.ui.menu.MainMenu
import com.dnklhrzmnn.herbsremixer.ui.menu.StartChecks
import com.dnklhrzmnn.herbsremixer.ui.queue.QueueScreen
import com.dnklhrzmnn.herbsremixer.ui.queue.rememberQueueCount
import com.dnklhrzmnn.herbsremixer.ui.settings.SettingsScreen

/** Where the app can be (design/layout.md, How you get around). */
sealed interface Dest {
    /** The two main screens in the bottom bar. */
    data object Import : Dest
    data object Queue : Dest
    /** Full screens with ← (no bottom bar): a job and Settings from ☰. */
    data class Job(val jobId: String) : Dest
    /** Edit Tags for a job: tagging its songs by hand; [search] opens it on Search MusicBrainz. */
    data class EditTags(val jobId: String, val search: Boolean = false) : Dest
    data object Settings : Dest
}

/** What a screen uses to move around: open a screen, or go back (←, the system's Back). */
interface Navigator {
    fun open(dest: Dest)
    fun back()
}

private fun Dest.key(): String = when (this) {
    Dest.Import -> "import"; Dest.Queue -> "queue"
    Dest.Settings -> "settings"; is Dest.Job -> "job:$jobId"; is Dest.EditTags -> (if (search) "search:" else "tags:") + jobId
}

private fun destOf(key: String): Dest = when {
    key.startsWith("job:") -> Dest.Job(key.removePrefix("job:"))
    key.startsWith("tags:") -> Dest.EditTags(key.removePrefix("tags:"))
    key.startsWith("search:") -> Dest.EditTags(key.removePrefix("search:"), search = true)
    else -> mapOf("import" to Dest.Import, "queue" to Dest.Queue,
        "settings" to Dest.Settings)[key] ?: Dest.Import
}

private val StackSaver = listSaver<SnapshotStateList<Dest>, String>(
    save = { stack -> stack.map { it.key() } },
    restore = { keys -> mutableStateListOf(*keys.map(::destOf).toTypedArray()) },
)

private data class Tab(val dest: Dest, val label: Int, val tip: Int, val icon: ImageVector)

private val Tabs = listOf(
    Tab(Dest.Import, R.string.nav_import, R.string.nav_import_tip, Icons.Outlined.SaveAlt),
    Tab(Dest.Queue, R.string.nav_queue, R.string.nav_queue_tip, Icons.AutoMirrored.Outlined.PlaylistPlay),
)

/**
 * The app: a stack of screens. The bottom bar (Import, Queue, then ☰ Menu) shows on the two main screens;
 * a job and Settings cover it with their own ←. The app opens on Import. The stack survives rotation and
 * the process being stopped (rememberSaveable).
 */
@Composable
fun RemixerApp() {
    val stack = rememberSaveable(saver = StackSaver) { mutableStateListOf<Dest>(Dest.Import) }
    var menuOpen by rememberSaveable { mutableStateOf(false) }
    val nav = remember(stack) {
        object : Navigator {
            override fun open(dest: Dest) {
                if (dest is Dest.Import || dest is Dest.Queue) {
                    stack.clear(); stack.add(dest)
                } else {
                    stack.add(dest)
                }
            }
            override fun back() { if (stack.size > 1) stack.removeAt(stack.lastIndex) }
        }
    }
    // The notification's Open Queue and the Share sheet's files (service/AppLinks.kt) say where to go.
    val link by AppLinks.open.collectAsState()
    LaunchedEffect(link) {
        when (link) {
            AppLinks.QUEUE -> { menuOpen = false; nav.open(Dest.Queue) }
            AppLinks.IMPORT -> { menuOpen = false; nav.open(Dest.Import) }
            else -> return@LaunchedEffect
        }
        AppLinks.open.value = null
    }
    val top = stack.last()
    BackHandler(enabled = stack.size > 1) { nav.back() }
    val main = top is Dest.Import || top is Dest.Queue
    val importState = androidx.compose.runtime.saveable.rememberSaveableStateHolder()
    val count = rememberQueueCount()
    Scaffold(
        bottomBar = {
            if (main) BottomBar(top, count.waiting, count.jobs, onTab = { menuOpen = false; nav.open(it) }, onMenu = { menuOpen = true }, menuOpen = menuOpen)
        },
    ) { padding ->
        Box(Modifier.fillMaxSize().padding(padding).consumeWindowInsets(padding)) {
            when (top) {
                Dest.Import -> importState.SaveableStateProvider("import") { ImportScreen(nav) }
                Dest.Queue -> QueueScreen(nav)
                Dest.Settings -> SettingsScreen(nav)
                is Dest.Job -> JobScreen(top.jobId, nav)
                is Dest.EditTags -> ManualScreen(top.jobId, nav, top.search)
            }
            // ☰'s sheet covers the screen in sight but not the bar, where Menu shows selected (design/menu.png).
            if (menuOpen) MainMenu(nav, onDismiss = { menuOpen = false })
        }
    }
    StartChecks()
}

/** Material lays its items out for an 80 dp bar; in 64 they sit high, so they move down to centre the pill and label. */
private val ItemShift = 6.dp

/** Android's bottom navigation bar, flat on the background as the Files app's bars are; ☰ is its last item. Queue
 *  carries Android's count badge of the [waiting] jobs [2]. */
@Composable
internal fun BottomBar(current: Dest, waiting: Int, jobs: Int, onTab: (Dest) -> Unit, onMenu: () -> Unit, menuOpen: Boolean = false) {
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
            val selected = !menuOpen && current == tab.dest
            val badge = if (tab.dest == Dest.Queue) waiting else 0
            val label = stringResource(tab.label)
            // Queue's tooltip says what its number counts: "Queue, 2 wait for you" over "6 jobs; 2 wait for you to …".
            val (name, tip) = if (badge > 0) {
                val wait = pluralStringResource(R.plurals.queue_wait, badge, badge)
                stringResource(R.string.queue_bar_name, label, wait) to
                    stringResource(R.string.queue_bar_tip, pluralStringResource(R.plurals.queue_jobs, jobs, jobs), wait)
            } else label to stringResource(tab.tip)
            BarItem(label, tip, tab.icon, selected, colors, badge, tipName = name) { onTab(tab.dest) }
        }
        BarItem(stringResource(R.string.nav_menu), stringResource(R.string.nav_menu_tip), Icons.Outlined.Menu, menuOpen, colors, 0, onClick = onMenu)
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
    badge: Int,
    tipName: String = label,
    onClick: () -> Unit,
) {
    // TooltipBox passes no weight on to the bar's row: the Box holds it, and the inner Row gives the item its scope.
    Box(Modifier.weight(1f).fillMaxHeight()) {
        TooltipBox(
            positionProvider = TooltipDefaults.rememberPlainTooltipPositionProvider(),
            tooltip = {
                PlainTooltip {
                    Column(Modifier.padding(vertical = 2.dp)) {
                        Text(tipName, fontWeight = FontWeight.Bold)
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
                    icon = {
                        if (badge > 0) {
                            val said = pluralStringResource(R.plurals.queue_wait, badge, badge)
                            BadgedBox(badge = { Badge(Modifier.semantics { contentDescription = said }) { Text("$badge") } }) {
                                Icon(icon, contentDescription = null)
                            }
                        } else Icon(icon, contentDescription = null)
                    },
                    label = { Text(label, fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal) },
                    colors = colors,
                )
            }
        }
    }
}
