package com.dnklhrzmnn.herbsremixer.ui.job.split

import android.content.Context
import android.media.MediaPlayer
import android.net.Uri
import android.os.Handler
import android.os.Looper
import com.dnklhrzmnn.herbsremixer.core.BackendInterface
import com.dnklhrzmnn.herbsremixer.core.SplitView
import com.dnklhrzmnn.herbsremixer.core.Waveform

/**
 * The backend's Split calls for one job (§4): what the editor reads and changes. Each change returns the new view;
 * a refusal throws (BackendException), and its message is what the step says.
 */
interface SplitSource {
    fun split(): SplitView
    fun waveform(fromMs: Long, toMs: Long, buckets: Int): Waveform
    fun add(atMs: Long): SplitView
    fun remove(id: ULong): SplitView
    fun move(id: ULong, atMs: Long): SplitView
    fun snap(id: ULong): SplitView
    fun sideStart(id: ULong, on: Boolean): SplitView
    fun checked(id: ULong): SplitView
    /** Detect Silence…: the gaps, then the number of tracks when one is given; all of it or nothing. */
    fun detect(thresholdDb: Int, minMs: Long, tracks: Int?): Detected
    fun undo(): SplitView
    /** Detect Silence…'s starting values: Settings' threshold and minimum duration. */
    fun silenceDefaults(): Pair<Int, Long>
}

/** What Detect Silence… made, and how many Undo steps take it back (each backend change is one). */
data class Detected(val view: SplitView, val steps: Int)

/** [SplitSource] on the app's backend. */
class BackendSource(private val backend: BackendInterface, private val job: ULong) : SplitSource {
    override fun split() = backend.split(job)
    override fun waveform(fromMs: Long, toMs: Long, buckets: Int) =
        backend.waveform(job, fromMs.toULong(), toMs.toULong(), buckets.toUInt())
    override fun add(atMs: Long) = backend.addSplitPoint(job, atMs.toULong())
    override fun remove(id: ULong) = backend.removeSplitPoint(job, id)
    override fun move(id: ULong, atMs: Long) = backend.moveSplitPoint(job, id, atMs.toULong())
    override fun snap(id: ULong) = backend.snapToSilence(job, id)
    override fun sideStart(id: ULong, on: Boolean) = backend.setSideStart(job, id, on)
    override fun checked(id: ULong) = backend.markChecked(job, id)
    override fun detect(thresholdDb: Int, minMs: Long, tracks: Int?): Detected {
        val before = backend.split(job).points
        val found = backend.detectSilence(job, thresholdDb.toShort(), minMs.toUInt())
        val steps = if (found.points != before) 1 else 0
        if (tracks == null || tracks <= 0) return Detected(found, steps)
        // Two backend changes: a refused track count takes the detection back too, so nothing is half done.
        val counted = try {
            backend.setTrackCount(job, tracks.toUInt())
        } catch (e: Exception) {
            if (steps > 0) runCatching { backend.undoSplit(job) }
            throw e
        }
        return Detected(counted, steps + if (counted.points != found.points) 1 else 0)
    }
    override fun undo() = backend.undoSplit(job)
    override fun silenceDefaults(): Pair<Int, Long> =
        backend.settings().let { it.silenceThresholdDb.toInt() to it.minSilenceMs.toLong() }
}

/** Plays a stretch of the job's file: Preview (2 s either side of a split point). */
interface Previewer {
    /** Plays [fromMs]..[toMs], telling [at] where it is about every 50 ms and [done] when it stops (true: it
     *  couldn't play the file). */
    fun play(fromMs: Long, toMs: Long, at: (Long) -> Unit, done: (failed: Boolean) -> Unit)
    fun stop()
}

/**
 * [Previewer] on Android's MediaPlayer, which plays the file's content URI with no copy. Media3 isn't one of the
 * app's libraries; a 4 s stretch needs nothing it adds.
 */
class MediaPreviewer(private val context: Context, private val uri: String) : Previewer {
    private var player: MediaPlayer? = null
    private val main = Handler(Looper.getMainLooper())
    private var ticker: Runnable? = null
    private var onDone: ((Boolean) -> Unit)? = null

    override fun play(fromMs: Long, toMs: Long, at: (Long) -> Unit, done: (failed: Boolean) -> Unit) {
        stop()
        onDone = done
        val p = MediaPlayer()
        player = p
        val ok = runCatching {
            p.setDataSource(context, Uri.parse(uri))
            p.setOnPreparedListener {
                it.seekTo(fromMs, MediaPlayer.SEEK_CLOSEST)
                it.start()
                val tick = object : Runnable {
                    override fun run() {
                        val now = runCatching { p.currentPosition.toLong() }.getOrDefault(toMs)
                        if (player !== p) return
                        if (now >= toMs) stop() else { at(now); main.postDelayed(this, 50) }
                    }
                }
                ticker = tick
                main.post(tick)
            }
            p.setOnCompletionListener { stop() }
            p.setOnErrorListener { _, _, _ -> end(true); true }
            p.prepareAsync()
        }.isSuccess
        if (!ok) end(true)
    }

    override fun stop() = end(false)

    private fun end(failed: Boolean) {
        ticker?.let { main.removeCallbacks(it) }
        ticker = null
        player?.let { runCatching { it.stop() }; it.release() }
        player = null
        onDone?.also { onDone = null }?.invoke(failed)
    }
}
