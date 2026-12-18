package com.dnklhrzmnn.herbsremixer.ui.job.shell

import android.content.Context
import kotlin.concurrent.withLock
import java.util.concurrent.locks.ReentrantLock
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.os.Build
import android.os.Environment
import android.os.Handler
import android.os.Looper
import com.dnklhrzmnn.herbsremixer.BuildConfig
import com.dnklhrzmnn.herbsremixer.core.AddWay
import com.dnklhrzmnn.herbsremixer.core.AddedItem
import com.dnklhrzmnn.herbsremixer.core.BackendException
import com.dnklhrzmnn.herbsremixer.core.BackendInterface
import com.dnklhrzmnn.herbsremixer.core.Change
import com.dnklhrzmnn.herbsremixer.core.Listener
import com.dnklhrzmnn.herbsremixer.core.NetworkKind
import com.dnklhrzmnn.herbsremixer.core.NetworkWatch
import com.dnklhrzmnn.herbsremixer.core.fakeBackend
import com.dnklhrzmnn.herbsremixer.core.realBackend
import java.io.File
import java.util.concurrent.CopyOnWriteArrayList

/**
 * The app's one Backend and its one listener, shared out to every screen that watches it (the backend takes a single
 * Listener, so the job's frame and its steps can't each set their own). The real backend on hrx-core (R20) once
 * [init] has the app's context (RemixerApp does it first thing); the fake, with the mockups' sample data, without
 * one and under Robolectric, so the screens' JVM tests and pictures stay as they were.
 */
object CoreLink {
    @Volatile private var context: Context? = null

    /** Gives the app's context; call before the first use of [backend]. */
    fun init(context: Context) {
        this.context = context.applicationContext
    }

    val backend: BackendInterface by lazy {
        val c = context
        if (c == null || Build.FINGERPRINT == "robolectric") fakeBackend() else (real(c) as OnPaths).also { it.cleanAfterRestart() }
    }

    /** The real backend in the app's storage, writing under the phone's shared storage ("Music/…"). */
    fun real(c: Context, dataDir: File = File(c.filesDir, "core")): BackendInterface {
        val net = c.getSystemService(ConnectivityManager::class.java)
        val watch = object : NetworkWatch {
            override fun network(): NetworkKind {
                val caps = net?.getNetworkCapabilities(net.activeNetwork) ?: return NetworkKind.NONE
                return when {
                    caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> NetworkKind.WIFI
                    caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) -> NetworkKind.OTHER
                    else -> NetworkKind.NONE
                }
            }
        }
        @Suppress("DEPRECATION") // The shared storage's root: the core writes there by path.
        val shared = Environment.getExternalStorageDirectory().path
        val core = realBackend(dataDir.path, shared, BuildConfig.ACOUSTID_CLIENT_KEY, watch)
        return OnPaths(c, core)
    }

    private val watchers = CopyOnWriteArrayList<(Change) -> Unit>()
    private val main by lazy { Handler(Looper.getMainLooper()) }
    @Volatile private var listening = false

    /** Calls [onChange] on the main thread after each change, until the returned handle is closed. */
    fun watch(onChange: (Change) -> Unit): AutoCloseable {
        synchronized(this) {
            if (!listening) {
                backend.setListener(object : Listener {
                    override fun changed(change: Change) {
                        main.post { watchers.forEach { it(change) } }
                    }
                })
                listening = true
            }
        }
        watchers += onChange
        return AutoCloseable { watchers -= onChange }
    }
}

/** Resolve picked URIs to paths and keep copies while an Import row or job needs them. */
class OnPaths(private val context: Context, private val core: BackendInterface) : BackendInterface by core {
    private val writes = ReentrantLock()
    internal val originals: Originals = Originals(context, core) { finishCompleted() }

    // Real has already recovered the queue. Stale prompts cannot authorize deletion after restart.
    internal fun cleanAfterRestart() {
        originals.keepAfterRestart()
        finishCompleted()
    }

    private fun finishCompleted(): Unit = writes.withLock {
        if (originals.awaitingChoice()) return@withLock
        runCatching { core.forgetCompleted() }.onFailure {
            Handler(context.mainLooper).post {
                android.widget.Toast.makeText(context, com.dnklhrzmnn.herbsremixer.R.string.cleanup_failed,
                    android.widget.Toast.LENGTH_LONG).show()
            }
        }
        tidy()
    }
    private val files = LocalFiles(context)
    // During staging and Start some private copies belong to neither a visible row nor a job.
    private val imports = ReentrantLock()

    private val skipped = java.util.concurrent.atomic.AtomicReference<List<String>>(emptyList())

    override fun takeImportWarnings(): List<String> =
        skipped.getAndSet(emptyList()) + core.takeImportWarnings()

    override fun add(uris: List<String>, way: AddWay): List<AddedItem> = imports.withLock {
        // Each pick owns its own path map. A later import at the same path cannot
        // change the document or digest attached to this pick's immutable file ID.
        val documents = mutableMapOf<String, android.net.Uri>()
        val picked = LocalFiles(context) { path, uri -> documents[path] = uri }
        // Pickers hand songs over in the order they were tapped; Import lists them, and the job takes them, by name.
        val (paths, sortedUris) = try {
            uris.map { picked.path(it) to it }.sortedWith(compareBy(LocalFiles.BY_NAME) { it.first }).unzip()
        } catch (e: Exception) {
            throw BackendException.Io(e.message ?: e.toString())
        } finally {
            skipped.set(picked.skipped.toList())
        }
        core.add(paths, way).also { rows ->
            rows.flatMap { it.files }.forEach { file ->
                picked.bindTreeChild(file.uri, paths, sortedUris)
                documents[file.uri]?.let { uri -> runCatching { originals.bind(file, uri) } }
            }
        }
    }

    override fun start(): List<ULong> = imports.withLock { core.start().also { tidy() } }

    override fun startSelected(selected: List<ULong>): List<ULong> = imports.withLock { core.startSelected(selected).also { tidy() } }

    override fun write(jobId: ULong, splitAnyway: Boolean): com.dnklhrzmnn.herbsremixer.core.WriteOutcome = writes.withLock {
        val sources = runCatching { originals.snapshot(jobId) }.getOrNull().orEmpty()
        core.write(jobId, splitAnyway).also {
            // A provider error must never turn a completed audio write into a failed job.
            runCatching { originals.completed(it.historyId, sources) }
            finishCompleted()
        }
    }

    override fun removeJob(id: ULong, deleteOutputs: Boolean) = core.removeJob(id, deleteOutputs).also { tidy() }

    /** Check the remaining jobs and discard unused private copies just once for a whole selection. */
    internal fun removeSelected(ids: List<ULong>): Result<Unit> {
        val failures = ids.mapNotNull { runCatching { core.removeJob(it, false) }.exceptionOrNull() }
        tidy()
        return failures.firstOrNull()?.let { Result.failure<Unit>(it) } ?: Result.success(Unit)
    }

    override fun cancelJob(id: ULong) = core.cancelJob(id).also { tidy() }

    override fun clearAdded() = imports.withLock { core.clearAdded().also { tidy() } }

    override fun removeAdded(id: ULong) = imports.withLock { core.removeAdded(id).also { tidy() } }

    /** Any read that fails skips the tidy: a copy is never dropped on a guess. */
    private fun tidy() {
        // Queue cleanup can be requested on another thread. Never wait for a slow provider.
        if (!imports.tryLock()) return
        try {
            discardUnused()
        } finally {
            imports.unlock()
        }
    }

    private fun discardUnused() {
        runCatching {
            // Identification can split a job between separate queue and job reads.
            val used = core.added().flatMap { it.files } + core.queuedFiles()
            files.forget(used.map { it.uri }.toSet())
            originals.forget(used.map { it.id }.toSet())
        }
    }
}
