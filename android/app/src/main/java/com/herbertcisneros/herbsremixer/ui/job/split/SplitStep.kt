package com.herbertcisneros.herbsremixer.ui.job.split

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier


/** A job's Split step, the waveform editor (§4). A placeholder until its piece (R24) draws it from design/. */
@Composable
fun SplitStep(jobId: String) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Text("Split", color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
