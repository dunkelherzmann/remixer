package com.herbertcisneros.herbsremixer.ui.history

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import com.herbertcisneros.herbsremixer.nav.Navigator

/** History (§10.6, §11). A placeholder until its piece (R28) draws it from design/. */
@Composable
fun HistoryScreen(nav: Navigator) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Text("History", color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
