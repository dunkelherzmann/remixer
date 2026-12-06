package com.herbertcisneros.herbsremixer.ui.job.release

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier


/** A job's Release step (§10.3). A placeholder until its piece (R25) draws it from design/. */
@Composable
fun ReleaseStep(jobId: String) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Text("Release", color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
