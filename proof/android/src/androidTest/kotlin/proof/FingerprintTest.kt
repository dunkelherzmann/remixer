package proof

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.lalilu.fpcalc.Fpcalc
import com.lalilu.fpcalc.FpcalcParams
import org.json.JSONObject
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/**
 * Fingerprints every file under the app's files folder `in/` (copied there by ../../run-device.sh) with
 * cy745/fpcalc, as fpcalc does by default (first 120 s, algorithm 2), and writes one JSON line per file to
 * `out/fingerprints.jsonl`.
 */
@RunWith(AndroidJUnit4::class)
class FingerprintTest {
    @Test
    fun fingerprintAll() {
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        val root = ctx.filesDir
        val files = File(root, "in").walkTopDown().filter { it.isFile }.sortedBy { it.path }.toList()
        assertTrue("no files in ${root}/in", files.isNotEmpty())
        val out = File(root, "out").apply { mkdirs() }.resolve("fingerprints.jsonl")
        out.bufferedWriter().use { w ->
            for (f in files) {
                val t0 = System.nanoTime()
                val r = Fpcalc.calc(FpcalcParams(targetFilePath = f.path))
                val ms = (System.nanoTime() - t0) / 1_000_000
                w.write(JSONObject().apply {
                    put("file", f.relativeTo(File(root, "in")).path)
                    put("duration_ms", r.sourceDurationMs)
                    put("fingerprint", r.fingerprint ?: "")
                    put("error", r.errorMessage ?: "")
                    put("sample_rate", r.sourceSampleRate)
                    put("channels", r.sourceChannels)
                    put("elapsed_ms", ms)
                }.toString())
                w.newLine()
            }
        }
    }
}
