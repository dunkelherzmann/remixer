package com.herbertcisneros.herbsremixer.ui.importscreen

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import com.herbertcisneros.herbsremixer.nav.Navigator

/** Import (SPECIFICATION.md §10.1). A placeholder until its piece (R22) draws it from design/. */
@Composable
fun ImportScreen(nav: Navigator) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Text("Import", color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
