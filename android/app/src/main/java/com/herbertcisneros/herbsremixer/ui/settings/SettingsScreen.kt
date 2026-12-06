package com.herbertcisneros.herbsremixer.ui.settings

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import com.herbertcisneros.herbsremixer.nav.Navigator

/** Settings (§12). A placeholder until its piece (R29) draws it from design/. */
@Composable
fun SettingsScreen(nav: Navigator) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Text("Settings", color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
