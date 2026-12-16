//! Cutting without re-encoding (R10), on real audio: track 4 of Nine Inch Nails' "The Slip" (CC BY-NC-SA 3.0 US, the
//! band's free release on archive.org), the band's FLAC turned into each format by ffmpeg. Ground truth is ffmpeg's
//! own decoder, never this code: each cut track is decoded and compared, sample by sample, with the same samples of
//! the decoded source. The measurements behind the tolerances are in docs/cut-proof.md.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use hrx_core::audio::{probe_path, Codec};
use hrx_core::cut::{CutError, Piece, Source};

/// The shared test-audio cache (~/Library/Caches/herbs-remixer/test-audio on the Mac), as tests/audio.rs uses it.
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

fn run(cmd: &mut Command) -> Vec<u8> {
    let out = cmd.output().unwrap_or_else(|e| panic!("{cmd:?}: {e}"));
    assert!(
        out.status.success() && out.stderr.is_empty(),
        "{cmd:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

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

fn discipline_flac() -> PathBuf {
    cached(cache().join("test-slip-04_discipline.flac"), |tmp| {
        run(Command::new("curl")
            .args(["-sfL", "-A", "HerbsRemixerTests/0.1", "-o"])
            .arg(tmp)
            .arg("https://archive.org/download/nine_inch_nails_the_slip/04_discipline.flac"));
    })
}

/// Discipline made by ffmpeg with `codec` (cached as test-cut-`name`).
fn made(name: &str, codec: &[&str]) -> PathBuf {
    let src = discipline_flac();
    cached(cache().join(format!("test-cut-{name}")), |tmp| {
        run(Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-y", "-i"])
            .arg(&src)
            .args(["-map", "0:a", "-map_metadata", "-1"])
            .args(codec)
            .arg(tmp));
    })
}

fn has_encoder(name: &str) -> bool {
    let out = Command::new("ffmpeg")
        .args(["-hide_banner", "-encoders"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .any(|l| l.split_whitespace().nth(1) == Some(name))
}

/// ffmpeg's decode of the file: interleaved f32 samples at the file's own rate and channels.
fn decode(path: &Path) -> Vec<f32> {
    let pcm = run(Command::new("ffmpeg")
        .args(["-nostdin", "-v", "error", "-i"])
        .arg(path)
        .args(["-map", "0:a", "-f", "f32le", "-c:a", "pcm_f32le", "-"]));
    pcm.as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect()
}

fn channels(path: &Path) -> usize {
    let out = run(Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=channels",
        ])
        .args(["-of", "default=nw=1:nk=1"])
        .arg(path));
    String::from_utf8_lossy(&out).trim().parse().unwrap()
}

/// The MD5 of each encoded packet, as ffmpeg reads them without decoding (field 6; trim notes may follow it).
fn packets(path: &Path) -> Vec<String> {
    let out = run(Command::new("ffmpeg")
        .args(["-nostdin", "-v", "error", "-i"])
        .arg(path)
        .args(["-map", "0:a", "-c", "copy", "-f", "framemd5", "-"]));
    String::from_utf8(out)
        .unwrap()
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split(',').nth(5).unwrap().trim().to_owned())
        .collect()
}

fn digest(path: &Path) -> (u64, u64) {
    use std::hash::{Hash, Hasher};
    let bytes = std::fs::read(path).unwrap();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    (bytes.len() as u64, h.finish())
}

struct Cut {
    piece: Piece,
    path: PathBuf,
}

fn cut(src: &Path, name: &str, start_ms: u64, end_ms: Option<u64>) -> Cut {
    let dir = std::env::temp_dir().join(format!("hrx-cut-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ext = src.extension().unwrap().to_str().unwrap();
    let path = dir.join(format!("{name}-{start_ms}.{ext}"));
    let mut source = Source::open_path(src).unwrap();
    let piece = source.cut_to_path(start_ms, end_ms, &path).unwrap();
    Cut { piece, path }
}

/// The largest difference between the cut's decode and the source's over the cut's samples, after checking the
/// cut's decode is exactly as long as the part it says it plays.
fn compare(source: &[f32], ch: usize, c: &Cut) -> f32 {
    let got = decode(&c.path);
    let want = &source[c.piece.start as usize * ch..c.piece.end as usize * ch];
    assert_eq!(
        got.len() / ch,
        want.len() / ch,
        "{}: decoded length against the part it says it plays ({:?})",
        c.path.display(),
        c.piece
    );
    got.iter()
        .zip(want)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max)
}

/// Cuts the start, a middle part and the end of `src`, checks the decoded audio against the source's (no sample may
/// differ by more than `tolerance`), that the parts start within `slack` samples of the points asked for, that the
/// app's own probe reads each part, and that the source file is unchanged.
fn check(name: &str, src: &Path, codec: Codec, tolerance: f32, slack: u64) {
    let before = digest(src);
    let source = Source::open_path(src).unwrap();
    assert_eq!(source.codec(), codec);
    let rate = source.rate() as u64;
    let total_ms = source.samples() * 1000 / rate;
    let pcm = decode(src);
    let ch = channels(src);
    let source_packets = packets(src);
    assert_eq!(
        source.samples(),
        (pcm.len() / ch) as u64,
        "{name}: the source's length against ffmpeg's decode"
    );
    for (start, end) in [
        (0, Some(10_000)),
        (61_234, Some(93_210)),
        (total_ms - 7_000, None),
    ] {
        let c = cut(src, name, start, end);
        let asked = start * rate / 1000;
        assert!(
            c.piece.start.abs_diff(asked) <= slack,
            "{name}: starts at {} for {asked}",
            c.piece.start
        );
        let asked_end = end.map_or(source.samples(), |e| e * rate / 1000);
        assert!(
            c.piece.end.abs_diff(asked_end) <= slack,
            "{name}: ends at {} for {asked_end}",
            c.piece.end
        );
        let worst = compare(&pcm, ch, &c);
        assert!(
            worst <= tolerance,
            "{name} {start}–{end:?} ms: a sample differs by {worst} from the source's"
        );
        if !matches!(codec, Codec::Pcm | Codec::Flac) {
            // WAV and FLAC are lossless: the same samples are the same audio. (FLAC's frame headers are numbered anew.)
            let part = packets(&c.path);
            // A low-bitrate MP3 may start with one silent frame of ours that carries the bit reservoir.
            let ours = usize::from(codec == Codec::Mp3 && !source_packets.contains(&part[0]));
            let part = &part[ours..];
            assert!(
                source_packets.windows(part.len()).any(|w| w == part),
                "{name}: the part's {} packets aren't a run of the source's",
                part.len()
            );
        }
        let probed = probe_path(&c.path).unwrap();
        assert_eq!(probed.codec, codec, "{name}: the app's probe of the part");
        let part_ms = c.piece.samples() * 1000 / rate;
        assert!(
            probed.length_ms.abs_diff(part_ms) <= 100,
            "{name}: the app's probe reads {} ms of a {part_ms} ms part",
            probed.length_ms
        );
        std::fs::remove_file(&c.path).unwrap();
    }
    assert_eq!(digest(src), before, "{name}: the source changed");
}

#[test]
fn wav_cuts_on_the_exact_sample() {
    let src = made("pcm.wav", &["-c:a", "pcm_s16le"]);
    check("wav", &src, Codec::Pcm, 0.0, 1);
}

#[test]
fn flac_cuts_on_the_nearest_frame_boundary() {
    // ffmpeg's FLAC frames hold 4608 samples at 44.1 kHz; the band's own file is cut too.
    let src = made("flac.flac", &["-c:a", "flac"]);
    check("flac", &src, Codec::Flac, 0.0, 2304);
    check("flac-band", &discipline_flac(), Codec::Flac, 0.0, 4096);
}

#[test]
fn mp3_cuts_on_the_exact_sample_for_a_gapless_decoder() {
    let vbr = made("vbr.mp3", &["-c:a", "libmp3lame", "-q:a", "2"]);
    check("mp3-vbr", &vbr, Codec::Mp3, 0.0, 1);
    let cbr = made("cbr128.mp3", &["-c:a", "libmp3lame", "-b:a", "128k"]);
    check("mp3-cbr", &cbr, Codec::Mp3, 0.0, 1);
}

#[test]
fn m4a_cuts_on_the_exact_sample_through_its_edit_list() {
    let src = made("aac.m4a", &["-c:a", "aac", "-b:a", "192k"]);
    check("m4a", &src, Codec::Aac, 0.0, 1);
}

#[test]
fn ogg_vorbis_starts_on_the_nearest_packet_boundary() {
    let codec: &[&str] = if has_encoder("libvorbis") {
        &["-c:a", "libvorbis", "-q:a", "5"]
    } else {
        &["-c:a", "vorbis", "-strict", "-2"]
    };
    let src = made("vorbis.ogg", codec);
    check("vorbis", &src, Codec::Vorbis, 0.0, 512);
}

#[test]
fn ogg_opus_cuts_on_the_exact_sample_after_its_pre_roll() {
    let src = made("opus.opus", &["-c:a", "libopus", "-b:a", "128k"]);
    check("opus", &src, Codec::Opus, 0.0, 1);
    // Opus's speech layer (SILK) has a state of its own to converge.
    let voice: &[&str] = &[
        "-c:a",
        "libopus",
        "-b:a",
        "14k",
        "-ac",
        "1",
        "-application",
        "voip",
    ];
    let src = made("opus-voice.opus", voice);
    check("opus-voice", &src, Codec::Opus, 0.0, 1);
}

#[test]
fn mp3s_of_other_shapes_cut_as_exactly() {
    // No Xing/LAME tag: a part from the very start begins after the decoder's own 529 samples.
    let bare = made(
        "bare.mp3",
        &["-c:a", "libmp3lame", "-b:a", "128k", "-write_xing", "0"],
    );
    check("mp3-bare", &bare, Codec::Mp3, 0.0, 529);
    // So few bytes a frame that the bit reservoir reaches further back than the LAME tag's delay can skip.
    let low: &[&str] = &["-c:a", "libmp3lame", "-b:a", "48k", "-ar", "44100"];
    check("mp3-low", &made("low.mp3", low), Codec::Mp3, 0.0, 1);
    let mono: &[&str] = &["-c:a", "libmp3lame", "-b:a", "32k", "-ac", "1"];
    check("mp3-mono", &made("mono.mp3", mono), Codec::Mp3, 0.0, 1);
    let half: &[&str] = &["-c:a", "libmp3lame", "-b:a", "32k", "-ar", "22050"];
    check("mp3-half", &made("half.mp3", half), Codec::Mp3, 0.0, 1);
    let tagged: &[&str] = &[
        "-c:a",
        "libmp3lame",
        "-q:a",
        "4",
        "-metadata",
        "title=TEST",
        "-write_id3v1",
        "1",
    ];
    let src = made("tagged.mp3", tagged);
    check("mp3-tagged", &src, Codec::Mp3, 0.0, 1);
}

#[test]
fn a_long_silence_is_cut_whole() {
    // Silent Ogg packets are a few bytes each, so a page fills its 255 segments before its bytes.
    let quiet = "volume=0:enable='between(t,62,85)'";
    let opus: &[&str] = &["-af", quiet, "-c:a", "libopus", "-b:a", "128k"];
    let src = made("quiet.opus", opus);
    check("opus-quiet", &src, Codec::Opus, 0.0, 1);
    if has_encoder("libvorbis") {
        let src = made("quiet.ogg", &["-af", quiet, "-c:a", "libvorbis"]);
        check("vorbis-quiet", &src, Codec::Vorbis, 0.0, 512);
    }
}

#[test]
fn an_m4a_with_a_picture_track_first_is_cut() {
    let sound = made("aac.m4a", &["-c:a", "aac", "-b:a", "192k"]);
    let src = cached(cache().join("test-cut-video.m4a"), |tmp| {
        run(Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-y", "-i"])
            .arg(&sound)
            .args(["-f", "lavfi", "-i", "color=s=64x64:r=1", "-shortest"])
            .args(["-map", "1:v", "-map", "0:a", "-c:a", "copy"])
            .args(["-c:v", "mpeg4", "-f", "mp4"])
            .arg(tmp));
    });
    check("m4a-video", &src, Codec::Aac, 0.0, 1);
}

/// Repeatable noise for the damaged files.
fn noise(seed: &mut u64) -> u64 {
    *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
    *seed >> 33
}

#[test]
fn a_flac_with_a_tag_after_its_last_frame_is_cut_as_one_without() {
    let clean = made("flac.flac", &["-c:a", "flac"]);
    let mut seed = 5;
    for mark in [&b"TAG"[..], b"APETAGEX", b"\0"] {
        let mut bytes = std::fs::read(&clean).unwrap();
        bytes.extend_from_slice(mark);
        if mark == b"\0" {
            bytes.extend([0; 5_000]);
        } else {
            bytes.extend((0..500_000).map(|_| noise(&mut seed) as u8));
        }
        let dir = std::env::temp_dir();
        let path = dir.join(format!("hrx-cut-tail-{}.flac", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        let mut out = [Vec::new(), Vec::new()];
        for (src, out) in [&clean, &path].into_iter().zip(&mut out) {
            let mut source = Source::open_path(src).unwrap();
            source.cut(250_000, None, out).unwrap();
        }
        std::fs::remove_file(&path).unwrap();
        assert!(out[0] == out[1], "{mark:?}: the last frame took in the tag");
    }
}

#[test]
fn damaged_files_are_refused_or_cut_but_never_crash() {
    let dir = std::env::temp_dir().join(format!("hrx-cut-damaged-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut seed = 11;
    for (name, codec) in [
        ("short.wav", &["-t", "1", "-c:a", "pcm_s16le"][..]),
        ("short.flac", &["-t", "1", "-c:a", "flac"]),
        ("short.mp3", &["-t", "1", "-c:a", "libmp3lame"]),
        ("short.m4a", &["-t", "1", "-c:a", "aac"]),
        ("short.opus", &["-t", "1", "-c:a", "libopus"]),
        ("short.ogg", &["-t", "1", "-c:a", "vorbis", "-strict", "-2"]),
    ] {
        let good = std::fs::read(made(name, codec)).unwrap();
        let path = dir.join(name);
        for round in 0..900 {
            let mut bytes = good.clone();
            match round % 3 {
                // Cut short, most often inside the headers.
                0 => bytes.truncate(noise(&mut seed) as usize % good.len().min(400 + round * 60)),
                // A few bytes replaced, near the start or (an M4A's moov) near the end.
                n => {
                    for _ in 0..1 + noise(&mut seed) % 4 {
                        let k = noise(&mut seed) as usize % good.len().min(3_000);
                        let k = if n == 1 { k } else { good.len() - 1 - k };
                        bytes[k] = [0, 1, 0x7f, 0xff, noise(&mut seed) as u8]
                            [noise(&mut seed) as usize % 5];
                    }
                }
            }
            std::fs::write(&path, bytes).unwrap();
            if let Ok(mut source) = Source::open_path(&path) {
                let _ = source.cut(0, Some(5), &mut std::io::sink());
                let _ = source.cut(100, Some(500), &mut std::io::sink());
                let _ = source.cut(700, None, &mut std::io::sink());
            }
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_part_never_replaces_a_file() {
    let src = made("short.mp3", &["-t", "1", "-c:a", "libmp3lame"]);
    let dir = std::env::temp_dir().join(format!("hrx-cut-keep-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let own = dir.join("TEST source.mp3");
    std::fs::copy(&src, &own).unwrap();
    let before = digest(&own);
    let mut source = Source::open_path(&own).unwrap();
    let err = source.cut_to_path(0, Some(500), &own).unwrap_err();
    assert!(err.to_string().contains("exists"), "{err}");
    assert_eq!(digest(&own), before);
    // A name as long as a file system allows still has room for the unfinished file's.
    let long = dir.join(format!("{}.mp3", "n".repeat(251)));
    source.cut_to_path(0, Some(500), &long).unwrap();
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Apple's decoder, as a second opinion beside ffmpeg's: keep all channels interleaved.
#[cfg(target_os = "macos")]
fn decode_apple(path: &Path, codec: Codec) -> Vec<f32> {
    let wav = std::env::temp_dir().join(format!(
        "hrx-cut-apple-{}-{}.wav",
        std::process::id(),
        path.file_name().unwrap().to_str().unwrap()
    ));
    // Avoid magnifying tiny AAC decoder differences by rounding to 16 bits (docs/cut-proof.md).
    let format = if codec == Codec::Aac {
        "LEF32"
    } else {
        "LEI16"
    };
    run(Command::new("afconvert")
        .args(["-f", "WAVE", "-d", format])
        .arg(path)
        .arg(&wav));
    let all = decode(&wav);
    assert_eq!(channels(&wav), channels(path));
    std::fs::remove_file(&wav).unwrap();
    all
}

#[cfg(target_os = "macos")]
fn apple_matches(codec: Codec, part: &[f32], expected: &[f32]) -> bool {
    let limit = if codec == Codec::Aac { 1e-6 } else { 0.0 };
    part.len() == expected.len()
        && part
            .iter()
            .zip(expected)
            .all(|(a, b)| (a - b).abs() <= limit)
}

#[cfg(target_os = "macos")]
#[test]
fn only_apple_aac_allows_sub_quantization_noise() {
    let reference = [0.0, 0.5, -0.5, 0.25];
    let mut decoded = reference;
    decoded[1] += 5.96e-7;
    assert!(apple_matches(Codec::Aac, &decoded, &reference));
    assert!(!apple_matches(Codec::Flac, &decoded, &reference));
    decoded[1] = reference[1] + 1.1e-6;
    assert!(!apple_matches(Codec::Aac, &decoded, &reference));
    assert!(!apple_matches(Codec::Aac, &reference[..2], &reference));
    assert!(!apple_matches(Codec::Aac, &reference[2..], &reference[..2]));
    decoded[1] = f32::NAN;
    assert!(!apple_matches(Codec::Aac, &decoded, &reference));
}

#[cfg(target_os = "macos")]
#[test]
fn apples_decoder_plays_the_same_samples() {
    for (name, codec) in [
        ("flac.flac", &["-c:a", "flac"][..]),
        ("vbr.mp3", &["-c:a", "libmp3lame", "-q:a", "2"]),
        ("aac.m4a", &["-c:a", "aac", "-b:a", "192k"]),
        ("opus.opus", &["-c:a", "libopus", "-b:a", "128k"]),
    ] {
        let src = made(name, codec);
        let kind = Source::open_path(&src).unwrap().codec();
        let ch = channels(&src);
        let source = decode_apple(&src, kind);
        for (start, end) in [(0, 10_000), (61_234, 93_210)] {
            let c = cut(&src, "apple", start, Some(end));
            let part = decode_apple(&c.path, kind);
            assert_eq!(channels(&c.path), ch);
            let expected = &source[c.piece.start as usize * ch..c.piece.end as usize * ch];
            assert!(
                apple_matches(kind, &part, expected),
                "{name}: {} values, expected {} for {:?}, peak difference {}",
                part.len(),
                expected.len(),
                c.piece,
                part.iter()
                    .zip(expected)
                    .map(|(a, b)| (a - b).abs())
                    .fold(0.0, f32::max)
            );
            std::fs::remove_file(&c.path).unwrap();
        }
    }
}

#[test]
fn an_empty_part_is_refused() {
    let src = made("pcm.wav", &["-c:a", "pcm_s16le"]);
    let mut source = Source::open_path(&src).unwrap();
    let err = source.cut(5_000, Some(5_000), &mut Vec::new()).unwrap_err();
    assert!(matches!(err, CutError::Empty { .. }), "{err}");
}
