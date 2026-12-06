package com.herbertcisneros.herbsremixer.ui.menu

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import com.herbertcisneros.herbsremixer.nav.Navigator

/**
 * ☰ Menu (design/menu.png): Settings, Trash, Back Up…, Restore from Backup…, Help, About, Quit. A placeholder until
 * its piece (R31) draws it; until then the menu closes at once.
 */
@Composable
fun MainMenu(nav: Navigator, onDismiss: () -> Unit) {
    LaunchedEffect(Unit) { onDismiss() }
}
