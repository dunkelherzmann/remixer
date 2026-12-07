//! Chromaprint fingerprints for AcoustID, made the way fpcalc makes them by default: the first 120 s of a track,
//! Chromaprint's algorithm 2, compressed and written in URL-safe base64. The audio goes to rusty-chromaprint as the
//! file's own 16-bit samples, every channel kept (Chromaprint mixes them down itself), exactly as the proof's
//! Rust fingerprinter did (proof/rust), so the fingerprints are the proof's bit for bit (docs/proof.md).
//!
//! One decode serves every span of a file: a long mix's tracks are each fingerprinted from their split point in a
//! single pass ([`fingerprint_spans`]).

use std::path::Path;

use rusty_chromaprint::{Configuration, FingerprintCompressor, Fingerprinter};
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error;

use crate::audio::{open, AudioError, Opened};

/// How much of a span is fingerprinted, as fpcalc does by default.
pub const MAX_MS: u64 = 120_000;

/// A part of a file to fingerprint: from `start_ms` to `end_ms` (the file's end when `None`), at most [`MAX_MS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start_ms: u64,
    pub end_ms: Option<u64>,
}

impl Span {
    /// A whole file (a single track): its first 120 s.
    pub const WHOLE: Span = Span {
        start_ms: 0,
        end_ms: None,
    };
}

/// The fingerprint of a whole file (its first 120 s), as AcoustID takes it.
pub fn fingerprint_path(path: &Path) -> Result<String, AudioError> {
    Ok(fingerprint_spans(path, &[Span::WHOLE])?.remove(0))
}

/// The fingerprint of each span of a file, in the order given, from one decode of the file.
pub fn fingerprint_spans(path: &Path, spans: &[Span]) -> Result<Vec<String>, AudioError> {
    let mut opened = Opened::new(open(path)?)?;
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&opened.params, &AudioDecoderOptions::default())
        .map_err(|e| match e {
            Error::Unsupported(_) => AudioError::Unsupported {
                codec: opened.codec.name(),
            },
            e => AudioError::NotAudio(e.to_string()),
        })?;
    let config = Configuration::preset_test2();
    let mut windows: Vec<Window> = Vec::new();
    // The rate and channels of the first decoded packet; Chromaprint is started with them.
    let mut spec: Option<(u32, usize)> = None;
    let mut samples: Vec<i16> = Vec::new();
    // Samples decoded so far (before the edit list's priming and padding are dropped), and samples played.
    let (mut decoded_frames, mut played) = (0u64, 0u64);
    loop {
        if spec.is_some() && windows.iter().all(|w| played >= w.to) {
            break;
        }
        let packet = match opened.format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(e) => return Err(AudioError::Damaged(e.to_string())),
        };
        if packet.track_id != opened.track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            // A damaged frame is skipped, as the decode for the waveform does.
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(AudioError::Damaged(e.to_string())),
        };
        let rate = decoded.spec().rate();
        let channels = decoded.spec().channels().count();
        let (rate, channels) = *spec.get_or_insert((rate, channels));
        if (decoded.spec().rate(), decoded.spec().channels().count()) != (rate, channels) {
            return Err(AudioError::Damaged(
                "its sample rate or channels change partway".into(),
            ));
        }
        if windows.is_empty() {
            windows = spans
                .iter()
                .map(|s| Window::new(&config, *s, rate, channels))
                .collect::<Result<_, _>>()?;
        }
        let frames = decoded.frames() as u64;
        let start = decoded_frames;
        decoded_frames += frames;
        let skip = (opened.skip.max(start) - start).min(frames) as usize;
        let keep = opened.playing(start + frames) - opened.playing(start);
        if keep == 0 {
            continue;
        }
        decoded.copy_to_vec_interleaved(&mut samples);
        let kept = &samples[skip * channels..(skip as u64 + keep) as usize * channels];
        for w in &mut windows {
            w.feed(kept, played, channels);
        }
        played += keep;
    }
    if spec.is_none() {
        return Err(AudioError::NotAudio("it holds no audio".into()));
    }
    let compressor = FingerprintCompressor::from(&config);
    windows
        .into_iter()
        .map(|mut w| {
            if w.to == w.from {
                return Err(AudioError::NotAudio(format!(
                    "the span from {} s ends before it starts",
                    w.span.start_ms / 1000
                )));
            }
            if played <= w.from {
                return Err(AudioError::NotAudio(format!(
                    "it has no audio at {} s",
                    w.span.start_ms / 1000
                )));
            }
            w.printer.finish();
            Ok(base64url(&compressor.compress(w.printer.fingerprint())))
        })
        .collect()
}

/// One span being fingerprinted: the samples from `from` up to `to` (counted in played samples) go to `printer`;
/// it has audio when the file plays past `from`.
struct Window {
    span: Span,
    printer: Fingerprinter,
    from: u64,
    to: u64,
}

impl Window {
    fn new(
        config: &Configuration,
        span: Span,
        rate: u32,
        channels: usize,
    ) -> Result<Window, AudioError> {
        // A time too far out to count in samples lies past any file's end.
        let at = |ms: u64| ms.saturating_mul(rate as u64) / 1000;
        let from = at(span.start_ms);
        let mut to = from.saturating_add(at(MAX_MS));
        if let Some(end) = span.end_ms {
            to = to.min(at(end)).max(from);
        }
        let mut printer = Fingerprinter::new(config);
        printer
            .start(rate, channels as u32)
            .map_err(|e| AudioError::NotAudio(format!("it can't be fingerprinted ({e:?})")))?;
        Ok(Window {
            span,
            printer,
            from,
            to,
        })
    }

    /// Feeds the part of `block` (interleaved, its first sample being played sample `at`) inside the window.
    fn feed(&mut self, block: &[i16], at: u64, channels: usize) {
        let frames = (block.len() / channels) as u64;
        let from = self.from.saturating_sub(at).min(frames);
        let to = self.to.saturating_sub(at).min(frames);
        // `to` is never below `from` (see `Window::new`); outside the window the slice is empty.
        self.printer
            .consume(&block[from as usize * channels..to as usize * channels]);
    }
}

/// URL-safe base64 without padding, as fpcalc writes fingerprints and AcoustID reads them.
fn base64url(data: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, &b)| n | (b as u32) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            s.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::base64url;

    #[test]
    fn base64url_has_no_padding_and_the_url_safe_letters() {
        assert_eq!(base64url(b""), "");
        assert_eq!(base64url(b"f"), "Zg");
        assert_eq!(base64url(b"fo"), "Zm8");
        assert_eq!(base64url(b"foo"), "Zm9v");
        assert_eq!(base64url(b"foob"), "Zm9vYg");
        assert_eq!(base64url(&[0xfb, 0xff, 0xbf]), "-_-_");
    }
}
