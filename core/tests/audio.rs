//! Decoding real audio (R03): the proof's free test audio, Nine Inch Nails' "The Slip" (CC BY-NC-SA 3.0 US, the
//! band's own free release on archive.org), fetched once into a cache outside the repo and turned into each format
//! with ffmpeg. Ground truth comes from ffprobe and ffmpeg's own decoder, never from this code.
//!
//! The 43-minute album test runs only in a release build (it times the decode):
//! `cargo test --release -p hrx-core --test audio -- --include-ignored`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::Instant;

use hrx_core::audio::{analyse, probe_path, AudioError, Codec, MonoReader, FRAME_MS, SILENT_DB};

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
    // Tests run in parallel and share files: one makes each at a time.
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

/// A file of the archive.org item as it is there (`04_discipline.flac`, `04_discipline_64kb.mp3`).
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

fn slip(track: &str) -> PathBuf {
    archive(&format!("{track}.mp3"))
}

/// Track 4 ("Discipline") in a format archive.org doesn't have, made by ffmpeg from the band's FLAC.
fn discipline(ext: &str, codec: &[&str]) -> PathBuf {
    let src = archive("04_discipline.flac");
    cached(cache().join(format!("test-discipline.{ext}")), |tmp| {
        run(Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-y", "-i"])
            .arg(&src)
            .args(["-map", "0:a"])
            .args(codec)
            .arg(tmp));
    })
}

/// 30 s of the M4A from 1 s in, copied without re-encoding: ffmpeg's edit list then starts 2129 samples in, part way
/// through the third AAC packet (an Apple file's 2112 priming samples land there too).
fn m4a_cut() -> PathBuf {
    let m4a = discipline("m4a", &["-c:a", "aac", "-b:a", "192k"]);
    cached(cache().join("test-discipline-cut.m4a"), |tmp| {
        run(Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-y", "-ss", "1", "-i"])
            .arg(&m4a)
            .args(["-t", "30", "-c", "copy"])
            .arg(tmp));
    })
}

/// What ffprobe says about the file's first audio stream: the `entries` of `-show_entries`, in its order.
fn ffprobe(path: &Path, entries: &str) -> Vec<String> {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "a:0", "-show_entries"])
        .arg(entries)
        .args(["-of", "default=nw=1:nk=1"])
        .arg(path)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_string)
        .collect()
}

fn ffprobe_ms(path: &Path) -> u64 {
    let s: f64 = ffprobe(path, "format=duration")[0].parse().unwrap();
    (s * 1000.0).round() as u64
}

/// ffmpeg is the tests' reference decoder, and before 9 it is a wrong one: Ubuntu's 8.1.2 kept an M4A's end padding
/// (942 samples past its edit list) and cut a copied M4A 6 samples short of the length its own ffprobe read
/// (2026-12-07). The Linux worker has 9 in ~/.local/opt/ffmpeg, which scripts/check-here.sh puts first.
fn ffmpeg_9() {
    let out = Command::new("ffmpeg").arg("-version").output().unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    let version = said.split_whitespace().nth(2).unwrap_or("");
    let major: u32 = version
        .trim_start_matches('n')
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .and_then(|m| m.parse().ok())
        .unwrap_or(0);
    assert!(
        major >= 9,
        "the audio tests need ffmpeg 9 or newer as their reference, found {version:?}"
    );
}

/// ffmpeg's own decode at the file's rate, its channels averaged (ffmpeg's `-ac 1` keeps power instead, 3 dB up),
/// in 10 ms RMS dBFS frames.
/// ffmpeg's decode of the file, mono as the channels' average (ffmpeg's `-ac 1` keeps power instead).
fn ffmpeg_mono(path: &Path, channels: usize) -> Vec<f32> {
    ffmpeg_9();
    let out = Command::new("ffmpeg")
        .args(["-nostdin", "-v", "error", "-i"])
        .arg(path)
        .args(["-f", "f32le", "-"])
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

/// Loudness per 10 ms frame of ffmpeg's decode, computed as the tests' own reference.
fn ffmpeg_db(samples: &[f32], rate: u32) -> Vec<f32> {
    // Frame k runs from sample k·rate/100 to (k+1)·rate/100, so a rate 100 doesn't divide doesn't drift.
    let edge = |k: usize| (k as u64 * rate as u64 * FRAME_MS / 1000) as usize;
    (0..)
        .map(|k| (edge(k), edge(k + 1).min(samples.len())))
        .take_while(|&(a, _)| a < samples.len())
        .map(|(a, b)| &samples[a..b])
        .map(|f| {
            let rms = (f.iter().map(|s| (*s as f64).powi(2)).sum::<f64>() / f.len() as f64).sqrt();
            if rms > 0.0 {
                (20.0 * rms.log10()).max(SILENT_DB as f64) as f32
            } else {
                SILENT_DB
            }
        })
        .collect()
}

/// Every format the app reads: probed and decoded, length and loudness against ffprobe and ffmpeg.
#[test]
fn every_format_decodes() {
    let files = [
        (slip("04_discipline"), Codec::Mp3),
        (archive("04_discipline_64kb.mp3"), Codec::Mp3),
        (archive("04_discipline.flac"), Codec::Flac),
        (archive("04_discipline.ogg"), Codec::Vorbis),
        (
            discipline("m4a", &["-c:a", "aac", "-b:a", "192k"]),
            Codec::Aac,
        ),
        (discipline("wav", &["-c:a", "pcm_s16le"]), Codec::Pcm),
        (m4a_cut(), Codec::Aac),
        (
            discipline("opus", &["-c:a", "libopus", "-b:a", "128k"]),
            Codec::Opus,
        ),
    ];
    for (path, codec) in files {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let info = probe_path(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
        let truth = ffprobe_ms(&path);
        assert_eq!(info.codec, codec, "{name}");
        assert_eq!(
            vec![info.sample_rate.to_string(), info.channels.to_string()],
            ffprobe(&path, "stream=sample_rate,channels"),
            "{name}"
        );
        assert!(
            info.length_ms.abs_diff(truth) <= 30,
            "{name}: probe {} ms, ffprobe {truth} ms",
            info.length_ms
        );
        let mut reader = MonoReader::open_path(&path).unwrap();
        let mut ours = Vec::new();
        let a = analyse(&mut reader, |block| ours.extend_from_slice(block)).unwrap();
        assert_eq!(reader.skipped, 0, "{name}");
        assert!(
            a.length_ms().abs_diff(truth) <= 30,
            "{name}: decoded {} ms, ffprobe {truth} ms",
            a.length_ms()
        );
        assert_eq!(a.db.len(), a.peaks.len());
        // Loudness against ffmpeg's decode of the same file, where there is sound. The best line-up must be no shift
        // at all: both drop the same encoder delay (an M4A's comes from its edit list).
        let samples = ffmpeg_mono(&path, info.channels as usize);
        assert_eq!(
            ours.len(),
            samples.len(),
            "{name}: samples decoded, ours and ffmpeg's"
        );
        // Sample by sample: loudness frames can't see an offset of a few ms (an M4A's 1024 priming samples are 23 ms).
        let lag = best_lag(&ours, &samples, info.sample_rate as usize * 10);
        assert_eq!(lag, 0, "{name}: ours runs {lag} samples off ffmpeg's");
        let theirs = ffmpeg_db(&samples, info.sample_rate);
        let shift = best_shift(&a.db, &theirs);
        assert_eq!(shift, 0, "{name}: ours runs {shift} frames off ffmpeg's");
        let (close, loud) = compare(&a.db, &theirs, shift);
        assert!(
            close as f64 >= loud as f64 * 0.99,
            "{name}: {close} of {loud} frames within 0.5 dB of ffmpeg (shift {shift})"
        );
        eprintln!(
            "{name}: {} kb/s, {} ms, shift {shift} frames, {close}/{loud} frames match",
            info.bitrate_kbps, info.length_ms
        );
    }
}

/// The frame offset (−10 to 10) at which ours and ffmpeg's agree best.
/// The offset of `ours` against `theirs` (within ±3000 samples) that matches best over 4096 samples from `at`.
fn best_lag(ours: &[f32], theirs: &[f32], at: usize) -> i64 {
    let window = &theirs[at..at + 4096];
    (-3000i64..=3000)
        .min_by(|&x, &y| {
            let diff = |lag: i64| -> f32 {
                let from = (at as i64 + lag) as usize;
                let ours = &ours[from..from + 4096];
                ours.iter().zip(window).map(|(o, t)| (o - t).abs()).sum()
            };
            diff(x).total_cmp(&diff(y))
        })
        .unwrap()
}

fn best_shift(ours: &[f32], theirs: &[f32]) -> i64 {
    (-10..=10)
        .max_by_key(|&s| compare(ours, theirs, s).0)
        .unwrap()
}

/// Frames louder than −60 dBFS in ffmpeg's decode, and how many of them ours matches within 0.5 dB.
fn compare(ours: &[f32], theirs: &[f32], shift: i64) -> (usize, usize) {
    let (mut close, mut loud) = (0, 0);
    for (i, &t) in theirs.iter().enumerate() {
        let j = i as i64 + shift;
        if t < -60.0 || j < 0 || j as usize >= ours.len() {
            continue;
        }
        loud += 1;
        if (ours[j as usize] - t).abs() <= 0.5 {
            close += 1;
        }
    }
    (close, loud)
}

#[test]
fn bitrates_are_the_files_own() {
    let wav = discipline("wav", &["-c:a", "pcm_s16le"]);
    let rate: u32 = ffprobe(&wav, "stream=sample_rate")[0].parse().unwrap();
    assert_eq!(probe_path(&wav).unwrap().bitrate_kbps, rate * 2 * 16 / 1000);
    // The constant-bitrate MP3: ffprobe states its bitrate from the frame headers.
    let mp3 = archive("04_discipline_64kb.mp3");
    let truth = ffprobe(&mp3, "stream=bit_rate")[0].parse::<u32>().unwrap() / 1000;
    let ours = probe_path(&mp3).unwrap().bitrate_kbps;
    assert!(
        ours.abs_diff(truth) <= 1,
        "probe {ours} kb/s, ffprobe {truth} kb/s"
    );
}

#[test]
fn opus_is_probed_to_its_source_length() {
    let path = discipline("opus", &["-c:a", "libopus", "-b:a", "128k"]);
    let info = probe_path(&path).unwrap();
    assert_eq!(info.codec, Codec::Opus);
    assert!(info.length_ms.abs_diff(ffprobe_ms(&path)) <= 60);
    // The 312-sample pre-skip (6.5 ms) at the start isn't music: the length is the source's, to the ms.
    let source = probe_path(&archive("04_discipline.flac")).unwrap();
    assert!(
        info.length_ms.abs_diff(source.length_ms) <= 1,
        "Opus {} ms, its source {} ms",
        info.length_ms,
        source.length_ms
    );
    // Decoding it is core/tests/opus.rs's.
}

#[test]
fn what_isnt_audio_is_named() {
    let dir = cache();
    let text = dir.join("not-audio.mp3");
    std::fs::write(&text, b"just some words, not an MP3").unwrap();
    assert!(matches!(probe_path(&text), Err(AudioError::NotAudio(_))));
    assert!(matches!(
        probe_path(&dir.join("no-such-file.mp3")),
        Err(AudioError::Io(_))
    ));
}

/// A WAV in a codec the app doesn't read (IMA ADPCM, which Symphonia can name) is refused by name, not taken for PCM.
#[test]
fn a_wav_in_another_codec_is_named() {
    let src = archive("04_discipline.flac");
    let adpcm = cached(cache().join("test-discipline-adpcm.wav"), |tmp| {
        run(Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-y", "-t", "5", "-i"])
            .arg(&src)
            .args(["-map", "0:a", "-c:a", "adpcm_ima_wav"])
            .arg(tmp));
    });
    match probe_path(&adpcm) {
        Err(AudioError::NotAudio(why)) => assert!(why.contains("isn't one the app reads"), "{why}"),
        other => panic!("an ADPCM WAV gave {other:?}"),
    }
}

/// A WAV with a header and no samples: nothing to average, so no bitrate, and no division by zero.
#[test]
fn an_empty_wav_has_no_length_or_bitrate() {
    let src = archive("04_discipline.flac");
    let empty = cached(cache().join("test-empty.wav"), |tmp| {
        run(Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-y", "-i"])
            .arg(&src)
            .args(["-map", "0:a", "-frames:a", "0", "-c:a", "pcm_s16le"])
            .arg(tmp));
    });
    let info = probe_path(&empty).unwrap();
    assert_eq!(
        (info.codec, info.length_ms, info.bitrate_kbps),
        (Codec::Pcm, 0, 0)
    );
}

/// A FLAC whose header gives 0 samples (what an encoder writing to a stream leaves: "unknown") is measured by its
/// packets, not taken for an empty file.
#[test]
fn a_flac_of_unknown_length_is_measured() {
    let src = archive("04_discipline.flac");
    let unknown = cached(cache().join("test-unknown-length.flac"), |tmp| {
        let mut bytes = std::fs::read(&src).unwrap();
        assert_eq!(&bytes[..4], b"fLaC");
        assert_eq!(bytes[4] & 0x7f, 0, "STREAMINFO comes first");
        // STREAMINFO's total samples: the low 4 bits of byte 21 and bytes 22 to 25.
        bytes[21] &= 0xf0;
        bytes[22..26].fill(0);
        std::fs::write(tmp, bytes).unwrap();
    });
    let info = probe_path(&unknown).unwrap();
    assert!(
        info.length_ms.abs_diff(ffprobe_ms(&src)) <= 30,
        "{} ms",
        info.length_ms
    );
}

/// An MP3 without a Xing header states no length; it still gets its true one, where ffprobe only estimates it.
#[test]
fn an_mp3_without_a_xing_header_is_measured() {
    let src = slip("04_discipline");
    let bare = cached(cache().join("test-no-xing.mp3"), |tmp| {
        run(Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-y", "-i"])
            .arg(&src)
            .args(["-map", "0:a", "-c:a", "copy", "-write_xing", "0"])
            .arg(tmp));
    });
    // ffprobe only estimates a VBR MP3 without a Xing header from its bitrate (2.7 s short here), so the truth is the
    // original's length; the copy keeps the encoder's delay, which its lost LAME tag would have trimmed.
    let info = probe_path(&bare).unwrap();
    let truth = ffprobe_ms(&src);
    assert!(
        info.length_ms.abs_diff(truth) <= 60,
        "{} ms against {truth} ms",
        info.length_ms
    );
}

/// An MP3 with damaged frames: the decoder skips them, counts them and goes on to the end.
#[test]
fn damaged_mp3_frames_are_skipped_and_counted() {
    let src = archive("04_discipline_64kb.mp3");
    let damaged = cached(cache().join("test-damaged.mp3"), |tmp| {
        let mut bytes = std::fs::read(&src).unwrap();
        // From the middle on, scramble the data after 20 frame headers, keeping their sync words.
        let (mut at, mut hit) = (bytes.len() / 2, 0);
        while hit < 20 {
            if bytes[at] == 0xff && bytes[at + 1] & 0xe0 == 0xe0 {
                bytes[at + 6..at + 40].iter_mut().for_each(|b| *b ^= 0x5a);
                hit += 1;
                at += 100;
            } else {
                at += 1;
            }
        }
        std::fs::write(tmp, bytes).unwrap();
    });
    let mut reader = MonoReader::open_path(&damaged).unwrap();
    let a = analyse(&mut reader, |_| {}).unwrap();
    assert!(reader.skipped > 0, "no frame was skipped");
    assert!(reader.skipped <= 20, "{} frames skipped", reader.skipped);
    let whole = ffprobe_ms(&src);
    assert!(
        a.length_ms() < whole && a.length_ms() + 1000 > whole,
        "{} ms of {whole}",
        a.length_ms()
    );
}

/// The Slip joined into one 43-minute MP3, as a ripped album comes: decoded and analysed in well under 5 s.
#[test]
#[cfg_attr(debug_assertions, ignore = "times the decode: run in a release build")]
fn a_43_minute_album_decodes_in_well_under_5_s() {
    let tracks: Vec<PathBuf> = SLIP.iter().map(|t| slip(t)).collect();
    let album = cached(cache().join("test-slip-album.mp3"), |tmp| {
        let list = cache().join("album-list.txt");
        let lines: String = tracks
            .iter()
            .map(|t| format!("file '{}'\n", t.display()))
            .collect();
        std::fs::write(&list, lines).unwrap();
        run(Command::new("ffmpeg")
            .args([
                "-nostdin", "-v", "error", "-y", "-f", "concat", "-safe", "0", "-i",
            ])
            .arg(&list)
            .args(["-map", "0:a", "-c:a", "libmp3lame", "-b:a", "320k"])
            .arg(tmp));
        std::fs::remove_file(&list).unwrap();
    });
    let truth = ffprobe_ms(&album);
    assert!(truth > 43 * 60_000, "the album runs {truth} ms");
    let t0 = Instant::now();
    let mut reader = MonoReader::open_path(&album).unwrap();
    let mut blocks = 0u64;
    let a = analyse(&mut reader, |_| blocks += 1).unwrap();
    let took = t0.elapsed();
    eprintln!(
        "album: {} ms decoded and analysed in {:.2} s ({blocks} blocks)",
        a.length_ms(),
        took.as_secs_f64()
    );
    assert!(a.length_ms().abs_diff(truth) <= 100);
    assert_eq!(a.overview.len(), 1000);
    // 1.7 s alone on the Mac; the margin covers a machine busy with other runs, still well under 5 s.
    assert!(took.as_secs_f64() < 3.5, "took {took:?}");
}
