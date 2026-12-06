package com.herbertcisneros.herbsremixer.ui.trash

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import com.herbertcisneros.herbsremixer.nav.Navigator

/** Trash (§11). A placeholder until its piece (R30) draws it from design/. */
@Composable
fun TrashScreen(nav: Navigator) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Text("Trash", color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
