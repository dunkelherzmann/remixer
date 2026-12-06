package com.herbertcisneros.herbsremixer.ui.job.shell

import androidx.compose.runtime.Composable
import com.herbertcisneros.herbsremixer.nav.Navigator
import com.herbertcisneros.herbsremixer.ui.job.split.SplitStep

/**
 * A job as its own full screen (§10): ←, its steps Split · Release · Tags and its ⋮ menu. A placeholder until its
 * piece (R23) draws the frame; the steps are R24's SplitStep, R25's ReleaseStep and R26's TagsStep.
 */
@Composable
fun JobScreen(jobId: String, nav: Navigator) {
    SplitStep(jobId)
}
