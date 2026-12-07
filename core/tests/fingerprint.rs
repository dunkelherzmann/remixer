//! Fingerprints (R04), pinned against the proof: every track of Nine Inch Nails' "The Slip" (the band's own free
//! release on archive.org, fetched once into a cache outside the repo) must give the fingerprint the proof's Rust
//! fingerprinter stored (proof/results/mac-rust-fingerprints.jsonl, the same bit for bit on the emulator), copied to
//! tests/fixtures/fingerprints. docs/proof.md's risk note: rusty-chromaprint is pinned and this test guards it.
//!
//! `the_proof_s_fingerprints_come_back` needs only the cached files, so it also runs on the emulator: built with
//! `cargo ndk -t arm64-v8a --platform 26 test --release -p hrx-core --test fingerprint --no-run`, pushed with the ten
//! MP3s to HOME/.cache/herbs-remixer/test-audio and run with that test's name. The tests that cut files need ffmpeg.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use hrx_core::audio::AudioError;
use hrx_core::fingerprint::{fingerprint_path, fingerprint_spans, Span, MAX_MS};

const SLIP: [&str; 10] = [
    "01_999999",
    "02_1000000",
    "03_letting_you",
    "04_discipline",
    "05_echoplex",
    "06_head_down",
    "07_lights_in_the_sky",
    "08_corona_radiata",
    "09_the_four_of_us_are_dying",
    "10_demon_seed",
];

/// The cache shared by every checkout and with core/tests/audio.rs: ~/Library/Caches/herbs-remixer/test-audio on
/// the Mac, ~/.cache/herbs-remixer/test-audio elsewhere (the emulator's run sets HOME).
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

/// A file of the archive.org item as it is there.
fn archive(file: &str) -> PathBuf {
    cached(cache().join(format!("test-slip-{file}")), |tmp| {
        run(Command::new("curl")
            .args(["-sfL", "-A", "HerbsRemixerTests/0.1", "-o"])
            .arg(tmp)
            .arg(format!(
                "https://archive.org/download/nine_inch_nails_the_slip/{file}"
            )));
    })
}

/// The proof's fingerprint of `file` (its name in proof/results, without the folder).
fn proof(file: &str) -> String {
    include_str!("fixtures/fingerprints/proof-mac-rust.jsonl")
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap())
        .find(|v| v["file"] == file)
        .unwrap_or_else(|| panic!("{file} isn't in the proof's fingerprints"))["fingerprint"]
        .as_str()
        .unwrap()
        .to_string()
}

/// Every track of The Slip, as archive.org has it, gives the proof's fingerprint bit for bit.
#[test]
fn the_proof_s_fingerprints_come_back() {
    for track in SLIP {
        let file = format!("test-slip-{track}.mp3");
        let got = fingerprint_path(&archive(&format!("{track}.mp3"))).unwrap();
        assert_eq!(got, proof(&file), "{file}");
    }
}

/// Track 4 as a lossless FLAC, and `secs` of it from `from_sample` copied into a 16-bit WAV by ffmpeg: the same
/// samples, so their fingerprints must match exactly.
fn discipline_cut(from_sample: u64, samples: u64) -> PathBuf {
    let flac = archive("04_discipline.flac");
    cached(
        cache().join(format!("test-discipline-{from_sample}-{samples}.wav")),
        |tmp| {
            run(Command::new("ffmpeg")
                .args(["-nostdin", "-v", "error", "-y", "-i"])
                .arg(&flac)
                .args([
                    "-af",
                    &format!(
                        "atrim=start_sample={from_sample}:end_sample={}",
                        from_sample + samples
                    ),
                    "-c:a",
                    "pcm_s16le",
                ])
                .arg(tmp));
        },
    )
}

/// A span of a file is fingerprinted as if it were cut out first: from its start, to its end, at most 120 s.
#[test]
fn a_span_fingerprints_like_the_same_audio_cut_out() {
    let flac = archive("04_discipline.flac");
    // 44 100 Hz: 30 s from 60 s, and the 120 s cap from 10 s (the track runs 259 s).
    let short = Span {
        start_ms: 60_000,
        end_ms: Some(90_000),
    };
    let long = Span {
        start_ms: 10_000,
        end_ms: None,
    };
    let got = fingerprint_spans(&flac, &[short, long]).unwrap();
    assert_eq!(
        got[0],
        fingerprint_path(&discipline_cut(60 * 44_100, 30 * 44_100)).unwrap()
    );
    assert_eq!(
        got[1],
        fingerprint_path(&discipline_cut(10 * 44_100, 120 * 44_100)).unwrap()
    );
    // The cap is 120 s: a longer cut gives the same fingerprint, a shorter one doesn't.
    assert_eq!(
        got[1],
        fingerprint_path(&discipline_cut(10 * 44_100, 150 * 44_100)).unwrap()
    );
    assert_ne!(
        got[1],
        fingerprint_path(&discipline_cut(10 * 44_100, 119 * 44_100)).unwrap()
    );
}

/// One decode gives each span what it gives alone, in the order asked, overlapping or not.
#[test]
fn spans_in_one_pass_match_spans_alone() {
    let mp3 = archive("05_echoplex.mp3");
    let spans = [
        Span {
            start_ms: 200_000,
            end_ms: None,
        },
        Span::WHOLE,
        Span {
            start_ms: 30_000,
            end_ms: Some(100_000),
        },
        Span {
            start_ms: 60_000,
            end_ms: Some(MAX_MS + 60_000),
        },
    ];
    let together = fingerprint_spans(&mp3, &spans).unwrap();
    assert_eq!(together.len(), spans.len());
    for (span, got) in spans.iter().zip(&together) {
        assert_eq!(
            got,
            &fingerprint_spans(&mp3, &[*span]).unwrap()[0],
            "{span:?}"
        );
    }
    assert_eq!(together[1], proof("test-slip-05_echoplex.mp3"));
    assert!(fingerprint_spans(&mp3, &[]).unwrap().is_empty());
}

/// A span past the end, a file with no audio, a text file and a missing file each say why.
#[test]
fn what_can_t_be_fingerprinted_says_why() {
    let mp3 = archive("01_999999.mp3"); // 85 s
    let past = Span {
        start_ms: 90_000,
        end_ms: None,
    };
    assert_eq!(
        fingerprint_spans(&mp3, &[Span::WHOLE, past]),
        Err(AudioError::NotAudio("it has no audio at 90 s".into()))
    );
    // A 30 s WAV of exactly 1 323 000 samples: a span from its last sample has audio, one from its end has none.
    let wav = discipline_cut(60 * 44_100, 30 * 44_100);
    let from = |start_ms| Span {
        start_ms,
        end_ms: None,
    };
    assert!(fingerprint_spans(&wav, &[from(29_999)]).is_ok());
    // A span that ends where or before it starts, and one too far out to count in samples, say so; neither panics.
    for end_ms in [10_000, 5_000] {
        assert_eq!(
            fingerprint_spans(
                &wav,
                &[Span {
                    start_ms: 10_000,
                    end_ms: Some(end_ms)
                }]
            ),
            Err(AudioError::NotAudio(
                "the span from 10 s ends before it starts".into()
            ))
        );
    }
    assert_eq!(
        fingerprint_spans(&wav, &[from(u64::MAX)]),
        Err(AudioError::NotAudio(format!(
            "it has no audio at {} s",
            u64::MAX / 1000
        )))
    );
    assert_eq!(
        fingerprint_spans(&wav, &[from(30_000)]),
        Err(AudioError::NotAudio("it has no audio at 30 s".into()))
    );

    let dir = std::env::temp_dir().join(format!("hrx-fingerprint-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let empty = dir.join("empty.wav");
    // A WAV header for 16-bit stereo at 44 100 Hz with no samples.
    let mut wav = b"RIFF\x24\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x44\xac\0\0\x10\xb1\x02\0\x04\0\x10\0data\0\0\0\0".to_vec();
    wav.truncate(44);
    std::fs::write(&empty, &wav).unwrap();
    assert_eq!(
        fingerprint_path(&empty),
        Err(AudioError::NotAudio("it holds no audio".into()))
    );
    let text = dir.join("notes.mp3");
    std::fs::write(&text, "not audio").unwrap();
    assert!(matches!(
        fingerprint_path(&text),
        Err(AudioError::NotAudio(_))
    ));
    assert!(matches!(
        fingerprint_path(&dir.join("missing.mp3")),
        Err(AudioError::Io(_))
    ));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Track 4 as ffmpeg's AAC in an M4A (as core/tests/audio.rs makes it, sharing the cached file), and 30 s of it from
/// 1 s in copied without re-encoding: that file's edit list starts 2129 samples in, part way through its third packet.
fn discipline_m4a_cut() -> PathBuf {
    let flac = archive("04_discipline.flac");
    let m4a = cached(cache().join("test-discipline.m4a"), |tmp| {
        run(Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-y", "-i"])
            .arg(&flac)
            .args(["-map", "0:a", "-c:a", "aac", "-b:a", "192k"])
            .arg(tmp));
    });
    cached(cache().join("test-discipline-cut.m4a"), |tmp| {
        run(Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-y", "-ss", "1", "-i"])
            .arg(&m4a)
            .args(["-t", "30", "-c", "copy"])
            .arg(tmp));
    })
}

/// A fingerprint as AcoustID reads it, back to Chromaprint's 32-bit items: URL-safe base64, then the algorithm
/// byte, the item count (24 bits) and each item's changed bits from the one before, as 3-bit steps (a 7 continues
/// in a 5-bit step stored after them all), each item's list ending in 0.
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

/// The share of differing bits between two fingerprints' items, over the shorter one.
fn bit_errors(a: &str, b: &str) -> f64 {
    let (a, b) = (items(a), items(b));
    let n = a.len().min(b.len());
    let differ: u32 = a.iter().zip(&b).map(|(x, y)| (x ^ y).count_ones()).sum();
    differ as f64 / (n as f64 * 32.0)
}

/// An M4A's priming and padding are dropped (its edit list), so its fingerprint lines up with the lossless FLAC's:
/// about 0.5 % of bits differ (AAC is lossy), against 3 % with the audio 23 ms late. The cut file's edit starts
/// inside its third packet.
#[test]
fn an_m4a_lines_up_with_the_flac() {
    let flac = archive("04_discipline.flac");
    let cut = discipline_m4a_cut();
    let m4a = cache().join("test-discipline.m4a");
    let span = |start_ms, end_ms| Span { start_ms, end_ms };
    let got = fingerprint_spans(&flac, &[Span::WHOLE, span(1000, Some(31_000))]).unwrap();
    let m4a_errors = bit_errors(&fingerprint_path(&m4a).unwrap(), &got[0]);
    assert!(
        m4a_errors < 0.01,
        "the M4A differs in {m4a_errors:.4} of its bits"
    );
    let cut_errors = bit_errors(&fingerprint_path(&cut).unwrap(), &got[1]);
    assert!(
        cut_errors < 0.01,
        "the cut M4A differs in {cut_errors:.4} of its bits"
    );
    // The measure itself: the same audio 23 ms later differs far more.
    let late = fingerprint_spans(&m4a, &[span(23, None)])
        .unwrap()
        .remove(0);
    assert!(bit_errors(&late, &got[0]) > 0.02);
}
