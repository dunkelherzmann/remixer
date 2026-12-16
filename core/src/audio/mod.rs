//! Decoding, probing and waveform peaks (R03).
//!
//! Every format the app reads goes through Symphonia (docs/proof.md): MP3, FLAC, M4A/AAC, Ogg Vorbis, Ogg Opus and
//! WAV decode. Symphonia has no Opus codec of its own; [`crate::opus`] adds one to the registry every decode uses.
//!
//! - [`probe`] reads a file's format, length, sample rate, channels and bitrate without decoding it.
//! - [`MonoReader`] decodes a file once, block by block, into mono samples: a 2 h mix is never held in memory whole.
//! - [`Analyser`] turns those samples into what the Split step needs: RMS loudness per 10 ms frame in dBFS (for silence
//!   and snapping) and waveform peaks at two resolutions, per 10 ms frame (the zoomed strip) and [`OVERVIEW_PEAKS`]
//!   for the whole file (the overview, §4).
//!
//! Files come in as an open [`File`] (Android hands the app a file descriptor for a content URI), or as a path in
//! tests. The format is read from the content, not the name.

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
    /// Opus, in an Ogg file (decoded by [`crate::opus`]).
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
    /// The audio's average bitrate over its first minute, in kb/s.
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
pub fn probe(file: File) -> Result<AudioInfo, AudioError> {
    let mut opened = Opened::new(file)?;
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
    // No audio (an empty WAV): nothing to average, so no bitrate.
    let bitrate_kbps = (span_bytes * 8).checked_div(span_ms).unwrap_or(0) as u32;
    Ok(AudioInfo {
        codec,
        length_ms,
        sample_rate: rate,
        channels,
        bitrate_kbps,
    })
}

/// [`probe`] on a path.
pub fn probe_path(path: &Path) -> Result<AudioInfo, AudioError> {
    probe(open(path)?)
}

pub(crate) fn open(path: &Path) -> Result<File, AudioError> {
    open_regular(path).map_err(|e| AudioError::Io(e.to_string()))
}

/// Open a media file without waiting for a writer if the queued path became a pipe.
pub fn open_regular(path: &Path) -> std::io::Result<File> {
    media_handle(path, false)
}

/// Open an existing media file for reading and writing without truncation.
pub(crate) fn open_regular_mut(path: &Path) -> std::io::Result<File> {
    media_handle(path, true)
}

fn media_handle(path: &Path, write: bool) -> std::io::Result<File> {
    let mut options = File::options();
    options.read(true).write(write);
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        use rustix::fs::OFlags;
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags((OFlags::NONBLOCK | OFlags::NOCTTY).bits() as i32);
    }
    let file = options.open(path)?;
    // Inspect the opened handle. A metadata check on the path alone races replacement.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    if !file.metadata()?.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Choose a regular audio file.",
        ));
    }
    Ok(file)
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
    time_base: TimeBase,
    /// Samples to drop at the start, and how many play after them (`None`: all the rest): an M4A's edit list, an
    /// Opus file's pre-skip.
    pub skip: u64,
    pub play: Option<u64>,
}

impl Opened {
    pub fn new(mut file: File) -> Result<Opened, AudioError> {
        let edit = mp4::edit(&mut file);
        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let format = symphonia::default::get_probe()
            .probe(
                &Hint::new(),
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
        // A track that states no time base counts in samples.
        let time_base = track
            .time_base
            .or_else(|| TimeBase::try_new(1, params.sample_rate?))
            .ok_or_else(|| no_param("sample rate"))?;
        let (skip, play) = match (codec, edit, params.sample_rate) {
            (Codec::Aac, Some(edit), Some(rate)) => edit.samples(rate),
            // Ogg Opus: the OpusHead's pre-skip (48 kHz samples, which Symphonia gives as the track's delay) is the
            // decoder's run-up, not music; the last granule counts it in, and what the last packet holds beyond it is
            // padding.
            (Codec::Opus, _, _) => {
                let skip = track.delay.map_or(0, u64::from);
                (skip, track.num_frames.map(|n| n.saturating_sub(skip)))
            }
            _ => (0, None),
        };
        Ok(Opened {
            track_id: track.id,
            num_frames: track.num_frames,
            time_base,
            skip,
            play,
            format,
            codec,
            params,
        })
    }

    fn length_from_header(&self) -> Option<u64> {
        let rate = self.params.sample_rate? as u64;
        // Symphonia reports an unknown length (a FLAC header's 0 samples) as none, and then the packets are counted.
        let frames = self.num_frames?;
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

    /// A length in the track's time base, in ms.
    fn ticks_ms(&self, ticks: u64) -> u64 {
        self.time_base
            .calc_duration(Duration::from(ticks))
            .map_or(u64::MAX, |t| t.as_millis().max(0) as u64)
    }
}
