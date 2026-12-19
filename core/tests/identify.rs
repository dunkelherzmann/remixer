//! Identifying (R12; SPECIFICATION.md §3.1, §5, §6, §9).
//!
//! The first tests build releases and AcoustID answers by hand. The `proof_*` tests run the proof's albums end to
//! end (docs/proof.md) against answers recorded from AcoustID and MusicBrainz in one live run, kept in
//! tests/fixtures/identify/ and served by a local server: Nine Inch Nails' "The Slip" as one long file and as single
//! tracks with two of Brad Sucks' in a batch (the audio is fetched once into the cache that core/tests/split.rs
//! and fingerprint.rs share), and the proof's other four albums by their lengths and names alone (no audio).
//!
//! Recording again (the live run): `HRX_RECORD=1 cargo test -p hrx-core --test identify -- --test-threads=1`. The
//! server then passes each request on to the real service, at most one a second to MusicBrainz and three to
//! AcoustID, with the AcoustID key from ~/Library/Application Support/herbs-remixer/acoustid.env (only the answers
//! are kept, never the key or the fingerprint). An answer is found by its request; when another machine's ffmpeg
//! made the joined album a little differently (another fingerprint, a split point a frame away), by the request's
//! kind and order instead: the n-th AcoustID lookup with that length, the n-th request to that MusicBrainz path.

use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use hrx_core::acoustid::{self, AcoustId, Keys, Match, Recording};
use hrx_core::audio::{analyse, probe_path, Analysis, MonoReader};
use hrx_core::identify::{
    self, group, look_up_tracks, match_tracks, move_to_album, score_release, segments_between,
    Group, IdentifyError, Levels, Lookups, Order, Segment, Services, Silence, TrackFile,
};
use hrx_core::model::{Guess, Hints, MediaHint};
use hrx_core::musicbrainz::{self as mb, MusicBrainz};
use hrx_core::net::{Connectivity, Net, NetConfig, Network};
use hrx_core::split::Point;

// ---------- built by hand ----------

fn mb_track(rec: &str, pos: u32, len_s: u64) -> mb::Track {
    mb::Track {
        id: format!("t-{rec}"),
        recording_id: rec.into(),
        position: pos,
        number: pos.to_string(),
        title: format!("Song {rec}"),
        artist: "Band".into(),
        artists: vec![],
        length_ms: Some(len_s * 1000),
        isrcs: vec![],
    }
}

/// A release `id` in group `group` with the recordings `recs` of the lengths `lens` (seconds), one medium.
fn release(
    id: &str,
    group: &str,
    kind: &str,
    format: &str,
    recs: &[&str],
    lens: &[u64],
) -> mb::Release {
    mb::Release {
        id: id.into(),
        title: format!("Album {group}"),
        artist: "Band".into(),
        artists: vec![],
        release_group: mb::ReleaseGroup {
            id: group.into(),
            title: Some(format!("Album {group}")),
            kind: Some("Album".into()),
            secondary_kinds: if kind == "Compilation" {
                vec![kind.into()]
            } else {
                vec![]
            },
            first_release_date: Some("2008".into()),
        },
        date: Some("2008-05-05".into()),
        year: Some(2008),
        country: Some("XW".into()),
        status: Some("Official".into()),
        barcode: None,
        labels: vec![],
        media: vec![mb::Medium {
            position: 1,
            format: Some(format.into()),
            title: None,
            track_count: recs.len() as u32,
            tracks: recs
                .iter()
                .zip(lens)
                .enumerate()
                .map(|(i, (r, l))| mb_track(r, i as u32 + 1, *l))
                .collect(),
        }],
        genres: vec![],
        tags: vec![],
        has_front_cover: Some(true),
        score: None,
    }
}

/// An AcoustID answer: recording `rec` at `score`, on the releases `on` (group id, release id, its track count).
fn answer(rec: &str, score: f64, on: &[(&str, &str, u32)], kind: &str) -> Vec<Match> {
    let mut groups: Vec<acoustid::ReleaseGroup> = Vec::new();
    for (g, r, n) in on {
        let rel = acoustid::Release {
            id: (*r).into(),
            country: None,
            year: None,
            track_count: Some(*n),
            medium_count: Some(1),
        };
        match groups.iter_mut().find(|x| x.id == *g) {
            Some(x) => x.releases.push(rel),
            None => groups.push(acoustid::ReleaseGroup {
                id: (*g).into(),
                title: Some(format!("Album {g}")),
                kind: Some("Album".into()),
                secondary_kinds: if kind == "Compilation" {
                    vec![kind.into()]
                } else {
                    vec![]
                },
                artists: vec![],
                releases: vec![rel],
            }),
        }
    }
    vec![Match {
        id: format!("a-{rec}"),
        score,
        recordings: vec![Recording {
            id: rec.into(),
            title: Some(format!("Song {rec}")),
            duration_ms: None,
            artists: vec![acoustid::Artist {
                id: "x".into(),
                name: "Band".into(),
            }],
            release_groups: groups,
        }],
    }]
}

fn seg(len_s: u64, matches: Vec<Match>) -> Segment {
    Segment {
        start_ms: 0,
        length_ms: len_s * 1000,
        looked_up: true,
        matches,
        number: None,
    }
}

/// Lookups from memory; counts the releases fetched.
#[derive(Default)]
struct Fake {
    releases: Vec<mb::Release>,
    toc: Vec<mb::Release>,
    fetched: Mutex<Vec<String>>,
    /// Releases MusicBrainz answers 404 for; with `refuse`, the TOC lookup and the search are refused too.
    gone: Vec<String>,
    refuse: bool,
}

fn not_found(id: &str) -> IdentifyError {
    IdentifyError::MusicBrainz(mb::MusicBrainzError::NotFound { id: id.into() })
}

impl Lookups for Fake {
    fn acoustid(&self, _: &str, _: u32) -> Result<Vec<Match>, IdentifyError> {
        Ok(vec![])
    }
    fn release(&self, id: &str) -> Result<mb::Release, IdentifyError> {
        self.fetched.lock().unwrap().push(id.into());
        if self.gone.iter().any(|g| g == id) {
            return Err(not_found(id));
        }
        Ok(self.releases.iter().find(|r| r.id == id).expect(id).clone())
    }
    fn search(&self, _: Option<&str>, _: Option<&str>) -> Result<Vec<mb::Release>, IdentifyError> {
        if self.refuse {
            return Err(not_found("search"));
        }
        Ok(vec![])
    }
    fn toc_lookup(&self, _: &[u64]) -> Result<Vec<mb::Release>, IdentifyError> {
        if self.refuse {
            return Err(not_found("toc"));
        }
        Ok(self.toc.clone())
    }
}

const LENS: [u64; 3] = [200, 180, 240];

#[test]
fn lengths_count_in_full_within_3_s_and_not_at_all_from_15_s() {
    use identify::closeness;
    assert_eq!(closeness(200_000, Some(203_000)), 1.0);
    assert_eq!(closeness(200_000, Some(185_000)), 0.0);
    assert!((closeness(200_000, Some(209_000)) - 0.5).abs() < 1e-9);
    assert_eq!(closeness(200_000, None), 0.0);
}

#[test]
fn votes_and_lengths_score_a_release_out_of_100() {
    let r = release("r1", "g1", "Album", "CD", &["a", "b", "c"], &LENS);
    let on = [("g1", "r1", 3)];
    let segs: Vec<Segment> = ["a", "b", "c"]
        .iter()
        .zip(LENS)
        .map(|(rec, l)| seg(l, answer(rec, 0.95, &on, "Album")))
        .collect();
    let h = Hints::default();
    // (3 × 0.95 + 2 × 1) / 5.
    assert_eq!(score_release(&r, &segs, &h, Order::InOrder, None), 97);
    // A fourth track on the release: the lengths count 3 of 4.
    let r4 = release(
        "r4",
        "g1",
        "Album",
        "CD",
        &["a", "b", "c", "d"],
        &[200, 180, 240, 100],
    );
    assert_eq!(score_release(&r4, &segs, &h, Order::InOrder, None), 87);
    // Part of an album, as single tracks: the missing track doesn't count.
    assert_eq!(score_release(&r4, &segs, &h, Order::AnyOrder, None), 97);
    // Hints that name another band, the TOC lookup that didn't find it and a vinyl hint all pull it down.
    let other = Hints {
        artist: Some(Guess {
            text: "Someone Else".into(),
            confidence: 100,
        }),
        album: Some(Guess {
            text: "Other Record".into(),
            confidence: 100,
        }),
        media: Some(MediaHint::Vinyl),
        ..Hints::default()
    };
    let toc: HashSet<String> = ["zz".to_string()].into();
    assert!(score_release(&r, &segs, &other, Order::InOrder, Some(&toc)) < 70);
}

#[test]
fn reissues_are_one_candidate_and_the_hinted_version_comes_first() {
    let recs = ["a", "b", "c"];
    let cd = release("cd", "g1", "Album", "CD", &recs, &LENS);
    let lp = release("lp", "g1", "Album", "12\" Vinyl", &recs, &LENS);
    let comp = release(
        "comp",
        "g2",
        "Compilation",
        "CD",
        &["a", "x", "y"],
        &[200, 300, 300],
    );
    let on = [("g1", "cd", 3), ("g1", "lp", 3), ("g2", "comp", 3)];
    let segs: Vec<Segment> = recs
        .iter()
        .zip(LENS)
        .map(|(rec, l)| seg(l, answer(rec, 0.9, &on, "Album")))
        .collect();
    let fake = Fake {
        releases: vec![cd, lp, comp],
        ..Fake::default()
    };
    let vinyl = Hints {
        media: Some(MediaHint::Vinyl),
        ..Hints::default()
    };
    let found = identify::identify(
        &fake,
        &segs,
        &vinyl,
        Order::InOrder,
        true,
        &[],
        Levels::default(),
    )
    .unwrap();
    assert_eq!(found.candidates.len(), 2);
    let best = &found.candidates[0];
    assert_eq!(
        best.versions.len(),
        2,
        "CD and vinyl have the same recordings"
    );
    assert_eq!(best.release.id, "lp");
    assert_eq!(best.release.media, "12″ Vinyl");
    assert_eq!(
        found.picked.as_deref(),
        Some("lp"),
        "{} vs {}",
        best.score,
        found.candidates[1].score
    );
    assert!(found
        .tracks
        .iter()
        .enumerate()
        .all(|(i, t)| t.track == Some(i) && !t.unmatched));
}

#[test]
fn no_pick_without_a_10_point_lead_and_an_album_before_a_compilation() {
    // One track on its album and on a compilation, both the same length: they can't be told apart.
    let album = release("al", "g1", "Album", "CD", &["a", "b"], &[200, 180]);
    let comp = release("co", "g2", "Compilation", "CD", &["a", "z"], &[200, 300]);
    let on = [("g2", "co", 2), ("g1", "al", 2)];
    let segs = vec![seg(200, answer("a", 0.97, &on, "Album"))];
    let fake = Fake {
        releases: vec![comp, album],
        ..Fake::default()
    };
    let found = identify::identify(
        &fake,
        &segs,
        &Hints::default(),
        Order::AnyOrder,
        false,
        &[],
        Levels::default(),
    )
    .unwrap();
    assert_eq!(found.picked, None);
    assert_eq!(found.candidates[0].release.id, "al");
    assert_eq!(found.candidates[0].score, found.candidates[1].score);
}

#[test]
fn a_weak_track_is_unmatched_and_each_track_is_used_once() {
    let r = release("r1", "g1", "Album", "CD", &["a", "b", "c"], &LENS);
    let on = [("g1", "r1", 3)];
    let segs = vec![
        seg(200, answer("a", 0.95, &on, "Album")),
        // The fingerprint found nothing: length alone is 40 of 100.
        seg(180, vec![]),
        // Matches "a" again (a repeated chorus?), but "a" is taken: the length decides.
        seg(240, answer("a", 0.5, &on, "Album")),
    ];
    let m = match_tracks(&r, &segs, Order::InOrder, 60);
    assert_eq!(m[0].track, Some(0));
    assert!(!m[0].unmatched);
    assert_eq!(
        (m[1].track, m[1].score, m[1].unmatched),
        (Some(1), 40, true)
    );
    assert_eq!((m[2].track, m[2].unmatched), (Some(2), true));
    // Known by its length alone (a CUE sheet's part): the length decides.
    let only = Segment {
        length_ms: 181_000,
        ..Segment::default()
    };
    let m = match_tracks(&r, &[only], Order::InOrder, 60);
    assert_eq!(
        (m[0].track, m[0].score, m[0].unmatched),
        (Some(1), 100, false)
    );
}

#[test]
fn a_batch_groups_by_shared_release_then_tags_and_folder() {
    let on_album = [("g1", "r1", 4)];
    let both = [("g1", "r1", 4), ("g9", "best-of", 20)];
    let segs = vec![
        seg(200, answer("a", 0.9, &both, "Album")),
        seg(180, answer("b", 0.9, &on_album, "Album")),
        seg(100, answer("s", 0.9, &[("g5", "single", 1)], "Album")),
        seg(240, answer("c", 0.9, &both, "Album")),
        // Nothing matched, but its album tag and folder are those of file 1.
        seg(300, vec![]),
        seg(310, vec![]),
    ];
    let tf = |album: Option<&str>, folder: &str| TrackFile {
        album: album.map(String::from),
        folder: folder.into(),
        number: None,
    };
    let files = vec![
        tf(Some("The Album"), "music/a"),
        tf(Some("The Album"), "music/a"),
        tf(None, "music/a"),
        tf(None, "music/a"),
        tf(Some("the album"), "music/a"),
        tf(Some("The Album"), "music/other"),
    ];
    let mut groups = group(&files, &segs);
    let g = |files: Vec<usize>, rg: Option<&str>| Group {
        files,
        release_group: rg.map(String::from),
    };
    assert_eq!(
        groups,
        vec![
            g(vec![0, 1, 3, 4], Some("g1")),
            g(vec![2], Some("g5")),
            g(vec![5], None)
        ]
    );
    // Move to Album…: file 5 into the album, then file 3 to its own.
    move_to_album(&mut groups, 5, Some(0));
    move_to_album(&mut groups, 3, None);
    assert_eq!(
        groups,
        vec![
            g(vec![0, 1, 4, 5], Some("g1")),
            g(vec![2], Some("g5")),
            g(vec![3], None)
        ]
    );
}

#[test]
fn split_points_cut_the_file_into_segments() {
    let p = |at_ms| Point {
        at_ms,
        check: false,
        starts_side: false,
        gap_from_ms: None,
    };
    let s = segments_between(&[p(1000), p(2500)], 4000);
    let got: Vec<(u64, u64, Option<u32>)> = s
        .iter()
        .map(|s| (s.start_ms, s.length_ms, s.number))
        .collect();
    assert_eq!(
        got,
        vec![
            (0, 1000, Some(1)),
            (1000, 1500, Some(2)),
            (2500, 1500, Some(3))
        ]
    );
}

#[test]
fn a_mix_s_tracklist_names_each_window_and_merges_flips() {
    // Windows of a mix with no release: a, b, a, b (the mix flips between two tracks), then nothing: one entry
    // each, the second from its last start (tracklist::merge).
    let mk = |start_s: u64, rec: &str| Segment {
        start_ms: start_s * 1000,
        length_ms: 30_000,
        looked_up: true,
        matches: if rec.is_empty() {
            vec![]
        } else {
            answer(rec, 0.8, &[], "Album")
        },
        number: None,
    };
    let segs = vec![
        mk(0, "a"),
        mk(30, "b"),
        mk(60, "a"),
        mk(90, "b"),
        mk(400, ""),
    ];
    let entries = identify::tracklist(&segs, None, &[], 60);
    let lines: Vec<String> = entries.iter().map(hrx_core::tracklist::line).collect();
    assert_eq!(
        lines,
        vec![
            "00:00 Band – Song a",
            "01:30 Band – Song b",
            "06:40 Unknown"
        ]
    );
}

#[test]
fn fetching_stops_at_the_limit() {
    // 30 versions of one album: one per group first, then the best group's versions up to 16 in all.
    let recs = ["a", "b", "c"];
    let mut releases = Vec::new();
    let mut on = Vec::new();
    let ids: Vec<String> = (0..30).map(|i| format!("v{i:02}")).collect();
    for id in &ids {
        releases.push(release(id, "g1", "Album", "CD", &recs, &LENS));
        on.push(("g1", id.as_str(), 3));
    }
    let segs: Vec<Segment> = recs
        .iter()
        .zip(LENS)
        .map(|(rec, l)| seg(l, answer(rec, 0.9, &on, "Album")))
        .collect();
    let fake = Fake {
        releases,
        ..Fake::default()
    };
    let found = identify::identify(
        &fake,
        &segs,
        &Hints::default(),
        Order::InOrder,
        false,
        &[],
        Levels::default(),
    )
    .unwrap();
    assert_eq!(fake.fetched.lock().unwrap().len(), identify::MAX_FETCH);
    assert_eq!(found.candidates[0].versions.len(), identify::MAX_FETCH);
}

#[test]
fn a_release_musicbrainz_lost_and_a_refused_toc_lookup_cost_only_themselves() {
    // AcoustID names "dead" first (a merged release); MusicBrainz answers 404 for it. The TOC lookup and the
    // search are refused. The group's other release still wins.
    let recs = ["a", "b", "c"];
    let on = [("g1", "dead", 3), ("g1", "cd", 3)];
    let segs: Vec<Segment> = recs
        .iter()
        .zip(LENS)
        .map(|(rec, l)| seg(l, answer(rec, 0.9, &on, "Album")))
        .collect();
    let fake = Fake {
        releases: vec![release("cd", "g1", "Album", "CD", &recs, &LENS)],
        gone: vec!["dead".into()],
        refuse: true,
        ..Fake::default()
    };
    let hints = Hints {
        album: Some(Guess {
            text: "Album g1".into(),
            confidence: 80,
        }),
        ..Hints::default()
    };
    let found = identify::identify(
        &fake,
        &segs,
        &hints,
        Order::InOrder,
        true,
        &[],
        Levels::default(),
    )
    .unwrap();
    assert_eq!(found.candidates.len(), 1);
    assert_eq!(found.picked.as_deref(), Some("cd"));
    assert_eq!(found.unmatched(), 0);
}

// ---------- the proof's albums, end to end ----------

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
const BRAD: [&str; 2] = [
    "Brad_Sucks_-_04_-_Bad_Sign",
    "Brad_Sucks_-_07_-_Total_Breakdown",
];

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

fn archive(item: &str, file: &str, name: &str) -> PathBuf {
    cached(cache().join(name), |tmp| {
        run(Command::new("curl")
            .args(["-sfL", "-A", "HerbsRemixerTests/0.1", "-o"])
            .arg(tmp)
            .arg(format!("https://archive.org/download/{item}/{file}.mp3")));
    })
}

fn slip(track: &str) -> PathBuf {
    archive(
        "nine_inch_nails_the_slip",
        track,
        &format!("test-slip-{track}.mp3"),
    )
}

fn brad(track: &str) -> PathBuf {
    archive(
        "Out_Of_It-3406",
        track,
        &format!("test-bradsucks-{track}.mp3"),
    )
}

/// The Slip as one 320 kb/s MP3 (the file core/tests/split.rs makes), analysed, and its nine real boundaries.
fn album() -> &'static (PathBuf, Analysis, Vec<u64>) {
    static ALBUM: OnceLock<(PathBuf, Analysis, Vec<u64>)> = OnceLock::new();
    ALBUM.get_or_init(|| {
        let tracks: Vec<PathBuf> = SLIP.iter().map(|t| slip(t)).collect();
        let path = cached(cache().join("test-slip-album.mp3"), |tmp| {
            let list = cache().join("album-list-identify.txt");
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
        let mut at = 0;
        let bounds = tracks[..9]
            .iter()
            .map(|t| {
                at += probe_path(t).unwrap().length_ms;
                at
            })
            .collect();
        let mut reader = MonoReader::open_path(&path).unwrap();
        (path.clone(), analyse(&mut reader, |_| {}).unwrap(), bounds)
    })
}

fn recording() -> bool {
    std::env::var("HRX_RECORD").is_ok_and(|v| v == "1")
}

/// A recorded answer.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Answer {
    /// "acoustid 85" (the lookup's length in seconds) or "mb /ws/2/release/ID": what the order fallback goes by.
    kind: String,
    /// The whole request: the kind and a hash of the fingerprint, or the MusicBrainz path and query.
    key: String,
    status: u16,
    body: String,
}

/// FNV-1a, 64 bits: a stable name for a fingerprint.
fn fnv(s: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn form_field(form: &str, name: &str) -> Option<String> {
    form.split('&').find_map(|p| {
        let (k, v) = p.split_once('=')?;
        (k == name).then(|| decode(v))
    })
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
                i += 2;
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8(out).unwrap()
}

/// The local server standing in for AcoustID and MusicBrainz: answers from the recording, or (recording) from the
/// real services.
struct Server {
    url: String,
    state: Arc<Mutex<Replay>>,
    file: PathBuf,
}

#[derive(Default)]
struct Replay {
    recorded: Vec<Answer>,
    used: Vec<bool>,
    fresh: Vec<Answer>,
    missing: Vec<String>,
    last_mb: Option<Instant>,
    last_acoustid: Option<Instant>,
}

impl Replay {
    fn answer(
        &mut self,
        kind: &str,
        key: &str,
        real: impl FnOnce(&mut Replay) -> (u16, String),
    ) -> (u16, String) {
        if recording() {
            let (status, body) = real(self);
            self.fresh.push(Answer {
                kind: kind.into(),
                key: key.into(),
                status,
                body: body.clone(),
            });
            return (status, body);
        }
        let at = (0..self.recorded.len())
            .find(|&i| !self.used[i] && self.recorded[i].key == key)
            .or_else(|| {
                (0..self.recorded.len()).find(|&i| !self.used[i] && self.recorded[i].kind == kind)
            });
        match at {
            Some(i) => {
                self.used[i] = true;
                (self.recorded[i].status, self.recorded[i].body.clone())
            }
            None => {
                self.missing.push(key.into());
                (500, "{}".into())
            }
        }
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(60)))
        .build()
        .into()
}

fn wait(last: &mut Option<Instant>, gap: Duration) {
    if let Some(t) = last {
        let since = t.elapsed();
        if since < gap {
            thread::sleep(gap - since);
        }
    }
    *last = Some(Instant::now());
}

fn real_acoustid(r: &mut Replay, form: &str) -> (u16, String) {
    wait(&mut r.last_acoustid, Duration::from_millis(400));
    let mut resp = agent()
        .post(acoustid::LOOKUP_URL)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(form)
        .expect("AcoustID");
    (
        resp.status().as_u16(),
        resp.body_mut().read_to_string().unwrap(),
    )
}

fn real_mb(r: &mut Replay, path: &str) -> (u16, String) {
    for attempt in 0..5 {
        wait(&mut r.last_mb, Duration::from_millis(1100));
        let mut resp = agent()
            .get(format!("https://musicbrainz.org{path}"))
            .header(
                "User-Agent",
                "HerbsRemixerTests/0.1 ( local test of a non-commercial app )",
            )
            .call()
            .expect("MusicBrainz");
        let status = resp.status().as_u16();
        if status == 503 && attempt < 4 {
            thread::sleep(Duration::from_secs(2 << attempt));
            continue;
        }
        let body = resp
            .body_mut()
            .with_config()
            .limit(50 << 20)
            .read_to_string()
            .unwrap();
        return (status, body);
    }
    unreachable!()
}

impl Server {
    fn start(name: &str) -> Server {
        let file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join(format!("tests/fixtures/identify/{name}.json"));
        let recorded: Vec<Answer> = if recording() {
            Vec::new()
        } else {
            serde_json::from_str(&std::fs::read_to_string(&file).expect("recorded answers"))
                .unwrap()
        };
        let used = vec![false; recorded.len()];
        let state = Arc::new(Mutex::new(Replay {
            recorded,
            used,
            ..Replay::default()
        }));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let st = state.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut first = String::new();
                reader.read_line(&mut first).unwrap();
                let mut parts = first.split_whitespace();
                let (method, path) = (
                    parts.next().unwrap_or("").to_string(),
                    parts.next().unwrap_or("").to_string(),
                );
                let mut len = 0;
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                        break;
                    }
                    if let Some((k, v)) = h.trim_end().split_once(':') {
                        if k.eq_ignore_ascii_case("content-length") {
                            len = v.trim().parse().unwrap();
                        }
                    }
                }
                let mut body = vec![0; len];
                reader.read_exact(&mut body).unwrap();
                let body = String::from_utf8(body).unwrap();
                let mut state = st.lock().unwrap();
                let (status, answer) = if method == "POST" {
                    let duration = form_field(&body, "duration").unwrap_or_default();
                    let fp = form_field(&body, "fingerprint").unwrap_or_default();
                    let kind = format!("acoustid {duration}");
                    let key = format!("{kind} {}", fnv(&fp));
                    state.answer(&kind, &key, |r| real_acoustid(r, &body))
                } else {
                    let kind = format!("mb {}", path.split('?').next().unwrap());
                    let key = format!("mb {path}");
                    state.answer(&kind, &key, |r| real_mb(r, &path))
                };
                drop(state);
                let mut out = stream;
                let _ = write!(
                    out,
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                    answer.len()
                );
            }
        });
        Server { url, state, file }
    }

    /// Saves a recording; else checks every request had its answer.
    fn finish(&self) {
        let st = self.state.lock().unwrap();
        if recording() {
            std::fs::create_dir_all(self.file.parent().unwrap()).unwrap();
            std::fs::write(
                &self.file,
                serde_json::to_string_pretty(&st.fresh).unwrap() + "\n",
            )
            .unwrap();
        } else {
            assert!(st.missing.is_empty(), "not recorded: {:?}", st.missing);
        }
    }
}

struct Fixed;

impl Connectivity for Fixed {
    fn network(&self) -> Network {
        Network::Wifi
    }
}

/// The key the live run sends; replaying, a stand-in (the local server never checks it).
fn app_key() -> String {
    if !recording() {
        return "replay".into();
    }
    let file =
        std::env::var("HOME").unwrap() + "/Library/Application Support/herbs-remixer/acoustid.env";
    std::fs::read_to_string(file)
        .expect("the AcoustID key file")
        .lines()
        .find_map(|l| {
            l.strip_prefix("ACOUSTID_CLIENT_KEY=")
                .map(|k| k.trim().to_string())
        })
        .expect("ACOUSTID_CLIENT_KEY=")
}

struct Live {
    services: Services,
    server: Server,
    dir: PathBuf,
}

impl Drop for Live {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn live(name: &str) -> Live {
    let server = Server::start(name);
    let dir = std::env::temp_dir().join(format!("hrx-identify-{name}-{}", std::process::id()));
    let mut c = NetConfig::new("0.1.0", dir.clone());
    c.limits.clear();
    c.first_retry_wait = Duration::from_millis(10);
    c.timeout = Duration::from_secs(120);
    let net = Arc::new(Net::new(c, Arc::new(Fixed)));
    let services = Services {
        acoustid: AcoustId::new(net.clone(), Keys::new(&app_key(), None))
            .with_url(&format!("{}/v2/lookup", server.url)),
        musicbrainz: MusicBrainz::new(net).with_urls(&format!("{}/ws/2", server.url), &server.url),
    };
    Live {
        services,
        server,
        dir,
    }
}

fn titles(found: &identify::Identified) -> Vec<String> {
    let r = found.release().unwrap();
    let flat: Vec<&mb::Track> = r.media.iter().flat_map(|m| &m.tracks).collect();
    found
        .tracks
        .iter()
        .map(|t| t.track.map_or("-".into(), |i| flat[i].title.clone()))
        .collect()
}

/// The Slip as one long file, no hints: the first track from the file's start, the release's lengths, each track's
/// fingerprint, the release picked automatically and all ten tracks matched in order.
#[test]
fn proof_the_slip_as_one_long_file() {
    let (path, analysis, bounds) = album();
    let l = live("slip-long-file");
    let found = identify::long_file(
        &l.services,
        path,
        analysis,
        &Hints::default(),
        Silence {
            threshold_db: -50,
            min_ms: 1500,
        },
        Levels::default(),
        &mut |_, _, _| {},
    )
    .unwrap();
    l.server.finish();
    let id = &found.identified;
    let best = &id.candidates[0];
    eprintln!(
        "first track at {:?} s; {} candidates: {:?}",
        found.first_track_s,
        id.candidates.len(),
        id.candidates
            .iter()
            .map(|c| (c.release.title.as_str(), c.score, c.versions.len()))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        (best.release.artist.as_str(), best.release.title.as_str()),
        ("Nine Inch Nails", "The Slip")
    );
    assert_eq!(
        id.picked.as_deref(),
        Some(best.release.id.as_str()),
        "picked above 85 with a lead"
    );
    assert_eq!(found.split_points.len(), 9);
    for (p, b) in found.split_points.iter().zip(bounds) {
        assert!(
            p.at_ms.abs_diff(*b) <= 2_500,
            "split point {} vs boundary {b}",
            p.at_ms
        );
    }
    assert_eq!(id.unmatched(), 0, "{:?}", id.tracks);
    assert!(
        id.tracks
            .iter()
            .enumerate()
            .all(|(i, t)| t.track == Some(i)),
        "{:?}",
        titles(id)
    );
}

/// The Slip's ten tracks and two of Brad Sucks' as one batch: two groups, each identified as its album, each track
/// matched to its own number.
#[test]
fn proof_a_batch_of_two_albums() {
    let mut paths: Vec<PathBuf> = SLIP.iter().map(|t| slip(t)).collect();
    paths.extend(BRAD.iter().map(|t| brad(t)));
    let files: Vec<(&Path, u64, Option<u32>)> = paths
        .iter()
        .map(|p| (p.as_path(), probe_path(p).unwrap().length_ms, None))
        .collect();
    let l = live("batch");
    let segments = look_up_tracks(&l.services, &files, &mut |_, _, _| {}).unwrap();
    let tags: Vec<TrackFile> = (0..files.len())
        .map(|i| TrackFile {
            folder: if i < 10 { "slip".into() } else { "brad".into() },
            ..TrackFile::default()
        })
        .collect();
    let groups = group(&tags, &segments);
    let mut found = Vec::new();
    for g in &groups {
        let segs: Vec<Segment> = g.files.iter().map(|&i| segments[i].clone()).collect();
        found.push(
            identify::identify(
                &l.services,
                &segs,
                &Hints::default(),
                Order::AnyOrder,
                false,
                &[],
                Levels::default(),
            )
            .unwrap(),
        );
    }
    l.server.finish();
    assert_eq!(
        groups.iter().map(|g| g.files.clone()).collect::<Vec<_>>(),
        vec![(0..10).collect::<Vec<_>>(), vec![10, 11]]
    );
    for f in &found {
        eprintln!(
            "{:?}",
            f.candidates
                .iter()
                .map(|c| (c.release.title.as_str(), c.score, c.versions.len()))
                .collect::<Vec<_>>()
        );
    }
    let slip = &found[0];
    assert_eq!(slip.candidates[0].release.title, "The Slip");
    assert!(slip.picked.is_some());
    assert_eq!(slip.unmatched(), 0);
    assert!(
        slip.tracks
            .iter()
            .enumerate()
            .all(|(i, t)| t.track == Some(i)),
        "{:?}",
        titles(slip)
    );
    let brad = &found[1];
    assert_eq!(brad.candidates[0].release.title, "Out of It");
    assert_eq!(brad.unmatched(), 0);
    assert_eq!(titles(brad), vec!["Bad Sign", "Total Breakdown"]);
}

/// The proof's other four albums (proof/toc.py), with no audio: the lengths MusicBrainz holds for one of their
/// releases, each moved by up to 3 s, the artist and album as hints, the TOC lookup. The right album comes first
/// and every track matches by length.
#[test]
fn proof_four_albums_by_their_lengths_and_names() {
    let l = live("four-albums");
    let mut results = Vec::new();
    for (artist, title) in [
        ("Radiohead", "OK Computer"),
        ("Daft Punk", "Discovery"),
        ("Brad Sucks", "Out of It"),
        ("Nine Inch Nails", "Ghosts I-IV"),
    ] {
        let search = l.services.search(Some(artist), Some(title)).unwrap();
        // As proof/toc.py: the first official release on one medium with every length known.
        let (group, lengths) = search
            .iter()
            .filter(|r| r.status.as_deref() == Some("Official"))
            .find_map(|r| {
                let full = l.services.release(&r.id).ok()?;
                let lens: Vec<u64> = full
                    .media
                    .first()?
                    .tracks
                    .iter()
                    .map(|t| t.length_ms.unwrap_or(0))
                    .collect();
                (full.media.len() == 1 && lens.iter().all(|&x| x > 0))
                    .then(|| (full.release_group.id.clone(), lens))
            })
            .expect(title);
        let moved = [2_000i64, -3_000, 1_000, 3_000, -2_000, 0, -1_000];
        let segments: Vec<Segment> = lengths
            .iter()
            .enumerate()
            .map(|(i, &ms)| Segment {
                length_ms: (ms as i64 + moved[i % moved.len()]) as u64,
                ..Segment::default()
            })
            .collect();
        let hints = Hints {
            artist: Some(Guess {
                text: artist.into(),
                confidence: 80,
            }),
            album: Some(Guess {
                text: title.into(),
                confidence: 80,
            }),
            ..Hints::default()
        };
        let found = identify::identify(
            &l.services,
            &segments,
            &hints,
            Order::InOrder,
            true,
            &[],
            Levels::default(),
        )
        .unwrap();
        eprintln!(
            "{title}: {:?}",
            found
                .candidates
                .iter()
                .map(|c| (c.release.title.as_str(), c.score, c.versions.len()))
                .collect::<Vec<_>>()
        );
        results.push((title, group, found));
    }
    // Saved before checking, so a live run that fails keeps what it recorded.
    l.server.finish();
    for (title, group, found) in results {
        assert_eq!(
            found.candidates[0].release.release_group_id, group,
            "{title}"
        );
        assert_eq!(found.unmatched(), 0, "{title}");
        assert!(
            found
                .tracks
                .iter()
                .enumerate()
                .all(|(i, t)| t.track == Some(i)),
            "{title}"
        );
    }
}

#[test]
fn numbered_album_folders_stay_separate_from_loose_or_conflicting_songs() {
    let mut files = Vec::new();
    for (folder, numbers) in [
        ("Band A/Album", vec![1, 2]),
        ("Band B/Album", vec![1, 2]),
        ("Canciones sueltas", vec![1, 2]),
        ("Misc", vec![1, 1]),
        ("Gaps", vec![1, 3]),
        ("Other", vec![1, 2]),
    ] {
        for number in numbers {
            files.push(TrackFile {
                folder: folder.into(),
                number: Some(number),
                album: None,
            });
        }
    }
    let mut segments = vec![Segment::default(); files.len()];
    segments[10] = seg(210, answer("a", 0.9, &[("g1", "r1", 2)], "Album"));
    segments[11] = seg(220, answer("b", 0.9, &[("g2", "r2", 2)], "Album"));
    let groups = group(&files, &segments);
    assert_eq!(groups.len(), 10);
    assert_eq!(groups[0].files, [0, 1]);
    assert_eq!(groups[1].files, [2, 3]);
    assert!(groups[2..].iter().all(|g| g.files.len() == 1));
}
