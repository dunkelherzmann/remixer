//! Optional vinyl click removal (R11, SPECIFICATION.md §4.5).
//!
//! Off by default; the app asks before turning it on, because it is the one place the app re-encodes. A split MP3
//! track is decoded, its clicks and pops found and repaired ([`repair`]'s autoregressive method), and the result
//! encoded again as MP3 at the source's bitrate (CBR; a VBR source gets its average, snapped to the nearest bitrate
//! an MP3 frame can have) by rusty_mp3, with a gapless Info tag so the track keeps its length to the sample. The
//! source's tags are copied over byte for byte. The track streams through: a long one is never held whole.
//!
//! Only MP3 is handled: other formats are refused with [`DeclickError::Unsupported`] and left as they are.

mod repair;

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use rusty_mp3::{Mp3Encoder, Mp3EncoderConfig};
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymError;

use crate::audio::{probe, AudioError, Codec, Opened};
use repair::{Channel, Params, Region};

/// What [`declick`] found and repaired.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// Clicks repaired (one click in both channels counts once).
    pub clicks: u32,
    /// Samples rewritten, every channel counted.
    pub samples: u64,
}

/// What [`declick_file`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    pub clicks: u32,
    pub samples: u64,
    /// The bitrate the track was written at, in kb/s.
    pub bitrate_kbps: u32,
}

/// Why a track couldn't be cleaned. The source is never touched, and nothing is left at the destination.
#[derive(Debug, thiserror::Error)]
pub enum DeclickError {
    #[error(transparent)]
    Audio(#[from] AudioError),
    /// A format click removal doesn't write yet.
    #[error("Click removal works on MP3 tracks only, not {codec}")]
    Unsupported { codec: &'static str },
    #[error("Couldn't encode the track: {0}")]
    Encode(String),
    #[error("Couldn't write the track: {0}")]
    Io(String),
}

fn io(e: std::io::Error) -> DeclickError {
    DeclickError::Io(e.to_string())
}

/// Removes clicks from interleaved samples in place.
pub fn declick(samples: &mut [f32], channels: usize, sample_rate: u32) -> Found {
    if !(1..=8).contains(&channels)
        || !samples.len().is_multiple_of(channels)
        || !(8000..=192000).contains(&sample_rate)
    {
        return Found::default();
    }
    let mut cleaner = Cleaner::new(channels, sample_rate);
    let mut out = Vec::with_capacity(samples.len());
    for chunk in samples.chunks(channels * 4096) {
        cleaner.push(chunk, &mut out);
    }
    cleaner.finish(&mut out);
    samples.copy_from_slice(&out);
    cleaner.found()
}

/// Removes the clicks from the MP3 track `src` and writes it to `dst` at the source's bitrate, with its tags.
pub fn declick_file(src: &Path, dst: &Path) -> Result<Report, DeclickError> {
    let file = crate::audio::open_regular(src).map_err(|e| AudioError::Io(e.to_string()))?;
    let info = probe(file.try_clone().map_err(io)?)?;
    if info.codec != Codec::Mp3 {
        return Err(DeclickError::Unsupported {
            codec: info.codec.name(),
        });
    }
    let bitrate_kbps = legal_bitrate(info.bitrate_kbps, info.sample_rate);
    // Never rename over a destination another writer could have just created.
    // The job runner supplies a private path in its recovery directory.
    let out = File::create_new(dst).map_err(io)?;
    match write(src, file, out, info.sample_rate, bitrate_kbps) {
        Ok(found) => Ok(Report {
            clicks: found.clicks,
            samples: found.samples,
            bitrate_kbps,
        }),
        Err(e) => {
            let _ = std::fs::remove_file(dst);
            Err(e)
        }
    }
}

/// The MP3 frame bitrate nearest `kbps` at `rate` (MPEG-1 from 32 kHz up, MPEG-2 and 2.5 below).
fn legal_bitrate(kbps: u32, rate: u32) -> u32 {
    const MPEG1: [u32; 14] = [
        32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ];
    const MPEG2: [u32; 14] = [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
    let table = if rate >= 32_000 { &MPEG1 } else { &MPEG2 };
    *table.iter().min_by_key(|&&k| k.abs_diff(kbps)).unwrap()
}

fn write(
    src: &Path,
    file: File,
    mut out: File,
    rate: u32,
    kbps: u32,
) -> Result<Found, DeclickError> {
    let (front, back) = tags(src)?;
    out.write_all(&front).map_err(io)?;
    let mut encoder = Mp3Encoder::new(Mp3EncoderConfig {
        bitrate_kbps: kbps,
        vbr_quality: None,
    });
    let mut cleaner: Option<Cleaner> = None;
    let mut clean = Vec::new();
    let drain = |encoder: &mut Mp3Encoder, out: &mut File| -> Result<(), DeclickError> {
        while let Ok(packet) = encoder.next_packet() {
            out.write_all(&packet).map_err(io)?;
        }
        Ok(())
    };
    decode(file, |channels, block| {
        let c = cleaner.get_or_insert_with(|| Cleaner::new(channels, rate));
        if c.channels != channels {
            return Err(DeclickError::Audio(AudioError::Damaged(
                "its channel count changes".into(),
            )));
        }
        clean.clear();
        c.push(block, &mut clean);
        if !clean.is_empty() {
            encoder
                .push_pcm_f32(&clean, channels as u16, rate)
                .map_err(|e| DeclickError::Encode(e.to_string()))?;
            drain(&mut encoder, &mut out)?;
        }
        Ok(())
    })?;
    let Some(mut cleaner) = cleaner else {
        return Err(DeclickError::Audio(AudioError::NotAudio(
            "it holds no audio".into(),
        )));
    };
    clean.clear();
    cleaner.finish(&mut clean);
    if !clean.is_empty() {
        encoder
            .push_pcm_f32(&clean, cleaner.channels as u16, rate)
            .map_err(|e| DeclickError::Encode(e.to_string()))?;
    }
    encoder.finish();
    drain(&mut encoder, &mut out)?;
    // The Info tag's counts are known only now: it goes over the first frame, which has the same length.
    if let Some(tag) = encoder.lame_tag_frame() {
        out.seek(SeekFrom::Start(front.len() as u64)).map_err(io)?;
        out.write_all(tag).map_err(io)?;
        out.seek(SeekFrom::End(0)).map_err(io)?;
    }
    out.write_all(&back).map_err(io)?;
    out.sync_all().map_err(io)?;
    Ok(cleaner.found())
}

/// The source's tags as bytes: an ID3v2 tag at the front; an APEv2 and an ID3v1 tag at the back.
fn tags(src: &Path) -> Result<(Vec<u8>, Vec<u8>), DeclickError> {
    let mut f = crate::audio::open_regular(src).map_err(io)?;
    let len = f.metadata().map_err(io)?.len();
    let mut front = Vec::new();
    let mut head = [0u8; 10];
    if len >= 10 && f.read_exact(&mut head).is_ok() && &head[..3] == b"ID3" {
        let size = head[6..10]
            .iter()
            .fold(0u64, |acc, &b| (acc << 7) | (b & 0x7f) as u64);
        let footer = if head[5] & 0x10 != 0 { 10 } else { 0 };
        let total = (10 + size + footer).min(len);
        front = vec![0; total as usize];
        f.seek(SeekFrom::Start(0)).map_err(io)?;
        f.read_exact(&mut front).map_err(io)?;
    }
    let mut end = len;
    let mut v1 = Vec::new();
    if end >= front.len() as u64 + 128 {
        let mut buf = vec![0u8; 128];
        f.seek(SeekFrom::Start(end - 128)).map_err(io)?;
        f.read_exact(&mut buf).map_err(io)?;
        if &buf[..3] == b"TAG" {
            v1 = buf;
            end -= 128;
        }
    }
    let mut ape = Vec::new();
    if end >= front.len() as u64 + 32 {
        let mut footer = [0u8; 32];
        f.seek(SeekFrom::Start(end - 32)).map_err(io)?;
        f.read_exact(&mut footer).map_err(io)?;
        if &footer[..8] == b"APETAGEX" {
            let size = u32::from_le_bytes([footer[12], footer[13], footer[14], footer[15]]) as u64;
            let has_header = footer[23] & 0x80 != 0;
            let total = size + if has_header { 32 } else { 0 };
            if total <= end - front.len() as u64 {
                ape = vec![0; total as usize];
                f.seek(SeekFrom::Start(end - total)).map_err(io)?;
                f.read_exact(&mut ape).map_err(io)?;
            }
        }
    }
    ape.extend(v1);
    Ok((front, ape))
}

/// Decodes the file's audio track, handing each packet's samples (interleaved) to `each`.
fn decode(
    file: File,
    mut each: impl FnMut(usize, &[f32]) -> Result<(), DeclickError>,
) -> Result<(), DeclickError> {
    let mut opened = Opened::new(file)?;
    let mut decoder = crate::opus::codecs()
        .make_audio_decoder(&opened.params, &AudioDecoderOptions::default())
        .map_err(|e| match e {
            SymError::Unsupported(_) => AudioError::Unsupported {
                codec: opened.codec.name(),
            },
            e => AudioError::NotAudio(e.to_string()),
        })?;
    let mut interleaved = Vec::new();
    let mut decoded = 0u64;
    loop {
        let packet = match opened.format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => return Ok(()),
            Err(e) => return Err(AudioError::Damaged(e.to_string()).into()),
        };
        if packet.track_id != opened.track_id {
            continue;
        }
        let audio = match decoder.decode(&packet) {
            Ok(d) => d,
            // A damaged frame is skipped, as the rest of the app does.
            Err(SymError::DecodeError(_)) => continue,
            Err(e) => return Err(AudioError::Damaged(e.to_string()).into()),
        };
        let channels = audio.spec().channels().count().max(1);
        let frames = audio.frames() as u64;
        let start = decoded;
        decoded += frames;
        let skip = (opened.skip.max(start) - start).min(frames) as usize;
        let keep = (opened.playing(start + frames) - opened.playing(start)) as usize;
        if keep == 0 {
            continue;
        }
        audio.copy_to_vec_interleaved(&mut interleaved);
        each(
            channels,
            &interleaved[skip * channels..(skip + keep) * channels],
        )?;
    }
}

/// Every channel's click remover, fed interleaved samples.
struct Cleaner {
    channels: usize,
    lanes: Vec<Channel>,
    split: Vec<f32>,
    outs: Vec<Vec<f32>>,
}

impl Cleaner {
    fn new(channels: usize, rate: u32) -> Cleaner {
        let p = Params::for_rate(rate);
        Cleaner {
            channels,
            lanes: (0..channels).map(|_| Channel::new(p)).collect(),
            split: Vec::new(),
            outs: vec![Vec::new(); channels],
        }
    }

    fn push(&mut self, interleaved: &[f32], out: &mut Vec<f32>) {
        for (c, lane) in self.lanes.iter_mut().enumerate() {
            self.split.clear();
            self.split
                .extend(interleaved.iter().skip(c).step_by(self.channels));
            lane.push(&self.split, &mut self.outs[c]);
        }
        self.interleave(out);
    }

    fn finish(&mut self, out: &mut Vec<f32>) {
        for (lane, o) in self.lanes.iter_mut().zip(&mut self.outs) {
            lane.finish(o);
        }
        self.interleave(out);
    }

    /// Every lane processes the same blocks, so their outputs line up.
    fn interleave(&mut self, out: &mut Vec<f32>) {
        let frames = self.outs.iter().map(Vec::len).min().unwrap_or(0);
        for f in 0..frames {
            for o in &self.outs {
                out.push(o[f]);
            }
        }
        for o in &mut self.outs {
            o.drain(..frames);
        }
    }

    /// Clicks counted across channels: overlapping regions in different channels are one click.
    fn found(&self) -> Found {
        let mut all: Vec<Region> = self.lanes.iter().flat_map(|l| l.regions.clone()).collect();
        let samples = all.iter().map(|(s, e)| e - s).sum();
        all.sort_unstable();
        let mut clicks = 0u32;
        let mut reach = 0u64;
        for (i, &(s, e)) in all.iter().enumerate() {
            if i == 0 || s > reach {
                clicks += 1;
            }
            reach = if i == 0 { e } else { reach.max(e) };
        }
        Found { clicks, samples }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bitrates_snap_to_what_a_frame_can_have() {
        assert_eq!(legal_bitrate(128, 44_100), 128);
        assert_eq!(legal_bitrate(184, 48_000), 192);
        assert_eq!(legal_bitrate(0, 44_100), 32);
        assert_eq!(legal_bitrate(999, 44_100), 320);
        assert_eq!(legal_bitrate(150, 22_050), 144);
    }

    #[test]
    fn stereo_lanes_stay_in_step() {
        let mut s: Vec<f32> = (0..20_000)
            .map(|i| ((i / 2) as f32 * 0.01).sin() * 0.3)
            .collect();
        let before = s.clone();
        let found = declick(&mut s, 2, 44_100);
        assert_eq!(found, Found::default());
        assert_eq!(s, before);
    }
}
