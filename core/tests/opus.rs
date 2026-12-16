//! Decoding Ogg Opus (R03b): the proof's free test audio, Nine Inch Nails' "Discipline" from "The Slip" (CC BY-NC-SA
//! 3.0 US, archive.org), encoded to Opus by ffmpeg's libopus in the shapes the app meets: music at 128 kb/s, speech-
//! like mono at 24 kb/s (SILK and hybrid frames), stereo at 12 kb/s, and 5.1 (channel mapping family 1).
//!
//! Two references, never this code: the band's FLAC, decoded by Symphonia's FLAC decoder (runs on a phone too, from
//! the cache test-core.sh copies there), and ffmpeg's own decode (the Mac and Linux only; core-host-only.txt).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use hrx_core::audio::{analyse, probe_path, Codec, MonoReader};
use hrx_core::fingerprint::fingerprint_path;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::codecs::CodecParameters;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::packet::Packet;
use symphonia::core::units::{Duration, Timestamp};

/// The cache shared by every checkout: ~/Library/Caches/herbs-remixer/test-audio on the Mac.
fn cache() -> PathBuf {
    let home = PathBuf::from(std::env::var("HOME").expect("HOME"));
    let base = if home.join("Library/Caches").is_dir() {
        home.join("Library/Caches")
    } else {
        home.join(".cache")
    };
    let dir = base.join("herbs-remixer/test-audio");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(cmd: &mut Command) {
    let out = cmd.output().unwrap_or_else(|e| panic!("{cmd:?}: {e}"));
    assert!(
        out.status.success(),
        "{cmd:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Makes `path` once with `make`, through a temporary name so a cut-off run leaves nothing half written.
fn cached(path: PathBuf, make: impl FnOnce(&Path)) -> PathBuf {
    static MAKING: Mutex<()> = Mutex::new(());
    let _turn = MAKING.lock().unwrap_or_else(|e| e.into_inner());
    if !path.is_file() {
        let ext = path.extension().unwrap().to_str().unwrap();
        let tmp = path.with_extension(format!("part.{ext}"));
        make(&tmp);
        std::fs::rename(&tmp, &path).unwrap();
    }
    path
}

fn flac() -> PathBuf {
    cached(cache().join("test-slip-04_discipline.flac"), |tmp| {
        run(Command::new("curl")
            .args(["-sfL", "-A", "HerbsRemixerTests/0.1", "-o"])
            .arg(tmp)
            .arg("https://archive.org/download/nine_inch_nails_the_slip/04_discipline.flac"));
    })
}

/// "Discipline" as Ogg Opus, made by ffmpeg's libopus with `args`.
fn opus(name: &str, args: &[&str]) -> PathBuf {
    let src = flac();
    cached(cache().join(format!("{name}.opus")), |tmp| {
        run(Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-y", "-i"])
            .arg(&src)
            .args(["-map", "0:a", "-c:a", "libopus"])
            .args(args)
            .arg(tmp));
    })
}

/// The music file: the same one core/tests/audio.rs makes.
fn music() -> PathBuf {
    opus("test-discipline", &["-b:a", "128k"])
}

fn voice() -> PathBuf {
    opus(
        "test-opus-voice",
        &["-ac", "1", "-b:a", "24k", "-application", "voip"],
    )
}

fn low() -> PathBuf {
    opus("test-opus-low", &["-b:a", "12k"])
}

fn surround() -> PathBuf {
    opus(
        "test-opus-surround",
        &["-ac", "6", "-b:a", "256k", "-mapping_family", "1"],
    )
}

/// Decodes `path` through the app's reader: its mono samples and loudness per 10 ms frame.
fn decode(path: &Path) -> (Vec<f32>, Vec<f32>, u32) {
    let mut reader = MonoReader::open_path(path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    let mut samples = Vec::new();
    let a = analyse(&mut reader, |b| samples.extend_from_slice(b)).unwrap();
    assert_eq!(reader.skipped, 0, "{path:?}: packets skipped");
    (samples, a.db, reader.sample_rate())
}

/// Frames louder than −50 dBFS in `truth`, and how many of `ours` are within `db` of them, `ours` shifted by `shift`.
fn close_frames(ours: &[f32], truth: &[f32], shift: i64, db: f32) -> (usize, usize) {
    let (mut close, mut loud) = (0, 0);
    for (i, &t) in truth.iter().enumerate() {
        let j = i as i64 + shift;
        if t < -50.0 || j < 0 || j as usize >= ours.len() {
            continue;
        }
        loud += 1;
        close += ((ours[j as usize] - t).abs() <= db) as usize;
    }
    (close, loud)
}

/// Each Opus file sounds as the FLAC it was made from: as long to the ms (the pre-skip and the end's padding are
/// dropped), on time to the 10 ms frame, and as loud frame by frame: at 128 kb/s 99.98 % of loud frames are within
/// 1 dB; at 24 and 12 kb/s, where Opus keeps only the low band, 97 % are within 6 dB (2026-12-15).
#[test]
fn opus_sounds_like_its_flac_source() {
    let (flac_samples, flac_db, flac_rate) = decode(&flac());
    let flac_ms = flac_samples.len() as u64 * 1000 / flac_rate as u64;
    // (file, dB, share of loud frames within that many dB of the FLAC's)
    for (path, db_off, share) in [
        (music(), 1.0, 0.99),
        (voice(), 6.0, 0.95),
        (low(), 6.0, 0.95),
    ] {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let info = probe_path(&path).unwrap();
        assert_eq!(info.codec, Codec::Opus, "{name}");
        let (samples, db, rate) = decode(&path);
        assert_eq!(rate, 48_000, "{name}: Opus decodes at 48 kHz");
        let ms = samples.len() as u64 * 1000 / rate as u64;
        assert!(
            ms.abs_diff(flac_ms) <= 1,
            "{name}: decoded {ms} ms, the FLAC {flac_ms} ms"
        );
        assert!(
            ms.abs_diff(info.length_ms) <= 1,
            "{name}: decoded {ms} ms, probed {} ms",
            info.length_ms
        );
        let shift = (-5..=5)
            .max_by_key(|&s| close_frames(&db, &flac_db, s, db_off).0)
            .unwrap();
        assert_eq!(shift, 0, "{name}: runs {shift} frames off the FLAC");
        let (close, loud) = close_frames(&db, &flac_db, 0, db_off);
        assert!(
            close as f64 >= loud as f64 * share,
            "{name}: {close} of {loud} loud frames within {db_off} dB of the FLAC's"
        );
        eprintln!("{name}: {ms} ms, {close}/{loud} frames within {db_off} dB");
    }
}

/// ffmpeg's decode at 48 kHz, its channels averaged.
fn ffmpeg_mono(path: &Path, channels: usize) -> Vec<f32> {
    let out = Command::new("ffmpeg")
        .args(["-nostdin", "-v", "error", "-i"])
        .arg(path)
        .args(["-ar", "48000", "-f", "f32le", "-"])
        .output()
        .unwrap();
    assert!(out.status.success());
    out.stdout
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect::<Vec<f32>>()
        .chunks_exact(channels)
        .map(|f| f.iter().sum::<f32>() / channels as f32)
        .collect()
}

/// Signal to difference, in dB, of `ours` against `theirs` over the length of both.
fn snr(ours: &[f32], theirs: &[f32]) -> f64 {
    let (mut signal, mut noise) = (0f64, 0f64);
    for (o, t) in ours.iter().zip(theirs) {
        signal += (*t as f64).powi(2);
        noise += (*o as f64 - *t as f64).powi(2);
    }
    10.0 * (signal / noise.max(1e-30)).log10()
}

/// Sample for sample against ffmpeg's decoder, 5.1 included: the same count of samples and the difference far below
/// the music. Measured 2026-12-15: 79 dB at 128 kb/s, 74 dB in 5.1, 46.5 dB at 24 kb/s mono and 15.3 dB at 12 kb/s,
/// where ffmpeg's own decoder is as far (15.3 dB) from ffmpeg's libopus: its SILK path differs, not ours. (Against
/// libopus itself this decoder is within 7·10⁻⁷ of full scale on every file: core/src/opus says how that was found.)
#[test]
fn opus_decodes_as_ffmpeg_does() {
    for (path, least_db) in [
        (music(), 60.0),
        (voice(), 35.0),
        (low(), 10.0),
        (surround(), 60.0),
    ] {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let info = probe_path(&path).unwrap();
        let (ours, _, _) = decode(&path);
        let theirs = ffmpeg_mono(&path, info.channels as usize);
        assert_eq!(
            ours.len(),
            theirs.len(),
            "{name}: samples, ours and ffmpeg's"
        );
        let snr = snr(&ours, &theirs);
        assert!(snr >= least_db, "{name}: {snr:.1} dB above the difference");
        eprintln!("{name}: {} channels, {snr:.1} dB", info.channels);
    }
}

/// The packets of a file's audio track, and its codec parameters, as Symphonia reads them.
fn packets(
    path: &Path,
) -> (
    Vec<Packet>,
    symphonia::core::codecs::audio::AudioCodecParameters,
) {
    let mss = MediaSourceStream::new(
        Box::new(std::fs::File::open(path).unwrap()),
        Default::default(),
    );
    let mut format = symphonia::default::get_probe()
        .probe(
            &Hint::new(),
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .unwrap();
    let track = format.default_track(TrackType::Audio).unwrap();
    let id = track.id;
    let Some(CodecParameters::Audio(params)) = track.codec_params.clone() else {
        panic!("no audio parameters");
    };
    let mut packets = Vec::new();
    while let Ok(Some(p)) = format.next_packet() {
        if p.track_id == id {
            packets.push(p);
        }
    }
    (packets, params)
}

/// `packets` decoded by the app's Opus decoder, interleaved.
fn decode_packets(
    params: &symphonia::core::codecs::audio::AudioCodecParameters,
    packets: &[Packet],
) -> Vec<f32> {
    let mut decoder = hrx_core::opus::codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .unwrap();
    let (mut all, mut one) = (Vec::new(), Vec::new());
    for p in packets {
        decoder.decode(p).unwrap().copy_to_vec_interleaved(&mut one);
        all.extend_from_slice(&one);
    }
    all
}

/// The OpusHead's output gain (RFC 7845 §5.1, Q7.8 dB) is applied: +6 dB doubles every sample, near enough, in
/// stereo (the stream's decoder applies it) and in 5.1 (applied here, after the streams are put together).
#[test]
fn the_output_gain_is_applied() {
    for path in [music(), surround()] {
        let (packets, params) = packets(&path);
        let packets = &packets[..500];
        let plain = decode_packets(&params, packets);
        let mut head = params.extra_data.clone().unwrap().to_vec();
        assert_eq!(&head[..8], b"OpusHead");
        head[16..18].copy_from_slice(&(6 * 256i16).to_le_bytes());
        let mut louder_params = params.clone();
        louder_params.extra_data = Some(head.into_boxed_slice());
        let louder = decode_packets(&louder_params, packets);
        assert_eq!(plain.len(), louder.len(), "{path:?}");
        let gain = 10f32.powf(6.0 / 20.0);
        let worst = plain
            .iter()
            .zip(&louder)
            .map(|(p, l)| (p * gain - l).abs())
            .fold(0f32, f32::max);
        assert!(worst < 1e-4, "{path:?}: louder by 6 dB within {worst}");
        assert!(
            plain.iter().any(|s| s.abs() > 0.1),
            "{path:?}: the music is there"
        );
    }
}

/// A broken or empty packet is a decode error the reader can skip (as it skips a damaged MP3 frame), and the next one decodes.
#[test]
fn a_broken_packet_is_a_decode_error() {
    let (packets, params) = packets(&music());
    let mut decoder = hrx_core::opus::codecs()
        .make_audio_decoder(&params, &AudioDecoderOptions::default())
        .unwrap();
    // A code 3 packet (several frames) with no byte to say how many.
    let broken = Packet::new(
        packets[0].track_id,
        Timestamp::from(0),
        Duration::from(960u64),
        vec![0xFFu8],
    );
    assert!(matches!(
        decoder.decode(&broken),
        Err(Error::DecodeError(_))
    ));
    // An empty packet is damage too, not 120 ms of made-up sound.
    let empty = Packet::new(
        packets[0].track_id,
        Timestamp::from(0),
        Duration::from(960u64),
        Vec::new(),
    );
    assert!(matches!(decoder.decode(&empty), Err(Error::DecodeError(_))));
    let good = decoder.decode(&packets[1]).unwrap();
    assert_eq!(good.frames(), 960);
}

/// The fingerprint, as `items` in core/tests/fingerprint.rs reads it: the items, from the base64 and the compression.
fn items(fingerprint: &str) -> Vec<u32> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut bytes = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
    for c in fingerprint.bytes() {
        acc = acc << 6 | ALPHABET.iter().position(|&a| a == c).unwrap() as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((acc >> bits) as u8);
        }
    }
    let count = (bytes[1] as usize) << 16 | (bytes[2] as usize) << 8 | bytes[3] as usize;
    let body = &bytes[4..];
    let read = |at: usize, width: usize| -> u32 {
        (0..width).fold(0, |v, i| {
            let bit = at * width + i;
            v | ((body[bit / 8] as u32 >> (bit % 8)) & 1) << i
        })
    };
    let mut steps = Vec::new();
    let mut ends = 0;
    while ends < count {
        let step = read(steps.len(), 3);
        ends += (step == 0) as usize;
        steps.push(step);
    }
    let exceptional_at = (steps.len() * 3).div_ceil(8);
    let mut exceptional = 0;
    let mut out = Vec::with_capacity(count);
    let (mut item, mut bit, mut prev) = (0u32, 0u32, 0u32);
    for mut step in steps {
        if step == 0 {
            prev ^= item;
            out.push(prev);
            (item, bit) = (0, 0);
            continue;
        }
        if step == 7 {
            let b = exceptional_at * 8 + exceptional * 5;
            step += (0..5).fold(0, |v, i| {
                v | ((body[(b + i) / 8] as u32 >> ((b + i) % 8)) & 1) << i
            });
            exceptional += 1;
        }
        bit += step;
        item |= 1 << (bit - 1);
    }
    out
}

/// An Opus file fingerprints as the FLAC it came from (few bits differ: Opus is lossy), so AcoustID can name it.
#[test]
fn an_opus_file_fingerprints_like_its_flac() {
    let truth = items(&fingerprint_path(&flac()).unwrap());
    let ours = items(&fingerprint_path(&music()).unwrap());
    let n = truth.len().min(ours.len());
    assert!(n > 900, "{n} items");
    let differ: u32 = truth
        .iter()
        .zip(&ours)
        .map(|(a, b)| (a ^ b).count_ones())
        .sum();
    let share = differ as f64 / (n as f64 * 32.0);
    assert!(
        share < 0.02,
        "the Opus file differs in {share:.4} of its bits"
    );
}
