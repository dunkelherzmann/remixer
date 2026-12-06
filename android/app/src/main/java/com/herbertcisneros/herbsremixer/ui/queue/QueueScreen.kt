package com.herbertcisneros.herbsremixer.ui.queue

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import com.herbertcisneros.herbsremixer.nav.Navigator

/** Queue (§8, §10.5). A placeholder until its piece (R27) draws it from design/. */
@Composable
fun QueueScreen(nav: Navigator) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Text("Queue", color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
