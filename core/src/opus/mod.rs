//! Decoding Ogg Opus (R03b), which Symphonia 0.6 reads as a container but has no codec for.
//!
//! The decoder is opus-pure (pure Rust, no C, no build script, no dependencies; BSD-3-Clause), wrapped here as a
//! Symphonia [`AudioDecoder`] so the reader and the fingerprinter take Opus packets as they take every other codec's:
//! [`codecs`] is Symphonia's own registry with this decoder added. Chosen on 2026-12-15 against symphonia-opus,
//! rusty-opus, opus-decoder, unsafe-libopus and the `opus` crate (libopus through C): on the test files it agreed with
//! libopus 1.3.1 to within 7·10⁻⁷ of full scale (rusty-opus differed by up to 0.8), decoded as fast as libopus (70
//! times opus-decoder's speed), has the most users and releases of the pure-Rust ones, and needs no C toolchain for
//! Android arm64 (the `opus` crate's libopus does).
//!
//! What the decoder gives is every sample the packets hold, at 48 kHz: the OpusHead's pre-skip and the padding after
//! the last granule are dropped by the reader (`Opened::skip`, `Opened::play`), as an M4A's edit list is. The head's
//! output gain is applied here (RFC 7845 §5.1). Mono and stereo (channel mapping family 0) and surround in the Vorbis
//! channel order (family 1) decode; other families are named as unsupported.

use std::sync::LazyLock;

use opus_pure::multistream::ChannelLayout;
use opus_pure::{OpusDecoder as Stream, OpusMSDecoder};
use symphonia::core::audio::{
    AsGenericAudioBufferRef, AudioBuffer, AudioMut, AudioSpec, GenericAudioBufferRef,
};
use symphonia::core::codecs::audio::well_known::CODEC_ID_OPUS;
use symphonia::core::codecs::audio::{
    AudioCodecParameters, AudioDecoder, AudioDecoderOptions, FinalizeResult,
};
use symphonia::core::codecs::registry::{
    CodecRegistry, RegisterableAudioDecoder, SupportedAudioCodec,
};
use symphonia::core::codecs::CodecInfo;
use symphonia::core::errors::{decode_error, unsupported_error, Result};
use symphonia::core::packet::PacketRef;

/// Opus always decodes at 48 kHz here; the OpusHead's input rate is only what the encoder was given.
const RATE: u32 = 48_000;
/// The longest packet Opus allows: 120 ms at 48 kHz.
const MAX_FRAMES: usize = 5760;

const INFO: CodecInfo = CodecInfo {
    short_name: "opus",
    long_name: "Opus (opus-pure)",
    profiles: &[],
};

static SUPPORTED: [SupportedAudioCodec; 1] = [SupportedAudioCodec {
    id: CODEC_ID_OPUS,
    info: INFO,
}];

/// Symphonia's codecs (the features hrx-core enables) and Opus: what every decode in the core makes its decoder from.
pub fn codecs() -> &'static CodecRegistry {
    static CODECS: LazyLock<CodecRegistry> = LazyLock::new(|| {
        let mut registry = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut registry);
        registry.register_audio_decoder::<OpusDecoder>();
        registry
    });
    &CODECS
}

/// The OpusHead fields decoding needs (RFC 7845 §5.1).
struct Head {
    channels: usize,
    family: u8,
    /// Q7.8 dB.
    gain_q8: i16,
    /// For family 1: streams, coupled streams and the channel mapping, as the file states them.
    streams: Option<(usize, usize, Vec<u8>)>,
}

impl Head {
    fn read(params: &AudioCodecParameters) -> Result<Head> {
        let Some(data) = params.extra_data.as_deref() else {
            // No head (not from an Ogg file): the channels the parameters state, no gain.
            let channels = params.channels.as_ref().map_or(0, |c| c.count());
            return Ok(Head {
                channels,
                family: 0,
                gain_q8: 0,
                streams: None,
            });
        };
        if data.len() < 19 || &data[..8] != b"OpusHead" || data[8] >> 4 != 0 {
            return decode_error("opus: the OpusHead can't be read");
        }
        let channels = data[9] as usize;
        let family = data[18];
        let streams = if family == 0 {
            None
        } else {
            let Some(table) = data.get(21..21 + channels) else {
                return decode_error("opus: the OpusHead's channel mapping is cut short");
            };
            Some((data[19] as usize, data[20] as usize, table.to_vec()))
        };
        Ok(Head {
            channels,
            family,
            gain_q8: i16::from_le_bytes([data[16], data[17]]),
            streams,
        })
    }
}

enum Inner {
    /// Mono or stereo: one Opus stream.
    One(Box<Stream>),
    /// Surround: several streams, their channels in the Vorbis order.
    Many(OpusMSDecoder),
}

/// An Opus decoder for Symphonia: one packet in, its samples at 48 kHz out, the head's gain applied.
pub struct OpusDecoder {
    params: AudioCodecParameters,
    inner: Inner,
    channels: usize,
    /// The head's output gain as a factor, applied here for surround (a single stream's decoder applies its own).
    gain: f32,
    interleaved: Vec<f32>,
    buffer: AudioBuffer<f32>,
}

impl OpusDecoder {
    pub fn try_new(
        params: &AudioCodecParameters,
        _options: &AudioDecoderOptions,
    ) -> Result<OpusDecoder> {
        if params.codec != CODEC_ID_OPUS {
            return unsupported_error("opus: not an Opus track");
        }
        let head = Head::read(params)?;
        let Some(spec_channels) = params.channels.clone() else {
            return unsupported_error("opus: the track states no channels");
        };
        if head.channels == 0 || head.channels != spec_channels.count() {
            return decode_error("opus: the OpusHead's channels and the track's differ");
        }
        let (inner, gain) = match head.family {
            0 if head.channels <= 2 => {
                let mut stream = Stream::new(RATE as i32, head.channels)
                    .or_else(|_| unsupported_error("opus: this channel count"))?;
                stream.gain_q8 = i32::from(head.gain_q8);
                (Inner::One(Box::new(stream)), 1.0)
            }
            1 if head.channels <= 8 => {
                // opus-pure decodes family 1 in its standard layout, the one libopus's surround encoder writes; a file
                // that splits its channels into streams some other way is named rather than played wrong.
                let layout = ChannelLayout::surround(head.channels, 1)
                    .or_else(|_| unsupported_error("opus: this surround layout"))?;
                let standard = (
                    layout.nb_streams,
                    layout.nb_coupled_streams,
                    layout.mapping.clone(),
                );
                if head.streams.as_ref() != Some(&standard) {
                    return unsupported_error("opus: a surround file with its own stream layout");
                }
                let many = OpusMSDecoder::new(RATE as i32, head.channels, 1)
                    .or_else(|_| unsupported_error("opus: this surround layout"))?;
                (
                    Inner::Many(many),
                    10f32.powf(f32::from(head.gain_q8) / (256.0 * 20.0)),
                )
            }
            _ => return unsupported_error("opus: this channel mapping family"),
        };
        let mut params = params.clone();
        params.sample_rate = Some(RATE);
        Ok(OpusDecoder {
            params,
            inner,
            channels: head.channels,
            gain,
            interleaved: vec![0.0; MAX_FRAMES * head.channels],
            buffer: AudioBuffer::new(AudioSpec::new(RATE, spec_channels), MAX_FRAMES),
        })
    }
}

impl AudioDecoder for OpusDecoder {
    fn reset(&mut self) {
        // A seek: the decoder's state belongs to the packets before it.
        let _ = match &mut self.inner {
            Inner::One(d) => d.reset_state(),
            Inner::Many(d) => d.reset_state(),
        };
        self.buffer.clear();
    }

    fn codec_info(&self) -> &CodecInfo {
        &INFO
    }

    fn codec_params(&self) -> &AudioCodecParameters {
        &self.params
    }

    fn decode_ref(&mut self, packet: &PacketRef<'_>) -> Result<GenericAudioBufferRef<'_>> {
        self.buffer.clear();
        // opus-pure takes an empty packet as a lost one and invents 120 ms to cover it; in a file it is damage.
        if packet.data.is_empty() {
            return decode_error("opus: an empty packet");
        }
        let decoded = match &mut self.inner {
            Inner::One(d) => d.decode(packet.data, MAX_FRAMES, &mut self.interleaved),
            Inner::Many(d) => d.decode(packet.data, MAX_FRAMES, &mut self.interleaved),
        };
        let Ok(frames) = decoded else {
            return decode_error("opus: a packet that doesn't decode");
        };
        let ch = self.channels;
        if self.gain != 1.0 {
            self.interleaved[..frames * ch]
                .iter_mut()
                .for_each(|s| *s *= self.gain);
        }
        self.buffer.render_uninit(Some(frames));
        for c in 0..ch {
            let plane = self.buffer.plane_mut(c).expect("a plane per channel");
            for (i, s) in plane[..frames].iter_mut().enumerate() {
                *s = self.interleaved[i * ch + c];
            }
        }
        Ok(self.buffer.as_generic_audio_buffer_ref())
    }

    fn finalize(&mut self) -> FinalizeResult {
        FinalizeResult::default()
    }

    fn last_decoded(&self) -> GenericAudioBufferRef<'_> {
        self.buffer.as_generic_audio_buffer_ref()
    }
}

impl RegisterableAudioDecoder for OpusDecoder {
    fn try_registry_new(
        params: &AudioCodecParameters,
        options: &AudioDecoderOptions,
    ) -> Result<Box<dyn AudioDecoder>> {
        Ok(Box::new(OpusDecoder::try_new(params, options)?))
    }

    fn supported_codecs() -> &'static [SupportedAudioCodec] {
        &SUPPORTED
    }
}
