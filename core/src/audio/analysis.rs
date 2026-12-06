//! Loudness per 10 ms frame and waveform peaks, from mono samples.

use super::{AudioError, MonoReader};

/// The length of one analysis frame.
pub const FRAME_MS: u64 = 10;
/// How many peaks the overview of a whole file has (§4's top strip).
pub const OVERVIEW_PEAKS: usize = 1000;
/// The loudness of digital silence: a frame of zeros, in dBFS.
pub const SILENT_DB: f32 = -120.0;

/// What one decode of a file gives the Split step.
#[derive(Clone, Debug, PartialEq)]
pub struct Analysis {
    pub sample_rate: u32,
    /// Samples decoded, at `sample_rate`.
    pub samples: u64,
    /// RMS loudness of each 10 ms frame, in dBFS (−120 for digital silence, 0 for a full-scale square wave).
    pub db: Vec<f32>,
    /// The loudest sample of each 10 ms frame, 0–255 (255 is full scale): the zoomed strip.
    pub peaks: Vec<u8>,
    /// The whole file in [`OVERVIEW_PEAKS`] peaks (fewer for a file under 10 s): the overview.
    pub overview: Vec<u8>,
}

impl Analysis {
    pub fn length_ms(&self) -> u64 {
        self.samples * 1000 / self.sample_rate.max(1) as u64
    }

    /// The peaks of `from_ms`–`to_ms` in `buckets` (at most one per 10 ms frame): any zoom of the strip.
    pub fn waveform(&self, from_ms: u64, to_ms: u64, buckets: usize) -> Vec<u8> {
        let from = (from_ms / FRAME_MS) as usize;
        let to = to_ms.div_ceil(FRAME_MS).min(self.peaks.len() as u64) as usize;
        if from >= to || buckets == 0 {
            return vec![];
        }
        squeeze(&self.peaks[from..to], buckets)
    }
}

/// Each bucket is the loudest of the frames it covers; never more buckets than frames.
fn squeeze(frames: &[u8], buckets: usize) -> Vec<u8> {
    let n = buckets.min(frames.len());
    (0..n)
        .map(|i| {
            let a = i * frames.len() / n;
            let b = (i + 1) * frames.len() / n; // n ≤ frames, so b > a
            frames[a..b].iter().copied().max().unwrap_or(0)
        })
        .collect()
}

/// Builds an [`Analysis`] from mono samples fed in blocks of any size.
pub struct Analyser {
    rate: u64,
    samples: u64,
    /// Where the current frame ends, in samples from the start.
    frame_end: u64,
    sum_sq: f64,
    count: u32,
    peak: f32,
    db: Vec<f32>,
    peaks: Vec<u8>,
}

impl Analyser {
    pub fn new(sample_rate: u32) -> Analyser {
        let rate = sample_rate.max(1) as u64;
        Analyser {
            rate,
            samples: 0,
            frame_end: frame_end(rate, 0),
            sum_sq: 0.0,
            count: 0,
            peak: 0.0,
            db: Vec::new(),
            peaks: Vec::new(),
        }
    }

    pub fn push(&mut self, block: &[f32]) {
        for &s in block {
            let s = s.clamp(-1.0, 1.0);
            self.sum_sq += (s as f64) * (s as f64);
            self.peak = self.peak.max(s.abs());
            self.count += 1;
            self.samples += 1;
            if self.samples == self.frame_end {
                self.close_frame();
            }
        }
    }

    fn close_frame(&mut self) {
        let rms = (self.sum_sq / self.count.max(1) as f64).sqrt();
        // Silence: log10(0) is −∞, which the floor turns into SILENT_DB.
        let db = (20.0 * rms.log10()).max(SILENT_DB as f64) as f32;
        self.db.push(db);
        self.peaks.push((self.peak * 255.0).round() as u8);
        self.sum_sq = 0.0;
        self.count = 0;
        self.peak = 0.0;
        self.frame_end = frame_end(self.rate, self.db.len() as u64);
    }

    pub fn finish(mut self) -> Analysis {
        if self.count > 0 {
            self.close_frame();
        }
        let overview = squeeze(&self.peaks, OVERVIEW_PEAKS);
        Analysis {
            sample_rate: self.rate as u32,
            samples: self.samples,
            db: self.db,
            peaks: self.peaks,
            overview,
        }
    }
}

/// The sample where frame `k` ends: frames follow the clock, so a rate that 100 doesn't divide (22 050 Hz) doesn't
/// drift.
fn frame_end(rate: u64, k: u64) -> u64 {
    // Below 100 Hz a 10 ms frame holds less than a sample: then each frame is one sample, never zero.
    ((k + 1) * rate * FRAME_MS / 1000).max(k + 1)
}

/// Decodes the whole file once and analyses it. `also` gets every block too, so the fingerprinter can take the same
/// decode.
pub fn analyse(
    reader: &mut MonoReader,
    mut also: impl FnMut(&[f32]),
) -> Result<Analysis, AudioError> {
    let mut analyser = Analyser::new(reader.sample_rate());
    while let Some(block) = reader.next_block()? {
        analyser.push(block);
        also(block);
    }
    Ok(analyser.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(rate: u32, ms: u64, amp: f32) -> Vec<f32> {
        let n = rate as u64 * ms / 1000;
        (0..n)
            .map(|i| amp * (i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin())
            .collect()
    }

    #[test]
    fn a_sine_reads_minus_3_db_and_silence_minus_120() {
        let mut a = Analyser::new(44_100);
        a.push(&sine(44_100, 1000, 1.0));
        a.push(&vec![0.0; 44_100]);
        let r = a.finish();
        assert_eq!(r.db.len(), 200);
        assert_eq!(r.length_ms(), 2000);
        assert!(
            r.db[..100].iter().all(|d| (d + 3.01).abs() < 0.1),
            "{:?}",
            &r.db[..3]
        );
        assert!(r.db[100..].iter().all(|&d| d == SILENT_DB));
        assert!(r.peaks[..100].iter().all(|&p| p >= 250));
        assert!(r.peaks[100..].iter().all(|&p| p == 0));
    }

    #[test]
    fn frames_follow_the_clock_whatever_the_block_size() {
        let samples = sine(22_050, 3000, 0.5);
        let whole = {
            let mut a = Analyser::new(22_050);
            a.push(&samples);
            a.finish()
        };
        let mut a = Analyser::new(22_050);
        for block in samples.chunks(1152) {
            a.push(block);
        }
        let blocks = a.finish();
        assert_eq!(whole, blocks);
        assert_eq!(
            whole.db.len(),
            300,
            "22 050 Hz: 220 or 221 samples a frame, 300 frames in 3 s"
        );
    }

    #[test]
    fn a_rate_below_100_hz_still_has_a_frame_per_sample() {
        let mut a = Analyser::new(50);
        a.push(&[0.5; 100]);
        let r = a.finish();
        assert_eq!((r.db.len(), r.peaks.len()), (100, 100));
    }

    #[test]
    fn a_partial_last_frame_counts() {
        let mut a = Analyser::new(48_000);
        a.push(&vec![0.5; 48_000 / 100 * 3 + 7]);
        assert_eq!(a.finish().db.len(), 4);
    }

    #[test]
    fn overview_and_zoom_keep_the_loudest() {
        let mut a = Analyser::new(1000);
        let mut s = vec![0.1; 60_000];
        // Frame 3005: the last of overview bucket 500 (6 frames each), the second of zoom bucket 52 (2 each).
        s[30_055] = 1.0;
        a.push(&s);
        let r = a.finish();
        assert_eq!(r.peaks.len(), 6000);
        assert_eq!(r.overview.len(), OVERVIEW_PEAKS);
        assert_eq!(r.overview[500], 255, "the click shows in the overview");
        assert_eq!(r.overview.iter().filter(|&&p| p == 255).count(), 1);
        let zoom = r.waveform(29_000, 31_000, 100);
        assert_eq!(zoom.len(), 100);
        assert_eq!(zoom[52], 255);
        assert_eq!(zoom.iter().filter(|&&p| p == 255).count(), 1);
        assert_eq!(
            r.waveform(0, 50, 100).len(),
            5,
            "never more buckets than frames"
        );
        assert!(r.waveform(70_000, 80_000, 10).is_empty());
    }

    #[test]
    fn a_short_file_has_a_short_overview() {
        let mut a = Analyser::new(8000);
        a.push(&vec![0.2; 8000 * 2]);
        assert_eq!(a.finish().overview.len(), 200);
    }
}
