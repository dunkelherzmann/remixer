//! Click removal (R11) on real audio. Two sources, fetched once into the shared test-audio cache outside the repo:
//!
//! - A real 78 rpm record with clicks: Vernon Dalhart's "The Wreck of the 1256" (1925, US public domain since
//!   2026), the Great 78 Project's transfer on archive.org, used as archive.org gives it (VBR MP3) and as a CBR
//!   128 kb/s MP3 made from it by ffmpeg (LAME).
//! - Clean music with clicks added at known places: track 4 of Nine Inch Nails' "The Slip" (CC BY-NC-SA 3.0 US, the
//!   band's free release), so what each click hid is known.
//!
//! Ground truth comes from ffmpeg and ffprobe, and the click count on the real record from a detector written here
//! (a sample's distance from its neighbours' average, against the block's median), not from the module's own.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use hrx_core::declick::{declick, declick_file, DeclickError};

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

/// Fixtures are made once; tests running in parallel wait for each other here.
static MAKING: Mutex<()> = Mutex::new(());

fn cached(path: PathBuf, make: impl FnOnce(&Path)) -> PathBuf {
    let _guard = MAKING.lock().unwrap_or_else(|e| e.into_inner());
    if !path.exists() {
        let ext = path.extension().unwrap().to_str().unwrap();
        let tmp = path.with_extension(format!("part.{ext}"));
        make(&tmp);
        std::fs::rename(&tmp, &path).unwrap();
    }
    path
}

fn run(cmd: &mut Command) -> Vec<u8> {
    let out = cmd.output().expect("run");
    assert!(
        out.status.success(),
        "{:?}: {}",
        cmd,
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

fn fetch(tmp: &Path, url: &str) {
    run(Command::new("curl")
        .args(["-sfL", "-A", "HerbsRemixerTests/0.1", "-o"])
        .arg(tmp)
        .arg(url));
}

fn wreck() -> PathBuf {
    cached(cache().join("test-declick-wreck.mp3"), |tmp| {
        fetch(tmp, "https://archive.org/download/78_the-wreck-of-the-1256_vernon-dalhart-and-company-carlos-b-mcafee_gbia0334572b/THE%20WRECK%20OF%20THE%201256%20-%20VERNON%20DALHART%20AND%20COMPANY.mp3");
    })
}

/// 30 s of the record, frames copied as they are (VBR, about 184 kb/s).
fn wreck_vbr() -> PathBuf {
    let src = wreck();
    cached(cache().join("test-declick-wreck-vbr30.mp3"), |tmp| {
        run(Command::new("ffmpeg")
            .args([
                "-nostdin", "-v", "error", "-y", "-ss", "20", "-t", "30", "-i",
            ])
            .arg(&src)
            .args(["-map", "0:a", "-c", "copy", "-map_metadata", "-1"])
            .arg(tmp));
    })
}

/// 30 s of the record as a CBR 128 kb/s MP3 with a title, made by ffmpeg's LAME.
fn wreck_cbr() -> PathBuf {
    let src = wreck();
    cached(cache().join("test-declick-wreck-cbr128.mp3"), |tmp| {
        run(Command::new("ffmpeg")
            .args([
                "-nostdin", "-v", "error", "-y", "-ss", "20", "-t", "30", "-i",
            ])
            .arg(&src)
            .args(["-map", "0:a", "-map_metadata", "-1"])
            .args(["-metadata", "title=The Wreck of the 1256"])
            .args(["-c:a", "libmp3lame", "-b:a", "128k", "-id3v2_version", "3"])
            .arg(tmp));
    })
}

fn discipline_flac() -> PathBuf {
    cached(cache().join("test-slip-04_discipline.flac"), |tmp| {
        fetch(
            tmp,
            "https://archive.org/download/nine_inch_nails_the_slip/04_discipline.flac",
        );
    })
}

/// ffmpeg's decode: interleaved f32 at the file's own rate, or mono when `mono`.
fn decode(path: &Path, mono: bool, from_s: u32, secs: u32) -> Vec<f32> {
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-nostdin", "-v", "error", "-i"]).arg(path);
    cmd.args(["-ss", &from_s.to_string(), "-t", &secs.to_string()]);
    if mono {
        cmd.args(["-ac", "1"]);
    }
    cmd.args(["-f", "f32le", "-"]);
    run(&mut cmd)
        .as_chunks::<4>()
        .0
        .iter()
        .copied()
        .map(f32::from_le_bytes)
        .collect()
}

fn ffprobe(path: &Path, entries: &str) -> String {
    let out = run(Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            entries,
            "-of",
            "default=nw=1:nk=1",
        ])
        .arg(path));
    String::from_utf8(out).unwrap().trim().to_string()
}

/// Clicks counted independently of the module: samples standing out from their neighbours' average by more than 10
/// times the median of that distance over their 1024-sample block (and by more than 0.02), runs merged.
fn impulses(mono: &[f32]) -> usize {
    let d: Vec<f32> = (1..mono.len().saturating_sub(1))
        .map(|n| (mono[n] - 0.5 * (mono[n - 1] + mono[n + 1])).abs())
        .collect();
    let mut count = 0;
    for block in d.chunks(1024) {
        let mut sorted = block.to_vec();
        sorted.sort_by(f32::total_cmp);
        let limit = (10.0 * sorted[sorted.len() / 2]).max(0.02);
        let mut inside = false;
        for &v in block {
            let hit = v > limit;
            if hit && !inside {
                count += 1;
            }
            inside = hit;
        }
    }
    count
}

/// A small fixed random sequence (no crate needed).
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// A click as a record makes it: a sharp spike of 1 to 40 samples that rings down, in both channels.
struct Click {
    at: usize,
    len: usize,
}

fn add_clicks(stereo: &mut [f32], count: usize) -> Vec<Click> {
    let frames = stereo.len() / 2;
    let mut rng = Lcg(11);
    let mut clicks = Vec::new();
    let spacing = frames / (count + 1);
    for i in 0..count {
        let at = spacing * (i + 1) + (rng.next() * 400.0) as usize;
        let len = 1 + (rng.next() * 39.0) as usize;
        let amp = (0.2 + 0.6 * rng.next()) * if rng.next() < 0.5 { -1.0 } else { 1.0 };
        for t in 0..len {
            let v =
                amp * (-4.0 * t as f32 / len as f32).exp() * if t % 3 == 2 { -0.5 } else { 1.0 };
            stereo[(at + t) * 2] += v;
            stereo[(at + t) * 2 + 1] += 0.8 * v;
        }
        clicks.push(Click { at, len });
    }
    clicks
}

/// ffmpeg's adeclick at its defaults (the same published method, Godsill and Rayner's): the reference these tests
/// measure against.
fn adeclick(stereo: &[f32]) -> Vec<f32> {
    use std::io::Write;
    let mut child = Command::new("ffmpeg")
        .args([
            "-nostdin", "-v", "error", "-f", "f32le", "-ar", "44100", "-ac", "2", "-i", "-",
        ])
        .args(["-af", "adeclick", "-f", "f32le", "-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let bytes: Vec<u8> = stereo.iter().flat_map(|v| v.to_le_bytes()).collect();
    let writer = std::thread::spawn(move || stdin.write_all(&bytes).unwrap());
    let out = child.wait_with_output().unwrap();
    writer.join().unwrap();
    assert!(out.status.success());
    out.stdout
        .as_chunks::<4>()
        .0
        .iter()
        .copied()
        .map(f32::from_le_bytes)
        .collect()
}

/// Summed squared difference, and the count of samples that differ.
fn diff(a: &[f32], b: &[f32], keep: impl Fn(usize) -> bool) -> (f64, usize) {
    a.iter()
        .zip(b)
        .enumerate()
        .filter(|(i, _)| keep(i / 2))
        .fold((0.0, 0), |(e, n), (_, (x, y))| {
            (e + ((x - y) as f64).powi(2), n + usize::from(x != y))
        })
}

fn db(ratio: f64) -> f64 {
    10.0 * ratio.log10()
}

#[test]
fn clicks_added_to_clean_music_are_found_and_repaired() {
    let music = discipline_flac();
    // Leave room for the impulses, as on the 78 transfer. Adding them to a
    // peak-normalised digital master would clip the recording before repair.
    let mut clean = decode(&music, false, 60, 20);
    for v in &mut clean {
        *v *= 0.05;
    }
    let mut clicked = clean.clone();
    let clicks = add_clicks(&mut clicked, 60);
    assert!(clicked.iter().all(|v| v.abs() < 1.0));
    let mut out = clicked.clone();
    let found = declick(&mut out, 2, 44_100);
    let reference = adeclick(&clicked);
    assert_eq!(reference.len(), clicked.len());

    // Each click is found: most of its samples were rewritten.
    let missed = |o: &[f32]| -> Vec<(usize, usize)> {
        clicks
            .iter()
            .filter(|c| {
                (c.at..c.at + c.len)
                    .filter(|&f| o[f * 2] != clicked[f * 2])
                    .count()
                    * 2
                    < c.len
            })
            .map(|c| (c.at, c.len))
            .collect()
    };
    let (mine, theirs) = (missed(&out), missed(&reference));
    let all = |_| true;
    let (before, after, after_ref) = (
        diff(&clicked, &clean, all).0,
        diff(&out, &clean, all).0,
        diff(&reference, &clean, all).0,
    );
    let near = |f: usize| {
        clicks
            .iter()
            .any(|c| f + 64 >= c.at && f < c.at + c.len + 64)
    };
    let (away, away_ref) = (
        diff(&out, &clicked, |f| !near(f)),
        diff(&reference, &clicked, |f| !near(f)),
    );
    eprintln!(
        "missed {} (adeclick {}), {found:?}; error {:.1} dB down (adeclick {:.1}); away from clicks changed {:?} (adeclick {:?})",
        mine.len(), theirs.len(), db(before / after), db(before / after_ref), away, away_ref
    );
    assert!(mine.len() <= 3, "missed {} of 60: {mine:?}", mine.len());
    assert!(found.clicks >= 57, "{found:?}");
    // What the clicks hid comes back at least as well as adeclick brings it back, and at least 20 dB.
    assert!(
        after <= after_ref && db(before / after) >= 20.0,
        "error {before:.2} -> {after:.2} (adeclick {after_ref:.2})"
    );
    // Away from the clicks the music changes less than adeclick changes it.
    assert!(
        away.0 < away_ref.0 && away.1 < away_ref.1,
        "{away:?} vs {away_ref:?}"
    );
}

#[test]
fn clean_music_is_changed_less_than_by_adeclick() {
    for from in [0, 120, 240] {
        let music = discipline_flac();
        let clean = decode(&music, false, from, 15);
        let mut out = clean.clone();
        let found = declick(&mut out, 2, 44_100);
        let reference = adeclick(&clean);
        let energy: f64 = clean.iter().map(|a| (*a as f64).powi(2)).sum();
        let ((mine, touched), (theirs, touched_ref)) = (
            diff(&out, &clean, |_| true),
            diff(&reference, &clean, |_| true),
        );
        eprintln!(
            "at {from} s: changed {:.1} dB, {touched} samples (adeclick {:.1} dB, {touched_ref}); {found:?}",
            db(mine / energy), db(theirs / energy)
        );
        // At least 3 dB less change, on far fewer samples.
        assert!(
            db(theirs / mine) >= 3.0 && touched * 10 < touched_ref,
            "at {from} s"
        );
    }
}

#[test]
fn a_real_record_loses_most_of_its_clicks_and_keeps_its_bitrate_and_tags() {
    let src = wreck_cbr();
    let dir = tempdir("cbr");
    let dst = dir.join("out.mp3");
    let report = declick_file(&src, &dst).unwrap();
    let written = std::fs::read(&dst).unwrap();
    assert!(declick_file(&src, &dst).is_err());
    assert_eq!(std::fs::read(&dst).unwrap(), written);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);

    // The bitrate is the source's: CBR 128 kb/s, as ffprobe reads it.
    assert_eq!(ffprobe(&src, "stream=bit_rate"), "128000");
    assert_eq!(ffprobe(&dst, "stream=codec_name,bit_rate"), "mp3\n128000");
    assert_eq!(report.bitrate_kbps, 128);
    // Same sample rate, channels and length (to the sample, through the encoders' gapless headers).
    assert_eq!(
        ffprobe(&dst, "stream=sample_rate,channels"),
        ffprobe(&src, "stream=sample_rate,channels")
    );
    let (a, b) = (decode(&src, false, 0, 60), decode(&dst, false, 0, 60));
    assert_eq!(a.len(), b.len(), "decoded lengths differ");
    // The tags come along.
    assert_eq!(ffprobe(&dst, "format_tags=title"), "The Wreck of the 1256");

    // Measurably fewer clicks, counted by this test's own detector.
    let (before, after) = (
        impulses(&decode(&src, true, 0, 60)),
        impulses(&decode(&dst, true, 0, 60)),
    );
    eprintln!("impulses {before} -> {after}, report {report:?}");
    assert!(before >= 50, "the record should click: {before}");
    assert!(after * 2 <= before, "clicks {before} -> {after}");
    assert!(
        report.clicks as usize * 2 >= before,
        "{report:?} for {before}"
    );

    // The music is still the music: away from repairs the re-encode stays close to the source.
    let diff: f64 = a
        .iter()
        .zip(&b)
        .map(|(x, y)| ((x - y) as f64).powi(2))
        .sum();
    let energy: f64 = a.iter().map(|x| (*x as f64).powi(2)).sum();
    let snr = 10.0 * (energy / diff).log10();
    assert!(snr > 12.0, "SNR {snr:.1} dB");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_vbr_source_gets_its_average_bitrate() {
    let src = wreck_vbr();
    let dir = tempdir("vbr");
    let dst = dir.join("out.mp3");
    let report = declick_file(&src, &dst).unwrap();
    let source: u32 = ffprobe(&src, "format=bit_rate").parse().unwrap();
    // The nearest bitrate an MP3 frame can have (Layer III: …, 160, 192, 224, …).
    let legal = [
        32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ];
    let nearest = *legal
        .iter()
        .min_by_key(|&&k| (k as i64 * 1000 - source as i64).abs())
        .unwrap();
    assert_eq!(report.bitrate_kbps, nearest, "source {source} b/s");
    assert_eq!(
        ffprobe(&dst, "stream=bit_rate"),
        (nearest * 1000).to_string()
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn other_formats_are_refused_and_nothing_is_written() {
    let dir = tempdir("flac");
    let dst = dir.join("out.flac");
    let err = declick_file(&discipline_flac(), &dst).unwrap_err();
    assert!(
        matches!(err, DeclickError::Unsupported { codec: "FLAC" }),
        "{err:?}"
    );
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    let err = declick_file(&dir.join("missing.mp3"), &dst).unwrap_err();
    assert!(matches!(err, DeclickError::Audio(_)), "{err:?}");
    std::fs::remove_dir_all(dir).unwrap();
}

fn tempdir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("hrx-declick-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
