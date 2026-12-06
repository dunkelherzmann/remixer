//! Decoding a file once, block by block, into mono samples.

use std::fs::File;
use std::path::Path;

use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error;

use super::{extension, open, AudioError, Codec, Opened};

/// Decodes a file's audio track into mono samples (the channels' average, −1.0 to 1.0) at the file's own sample
/// rate, one packet at a time, so a long mix is never held in memory whole.
pub struct MonoReader {
    opened: Opened,
    decoder: Box<dyn AudioDecoder>,
    sample_rate: u32,
    interleaved: Vec<f32>,
    mono: Vec<f32>,
    /// Samples decoded so far, before the edit list's priming and padding are dropped.
    decoded: u64,
    /// Packets the decoder couldn't read and skipped (a damaged frame in an MP3).
    pub skipped: u32,
}

impl MonoReader {
    pub fn open(file: File, extension: Option<&str>) -> Result<MonoReader, AudioError> {
        let opened = Opened::new(file, extension)?;
        // Symphonia has no Opus decoder. The follow-up piece R03b-opus replaces this refusal with its own decoder
        // (core/src/opus), fed with the Ogg packets of `opened`.
        if opened.codec == Codec::Opus {
            return Err(AudioError::Unsupported {
                codec: Codec::Opus.name(),
            });
        }
        let sample_rate = opened
            .params
            .sample_rate
            .ok_or_else(|| AudioError::NotAudio("its sample rate isn't stated".into()))?;
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(&opened.params, &AudioDecoderOptions::default())
            .map_err(|e| match e {
                Error::Unsupported(_) => AudioError::Unsupported {
                    codec: opened.codec.name(),
                },
                e => AudioError::NotAudio(e.to_string()),
            })?;
        Ok(MonoReader {
            opened,
            decoder,
            sample_rate,
            interleaved: Vec::new(),
            mono: Vec::new(),
            decoded: 0,
            skipped: 0,
        })
    }

    /// [`MonoReader::open`] on a path, its extension as the hint.
    pub fn open_path(path: &Path) -> Result<MonoReader, AudioError> {
        MonoReader::open(open(path)?, extension(path))
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn codec(&self) -> Codec {
        self.opened.codec
    }

    /// The next block of mono samples, or `None` at the end of the file.
    pub fn next_block(&mut self) -> Result<Option<&[f32]>, AudioError> {
        loop {
            let packet = match self.opened.format.next_packet() {
                Ok(Some(p)) => p,
                Ok(None) => return Ok(None),
                Err(e) => return Err(AudioError::Damaged(e.to_string())),
            };
            if packet.track_id != self.opened.track_id {
                continue;
            }
            let decoded = match self.decoder.decode(&packet) {
                Ok(d) => d,
                Err(Error::DecodeError(_)) => {
                    self.skipped += 1;
                    continue;
                }
                Err(e) => return Err(AudioError::Damaged(e.to_string())),
            };
            let channels = decoded.spec().channels().count().max(1);
            let frames = decoded.frames() as u64;
            // MP3 and Vorbis decoders drop the encoder's delay and padding themselves; an M4A's are in its edit list.
            let start = self.decoded;
            self.decoded += frames;
            let skip = (self.opened.skip.max(start) - start).min(frames) as usize;
            let keep = (self.opened.playing(start + frames) - self.opened.playing(start)) as usize;
            if keep == 0 {
                continue;
            }
            decoded.copy_to_vec_interleaved(&mut self.interleaved);
            let kept = &self.interleaved[skip * channels..(skip + keep) * channels];
            self.mono.clear();
            if channels == 1 {
                self.mono.extend_from_slice(kept);
            } else {
                let scale = 1.0 / channels as f32;
                self.mono.extend(
                    kept.chunks_exact(channels)
                        .map(|frame| frame.iter().sum::<f32>() * scale),
                );
            }
            return Ok(Some(&self.mono));
        }
    }
}
