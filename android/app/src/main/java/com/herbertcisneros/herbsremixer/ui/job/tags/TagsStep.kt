package com.herbertcisneros.herbsremixer.ui.job.tags

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier


/** A job's Tags step (§10.4). A placeholder until its piece (R26) draws it from design/. */
@Composable
fun TagsStep(jobId: String) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Text("Tags", color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
