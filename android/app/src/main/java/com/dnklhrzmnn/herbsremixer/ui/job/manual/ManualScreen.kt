package com.dnklhrzmnn.herbsremixer.ui.job.manual

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import com.dnklhrzmnn.herbsremixer.nav.Navigator
import com.dnklhrzmnn.herbsremixer.ui.job.shell.CoreLink
import kotlinx.coroutines.Dispatchers

/** Edit Tags for job [jobId] on the app's backend, a full screen with ←; Apply, ← and Cancel go back to the job. */
@Composable
fun ManualScreen(jobId: String, nav: Navigator, search: Boolean = false) {
    val id = jobId.toULongOrNull()
    if (id == null) {
        LaunchedEffect(Unit) { nav.back() }
        return
    }
    val source = remember(id) { BackendManual(CoreLink.backend, id) }
    ManualEditor(source, Dispatchers.IO, onDone = { nav.back() }, startView = if (search) ManualView.SEARCH else ManualView.FORM)
}
