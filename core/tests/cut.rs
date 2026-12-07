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
    pcm.chunks_exact(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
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
fn ogg_vorbis_cuts_on_the_exact_sample() {
    let codec: &[&str] = if has_encoder("libvorbis") {
        &["-c:a", "libvorbis", "-q:a", "5"]
    } else {
        &["-c:a", "vorbis", "-strict", "-2"]
    };
    let src = made("vorbis.ogg", codec);
    check("vorbis", &src, Codec::Vorbis, 0.0, 1);
}

#[test]
fn ogg_opus_cuts_on_the_exact_sample_after_its_pre_roll() {
    let src = made("opus.opus", &["-c:a", "libopus", "-b:a", "128k"]);
    check("opus", &src, Codec::Opus, OPUS_TOLERANCE, 1);
}

/// How far an Opus part's samples may stray from the continuous decode's: the decoder starts 80 ms early and
/// converges by the first played sample (docs/cut-proof.md has the measured figure).
const OPUS_TOLERANCE: f32 = 1e-3;

#[test]
fn an_empty_part_is_refused() {
    let src = made("pcm.wav", &["-c:a", "pcm_s16le"]);
    let mut source = Source::open_path(&src).unwrap();
    let err = source.cut(5_000, Some(5_000), &mut Vec::new()).unwrap_err();
    assert!(matches!(err, CutError::Empty { .. }), "{err}");
}
