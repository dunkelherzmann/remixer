//! The Rust leg of the proof: decodes MP3 or FLAC with Symphonia (MPL-2.0) and fingerprints it with
//! rusty-chromaprint (MIT), the way fpcalc does by default (the first 120 s, algorithm 2, compressed and base64'd),
//! so the result can be compared with cy745/fpcalc's on the same device and looked up on AcoustID.
//!
//! `remixer-proof [--start S] [--len L] FILE...` prints one JSON line per file. `--start`/`--len` take a window
//! (seconds) from the decoded audio instead of cutting a file first.

use rusty_chromaprint::{Configuration, FingerprintCompressor, Fingerprinter};
use std::fs::File;
use std::time::Instant;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::codecs::CodecParameters;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

const MAX_SECONDS: f64 = 120.0;

struct Out {
    fingerprint: String,
    duration_ms: u64,
    sample_rate: u32,
    channels: u32,
}

fn base64url(data: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut s = String::with_capacity(data.len() * 4 / 3 + 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..c.len() + 1 {
            s.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    s
}

fn fingerprint(path: &str, start: f64, len: Option<f64>) -> Result<Out, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.rsplit('.').next() {
        hint.with_extension(ext);
    }
    let mut format = symphonia::default::get_probe()
        .probe(&hint, mss, FormatOptions::default(), MetadataOptions::default())
        .map_err(|e| e.to_string())?;
    let track = format.default_track(TrackType::Audio).ok_or("no audio track")?;
    let track_id = track.id;
    let Some(CodecParameters::Audio(params)) = track.codec_params.clone() else { return Err("no audio codec".into()) };
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&params, &AudioDecoderOptions::default())
        .map_err(|e| e.to_string())?;

    let config = Configuration::preset_test2();
    let mut printer = Fingerprinter::new(&config);
    let mut started: Option<(u32, u32)> = None;
    let mut seen_frames: u64 = 0; // decoded frames, for the window
    let mut fed_frames: u64 = 0;
    let mut total_frames: u64 = 0;
    let mut buf: Vec<i16> = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(e) => return Err(e.to_string()),
        };
        if packet.track_id != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(symphonia::core::errors::Error::DecodeError(_)) => continue,
            Err(e) => return Err(e.to_string()),
        };
        let rate = decoded.spec().rate();
        let ch = decoded.spec().channels().count() as u32;
        if started.is_none() {
            printer.start(rate, ch).map_err(|e| format!("{e:?}"))?;
            started = Some((rate, ch));
        }
        let frames = decoded.frames() as u64;
        total_frames += frames;
        decoded.copy_to_vec_interleaved(&mut buf);
        // The part of this packet inside [start, start + len), and within the 120 s fpcalc reads.
        let from = ((start * rate as f64) as u64).saturating_sub(seen_frames).min(frames);
        let end_abs = len.map(|l| ((start + l) * rate as f64) as u64).unwrap_or(u64::MAX);
        let to = end_abs.saturating_sub(seen_frames).min(frames);
        let room = ((MAX_SECONDS * rate as f64) as u64).saturating_sub(fed_frames);
        let to = to.min(from + room);
        if to > from {
            printer.consume(&buf[(from * ch as u64) as usize..(to * ch as u64) as usize]);
            fed_frames += to - from;
        }
        seen_frames += frames;
    }
    printer.finish();
    let (rate, ch) = started.ok_or("no audio decoded")?;
    let compressed = FingerprintCompressor::from(&config).compress(printer.fingerprint());
    let window_frames = match len {
        Some(l) => ((l * rate as f64) as u64).min(total_frames.saturating_sub((start * rate as f64) as u64)),
        None => total_frames.saturating_sub((start * rate as f64) as u64),
    };
    Ok(Out {
        fingerprint: base64url(&compressed),
        duration_ms: window_frames * 1000 / rate as u64,
        sample_rate: rate,
        channels: ch,
    })
}

fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn main() {
    let mut args = std::env::args().skip(1).peekable();
    let (mut start, mut len) = (0.0, None);
    let mut files = Vec::new();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--start" => start = args.next().and_then(|v| v.parse().ok()).expect("--start SECONDS"),
            "--len" => len = Some(args.next().and_then(|v| v.parse().ok()).expect("--len SECONDS")),
            _ => files.push(a),
        }
    }
    for f in files {
        let t0 = Instant::now();
        let r = fingerprint(&f, start, len);
        let ms = t0.elapsed().as_millis();
        match r {
            Ok(o) => println!(
                "{{\"file\":{},\"duration_ms\":{},\"fingerprint\":{},\"error\":\"\",\"sample_rate\":{},\"channels\":{},\"elapsed_ms\":{}}}",
                json_str(&f), o.duration_ms, json_str(&o.fingerprint), o.sample_rate, o.channels, ms
            ),
            Err(e) => println!("{{\"file\":{},\"error\":{},\"elapsed_ms\":{}}}", json_str(&f), json_str(&e), ms),
        }
    }
}
