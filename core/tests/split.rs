//! Split points (R09), §3.1–3.3 and §4's Snap to Silence. The rules are pinned on made-up loudness; the release's
//! offsets are pinned on the proof's album: Nine Inch Nails' "The Slip" (the band's own free release on archive.org,
//! fetched once into a cache outside the repo), its ten tracks joined into one MP3 as in proof/make-inputs.sh, cut
//! with the lengths MusicBrainz holds for the release. Those tests need ffmpeg and ffprobe.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};

use hrx_core::audio::{analyse, Analysis, MonoReader, SILENT_DB};
use hrx_core::model::{track_numbers, SplitPoint, Track};
use hrx_core::split::{
    detect_silence, gaps, release_points, snap_point, strongest, trim, Gap, Point, SIDE_SILENCE_MS,
};

// ---- made-up loudness ------------------------------------------------------------------------------------------

/// 10 ms frames: `(dB, ms)` runs, end to end.
fn analysis(runs: &[(f32, u64)]) -> Analysis {
    let db: Vec<f32> = runs
        .iter()
        .flat_map(|&(d, ms)| std::iter::repeat_n(d, (ms / 10) as usize))
        .collect();
    Analysis {
        sample_rate: 1000,
        samples: db.len() as u64 * 10,
        peaks: vec![0; db.len()],
        overview: vec![],
        db,
    }
}

const LOUD: f32 = -20.0;
const QUIET: f32 = -70.0;

#[test]
fn a_gap_is_a_run_quieter_than_the_threshold_for_at_least_the_minimum() {
    let a = analysis(&[
        (LOUD, 10_000),
        (QUIET, 2_000), // a gap: 10–12 s
        (LOUD, 10_000),
        (QUIET, 1_000), // too short
        (LOUD, 10_000),
        (-50.0, 3_000), // at the threshold is not quieter than it
        (LOUD, 10_000),
        (SILENT_DB, 1_500), // exactly the minimum: 46–47.5 s
        (LOUD, 5_000),
    ]);
    assert_eq!(
        gaps(&a, -50, 1_500),
        vec![
            Gap {
                start_ms: 10_000,
                end_ms: 12_000
            },
            Gap {
                start_ms: 46_000,
                end_ms: 47_500
            }
        ]
    );
    // A lower threshold leaves out the −70 dB gap; a higher one takes the −50 dB run too.
    assert_eq!(gaps(&a, -80, 1_500).len(), 1);
    assert_eq!(gaps(&a, -45, 1_500).len(), 3);
}

#[test]
fn silence_at_the_start_or_end_of_the_file_is_no_gap() {
    let a = analysis(&[(QUIET, 3_000), (LOUD, 10_000), (QUIET, 3_000)]);
    assert!(gaps(&a, -50, 1_500).is_empty());
    assert!(gaps(&analysis(&[(QUIET, 9_000)]), -50, 1_500).is_empty());
    assert!(gaps(&analysis(&[]), -50, 1_500).is_empty());
}

#[test]
fn detect_silence_splits_at_each_gap_s_middle() {
    let a = analysis(&[
        (LOUD, 60_000),
        (QUIET, 2_000),
        (LOUD, 60_000),
        (QUIET, 3_000),
        (LOUD, 60_000),
    ]);
    let points = detect_silence(&a, -50, 1_500);
    assert_eq!(
        points,
        vec![
            Point {
                at_ms: 61_000,
                check: false,
                starts_side: false,
                gap_from_ms: None
            },
            Point {
                at_ms: 123_500,
                check: false,
                starts_side: false,
                gap_from_ms: None
            }
        ]
    );
}

/// A side or disc change on a record is a long silence: the needle lifted, the record turned over (§3.2).
#[test]
fn a_long_silence_starts_the_next_side() {
    let a = analysis(&[
        (LOUD, 60_000),
        (QUIET, 2_000),
        (LOUD, 60_000),
        (QUIET, SIDE_SILENCE_MS),
        (LOUD, 60_000),
        (QUIET, SIDE_SILENCE_MS - 10),
        (LOUD, 60_000),
    ]);
    let sides: Vec<bool> = detect_silence(&a, -50, 1_500)
        .iter()
        .map(|p| p.starts_side)
        .collect();
    assert_eq!(sides, vec![false, true, false]);
}

#[test]
fn a_known_count_keeps_the_longest_gaps_in_order() {
    let gap = |start_ms: u64, len: u64| Gap {
        start_ms,
        end_ms: start_ms + len,
    };
    let found = [
        gap(10_000, 2_000),
        gap(30_000, 5_000),
        gap(60_000, 1_600),
        gap(90_000, 3_000),
    ];
    // 3 tracks: the 5 s and 3 s gaps, in the file's order.
    assert_eq!(strongest(&found, 3), (vec![found[1], found[3]], 0));
    assert_eq!(strongest(&found, 5), (found.to_vec(), 0));
    // More tracks than gaps: every gap, and how many split points are missing.
    assert_eq!(strongest(&found, 7), (found.to_vec(), 2));
    assert_eq!(strongest(&found, 1), (vec![], 0));
    assert_eq!(strongest(&found, 0), (vec![], 0));
    // Equal lengths: the earlier gap wins, so the answer never depends on sorting.
    let even = [gap(10_000, 2_000), gap(20_000, 2_000), gap(30_000, 2_000)];
    assert_eq!(strongest(&even, 2), (vec![even[0]], 0));
}

#[test]
fn trim_keeps_a_padding_of_silence_at_each_end() {
    // A track at 10–70 s: 2 s of silence, 50 s of sound, 8 s of silence.
    let a = analysis(&[
        (LOUD, 10_000),
        (QUIET, 2_000),
        (LOUD, 50_000),
        (QUIET, 8_000),
        (LOUD, 10_000),
    ]);
    assert_eq!(trim(&a, 10_000, 70_000, -50, 300), (11_700, 62_300));
    assert_eq!(trim(&a, 10_000, 70_000, -50, 0), (12_000, 62_000));
    // A padding longer than the silence keeps the track's own ends.
    assert_eq!(trim(&a, 10_000, 70_000, -50, 5_000), (10_000, 67_000));
    // Nothing quiet at either end: nothing trimmed.
    assert_eq!(trim(&a, 12_000, 62_000, -50, 300), (12_000, 62_000));
    // All silence: kept as it is, never made empty.
    assert_eq!(trim(&a, 62_500, 69_000, -50, 300), (62_500, 69_000));
    // A track running to the file's end, or given past it, ends at the file's end.
    let b = analysis(&[(LOUD, 10_000), (QUIET, 3_000)]);
    assert_eq!(trim(&b, 0, 13_000, -50, 300), (0, 10_300));
    assert_eq!(trim(&b, 0, 99_000, -50, 300), (0, 10_300));
    assert_eq!(trim(&b, 20_000, 30_000, -50, 300), (20_000, 30_000));
}

// ---- Snap to Silence and the release's offsets ------------------------------------------------------------------

#[test]
fn snap_to_silence_takes_the_middle_of_the_quietest_gap_within_10_s() {
    let a = analysis(&[
        (LOUD, 50_000),
        (QUIET, 100), // 50 s: short and near
        (LOUD, 3_900),
        (QUIET, 1_000), // 54–55 s: long and further
        (LOUD, 40_000),
    ]);
    // From 49 s: 1 s to the short gap, 5.5 s to the long one; the long one wins.
    assert_eq!(snap_point(&a, 49_000, -50, EVERYWHERE), Some(54_500));
    // A gap further than 10 s isn't nearby.
    assert_eq!(snap_point(&a, 64_000, -50, EVERYWHERE), Some(54_500));
    assert_eq!(snap_point(&a, 65_010, -50, EVERYWHERE), None);
    // Nothing quiet at all.
    assert_eq!(
        snap_point(&analysis(&[(LOUD, 30_000)]), 15_000, -50, EVERYWHERE),
        None
    );
    // A point past the end of the file.
    assert_eq!(snap_point(&a, 500_000, -50, EVERYWHERE), None);
}

/// No neighbouring split point: the whole file.
const EVERYWHERE: std::ops::Range<u64> = 0..u64::MAX;

#[test]
fn snap_to_silence_stays_between_the_neighbouring_split_points() {
    let a = analysis(&[
        (LOUD, 50_000),
        (QUIET, 1_000),
        (LOUD, 4_000),
        (QUIET, 200),
        (LOUD, 40_000),
    ]);
    assert_eq!(snap_point(&a, 53_000, -50, EVERYWHERE), Some(50_500));
    // A neighbour at 52 s: the long gap is on its other side.
    assert_eq!(snap_point(&a, 53_000, -50, 52_000..90_000), Some(55_100));
    assert_eq!(snap_point(&a, 53_000, -50, 0..55_000), Some(50_500));
    assert_eq!(snap_point(&a, 53_000, -50, 0..55_100), Some(50_500));
    // A neighbour in the middle of a gap: the rest of that gap is its silence, not a quiet point of this one.
    assert_eq!(snap_point(&a, 53_000, -50, 50_500..90_000), Some(55_100));
    assert_eq!(snap_point(&a, 50_200, -50, 0..50_500), None);
    // A point outside its neighbours, or at one, has nowhere to go.
    assert_eq!(snap_point(&a, 53_000, -50, 53_000..90_000), None);
    assert_eq!(snap_point(&a, 53_000, -50, 0..53_000), None);
}

#[test]
fn a_frame_at_the_threshold_ends_a_gap() {
    let a = analysis(&[(LOUD, 10_000), (QUIET, 2_000), (-50.0, 500), (LOUD, 10_000)]);
    assert_eq!(
        gaps(&a, -50, 1_500),
        vec![Gap {
            start_ms: 10_000,
            end_ms: 12_000
        }]
    );
}

/// A neighbour in sound (a marked split point, or one at the threshold) leaves the gap right after it free to take.
#[test]
fn a_gap_right_after_a_neighbour_in_sound_is_taken() {
    let a = analysis(&[(LOUD, 49_990), (-50.0, 10), (QUIET, 1_000), (LOUD, 40_000)]);
    assert_eq!(snap_point(&a, 52_000, -50, 49_990..90_000), Some(50_500));
    assert_eq!(snap_point(&a, 52_000, -50, 49_980..90_000), Some(50_500));
}

#[test]
fn silence_running_to_the_file_s_end_is_no_quiet_point() {
    let a = analysis(&[(LOUD, 50_000), (QUIET, 2_000)]);
    assert_eq!(snap_point(&a, 49_000, -50, EVERYWHERE), None);
}

/// Each 10 ms of distance counts as 1 ms of length: a 1 s gap 5 s away beats a 100 ms gap 0.5 s away.
#[test]
fn length_outweighs_distance_ten_to_one() {
    let a = analysis(&[
        (LOUD, 54_500),
        (QUIET, 1_000), // 54.5–55.5 s
        (LOUD, 4_950),
        (QUIET, 100), // 60.45–60.55 s
        (LOUD, 30_000),
    ]);
    assert_eq!(snap_point(&a, 60_000, -50, EVERYWHERE), Some(55_000));
    // From 64.5 s: the 1 s gap 9.5 s away still beats the 100 ms gap 4 s away.
    assert_eq!(snap_point(&a, 64_500, -50, EVERYWHERE), Some(55_000));
}

#[test]
fn of_two_equal_gaps_the_nearer_wins() {
    let a = analysis(&[
        (LOUD, 50_000),
        (QUIET, 500),
        (LOUD, 6_000),
        (QUIET, 500),
        (LOUD, 50_000),
    ]);
    assert_eq!(snap_point(&a, 54_000, -50, EVERYWHERE), Some(56_750));
    assert_eq!(snap_point(&a, 52_000, -50, EVERYWHERE), Some(50_250));
}

#[test]
fn a_lone_quiet_frame_is_no_quiet_point() {
    let a = analysis(&[(LOUD, 50_000), (QUIET, 10), (LOUD, 50_000)]);
    assert_eq!(snap_point(&a, 50_000, -50, EVERYWHERE), None);
    let b = analysis(&[(LOUD, 50_000), (QUIET, 20), (LOUD, 50_000)]);
    assert_eq!(snap_point(&b, 50_000, -50, EVERYWHERE), Some(50_010));
}

/// A made-up release: its tracks' lengths and numbers.
fn tracks(lengths_ms: &[u64], numbers: &[&str], discs: &[u32]) -> Vec<Track> {
    lengths_ms
        .iter()
        .enumerate()
        .map(|(i, &length_ms)| Track {
            id: format!("t{i}"),
            recording_id: format!("r{i}"),
            number: numbers
                .get(i)
                .map_or((i + 1).to_string(), |n| n.to_string()),
            title: format!("Track {}", i + 1),
            artist: "Artist".into(),
            length_ms,
            disc: discs.get(i).copied().unwrap_or(1),
        })
        .collect()
}

#[test]
fn each_split_point_starts_from_the_one_before_plus_the_track_s_length() {
    // Gaps at 69–70 s and 197–198 s; the release says 60 s and 120 s. The second track starts where the first gap
    // ends, at 70 s, so the second split point looks around 70 + 120 = 190 s and finds its gap; from the release's
    // own 180 s it would be out of reach.
    let a = analysis(&[
        (LOUD, 69_000),
        (QUIET, 1_000),
        (LOUD, 127_000),
        (QUIET, 1_000),
        (LOUD, 100_000),
    ]);
    let points = release_points(&a, &tracks(&[60_000, 120_000, 100_000], &[], &[]), -50);
    assert_eq!(
        points,
        vec![
            Point {
                at_ms: 69_500,
                check: false,
                starts_side: false,
                gap_from_ms: None
            },
            Point {
                at_ms: 197_500,
                check: false,
                starts_side: false,
                gap_from_ms: None
            }
        ]
    );
}

/// A track starts where the gap before it ends, not at the split point in its middle: after a record is turned
/// over (10 s of silence the release's lengths don't count), the next offset is still right.
#[test]
fn the_next_track_starts_where_the_gap_ends() {
    let a = analysis(&[
        (LOUD, 60_000),
        (QUIET, 10_000),
        (LOUD, 129_500),
        (QUIET, 500),
        (LOUD, 60_000),
    ]);
    let points = release_points(&a, &tracks(&[60_000, 120_000, 60_000], &[], &[]), -50);
    // From 70 s + 120 s = 190 s the gap at 199.5–200 s is in reach; from the middle, 65 s + 120 s, it is not.
    assert_eq!(
        points.iter().map(|p| p.at_ms).collect::<Vec<_>>(),
        vec![65_000, 199_750]
    );
    assert!(points.iter().all(|p| !p.check));
}

/// A silence longer than the window (a record turned over, 30 s): the split point stays within 10 s of its offset,
/// but the next track still starts where the silence really ends, past the window.
#[test]
fn the_next_track_starts_where_a_long_silence_really_ends() {
    let a = analysis(&[
        (LOUD, 95_000),
        (QUIET, 30_000), // 95–125 s
        (LOUD, 59_500),
        (QUIET, 1_000), // 184.5–185.5 s
        (LOUD, 60_000),
    ]);
    let points = release_points(&a, &tracks(&[100_000, 60_000, 60_000], &[], &[]), -50);
    // The first snaps to the middle of what the window holds (95–110 s); the second looks around 125 + 60 s.
    assert_eq!(
        points.iter().map(|p| p.at_ms).collect::<Vec<_>>(),
        vec![102_500, 185_000]
    );
    assert!(points.iter().all(|p| !p.check));
    // Sound at the threshold ends the silence too: B1 starts at 125 s, so its kept offset is 185 s.
    let b = analysis(&[
        (LOUD, 95_000),
        (QUIET, 30_000),
        (-50.0, 500),
        (LOUD, 200_000),
    ]);
    let points = release_points(&b, &tracks(&[100_000, 60_000, 60_000], &[], &[]), -50);
    assert_eq!(points[1].at_ms, 185_000);
    assert!(points[1].check);
}

#[test]
fn a_split_point_with_no_quiet_point_keeps_the_offset_and_is_marked() {
    let a = analysis(&[(LOUD, 61_000), (QUIET, 1_000), (LOUD, 200_000)]);
    let points = release_points(&a, &tracks(&[60_000, 120_000, 80_000], &[], &[]), -50);
    assert_eq!(
        points,
        vec![
            Point {
                at_ms: 61_500,
                check: false,
                starts_side: false,
                gap_from_ms: None
            },
            // The second track starts at 62 s, where the gap ends.
            Point {
                at_ms: 182_000,
                check: true,
                starts_side: false,
                gap_from_ms: None
            }
        ]
    );
}

#[test]
fn a_release_longer_than_the_file_gives_no_split_point_past_its_end() {
    let a = analysis(&[(LOUD, 61_000), (QUIET, 1_000), (LOUD, 60_000)]);
    let points = release_points(&a, &tracks(&[60_000, 120_000, 120_000], &[], &[]), -50);
    assert_eq!(points.len(), 1);
    assert_eq!(points[0].at_ms, 61_500);
    // One track, or none: no split point.
    assert!(release_points(&a, &tracks(&[122_000], &[], &[]), -50).is_empty());
    assert!(release_points(&a, &[], -50).is_empty());
    assert!(release_points(&analysis(&[]), &tracks(&[1, 1], &[], &[]), -50).is_empty());
    // A track of unknown length (0): every offset after it is unknown too, so the split points stop there.
    let b = analysis(&[
        (LOUD, 61_000),
        (QUIET, 1_000),
        (LOUD, 121_000),
        (QUIET, 1_000),
        (LOUD, 100_000),
    ]);
    let points = release_points(&b, &tracks(&[60_000, 0, 120_000, 100_000], &[], &[]), -50);
    assert_eq!(points.len(), 1);
    assert_eq!(points[0].at_ms, 61_500);
}

#[test]
fn a_snap_never_crosses_the_split_point_before() {
    // The release says 5 s then 5 s; the only gap near the second offset (4 + 5 = 9 s) is the first point's.
    let a = analysis(&[(LOUD, 3_000), (QUIET, 1_000), (LOUD, 30_000)]);
    let points = release_points(&a, &tracks(&[5_000, 5_000, 20_000], &[], &[]), -50);
    assert_eq!(
        points.iter().map(|p| p.at_ms).collect::<Vec<_>>(),
        vec![3_500, 9_000]
    );
    assert_eq!(
        points.iter().map(|p| p.check).collect::<Vec<_>>(),
        vec![false, true]
    );
    assert!(points.windows(2).all(|w| w[0].at_ms < w[1].at_ms));
}

#[test]
fn the_release_s_sides_and_discs_start_where_its_numbering_does() {
    let a = analysis(&[(LOUD, 400_000)]);
    let ls = [60_000; 5];
    let vinyl = release_points(&a, &tracks(&ls, &["A1", "A2", "B1", "B2", "C1"], &[]), -50);
    assert_eq!(
        vinyl.iter().map(|p| p.starts_side).collect::<Vec<_>>(),
        vec![false, true, false, true]
    );
    let discs = release_points(
        &a,
        &tracks(&ls, &["1", "2", "1", "2", "3"], &[1, 1, 2, 2, 2]),
        -50,
    );
    assert_eq!(
        discs.iter().map(|p| p.starts_side).collect::<Vec<_>>(),
        vec![false, true, false, false]
    );
    let cd = release_points(&a, &tracks(&ls, &[], &[]), -50);
    assert!(cd.iter().all(|p| !p.starts_side));
}

// ---- The Slip --------------------------------------------------------------------------------------------------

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

/// The track lengths MusicBrainz holds for The Slip's first digital release (12b57d46-a192-499e-a91f-7da66790a1c1)
/// and its US 12″ vinyl (9244e17d-5559-3836-810b-3c12999b6cfa), fetched 2026-12-07.
const DIGITAL_MS: [u64; 10] = [
    85_586, 236_133, 229_560, 259_200, 285_106, 295_000, 209_680, 453_520, 277_813, 298_000,
];
const VINYL_MS: [u64; 10] = [
    85_586, 236_133, 229_560, 259_200, 285_106, 295_560, 209_680, 453_520, 277_813, 299_400,
];
const VINYL_NUMBERS: [&str; 10] = ["A1", "A2", "A3", "A4", "A5", "B1", "B2", "B3", "B4", "B5"];

/// The cache shared by every checkout and with core/tests/audio.rs and fingerprint.rs.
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

fn run(cmd: &mut Command) -> String {
    let out = cmd.output().unwrap_or_else(|e| panic!("{cmd:?}: {e}"));
    assert!(
        out.status.success(),
        "{cmd:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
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

fn slip(track: &str) -> PathBuf {
    cached(cache().join(format!("test-slip-{track}.mp3")), |tmp| {
        run(Command::new("curl")
            .args(["-sfL", "-A", "HerbsRemixerTests/0.1", "-o"])
            .arg(tmp)
            .arg(format!(
                "https://archive.org/download/nine_inch_nails_the_slip/{track}.mp3"
            )));
    })
}

fn seconds(path: &Path) -> f64 {
    run(Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
        ])
        .arg(path))
    .trim()
    .parse()
    .unwrap()
}

/// The album as one 320 kb/s MP3 (the same file core/tests/audio.rs makes), analysed once, and where its nine real
/// boundaries are: the sums of the tracks' own lengths.
fn album() -> &'static (Analysis, Vec<f64>) {
    static ALBUM: OnceLock<(Analysis, Vec<f64>)> = OnceLock::new();
    ALBUM.get_or_init(|| {
        let tracks: Vec<PathBuf> = SLIP.iter().map(|t| slip(t)).collect();
        let path = cached(cache().join("test-slip-album.mp3"), |tmp| {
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
        let mut at = 0.0;
        let bounds = tracks[..9]
            .iter()
            .map(|t| {
                at += seconds(t) * 1000.0;
                at
            })
            .collect();
        let mut reader = MonoReader::open_path(&path).unwrap();
        (analyse(&mut reader, |_| {}).unwrap(), bounds)
    })
}

fn slip_release(lengths: &[u64; 10], numbers: &[&str]) -> Vec<Track> {
    tracks(lengths, numbers, &[])
}

/// The brief's bar: given the release's lengths, all 9 boundaries land within the proof's tolerance. A fingerprint
/// from up to 5 s before or 10 s after a track's start matched 9 of 9 (proof/results/results-offset.md); every
/// split point here lands within 2.5 s, those the snap moved inside the silence between the tracks. The two
/// boundaries where one track runs straight into the next (3|4 and 7|8, never under −50 dB for 20 ms within 10 s) have no quiet point:
/// they keep the release's offset, under half a second off, and are marked.
#[test]
fn the_slip_s_nine_boundaries_land_from_the_release_s_lengths() {
    let (a, bounds) = album();
    let points = release_points(a, &slip_release(&DIGITAL_MS, &[]), -50);
    assert_eq!(points.len(), 9);
    for (k, (p, b)) in points.iter().zip(bounds).enumerate() {
        let off = (p.at_ms as f64 - b) / 1000.0;
        eprintln!(
            "boundary {}|{}: {off:+.2} s, check {}",
            k + 1,
            k + 2,
            p.check
        );
        assert!(
            (-2.5..=2.5).contains(&off),
            "boundary {}: {off:+.2} s",
            k + 1
        );
        assert!(!p.starts_side);
    }
    let marked: Vec<usize> = (0..9).filter(|&k| points[k].check).collect();
    assert_eq!(marked, vec![2, 6], "the two gapless boundaries");
    for &k in &marked {
        let off = (points[k].at_ms as f64 - bounds[k]).abs();
        assert!(off < 500.0, "boundary {}: {off} ms", k + 1);
    }
}

/// The US vinyl's lengths, numbered A1–B5: Side B starts at Head Down, so the tracks are numbered as the record is.
#[test]
fn the_slip_on_vinyl_starts_side_b_at_head_down() {
    let (a, bounds) = album();
    let points = release_points(a, &slip_release(&VINYL_MS, &VINYL_NUMBERS), -50);
    assert_eq!(points.len(), 9);
    for (p, b) in points.iter().zip(bounds) {
        assert!((p.at_ms as f64 - b).abs() <= 2_500.0);
    }
    let model: Vec<SplitPoint> = points
        .iter()
        .enumerate()
        .map(|(i, p)| SplitPoint {
            id: i as u64,
            at_ms: p.at_ms,
            check: p.check,
            starts_side: p.starts_side,
            gap_from_ms: None,
        })
        .collect();
    assert_eq!(track_numbers(&model, true), VINYL_NUMBERS);
}

/// Detect Silence at its defaults (−50 dBFS, 1.5 s) finds what the proof's scan found (proof/results/
/// results-silence.md): the album mostly runs track into track, so of the 9 boundaries only the two real gaps (5|6
/// and 6|7) are found, each within 2.5 s, and a pause inside "1,000,000" (at 4:22) is a false cut.
#[test]
fn detect_silence_on_the_slip_finds_its_two_real_gaps_and_a_pause() {
    let (a, bounds) = album();
    let points = detect_silence(a, -50, 1_500);
    let found: Vec<Option<usize>> = points
        .iter()
        .map(|p| (0..9).find(|&k| (p.at_ms as f64 - bounds[k]).abs() <= 2_500.0))
        .collect();
    assert_eq!(found, vec![None, Some(4), Some(5)], "{points:?}");
    let pause = points[0].at_ms as f64;
    assert!(bounds[0] < pause && pause < bounds[1], "{pause} ms");
    assert!(points.iter().all(|p| !p.check && !p.starts_side));
    // Told there are 10 tracks, it keeps all three and says 6 are missing. Told 3, it keeps the two longest: the
    // 2.9 s pause outlasts the 2.4 s gap at 5|6, which is why a known count alone can't place a gapless album.
    let all = gaps(a, -50, 1_500);
    assert_eq!(strongest(&all, 10), (all.clone(), 6));
    assert_eq!(strongest(&all, 3), (vec![all[0], all[2]], 0));
}

/// Trimming each track cut at the release's split points never eats into its sound: what it takes off is silence,
/// and the padding stays.
#[test]
fn trimming_the_slip_s_tracks_keeps_their_sound() {
    let (a, _) = album();
    let points = release_points(a, &slip_release(&DIGITAL_MS, &[]), -50);
    let mut starts = vec![0];
    starts.extend(points.iter().map(|p| p.at_ms));
    let end = a.length_ms();
    for (i, &s) in starts.iter().enumerate() {
        let e = starts.get(i + 1).copied().unwrap_or(end);
        let (ts, te) = trim(a, s, e, -50, 300);
        assert!(
            s <= ts && ts < te && te <= e,
            "track {}: {s}–{e} → {ts}–{te}",
            i + 1
        );
        let frames = |from: u64, to: u64| &a.db[(from / 10) as usize..(to / 10) as usize];
        assert!(frames(s, ts).iter().all(|&d| d < -50.0), "track {}", i + 1);
        assert!(frames(te, e).iter().all(|&d| d < -50.0), "track {}", i + 1);
    }
}

#[test]
fn album_timings_require_complete_lengths_and_a_close_total() {
    use hrx_core::split::album_fits;
    let fits = |ms, lengths: &[u64]| album_fits(ms, &tracks(lengths, &[], &[]));
    assert!(fits(
        3_005_219,
        &[270000, 270000, 270000, 270000, 270000, 270000, 270000, 270000, 270000, 270000, 301000]
    ));
    assert!(fits(2, &[1, 1]));
    assert!(!fits(1000, &[1000]));
    assert!(!fits(1000, &[1000, 0]));
    assert!(!fits(1000, &[u64::MAX, 1001]));
    assert!(fits(100000, &[51000, 50000]));
    assert!(!fits(100000, &[51001, 50000]));
    assert!(fits(300000, &[148000, 150000]));
    assert!(!fits(300000, &[147999, 150000]));
    assert!(fits(2_210_000, &[200000; 11]));
    assert!(!fits(2_210_001, &[200000; 11]));
}
