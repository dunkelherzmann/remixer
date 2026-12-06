//! Decoding, probing and waveform peaks (R03).
//!
//! Every format the app reads goes through Symphonia (docs/proof.md): MP3, FLAC, M4A/AAC, Ogg Vorbis and WAV decode.
//! Ogg Opus is recognised and probed, but Symphonia has no Opus decoder, so decoding it fails with
//! [`AudioError::Unsupported`].
//!
//! - [`probe`] reads a file's format, length, sample rate, channels and bitrate without decoding it.
//! - [`MonoReader`] decodes a file once, block by block, into mono samples: a 2 h mix is never held in memory whole.
//! - [`Analyser`] turns those samples into what the Split step needs: RMS loudness per 10 ms frame in dBFS (for silence
//!   and snapping) and waveform peaks at two resolutions, per 10 ms frame (the zoomed strip) and [`OVERVIEW_PEAKS`]
//!   for the whole file (the overview, §4).
//!
//! Files come in as an open [`File`] (Android hands the app a file descriptor for a content URI) with the name's
//! extension as a hint, or as a path in tests.

mod analysis;
mod mp4;
mod reader;

pub use analysis::{analyse, Analyser, Analysis, FRAME_MS, OVERVIEW_PEAKS, SILENT_DB};
pub use reader::MonoReader;

use std::fs::File;
use std::path::Path;

use symphonia::core::codecs::audio::well_known::{
    CODEC_ID_AAC, CODEC_ID_ADPCM_G722, CODEC_ID_FLAC, CODEC_ID_MP3, CODEC_ID_OPUS,
    CODEC_ID_PCM_S32LE, CODEC_ID_VORBIS,
};
use symphonia::core::codecs::audio::{AudioCodecId, AudioCodecParameters};
use symphonia::core::codecs::CodecParameters;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::{Duration, TimeBase};

/// How a file's audio is coded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    Mp3,
    Flac,
    /// AAC, in an M4A (MP4) file.
    Aac,
    /// Vorbis, in an Ogg file.
    Vorbis,
    /// Opus, in an Ogg file: probed, not decoded.
    Opus,
    /// Uncompressed, in a WAV file.
    Pcm,
}

impl Codec {
    /// The name the app shows ("MP3", "Ogg Vorbis").
    pub fn name(self) -> &'static str {
        match self {
            Codec::Mp3 => "MP3",
            Codec::Flac => "FLAC",
            Codec::Aac => "AAC",
            Codec::Vorbis => "Ogg Vorbis",
            Codec::Opus => "Opus",
            Codec::Pcm => "WAV",
        }
    }

    fn of(id: AudioCodecId) -> Option<Codec> {
        // PCM codec ids run from 0x100 to 0x1ff in Symphonia (signed, unsigned, float, either byte order).
        match id {
            CODEC_ID_MP3 => Some(Codec::Mp3),
            CODEC_ID_FLAC => Some(Codec::Flac),
            CODEC_ID_AAC => Some(Codec::Aac),
            CODEC_ID_VORBIS => Some(Codec::Vorbis),
            CODEC_ID_OPUS => Some(Codec::Opus),
            id if (CODEC_ID_PCM_S32LE..CODEC_ID_ADPCM_G722).contains(&id) => Some(Codec::Pcm),
            _ => None,
        }
    }
}

/// What [`probe`] finds in a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioInfo {
    pub codec: Codec,
    pub length_ms: u64,
    pub sample_rate: u32,
    pub channels: u32,
    /// The audio's average bitrate (over its first minute, or exactly for WAV), in kb/s.
    pub bitrate_kbps: u32,
}

/// Why a file can't be read. Each names the cause, so the app's message can say it.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AudioError {
    #[error("Can't open the file: {0}")]
    Io(String),
    /// Not an audio file the app reads (or a damaged one).
    #[error("Not an audio file the app can read: {0}")]
    NotAudio(String),
    /// A format the app recognises but can't decode.
    #[error("{codec} files can't be decoded yet")]
    Unsupported { codec: &'static str },
    #[error("The audio is damaged: {0}")]
    Damaged(String),
}

/// How much of the start [`probe`] reads to work out the bitrate.
const BITRATE_SPAN_MS: u64 = 60_000;

/// The file's format, length, sample rate, channels and bitrate, read without decoding.
pub fn probe(file: File, extension: Option<&str>) -> Result<AudioInfo, AudioError> {
    let mut opened = Opened::new(file, extension)?;
    let codec = opened.codec;
    let rate = opened
        .params
        .sample_rate
        .ok_or_else(|| no_param("sample rate"))?;
    let channels = match &opened.params.channels {
        Some(c) => c.count() as u32,
        None => return Err(no_param("channels")),
    };
    // Length: from the header when it gives one, else by adding up every packet (an MP3 without a Xing header).
    let header_ms = opened.length_from_header();
    let (span_bytes, span_ms, scanned_ms) = opened.scan(header_ms.map(|_| BITRATE_SPAN_MS))?;
    let length_ms = header_ms.unwrap_or(scanned_ms);
    let bitrate_kbps = match (codec, opened.params.bits_per_sample) {
        (Codec::Pcm, Some(bits)) => rate * channels * bits / 1000,
        _ if span_ms > 0 => (span_bytes * 8 / span_ms) as u32,
        _ => 0,
    };
    Ok(AudioInfo {
        codec,
        length_ms,
        sample_rate: rate,
        channels,
        bitrate_kbps,
    })
}

/// [`probe`] on a path, its extension as the hint.
pub fn probe_path(path: &Path) -> Result<AudioInfo, AudioError> {
    probe(open(path)?, extension(path))
}

pub(crate) fn open(path: &Path) -> Result<File, AudioError> {
    File::open(path).map_err(|e| AudioError::Io(e.to_string()))
}

pub(crate) fn extension(path: &Path) -> Option<&str> {
    path.extension().and_then(|e| e.to_str())
}

fn no_param(what: &str) -> AudioError {
    AudioError::NotAudio(format!("its {what} isn't stated"))
}

/// A file opened by Symphonia, at its audio track.
pub(crate) struct Opened {
    pub format: Box<dyn FormatReader>,
    pub track_id: u32,
    pub codec: Codec,
    pub params: AudioCodecParameters,
    num_frames: Option<u64>,
    time_base: Option<TimeBase>,
    /// Samples to drop at the start, and how many play after them (`None`: all the rest): an M4A's edit list.
    pub skip: u64,
    pub play: Option<u64>,
}

impl Opened {
    pub fn new(mut file: File, extension: Option<&str>) -> Result<Opened, AudioError> {
        let edit = mp4::edit(&mut file);
        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = extension {
            hint.with_extension(ext);
        }
        let format = symphonia::default::get_probe()
            .probe(
                &hint,
                mss,
                FormatOptions::default(),
                MetadataOptions::default(),
            )
            .map_err(|e| AudioError::NotAudio(e.to_string()))?;
        let track = format
            .default_track(TrackType::Audio)
            .ok_or_else(|| AudioError::NotAudio("it has no audio track".into()))?;
        let Some(CodecParameters::Audio(params)) = track.codec_params.clone() else {
            return Err(AudioError::NotAudio("its audio codec isn't stated".into()));
        };
        let codec = Codec::of(params.codec).ok_or_else(|| {
            AudioError::NotAudio(format!(
                "its codec ({}) isn't one the app reads",
                params.codec
            ))
        })?;
        let (skip, play) = match (codec, edit, params.sample_rate) {
            (Codec::Aac, Some(edit), Some(rate)) => edit.samples(rate),
            _ => (0, None),
        };
        Ok(Opened {
            track_id: track.id,
            num_frames: track.num_frames,
            time_base: track.time_base,
            skip,
            play,
            format,
            codec,
            params,
        })
    }

    fn length_from_header(&self) -> Option<u64> {
        let rate = self.params.sample_rate? as u64;
        let frames = self.num_frames.filter(|&n| n > 0)?;
        Some(self.playing(frames) * 1000 / rate)
    }

    /// Of `frames` decoded from the start, how many play (the edit list's priming and padding left out).
    pub fn playing(&self, frames: u64) -> u64 {
        let after_skip = frames.saturating_sub(self.skip);
        self.play.map_or(after_skip, |p| after_skip.min(p))
    }

    /// Reads packets without decoding them: the bytes and length of the first `span_ms` (all of the file when
    /// `None`), and the length of everything read.
    fn scan(&mut self, span_ms: Option<u64>) -> Result<(u64, u64, u64), AudioError> {
        let (mut bytes, mut ticks) = (0u64, 0u64);
        loop {
            if span_ms.is_some_and(|l| self.ticks_ms(ticks) >= l) {
                break;
            }
            let packet = match self.format.next_packet() {
                Ok(Some(p)) => p,
                Ok(None) => break,
                Err(e) => return Err(AudioError::Damaged(e.to_string())),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            bytes += packet.data.len() as u64;
            ticks += packet.dur.get();
        }
        let ms = self.ticks_ms(ticks);
        let rate = self.params.sample_rate.unwrap_or(1).max(1) as u64;
        let all_ms = self.playing(ms * rate / 1000) * 1000 / rate;
        Ok((bytes, ms, all_ms))
    }

    /// A length in the track's time base, in ms (in samples when the track states no time base).
    fn ticks_ms(&self, ticks: u64) -> u64 {
        match self.time_base {
            Some(tb) => tb
                .calc_duration(Duration::from(ticks))
                .map_or(u64::MAX, |t| t.as_millis().max(0) as u64),
            None => ticks * 1000 / self.params.sample_rate.unwrap_or(1).max(1) as u64,
        }
    }
}
