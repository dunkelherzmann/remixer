package com.dnklhrzmnn.herbsremixer.service

import kotlinx.coroutines.flow.MutableStateFlow

/**
 * Where the window should go when something outside it opens the app: the notification's Open Queue, or files the
 * Share sheet sent (to Import). The navigation reads [open] and sets it back to null.
 */
object AppLinks {
    const val OPEN_QUEUE = "com.dnklhrzmnn.herbsremixer.OPEN_QUEUE"
    const val QUEUE = "queue"
    const val IMPORT = "import"

    val open = MutableStateFlow<String?>(null)
}
