//! The runner on made-up audio (tones between silences, as WAV) and answers from memory: the states, waiting for
//! the user while the rest go on, pause, resume and cancel, retrying without network, surviving a restart, a write
//! cut off by a kill, Undo (also after one cut off midway, and refused when the audio changed), Change Release,
//! Tracklist only and Move to Album.

use std::sync::atomic::{AtomicU32, Ordering};

use super::write::{save_journal, Journal};
use super::*;
use crate::acoustid::{self, AcoustIdError, Match, Recording};
use crate::model::{
    AddWay, AddedWhat, AudioFile, CoverEdit, FieldEdit, IdsEdit, ManualDraft, ManualRow, RowSource,
};
use crate::musicbrainz as mb;
use crate::net::NetError;
use crate::tags;

const RATE: u32 = 11_025;

/// A mono 16-bit WAV of `parts`: (tone in Hz or 0 for silence, seconds).
fn wav(path: &Path, parts: &[(f32, f32)]) {
    let mut samples: Vec<i16> = Vec::new();
    for &(hz, secs) in parts {
        let n = (secs * RATE as f32) as usize;
        for i in 0..n {
            let t = i as f32 / RATE as f32;
            let v = if hz == 0.0 {
                0.0
            } else {
                (t * hz * std::f32::consts::TAU).sin() * 0.5 + (t * hz * 2.7).sin() * 0.2
            };
            samples.push((v * 32767.0) as i16);
        }
    }
    let data = samples.len() as u32 * 2;
    let mut b = Vec::new();
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        b.extend_from_slice(&s.to_le_bytes());
    }
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, b).unwrap();
}

fn mb_release(id: &str, group: &str, title: &str, tracks: &[(&str, &str, u64)]) -> mb::Release {
    mb::Release {
        id: id.into(),
        title: title.into(),
        artist: "Band".into(),
        artists: vec![],
        release_group: mb::ReleaseGroup {
            id: group.into(),
            title: Some(title.into()),
            kind: Some("Album".into()),
            secondary_kinds: vec![],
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
            format: Some("Digital Media".into()),
            title: None,
            track_count: tracks.len() as u32,
            tracks: tracks
                .iter()
                .enumerate()
                .map(|(i, (rec, name, secs))| mb::Track {
                    id: format!("t-{rec}-{id}"),
                    recording_id: (*rec).into(),
                    position: i as u32 + 1,
                    number: (i + 1).to_string(),
                    title: (*name).into(),
                    artist: "Band".into(),
                    artists: vec![],
                    length_ms: Some(secs * 1000),
                    isrcs: vec![],
                })
                .collect(),
        }],
        genres: vec![],
        tags: vec![],
        has_front_cover: Some(false),
        score: None,
    }
}

/// AcoustID's answer: each recording on its release (group, release, track count).
fn answer(recs: &[(&str, &str, &str, u32)]) -> Vec<Match> {
    vec![Match {
        id: format!("a-{}", recs[0].0),
        score: 0.9,
        recordings: recs
            .iter()
            .map(|(rec, group, rel, n)| Recording {
                id: (*rec).into(),
                title: Some(format!("Song {rec}")),
                duration_ms: None,
                artists: vec![],
                release_groups: vec![acoustid::ReleaseGroup {
                    id: (*group).into(),
                    title: Some(format!("Album {group}")),
                    kind: Some("Album".into()),
                    secondary_kinds: vec![],
                    artists: vec![],
                    releases: vec![acoustid::Release {
                        id: (*rel).into(),
                        country: None,
                        year: None,
                        track_count: Some(*n),
                        medium_count: Some(1),
                    }],
                }],
            })
            .collect(),
    }]
}

const R1: &str = "11111111-1111-1111-1111-111111111111";
const R2: &str = "22222222-2222-2222-2222-222222222222";
const R3: &str = "33333333-3333-3333-3333-333333333333";

/// Lookups from memory: anything of 60 s or more (a long file's first track) and of 15–28 s is on album one
/// (R1, and its reissue R2); 29–40 s is on album three (R3). `offline` lookups fail first for want of network.
struct Fake {
    covers: bool,
    releases: Vec<mb::Release>,
    offline: AtomicU32,
    lookups: AtomicU32,
    release_offline: AtomicU32,
    /// LRCLIB's answer, and how many times it was asked.
    lyrics: Mutex<crate::lyrics::Outcome>,
    lyrics_asked: AtomicU32,
    /// Lyrics lookups left to fail for want of network.
    lyrics_offline: AtomicU32,
    /// With lyrics_offline: LRCLIB answers 500 instead of there being no network.
    lyrics_500: std::sync::atomic::AtomicBool,
}

impl Fake {
    fn new() -> Fake {
        let one = [("a", "Alpha", 21), ("b", "Beta", 25), ("c", "Gamma", 21)];
        Fake {
            covers: false,
            releases: vec![
                mb_release(R1, "g1", "Album One", &one),
                mb_release(
                    R2,
                    "g1",
                    "Album One (Reissue)",
                    &[
                        ("a", "Alpha (2)", 21),
                        ("b", "Beta (2)", 25),
                        ("c", "Gamma (2)", 21),
                    ],
                ),
                mb_release(R3, "g3", "Album Three", &[("x", "Ex", 33)]),
            ],
            offline: AtomicU32::new(0),
            lookups: AtomicU32::new(0),
            release_offline: AtomicU32::new(0),
            lyrics: Mutex::new(crate::lyrics::Outcome::NotFound),
            lyrics_asked: AtomicU32::new(0),
            lyrics_offline: AtomicU32::new(0),
            lyrics_500: std::sync::atomic::AtomicBool::new(false),
        }
    }
}

impl Lookups for Fake {
    fn acoustid(&self, _: &str, duration_s: u32) -> Result<Vec<Match>, IdentifyError> {
        self.lookups.fetch_add(1, Ordering::SeqCst);
        let left = self.offline.load(Ordering::SeqCst);
        if left > 0 {
            self.offline.store(left - 1, Ordering::SeqCst);
            return Err(IdentifyError::AcoustId(AcoustIdError::Net(
                NetError::Offline,
            )));
        }
        Ok(match duration_s {
            15..=28 | 60.. => answer(&[("a", "g1", R1, 3), ("b", "g1", R1, 3), ("c", "g1", R1, 3)]),
            29..=40 => answer(&[("x", "g3", R3, 1)]),
            _ => vec![],
        })
    }
    fn release(&self, id: &str) -> Result<mb::Release, IdentifyError> {
        if self.release_offline.swap(0, Ordering::SeqCst) != 0 {
            return Err(IdentifyError::MusicBrainz(mb::MusicBrainzError::Net(
                NetError::Offline,
            )));
        }
        self.releases
            .iter()
            .find(|r| r.id == id)
            .cloned()
            .ok_or_else(|| {
                IdentifyError::MusicBrainz(mb::MusicBrainzError::NotFound { id: id.into() })
            })
    }
    fn search(&self, _: Option<&str>, _: Option<&str>) -> Result<Vec<mb::Release>, IdentifyError> {
        Ok(vec![])
    }
    fn toc_lookup(&self, _: &[u64]) -> Result<Vec<mb::Release>, IdentifyError> {
        Ok(vec![])
    }
}

// Two one-pixel PNGs stand in for different Cover Art Archive responses.
const DARK:&[u8]=b"\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\x00\x00\x01\x00\x00\x00\x01\x08\x00\x00\x00\x00\x3a\x7e\x9b\x55\x00\x00\x00\x0a\x49\x44\x41\x54\x78\x9c\x63\x10\x01\x00\x00\x16\x00\x15\x6e\x6e\x78\x2e\x00\x00\x00\x00\x49\x45\x4e\x44\xae\x42\x60\x82";
const LIGHT:&[u8]=b"\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\x00\x00\x01\x00\x00\x00\x01\x08\x00\x00\x00\x00\x3a\x7e\x9b\x55\x00\x00\x00\x0a\x49\x44\x41\x54\x78\x9c\x63\x78\x08\x00\x00\xe3\x00\xe2\x61\xee\xfd\xe0\x00\x00\x00\x00\x49\x45\x4e\x44\xae\x42\x60\x82";
impl Outside for Fake {
    fn lyrics(
        &self,
        _: &crate::lyrics::Query,
    ) -> Result<crate::lyrics::Outcome, crate::lyrics::LyricsError> {
        self.lyrics_asked.fetch_add(1, Ordering::SeqCst);
        if self.lyrics_offline.load(Ordering::SeqCst) > 0 {
            self.lyrics_offline.fetch_sub(1, Ordering::SeqCst);
            if self.lyrics_500.load(Ordering::SeqCst) {
                return Err(crate::lyrics::LyricsError::Net(NetError::Status {
                    status: 500,
                }));
            }
            return Err(crate::lyrics::LyricsError::Net(NetError::Offline));
        }
        Ok(self.lyrics.lock().unwrap().clone())
    }
    fn front_cover(&self, _: &str, size: CoverSize) -> Result<Option<Vec<u8>>, IdentifyError> {
        Ok(self.covers.then(|| {
            if size == CoverSize::Px250 {
                DARK.to_vec()
            } else {
                LIGHT.to_vec()
            }
        }))
    }
}

#[test]
#[cfg(not(target_os = "android"))]
fn changing_cover_size_after_lookup_writes_the_reviewed_size() {
    let mut env = Env::new("cover-resize");
    Arc::get_mut(&mut env.fake).unwrap().covers = true;
    let r = env.runner();
    let a = env.track("a", 300., 21.);
    let mut settings = r.settings();
    settings.save_cover_jpg = true;
    settings.cover_size = CoverSize::Px250;
    r.set_settings(settings.clone()).unwrap();
    let id = r.add(&[tracks_item(std::slice::from_ref(&a))]).unwrap()[0];
    idle(&r);
    r.bind_input(r.job(id).unwrap().files[0].id, &a).unwrap();
    assert_eq!(
        r.lock().work(id).cover.as_ref().unwrap().1,
        CoverSize::Px250
    );
    settings.cover_size = CoverSize::Px1200;
    r.set_settings(settings).unwrap();
    r.write_verified(id, false).unwrap();
    let image = files_in(&env.out())
        .into_iter()
        .find(|p| p.ends_with("cover.png"))
        .unwrap();
    assert_eq!(std::fs::read(image).unwrap(), LIGHT);
}

/// B231: a desktop folder that takes the songs but refuses the cover image beside them fails the write; the
/// picture never goes to Documents without asking.
#[test]
#[cfg(not(target_os = "android"))]
fn desktop_refused_cover_stays_out_of_documents() {
    let mut env = Env::new("desktop-refused-cover");
    Arc::get_mut(&mut env.fake).unwrap().covers = true;
    let r = env.runner();
    let a = env.track("a", 300., 21.);
    let mut settings = r.settings();
    settings.save_cover_jpg = true;
    r.set_settings(settings).unwrap();
    let id = r.add(&[tracks_item(std::slice::from_ref(&a))]).unwrap()[0];
    idle(&r);
    r.bind_input(r.job(id).unwrap().files[0].id, &a).unwrap();
    let music = env.out().join("Music");
    *write::REFUSE_COVERS_IN.lock().unwrap() = Some(music.clone());
    let result = r.write_verified(id, false);
    *write::REFUSE_COVERS_IN.lock().unwrap() = None;
    assert!(result.is_err(), "{result:?}");
    assert!(!env.out().join("Documents").exists());
    r.write_verified(id, false).unwrap();
    let out = files_in(&music);
    assert!(out.iter().any(|p| p.ends_with("cover.png")), "{out:?}");
    assert!(!env.out().join("Documents").exists());
}

#[cfg(all(unix, not(target_os = "android")))]
#[test]
fn desktop_retry_keeps_tracklist_in_the_chosen_folder() {
    use std::os::unix::fs::PermissionsExt;
    let env = Env::new("desktop-blocked");
    let r = env.runner();
    let long = env.long_file();
    let id = r.add(&[long_item(&long)]).unwrap()[0];
    r.set_tracklist_only(id, true).unwrap();
    idle(&r);
    r.bind_input(r.job(id).unwrap().files[0].id, &long).unwrap();
    let music = env.out().join("Music");
    std::fs::create_dir_all(&music).unwrap();
    std::fs::set_permissions(&music, std::fs::Permissions::from_mode(0o555)).unwrap();
    let result = r.write_verified(id, false);
    std::fs::set_permissions(&music, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(result.is_err());
    assert!(!env.out().join("Documents").exists());
    r.write_verified(id, false).unwrap();
    assert!(music.join("long tracklist.txt").is_file());
    let mut settings = r.settings();
    settings.output_folder = ".".into();
    r.set_settings(settings).unwrap();
    r.undo(id).unwrap();
    assert!(music.is_dir());
    assert!(!music.join("long tracklist.txt").exists());
}

struct Env {
    dir: PathBuf,
    fake: Arc<Fake>,
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Env {
    fn new(name: &str) -> Env {
        let dir = std::env::temp_dir().join(format!("hrx-jobs-unit-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Env {
            dir,
            fake: Arc::new(Fake::new()),
        }
    }

    fn config(&self) -> Config {
        Config {
            retry_after: Duration::ZERO,
            ..Config::new(self.dir.join("data"), self.dir.join("out"))
        }
    }

    fn runner(&self) -> Runner {
        Runner::open(self.config(), self.fake.clone()).unwrap()
    }

    fn out(&self) -> PathBuf {
        self.dir.join("out")
    }

    /// The long file: three tones of 20, 23 and 20 s between 2 s silences (67 s).
    fn long_file(&self) -> PathBuf {
        let p = self.dir.join("in/long.wav");
        wav(
            &p,
            &[
                (440.0, 20.0),
                (0.0, 2.0),
                (660.0, 23.0),
                (0.0, 2.0),
                (550.0, 20.0),
            ],
        );
        p
    }

    fn track(&self, name: &str, hz: f32, secs: f32) -> PathBuf {
        let p = self.dir.join(format!("in/{name}.wav"));
        wav(&p, &[(hz, secs)]);
        p
    }
}

fn audio(id: Id, path: &Path, kind: FileKind) -> AudioFile {
    AudioFile {
        id,
        uri: path.display().to_string(),
        name: path.file_name().unwrap().to_string_lossy().into_owned(),
        kind,
        length_ms: crate::audio::probe_path(path).unwrap().length_ms,
        hints: Hints::default(),
    }
}

fn long_item(path: &Path) -> AddedItem {
    let f = audio(900, path, FileKind::LongFile);
    AddedItem {
        id: 901,
        way: AddWay::SplitLongFile,
        label: f.name.clone(),
        what: AddedWhat::LongFile,
        length_ms: f.length_ms,
        hints: Hints::default(),
        files: vec![f],
    }
}

fn tracks_item(paths: &[PathBuf]) -> AddedItem {
    let files: Vec<AudioFile> = paths
        .iter()
        .enumerate()
        .map(|(i, p)| audio(800 + i as Id, p, FileKind::Track))
        .collect();
    AddedItem {
        id: 899,
        way: AddWay::TagTracks,
        label: "Tracks".into(),
        what: AddedWhat::Tracks {
            count: files.len() as u32,
        },
        length_ms: files.iter().map(|f| f.length_ms).sum(),
        hints: Hints::default(),
        files,
    }
}

fn idle(r: &Runner) {
    let mut n = 0;
    while r.run_next() {
        n += 1;
        assert!(n < 50, "the queue never settles");
    }
}

fn manual(r: &Runner) {
    let mut s = r.settings();
    s.auto_best_match = false;
    r.set_settings(s).unwrap();
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(files_in(&p));
            } else {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

fn state(r: &Runner, id: Id) -> JobState {
    r.job(id).unwrap().state
}

#[test]
fn a_job_waiting_for_a_pick_lets_the_next_go_on_then_splits_anyway() {
    let env = Env::new("pick");
    let r = env.runner();
    manual(&r);
    let long = env.long_file();
    let t = env.track("t1", 300.0, 21.0);
    let ids = r.add(&[long_item(&long), tracks_item(&[t])]).unwrap();
    assert_eq!(state(&r, ids[0]), JobState::Waiting);
    assert!(r.run_next());
    assert_eq!(
        state(&r, ids[0]),
        JobState::NeedsYourPick {
            reason: PickReason::Release { candidates: 1 }
        }
    );
    assert_eq!(r.notice().waiting_for_you, 1);
    assert_eq!(r.notice().left, 1);
    // The tracks go on while the long file waits.
    assert!(r.run_next());
    assert!(state(&r, ids[1]).waits_for_user());
    assert!(!r.run_next());

    let job = r.job(ids[0]).unwrap();
    assert_eq!(job.split_points.len(), 2, "{:?}", job.split_points);
    assert!(job.split_points[0].at_ms.abs_diff(21_000) < 1_500);
    r.use_release(ids[0], R1).unwrap();
    assert_eq!(state(&r, ids[0]), JobState::LookingUp);
    idle(&r);
    assert_eq!(state(&r, ids[0]), JobState::ReadyToWrite);
    assert_eq!(r.job(ids[0]).unwrap().title, "Album One");
    let parts = r.segments(ids[0]).unwrap();
    assert_eq!(
        parts.iter().map(|p| p.title.as_str()).collect::<Vec<_>>(),
        ["Alpha", "Beta", "Gamma"]
    );

    // A split point marked "Check": Split and Write Tags asks first.
    let mut points = r.job(ids[0]).unwrap().split_points;
    points[1].check = true;
    r.set_split_points(ids[0], points).unwrap();
    assert_eq!(
        state(&r, ids[0]),
        JobState::NeedsYourPick {
            reason: PickReason::SplitPoints { to_check: 1 }
        }
    );
    assert!(matches!(
        r.write(ids[0], false),
        Err(JobError::SplitPointsToCheck(1))
    ));
    let done = r.write(ids[0], true).unwrap();
    assert_eq!(done.files, 3);
    assert_eq!(
        Path::new(&done.folder),
        Path::new("Music/Band/Album One (2008)")
    );
    let written = files_in(&env.out());
    assert_eq!(written.len(), 3, "{written:?}");
    assert!(written[0].ends_with("Music/Band/Album One (2008)/01 Alpha.wav"));
    let v = tags::read(&written[1]).unwrap();
    assert_eq!(v.title.as_deref(), Some("Beta"));
    assert_eq!(v.mb_release_id.as_deref(), Some(R1));
    assert_eq!(v.acoustid_id.as_deref(), Some("a-a"));
    // Trimmed to the sound with 0.3 s each side: the middle tone is 23 s.
    let len = crate::audio::probe_path(&written[1]).unwrap().length_ms;
    assert!(len.abs_diff(23_600) < 150, "{len}");
    assert!(matches!(state(&r, ids[0]), JobState::Done { .. }));
}

#[test]
fn pause_resume_and_cancel_per_job_and_for_all() {
    let env = Env::new("pause");
    let r = env.runner();
    let a = env.track("a", 300.0, 21.0);
    let b = env.track("b", 350.0, 33.0);
    let ids = r.add(&[tracks_item(&[a]), tracks_item(&[b])]).unwrap();
    r.pause_job(ids[0]).unwrap();
    assert!(r.run_next());
    assert_eq!(state(&r, ids[0]), JobState::Waiting);
    assert!(!state(&r, ids[1]).eq(&JobState::Waiting));
    assert!(!r.run_next(), "the paused job waits");
    r.resume_job(ids[0]).unwrap();
    r.pause_all();
    assert!(!r.run_next());
    assert!(r.notice().paused);
    r.resume_all();
    assert!(r.run_next());
    assert_eq!(state(&r, ids[0]), JobState::ReadyToWrite);
    r.cancel_job(ids[1]).unwrap();
    assert_eq!(r.jobs().len(), 1);
    assert!(matches!(r.job(ids[1]), Err(JobError::NotFound(_))));
}

#[test]
fn manual_cuts_and_a_delayed_automatic_retry_cannot_overwrite_each_other() {
    for apply_first in [true, false] {
        let env = Env::new("manual-retry");
        env.fake.offline.store(1, Ordering::SeqCst);
        let r = env.runner();
        let id = r.add(&[long_item(&env.long_file())]).unwrap()[0];
        assert!(r.run_next());
        assert!(matches!(
            state(&r, id),
            JobState::Failed { retries: true, .. }
        ));
        let length = r.split_analysis(id).unwrap().length_ms();
        let draft = r.job(id).unwrap().split_points;
        assert!(draft.is_empty());
        // Hold the worker result just before finish takes the queue lock.
        let (running, gen, input) = r.shared.next().unwrap();
        assert_eq!(running, id);
        let result = pipeline::run(&*env.fake, input, &mut |_, _, _| {}).unwrap();
        assert!(!result.points.as_ref().unwrap().is_empty());
        let apply = || r.apply_manual_cuts(id, vec![], None, &draft, length);
        if apply_first {
            apply().unwrap();
            r.shared.finish(id, gen, Ok(result));
            idle(&r);
            assert!(r.job(id).unwrap().hand_points);
            assert_eq!(r.segments(id).unwrap().len(), 1);
        } else {
            r.shared.finish(id, gen, Ok(result));
            let current = r.job(id).unwrap();
            assert!(apply().is_err());
            assert_eq!(r.job(id).unwrap(), current);
        }
    }
}

#[test]
fn no_network_fails_with_waiting_to_retry_then_runs_again() {
    let env = Env::new("offline");
    env.fake.offline.store(1, Ordering::SeqCst);
    let r = env.runner();
    let a = env.track("a", 300.0, 21.0);
    let id = r.add(&[tracks_item(&[a])]).unwrap()[0];
    assert!(r.run_next());
    assert_eq!(
        state(&r, id),
        JobState::Failed {
            cause: "AcoustID: No network".into(),
            next_step: "Waiting to retry".into(),
            retries: true
        }
    );
    assert_eq!(state(&r, id).section(), QueueSection::Next);
    assert!(r.run_next());
    assert_eq!(state(&r, id), JobState::ReadyToWrite);
}

#[test]
fn jobs_survive_a_restart_and_run_again() {
    let env = Env::new("restart");
    let a = env.track("a", 300.0, 21.0);
    let long = env.long_file();
    let ids = {
        let r = env.runner();
        let ids = r.add(&[tracks_item(&[a]), long_item(&long)]).unwrap();
        assert!(r.run_next());
        assert_eq!(state(&r, ids[0]), JobState::ReadyToWrite);
        r.pause_job(ids[1]).unwrap();
        ids
    };
    let r = env.runner();
    assert_eq!(state(&r, ids[0]), JobState::LookingUp);
    assert!(r.job(ids[1]).unwrap().paused);
    assert!(r.run_next());
    assert!(!r.run_next());
    assert_eq!(state(&r, ids[0]), JobState::ReadyToWrite);
    r.resume_job(ids[1]).unwrap();
    idle(&r);
    assert_eq!(state(&r, ids[1]), JobState::ReadyToWrite);
    let w = r.write(ids[0], false).unwrap();
    assert_eq!(w.files, 1);
}

#[test]
fn a_write_cut_off_by_a_kill_is_put_back_at_the_next_start() {
    let env = Env::new("killed");
    let a = env.track("a", 300.0, 21.0);
    let half = env.out().join("Music/Band/Album One (2008)/01 Alpha.wav");
    let id = {
        let r = env.runner();
        let id = r.add(&[tracks_item(&[a])]).unwrap()[0];
        idle(&r);
        // As if the app were killed after the first file: the journal names it, the job shows Writing.
        let mut st = r.lock();
        let mut job = st.job(id).unwrap();
        job.state = JobState::Writing {
            progress: Progress { done: 1, total: 1 },
        };
        st.put(job).unwrap();
        drop(st);
        std::fs::create_dir_all(half.parent().unwrap()).unwrap();
        std::fs::write(&half, b"half").unwrap();
        let j = Journal {
            written: vec![half.display().to_string()],
            in_place: vec![],
        };
        save_journal(&env.dir.join("data"), id, &j).unwrap();
        outputs::save(
            &env.dir.join("data"),
            id,
            &[outputs::capture(&half).unwrap()],
        )
        .unwrap();
        id
    };
    let r = env.runner();
    assert!(!half.exists());
    assert!(
        env.out().join("Music/Band").is_dir(),
        "the journal never established ownership of this folder"
    );
    assert!(r.lock().store.trash().is_empty());
    assert_eq!(state(&r, id), JobState::Waiting);
    idle(&r);
    assert_eq!(r.write(id, false).unwrap().files, 1);
}

#[test]
fn undo_after_one_cut_off_midway_removes_only_what_is_left() {
    let env = Env::new("undo-half");
    let r = env.runner();
    let a = env.track("a", 300.0, 21.0);
    let b = env.track("b", 320.0, 25.0);
    let id = r.add(&[tracks_item(&[a, b])]).unwrap()[0];
    idle(&r);
    let w = r.write(id, false).unwrap();
    assert_eq!(w.files, 2);
    let written = files_in(&env.out());
    assert_eq!(written.len(), 2);
    // The earlier Undo removed the first file and was killed.
    std::fs::remove_file(&written[0]).unwrap();
    r.undo(w.history_id).unwrap();
    assert!(files_in(&env.out()).is_empty());
    assert!(r.lock().store.trash().is_empty());
    assert!(r.history()[0].undone_ms.is_some());
    assert!(r.job(w.history_id).is_ok());
    assert!(r
        .sections()
        .iter()
        .all(|(_, jobs)| jobs.iter().all(|job| job.id != w.history_id)));
    assert!(matches!(r.undo(w.history_id), Err(JobError::Invalid(_))));
}

#[test]
fn undo_in_place_refuses_when_a_file_s_audio_changed() {
    let env = Env::new("undo-changed");
    let r = env.runner();
    let mut s = r.settings();
    s.tag_in_place = true;
    r.set_settings(s).unwrap();
    let a = env.track("a", 300.0, 21.0);
    let b = env.track("b", 320.0, 25.0);
    let before_a = std::fs::read(&a).unwrap();
    let id = r.add(&[tracks_item(&[a.clone(), b.clone()])]).unwrap()[0];
    idle(&r);
    let w = r.write(id, false).unwrap();
    assert_eq!(tags::read(&a).unwrap().title.as_deref(), Some("Alpha"));
    // Change b's audio: the last sample.
    let mut bytes = std::fs::read(&b).unwrap();
    let tagged_b = tags::read(&b).unwrap();
    let audio_end = 44 + (25 * RATE as usize * 2);
    bytes[audio_end - 1] ^= 0x7f;
    std::fs::write(&b, &bytes).unwrap();
    assert!(r.undo(w.history_id).is_err());
    assert_eq!(
        tags::read(&a).unwrap().title.as_deref(),
        Some("Alpha"),
        "a is left as it was"
    );
    assert_eq!(tags::read(&b).unwrap(), tagged_b);
    assert!(r.history()[0].undone_ms.is_none());
    // Put b's audio back: now Undo works, byte for byte.
    bytes[audio_end - 1] ^= 0x7f;
    std::fs::write(&b, &bytes).unwrap();
    r.undo(w.history_id).unwrap();
    assert_eq!(std::fs::read(&a).unwrap(), before_a);
}

#[test]
fn change_release_undoes_the_write_and_tags_from_the_new_pick() {
    let env = Env::new("change");
    let r = env.runner();
    let a = env.track("a", 300.0, 21.0);
    let b = env.track("b", 320.0, 25.0);
    let id = r.add(&[tracks_item(&[a, b])]).unwrap()[0];
    idle(&r);
    let w = r.write(id, false).unwrap();
    let new = r.change_release(w.history_id).unwrap();
    assert_ne!(new, id);
    assert!(files_in(&env.out()).is_empty());
    assert!(matches!(
        state(&r, new),
        JobState::NeedsYourPick {
            reason: PickReason::Release { .. }
        }
    ));
    assert!(!r.candidates(new).unwrap().candidates.is_empty());
    r.use_release(new, R2).unwrap();
    idle(&r);
    assert_eq!(state(&r, new), JobState::ReadyToWrite);
    let w2 = r.write(new, false).unwrap();
    assert_eq!(w2.history_id, new);
    let titles: Vec<String> = files_in(&env.out())
        .iter()
        .map(|p| tags::read(p).unwrap().title.unwrap())
        .collect();
    assert_eq!(titles, ["Alpha (2)", "Beta (2)"]);
    assert_eq!(r.history().len(), 2);
}

#[test]
fn tracklist_only_writes_the_tracklist_and_no_tracks() {
    let env = Env::new("tracklist");
    let r = env.runner();
    let long = env.long_file();
    let id = r.add(&[long_item(&long)]).unwrap()[0];
    r.set_tracklist_only(id, true).unwrap();
    idle(&r);
    assert_eq!(state(&r, id), JobState::ReadyToWrite);
    let text = r.export_tracklist(id).unwrap();
    assert_eq!(text.lines().count(), 3, "{text}");
    assert!(text.starts_with("00:00 Band – Alpha\n"), "{text}");
    assert!(r.export_cue(id).unwrap().contains("TITLE \"Beta\""));
    let w = r.write(id, false).unwrap();
    let out = files_in(&env.out());
    assert_eq!(out.len(), 1);
    assert!(out[0].ends_with("Music/long tracklist.txt"));
    assert_eq!(std::fs::read_to_string(&out[0]).unwrap(), text);
    assert_eq!(r.history()[0].what, Done::TracklistOnly { lines: 3 });
    r.undo(w.history_id).unwrap();
    assert!(files_in(&env.out()).is_empty());
}

/// A written long file's cue sheet keeps its matched titles after a restart, though the lookups are gone (bugs.md,
/// found by R20).
#[test]
fn a_written_jobs_cue_sheet_keeps_its_titles_after_a_restart() {
    let env = Env::new("cue-restart");
    let id = {
        let r = env.runner();
        let id = r.add(&[long_item(&env.long_file())]).unwrap()[0];
        r.set_tracklist_only(id, true).unwrap();
        idle(&r);
        let before = r.export_cue(id).unwrap();
        assert!(before.contains("TITLE \"Beta\""), "{before}");
        r.write(id, false).unwrap();
        assert_eq!(r.export_cue(id).unwrap(), before);
        id
    };
    let r = env.runner();
    let after = r.export_cue(id).unwrap();
    assert!(after.contains("TITLE \"Beta\""), "{after}");
}

/// Android refuses a .txt in its Music folder (EPERM; a read-only Music stands in for it here): the tracklist goes to
/// the same place under Documents, History says so, and Undo takes it back (bugs.md, found by R20).
#[cfg(unix)]
#[test]
fn a_tracklist_the_music_folder_refuses_goes_to_documents() {
    use std::os::unix::fs::PermissionsExt;
    let env = Env::new("tracklist-refused");
    let r = env.runner();
    let long = env.long_file();
    let id = r.add(&[long_item(&long)]).unwrap()[0];
    r.set_tracklist_only(id, true).unwrap();
    idle(&r);
    let music = env.out().join("Music");
    std::fs::create_dir_all(&music).unwrap();
    std::fs::set_permissions(&music, std::fs::Permissions::from_mode(0o555)).unwrap();
    let w = r.write(id, false);
    std::fs::set_permissions(&music, std::fs::Permissions::from_mode(0o755)).unwrap();
    let w = w.unwrap();
    let out = files_in(&env.out());
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(out[0].ends_with("Documents/long tracklist.txt"), "{out:?}");
    assert_eq!(r.history()[0].folder, "Documents");
    r.undo(w.history_id).unwrap();
    assert!(files_in(&env.out()).is_empty());
}

#[test]
fn a_refused_file_goes_to_the_same_place_under_documents() {
    let base = Path::new("/storage/emulated/0");
    assert_eq!(
        write::in_documents(&base.join("Music/Band/Album/cover.jpg"), base),
        Some(base.join("Documents/Band/Album/cover.jpg"))
    );
    assert_eq!(
        write::in_documents(&base.join("Documents/a.txt"), base),
        None
    );
    assert_eq!(
        write::in_documents(Path::new("/elsewhere/a.txt"), base),
        None
    );
}

#[test]
#[cfg(not(target_os = "android"))]
fn removing_a_batch_after_grouping_keeps_the_other_albums_inputs() {
    let env = Env::new("batch-remove");
    let r = env.runner();
    let mut item = tracks_item(&[
        env.track("a", 300., 21.),
        env.track("x", 400., 33.),
        env.track("b", 320., 25.),
    ]);
    item.way = AddWay::Batch;
    for file in &item.files {
        r.bind_input(file.id, &path_of(&file.uri)).unwrap();
    }
    let batch = r.add(&[item]).unwrap()[0];
    idle(&r);
    assert_eq!(r.jobs().len(), 2);
    let removed = r.job(batch).unwrap().files;
    let proof =
        |file: &AudioFile| outputs::load_input(&env.config().root, file.id, &path_of(&file.uri));
    assert!(removed.iter().all(|f| proof(f).is_ok()));
    r.cancel_job(batch).unwrap();
    assert!(removed.iter().all(|f| proof(f).is_err()));
    let other = r.jobs().pop().unwrap();
    assert_eq!(other.title, "Album Three");
    r.write_verified(other.id, false).unwrap();
}

#[test]
fn mixed_import_uses_each_albums_own_hints() {
    let env = Env::new("batch-hints");
    let r = env.runner();
    let mut item = tracks_item(&[
        env.track("a", 300., 21.),
        env.track("x", 400., 33.),
        env.track("b", 320., 25.),
    ]);
    item.files
        .insert(0, audio(950, &env.long_file(), FileKind::LongFile));
    item.way = AddWay::Batch;
    for (f, title) in item
        .files
        .iter_mut()
        .zip(["Mix", "Album One", "Album Three", "Album One"])
    {
        f.hints.album = Some(crate::model::Guess {
            text: title.into(),
            confidence: 90,
        });
        f.hints.artist = Some(crate::model::Guess {
            text: format!("Artist of {title}"),
            confidence: 80,
        });
    }
    item.hints = item.files[0].hints.clone();
    r.add(&[item]).unwrap();
    idle(&r);
    let jobs = r.jobs();
    assert_eq!(jobs.len(), 3);
    for job in &jobs {
        assert_eq!(job.hints, job.files[0].hints);
    }
}

#[test]
fn a_batch_splits_into_one_job_per_album_and_a_file_can_move() {
    let env = Env::new("batch");
    let r = env.runner();
    let a = env.track("a", 300.0, 21.0);
    let x = env.track("x", 400.0, 33.0);
    let b = env.track("b", 320.0, 25.0);
    let long = env.long_file();
    let mut item = tracks_item(&[a, x, b]);
    item.files.push(audio(950, &long, FileKind::LongFile));
    item.way = AddWay::Batch;
    let ids = r.add(&[item]).unwrap();
    assert_eq!(ids.len(), 2, "the long file and the tracks");
    idle(&r);
    let jobs = r.jobs();
    assert_eq!(
        jobs.len(),
        3,
        "{:?}",
        jobs.iter().map(|j| &j.title).collect::<Vec<_>>()
    );
    let tracks: Vec<&Job> = jobs
        .iter()
        .filter(|j| j.kind == JobKind::TagTracks)
        .collect();
    assert_eq!(tracks[0].title, "Album One");
    assert_eq!(tracks[0].files.len(), 2);
    assert_eq!(tracks[1].title, "Album Three");
    assert_eq!(tracks[1].files[0].id, 801);
    // Move to Album…: x joins album one; its own job goes.
    let into = r.move_to_album(801, Some(tracks[0].id)).unwrap();
    assert_eq!(into, tracks[0].id);
    assert_eq!(r.jobs().len(), 2);
    idle(&r);
    let job = r.job(into).unwrap();
    assert_eq!(job.files.len(), 3);
    // Two albums' tracks in one job: no best match stands out, the user picks.
    assert_eq!(
        job.state,
        JobState::NeedsYourPick {
            reason: PickReason::Release { candidates: 2 }
        }
    );
    r.use_release(into, R1).unwrap();
    idle(&r);
    let job = r.job(into).unwrap();
    assert_eq!(
        job.state,
        JobState::NeedsYourPick {
            reason: PickReason::Unmatched { tracks: 1 }
        }
    );
    r.match_to_track(into, 2, None).unwrap();
    // Unmatched it stays; written all the same, keeping its own name.
    let w = r.write(into, false).unwrap();
    assert_eq!(w.files, 3);
}

#[test]
fn events_reach_the_listener() {
    let env = Env::new("events");
    let r = env.runner();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let s = seen.clone();
    r.set_listener(Some(Arc::new(move |e| s.lock().unwrap().push(e))));
    let a = env.track("a", 300.0, 21.0);
    let id = r.add(&[tracks_item(&[a])]).unwrap()[0];
    r.start();
    let t = Instant::now();
    while state(&r, id) != JobState::ReadyToWrite {
        assert!(t.elapsed() < Duration::from_secs(30), "{:?}", state(&r, id));
        std::thread::sleep(Duration::from_millis(20));
    }
    r.stop();
    let seen = seen.lock().unwrap();
    assert!(seen.contains(&Event::Queue));
    assert!(seen.contains(&Event::Job(id)));
}

/// The Reviewer's case: a check box ticked while the worker matches the tracks to a newly picked release must not
/// settle the job on the old matches, and Match to Track waits until the lookup is done.
#[test]
fn edits_during_a_running_stage_wait_for_its_end() {
    let env = Env::new("busy");
    let r = env.runner();
    let long = env.long_file();
    let id = r.add(&[long_item(&long)]).unwrap()[0];
    idle(&r);
    assert_eq!(state(&r, id), JobState::ReadyToWrite);
    r.use_release(id, R2).unwrap();
    // The worker takes the stage…
    let (sid, gen, input) = r.shared.next().unwrap();
    assert_eq!(sid, id);
    // …and meanwhile the user ticks a split point and tries to match a track.
    let mut points = r.job(id).unwrap().split_points;
    points[0].check = true;
    r.set_split_points(id, points).unwrap();
    assert_eq!(
        state(&r, id),
        JobState::LookingUp,
        "not settled on stale matches"
    );
    assert!(matches!(
        r.match_to_track(id, 0, Some(1)),
        Err(JobError::Invalid(_))
    ));
    assert!(matches!(r.write(id, true), Err(JobError::Invalid(_))));
    let out = pipeline::run(&*env.fake, input, &mut |_, _, _| {});
    r.shared.finish(sid, gen, out);
    assert_eq!(
        state(&r, id),
        JobState::NeedsYourPick {
            reason: PickReason::SplitPoints { to_check: 1 }
        }
    );
    assert_eq!(r.segments(id).unwrap()[0].title, "Alpha (2)");
    r.write(id, true).unwrap();
    let t = tags::read(&files_in(&env.out())[0]).unwrap();
    assert_eq!(t.title.as_deref(), Some("Alpha (2)"));
}

/// Move to Album into a finished job is refused and changes nothing: every file is still written.
#[test]
fn a_refused_move_to_album_changes_nothing() {
    let env = Env::new("move-refused");
    let r = env.runner();
    let a = env.track("x", 400.0, 33.0);
    let b = env.track("b", 320.0, 25.0);
    let c = env.track("c", 330.0, 21.0);
    let mut second = tracks_item(&[b, c]);
    for (n, f) in second.files.iter_mut().enumerate() {
        f.id = 850 + n as Id;
    }
    let ids = r.add(&[tracks_item(&[a]), second]).unwrap();
    idle(&r);
    r.write(ids[0], false).unwrap();
    let file = r.job(ids[1]).unwrap().files[0].id;
    assert!(matches!(
        r.move_to_album(file, Some(ids[0])),
        Err(JobError::Invalid(_))
    ));
    assert!(matches!(
        r.move_to_album(file, Some(9_999)),
        Err(JobError::NotFound(_))
    ));
    assert_eq!(r.job(ids[1]).unwrap().files.len(), 2);
    assert_eq!(r.write(ids[1], false).unwrap().files, 2);
}

/// When the History entry can't be saved, the write is put back: no journal, no files, the job Failed.
#[test]
fn a_history_that_cannot_be_saved_puts_the_write_back() {
    let env = Env::new("no-history");
    let r = env.runner();
    let a = env.track("a", 300.0, 21.0);
    let id = r.add(&[tracks_item(&[a])]).unwrap()[0];
    idle(&r);
    // history.json can't be replaced while a folder has its name.
    std::fs::create_dir_all(env.dir.join("data/data/history.json/x")).unwrap();
    assert!(r.write(id, false).is_err());
    assert!(
        files_in(&env.out()).is_empty(),
        "{:?}",
        files_in(&env.out())
    );
    assert!(write::left_journals(&env.dir.join("data")).is_empty());
    assert!(matches!(
        state(&r, id),
        JobState::Failed { retries: false, .. }
    ));
    assert!(r.lock().store.trash().is_empty());
}

#[test]
fn output_dir_reads_the_folder_pickers_tree_uris() {
    let base = Path::new("/storage/emulated/0");
    let tree = "content://com.android.externalstorage.documents/tree/";
    assert_eq!(output_dir(base, "Music"), base.join("Music"));
    assert_eq!(
        output_dir(base, &format!("{tree}primary%3AMusic%2FRips")),
        base.join("Music/Rips")
    );
    assert_eq!(
        output_dir(base, &format!("{tree}1234-ABCD%3AMusic")),
        Path::new("/storage/1234-ABCD/Music")
    );
    assert_eq!(
        output_dir(base, &format!("{tree}primary%3AMusic%2F..%2F..%2Fdata")),
        base.join("Music/data")
    );
    assert_eq!(output_dir(base, "../x/Music"), base.join("x/Music"));
}

fn record_mp3(env: &Env) -> (PathBuf, Vec<u8>) {
    use rusty_mp3::{Mp3Encoder, Mp3EncoderConfig};
    use std::fs;
    let mp3 = env.dir.join("record.mp3");
    let mut encoder = Mp3Encoder::new(Mp3EncoderConfig {
        bitrate_kbps: 128,
        vbr_quality: None,
    });
    let mut pcm: Vec<f32> = (0..44_100).map(|i| (i as f32 * 0.08).sin() * 0.1).collect();
    pcm[18_200] = 0.8;
    encoder.push_pcm_f32(&pcm, 1, 44_100).unwrap();
    encoder.finish();
    let mut original = Vec::new();
    while let Ok(packet) = encoder.next_packet() {
        original.extend(packet);
    }
    fs::write(&mp3, &original).unwrap();
    (mp3, original)
}

fn split_plan(source: &Path, dest: &Path) -> Plan {
    Plan {
        proofs: None,
        how: How::Split,
        files: vec![write::Planned {
            source: source.to_owned(),
            span: Some((100, 900)),
            values: tags::TagValues {
                title: Some("A Side".into()),
                ..Default::default()
            },
            dest: dest.to_path_buf(),
            number: "1".into(),
            length_ms: 800,
            unmatched: false,
            stale_ids: false,
        }],
        album: String::new(),
        artist: String::new(),
        folder: dest.parent().unwrap().to_path_buf(),
        tracklist: None,
    }
}

#[test]
#[cfg(not(target_os = "android"))]
fn replacing_a_later_recording_during_a_batch_stops_before_touching_it() {
    use std::fs;
    let env = Env::new("batch-swap");
    let (first, original) = record_mp3(&env);
    let second = env.dir.join("second.mp3");
    fs::write(&second, &original).unwrap();
    let mut plan = split_plan(&first, &first);
    plan.how = How::InPlace;
    plan.files.extend(split_plan(&second, &second).files);
    plan.proofs = Some(
        [&first, &second]
            .into_iter()
            .map(|p| (p.clone(), outputs::capture(p).unwrap()))
            .collect(),
    );
    let (journal, _) = write::execute(
        &plan,
        &Settings::default(),
        None,
        &env.dir.join("data"),
        &env.out(),
        1,
        &mut |i, _| {
            if i == 1 {
                fs::rename(&second, env.dir.join("moved.mp3")).unwrap();
                fs::write(&second, &original).unwrap();
                tags::write(
                    &second,
                    &tags::TagValues {
                        title: Some("Replacement".into()),
                        ..Default::default()
                    },
                    None,
                    Settings::default().id3_version,
                )
                .unwrap();
                fs::copy(&second, env.dir.join("expected.mp3")).unwrap();
            }
        },
    )
    .unwrap_err();
    assert_eq!(journal.in_place.len(), 1);
    assert_eq!(
        fs::read(second).unwrap(),
        fs::read(env.dir.join("expected.mp3")).unwrap()
    );
    write::restore_tags(&env.dir.join("data"), 1, &journal.in_place).unwrap();
    assert_ne!(tags::read(&first).unwrap().title.as_deref(), Some("A Side"));
}

#[test]
#[cfg(not(target_os = "android"))]
fn replacing_the_destination_during_the_last_check_preserves_the_new_file() {
    use std::fs;
    let env = Env::new("swapped-destination");
    let a = env.track("a", 300.0, 1.0);
    let held = env.dir.join("held.wav");
    let old = tags::OldTags::take(&a).unwrap();
    let file = crate::audio::open_regular_mut(&a).unwrap();
    let result = tags::undo_verified(
        &a,
        &old,
        file,
        |_, _| Ok(()),
        || {
            fs::rename(&a, &held).unwrap();
            fs::write(&a, b"another recording").unwrap();
            true
        },
        |_, _| Ok(()),
    );
    assert!(result.is_err());
    assert_eq!(fs::read(&a).unwrap(), b"another recording");
    assert_eq!(tags::OldTags::take(&held).unwrap(), old);
}

#[test]
#[cfg(not(target_os = "android"))]
fn interrupted_before_publication_leaves_the_original_ready_for_retry() {
    use std::fs;
    let env = Env::new("unpublished-edit");
    let r = env.runner();
    let a = env.track("a", 300.0, 21.0);
    let original = fs::read(&a).unwrap();
    let root = env.dir.join("data");
    let mut settings = r.settings();
    settings.tag_in_place = true;
    r.set_settings(settings).unwrap();
    let id = r.add(&[tracks_item(std::slice::from_ref(&a))]).unwrap()[0];
    idle(&r);
    r.bind_input(r.job(id).unwrap().files[0].id, &a).unwrap();
    let journal = Journal {
        in_place: vec![(a.display().to_string(), tags::OldTags::take(&a).unwrap())],
        ..Default::default()
    };
    save_journal(&root, id, &journal).unwrap();
    let stage = env.track("staged", 400.0, 21.0);
    outputs::remember_edit(
        &root,
        id,
        &mut vec![],
        &a,
        &stage,
        fs::File::open(&stage).unwrap(),
    )
    .unwrap();
    drop(r);
    let r = env.runner();
    assert_eq!(fs::read(&a).unwrap(), original);
    idle(&r);
    r.write_verified(id, false).unwrap();
    r.undo(id).unwrap();
    assert_eq!(fs::read(a).unwrap(), original);
}

#[test]
#[cfg(not(target_os = "android"))]
fn undo_does_not_publish_or_remove_a_swapped_temporary_file() {
    use std::{cell::RefCell, fs};
    let env = Env::new("swapped-undo");
    let a = env.track("a", 300.0, 1.0);
    let bytes = fs::read(&a).unwrap();
    let part = RefCell::new(PathBuf::new());
    let old = tags::OldTags::take(&a).unwrap();
    let file = crate::audio::open_regular_mut(&a).unwrap();
    let result = tags::undo_verified(
        &a,
        &old,
        file,
        |_, _| Ok(()),
        || {
            let name = part.borrow();
            fs::rename(&*name, env.dir.join("held.wav")).unwrap();
            fs::write(&*name, b"unrelated").unwrap();
            true
        },
        |name, _| {
            *part.borrow_mut() = name.into();
            Ok(())
        },
    );
    assert!(result.is_err());
    assert_eq!(fs::read(&a).unwrap(), bytes);
    assert_eq!(fs::read(part.into_inner()).unwrap(), b"unrelated");
}

#[test]
#[cfg(not(target_os = "android"))]
fn change_release_does_not_bind_a_replacement_during_restore() {
    use std::fs;
    let env = Env::new("change-swap");
    let r = env.runner();
    let a = env.track("a", 300.0, 21.0);
    let b = env.track("b", 320.0, 25.0);
    let mut settings = r.settings();
    settings.tag_in_place = true;
    r.set_settings(settings).unwrap();
    let id = r.add(&[tracks_item(&[a.clone(), b])]).unwrap()[0];
    idle(&r);
    for f in r.job(id).unwrap().files {
        r.bind_input(f.id, &path_of(&f.uri)).unwrap();
    }
    r.write_verified(id, false).unwrap();
    let root = env.dir.join("data");
    let record = r.lock().store.history_record(id).unwrap();
    write::restore_verified(&root, id, &record.in_place, |i| {
        if i == 1 {
            let held = env.dir.join("held.wav");
            fs::rename(&a, &held).unwrap();
            fs::copy(held, &a).unwrap();
        }
        Ok(())
    })
    .unwrap();
    refresh_recovered_inputs(&r.lock(), id).unwrap();
    let f = &r.job(id).unwrap().files[0];
    assert!(outputs::load_input(&root, f.id, &a)
        .unwrap()
        .checked_handle(true)
        .is_err());
}

#[test]
#[cfg(not(target_os = "android"))]
fn verified_write_can_retry_after_reopening_a_rolled_back_album() {
    let env = Env::new("recover-verified");
    let a = env.track("a", 300.0, 21.0);
    let b = env.track("b", 320.0, 25.0);
    let root = env.dir.join("data");
    let r = env.runner();
    let mut settings = r.settings();
    settings.tag_in_place = true;
    r.set_settings(settings).unwrap();
    let id = r.add(&[tracks_item(&[a.clone(), b.clone()])]).unwrap()[0];
    idle(&r);
    let mut plan = split_plan(&a, &a);
    plan.how = How::InPlace;
    plan.files.extend(split_plan(&b, &b).files);
    let mut proofs = std::collections::HashMap::new();
    for file in r.job(id).unwrap().files {
        let path = path_of(&file.uri);
        r.bind_input(file.id, &path).unwrap();
        proofs.insert(
            path.clone(),
            outputs::load_input(&root, file.id, &path).unwrap(),
        );
    }
    plan.proofs = Some(proofs);
    write::execute(
        &plan,
        &Settings::default(),
        None,
        &root,
        &env.out(),
        id,
        &mut |_, _| {},
    )
    .unwrap();
    drop(r);
    let path = write::journal_dir(&root).join(format!("{id}.json"));
    let saved = std::fs::read(&path).unwrap();
    std::fs::write(&path, b"{").unwrap();
    let blocked = env.runner();
    assert!(matches!(
        blocked.job(id).unwrap().state,
        JobState::Failed { retries: false, .. }
    ));
    assert_eq!(std::fs::read(&path).unwrap(), b"{");
    drop(blocked);
    std::fs::write(&path, saved).unwrap();
    let r = env.runner();
    assert!(write::journal_gone(&root, id));
    idle(&r);
    r.write_verified(id, false).unwrap();
    assert_eq!(tags::read(&a).unwrap().title.as_deref(), Some("Alpha"));
    r.undo(id).unwrap();
}

#[test]
#[cfg(not(target_os = "android"))]
fn interrupted_undo_resumes_after_rename_without_post_rename_capture() {
    use std::fs;
    let env = Env::new("resume-undo");
    let a = env.track("a", 300.0, 21.0);
    let b = env.track("b", 320.0, 25.0);
    let start = [fs::read(&a).unwrap(), fs::read(&b).unwrap()];
    let root = env.dir.join("data");
    let r = env.runner();
    let mut settings = r.settings();
    settings.tag_in_place = true;
    r.set_settings(settings).unwrap();
    let id = r.add(&[tracks_item(&[a.clone(), b.clone()])]).unwrap()[0];
    idle(&r);
    r.write(id, false).unwrap();
    let record = r.lock().store.history_record(id).unwrap();
    let proof = &mut outputs::load_edits(&root, id).unwrap()[0];
    let (name, old) = &record.in_place[0];
    let path = Path::new(name);
    proof.preflight_edit(path).unwrap();
    tags::undo_verified(
        path,
        old,
        proof.checked_handle(true).unwrap(),
        |_, _| Ok(()),
        || true,
        |part, out| outputs::prepare_restore(&root, id, path, part, out),
    )
    .unwrap();
    drop(r);
    let r = env.runner();
    r.undo(id).unwrap();
    assert_eq!(fs::read(a).unwrap(), start[0]);
    assert_eq!(fs::read(b).unwrap(), start[1]);
}

#[test]
#[cfg(not(target_os = "android"))]
fn interrupted_album_recovers_verified_prefix_and_protects_the_remaining_journal() {
    use std::fs;
    let env = Env::new("recover-prefix");
    let a = env.track("a", 300.0, 21.0);
    let b = env.track("b", 320.0, 25.0);
    let original = fs::read(&a).unwrap();
    let second = fs::read(&b).unwrap();
    let root = env.dir.join("data");
    let r = env.runner();
    let id = r.add(&[tracks_item(&[a.clone(), b.clone()])]).unwrap()[0];
    idle(&r);
    let mut plan = split_plan(&a, &a);
    plan.how = How::InPlace;
    plan.files.extend(split_plan(&b, &b).files);
    let journal = write::execute(
        &plan,
        &Settings::default(),
        None,
        &root,
        &env.out(),
        id,
        &mut |_, _| {},
    )
    .unwrap();
    let proofs = outputs::load_edits(&root, id).unwrap();
    outputs::save_edits(&root, id, &proofs[..1]).unwrap();
    let edited = fs::read(&b).unwrap();
    assert_ne!(second, edited);
    // Before any restart the job still looks writable: only the leftover journal stops a retry.
    assert!(r.write(id, false).is_err());
    assert_eq!(write::left_journals(&root), vec![(id, journal.clone())]);
    drop(r);
    let r = env.runner();
    assert_eq!(fs::read(&a).unwrap(), original);
    assert_eq!(fs::read(&b).unwrap(), edited);
    assert!(matches!(
        state(&r, id),
        JobState::Failed { retries: false, .. }
    ));
    assert!(r.write(id, false).is_err());
    assert_eq!(write::left_journals(&root), vec![(id, journal)]);
    drop(r);
    fs::write(&b, second).unwrap();
    let _r = env.runner();
    assert!(write::journal_gone(&root, id));
}

#[test]
#[cfg(not(target_os = "android"))]
fn retry_undo_after_second_file_failure_recognizes_the_rolled_forward_first_file() {
    use std::fs;
    let env = Env::new("undo-retry");
    let a = env.track("a", 300.0, 21.0);
    let b = env.track("b", 320.0, 25.0);
    let original = fs::read(&a).unwrap();
    let second = fs::read(&b).unwrap();
    let root = env.dir.join("data");
    let mut plan = split_plan(&a, &a);
    plan.how = How::InPlace;
    plan.files.extend(split_plan(&b, &b).files);
    let journal = write::execute(
        &plan,
        &Settings::default(),
        None,
        &root,
        &env.out(),
        1,
        &mut |_, _| {},
    )
    .unwrap();
    let edited = fs::read(&a).unwrap();
    assert!(
        write::restore_verified(&root, 1, &journal.in_place, |i| if i == 1 {
            Err(JobError::Io("no temporary file".into()))
        } else {
            Ok(())
        })
        .is_err()
    );
    assert_eq!(fs::read(&a).unwrap(), edited);
    write::restore_tags(&root, 1, &journal.in_place).unwrap();
    assert_eq!(fs::read(&a).unwrap(), original);
    assert_eq!(fs::read(&b).unwrap(), second);
}

#[test]
#[cfg(not(target_os = "android"))]
fn undo_rejects_replaced_recordings_even_when_the_audio_matches() {
    use std::fs;
    let env = Env::new("edited-swap");
    let r = env.runner();
    let mut settings = r.settings();
    settings.tag_in_place = true;
    r.set_settings(settings).unwrap();
    let a = env.track("a", 300.0, 21.0);
    let b = env.track("b", 320.0, 25.0);
    let id = r.add(&[tracks_item(&[a.clone(), b.clone()])]).unwrap()[0];
    idle(&r);
    r.write(id, false).unwrap();
    let first = fs::read(&a).unwrap();
    let other = env.dir.join("moved.wav");
    fs::rename(&b, &other).unwrap();
    fs::copy(&other, &b).unwrap();
    assert!(r.undo(id).is_err());
    tags::write(
        &b,
        &tags::TagValues {
            title: Some("Different tags".into()),
            ..Default::default()
        },
        None,
        Settings::default().id3_version,
    )
    .unwrap();
    let changed = fs::read(&b).unwrap();
    assert!(r.change_release(id).is_err());
    assert_eq!(fs::read(&a).unwrap(), first);
    assert_eq!(fs::read(&b).unwrap(), changed);
}

#[cfg(unix)]
#[test]
#[cfg(not(target_os = "android"))]
fn rollback_leaves_newly_linked_opus_comments_alone() {
    use std::fs;
    let env = Env::new("edited-links");
    let path = env.dir.join("tone.opus");
    assert!(std::process::Command::new("ffmpeg")
        .args([
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=duration=1",
            "-c:a",
            "libopus"
        ])
        .arg(&path)
        .status()
        .unwrap()
        .success());
    let root = env.dir.join("data");
    let mut plan = split_plan(&path, &path);
    plan.how = How::InPlace;
    plan.proofs = Some([(path.clone(), outputs::capture(&path).unwrap())].into());
    let journal = write::execute(
        &plan,
        &Settings::default(),
        None,
        &root,
        &env.out(),
        1,
        &mut |_, _| {},
    )
    .unwrap();
    let tagged = fs::read(&path).unwrap();
    let link = env.dir.join("linked.opus");
    fs::hard_link(&path, &link).unwrap();
    assert!(write::undo_files(&root, 1, &journal).is_err());
    assert_eq!(fs::read(&link).unwrap(), tagged);
    fs::remove_file(link).unwrap();
    write::undo_files(&root, 1, &journal).unwrap();
    assert_ne!(tags::read(&path).unwrap().title.as_deref(), Some("A Side"));
}

#[test]
#[cfg(not(target_os = "android"))]
fn hard_links_require_tagged_copies() {
    use std::fs;
    let env = Env::new("input-links");
    let (first, original) = record_mp3(&env);
    let link = env.dir.join("other.mp3");
    fs::hard_link(&first, &link).unwrap();
    let mut plan = split_plan(&first, &first);
    plan.how = How::InPlace;
    let proof = outputs::capture(&first).unwrap();
    proof.checked_handle(false).unwrap();
    plan.proofs = Some([(first.clone(), proof)].into());
    let (journal, error) = write::execute(
        &plan,
        &Settings::default(),
        None,
        &env.dir.join("data"),
        &env.out(),
        1,
        &mut |_, _| {},
    )
    .unwrap_err();
    assert!(error.to_string().contains("hard links"));
    assert!(journal.in_place.is_empty());
    assert_eq!(fs::read(link).unwrap(), original);
    assert_eq!(fs::read(first).unwrap(), original);
}

#[test]
fn click_removal_only_reencodes_split_mp3s_when_enabled() {
    use std::fs;
    let env = Env::new("declick");
    let (mp3, original) = record_mp3(&env);
    let wav_path = env.dir.join("record.wav");
    wav(&wav_path, &[(440.0, 1.0)]);
    let run = |source: &Path, click_removal: bool| {
        let dest = env
            .out()
            .join(format!("track-{click_removal}"))
            .with_extension(source.extension().unwrap());
        let plan = split_plan(source, &dest);
        let settings = Settings {
            click_removal,
            ..Default::default()
        };
        let root = env.dir.join("data");
        let journal =
            write::execute(&plan, &settings, None, &root, &env.out(), 1, &mut |_, _| {}).unwrap();
        assert_eq!(journal.written, [dest.display().to_string()]);
        assert!(!write::journal_dir(&root).join("1.mp3").exists());
        assert_eq!(tags::read(&dest).unwrap().title.as_deref(), Some("A Side"));
        assert_eq!(crate::audio::probe_path(&dest).unwrap().length_ms, 800);
        fs::read(dest).unwrap()
    };
    assert_ne!(run(&mp3, false), run(&mp3, true));
    assert_eq!(fs::read(mp3).unwrap(), original);
    assert_eq!(run(&wav_path, false), run(&wav_path, true));
}

#[test]
fn overlapping_declick_writes_only_journal_the_winners_file() {
    use std::fs;
    use std::sync::Barrier;
    let env = Env::new("declick-race");
    let (source, _) = record_mp3(&env);
    let dest = env.out().join("shared.mp3");
    let root = env.dir.join("data");
    let settings = Settings {
        click_removal: true,
        ..Default::default()
    };
    let start = Barrier::new(2);
    let run = |id| {
        let mut plan = split_plan(&source, &dest);
        plan.files[0].values.title = Some(format!("Job {id}"));
        let result = write::execute(
            &plan,
            &settings,
            None,
            &root,
            &env.out(),
            id,
            &mut |done, _| {
                if done == 0 {
                    start.wait();
                }
            },
        );
        (id, result)
    };
    let (first, second) = std::thread::scope(|scope| {
        let a = scope.spawn(|| run(1));
        let b = run(2);
        (a.join().unwrap(), b)
    });
    let (winner, loser) = if first.1.is_ok() {
        (first, second)
    } else {
        (second, first)
    };
    let won = winner.1.unwrap();
    assert_eq!(won.written, [dest.display().to_string()]);
    let (lost, err) = loser.1.unwrap_err();
    assert!(matches!(err, JobError::Tags(tags::TagError::Exists { .. })));
    assert!(lost.written.is_empty());
    assert_eq!(
        tags::read(&dest).unwrap().title,
        Some(format!("Job {}", winner.0))
    );
    let bytes = fs::read(&dest).unwrap();
    // Complete just the winning job. Opening the runner must roll the loser
    // back without sending any of the winner's bytes to Trash.
    write::drop_journal(&root, winner.0);
    let r = env.runner();
    assert!(r.lock().store.trash().is_empty());
    assert_eq!(fs::read(&dest).unwrap(), bytes);
    assert!(files_in(&write::journal_dir(&root)).is_empty());
}

#[test]
fn interrupted_declick_is_swept_on_reopen_before_publication() {
    use std::fs;
    let env = Env::new("declick-reopen");
    let root = env.dir.join("data");
    save_journal(&root, 93, &Journal::default()).unwrap();
    let dir = write::journal_dir(&root);
    // Killed after cutting the input and encoding part of the track.
    fs::write(dir.join("93.mp3"), b"cut").unwrap();
    fs::write(dir.join("93-clean.mp3"), b"part of clean output").unwrap();
    let r = env.runner();
    assert!(files_in(&dir).is_empty());
    assert!(files_in(&env.out()).is_empty());
    assert!(r.lock().store.trash().is_empty());
}

#[test]
fn remove_keep_then_undo_after_reopen_changes_only_generated_files() {
    let env = Env::new("remove-keep");
    let source = env.track("a", 300.0, 21.0);
    let original = std::fs::read(&source).unwrap();
    let (id, output, bytes) = {
        let r = env.runner();
        let id = r
            .add(&[tracks_item(std::slice::from_ref(&source))])
            .unwrap()[0];
        idle(&r);
        r.write(id, true).unwrap();
        let output = files_in(&env.out()).remove(0);
        let bytes = std::fs::read(&output).unwrap();
        r.remove_job(id, false).unwrap();
        assert!(r.jobs().is_empty());
        (id, output, bytes)
    };
    let r = env.runner();
    assert!(r.jobs().is_empty());
    assert_eq!(std::fs::read(&output).unwrap(), bytes);
    assert!(r.history()[0].undone_ms.is_none());
    r.undo(id).unwrap();
    assert!(!output.exists());
    assert_eq!(std::fs::read(source).unwrap(), original);
    assert!(r.history()[0].undone_ms.is_some());
    assert!(r.lock().store.trash().is_empty());
}

#[test]
fn remove_deletes_only_generated_files_even_after_reopen() {
    let env = Env::new("remove-outputs");
    let source = env.long_file();
    let original = std::fs::read(&source).unwrap();
    let id = {
        let r = env.runner();
        let id = r.add(&[long_item(&source)]).unwrap()[0];
        idle(&r);
        r.write(id, true).unwrap();
        id
    };
    let r = env.runner();
    let outputs = files_in(&env.out());
    assert!(outputs.len() >= 2);
    let neighbor = outputs[0].with_file_name("also mine.wav");
    std::fs::write(&neighbor, b"unrelated").unwrap();
    std::fs::remove_file(&outputs[0]).unwrap();
    r.remove_job(id, true).unwrap();
    assert_eq!(files_in(&env.out()), [neighbor]);
    assert!(r.jobs().is_empty());
    assert_eq!(std::fs::read(source).unwrap(), original);
    assert!(r.history()[0].undone_ms.is_some());
    assert!(r.lock().store.trash().is_empty());
}

#[test]
fn remove_never_deletes_or_retags_in_place_and_history_still_undoes() {
    let env = Env::new("remove-in-place");
    let r = env.runner();
    r.set_settings(Settings {
        tag_in_place: true,
        ..r.settings()
    })
    .unwrap();
    let source = env.track("a", 300.0, 21.0);
    let original = std::fs::read(&source).unwrap();
    let id = r
        .add(&[tracks_item(std::slice::from_ref(&source))])
        .unwrap()[0];
    idle(&r);
    r.write(id, true).unwrap();
    let tagged = std::fs::read(&source).unwrap();
    assert_ne!(tagged, original);
    r.remove_job(id, true).unwrap();
    assert_eq!(std::fs::read(&source).unwrap(), tagged);
    assert!(r.history()[0].undone_ms.is_none());
    r.undo(id).unwrap();
    assert_eq!(std::fs::read(source).unwrap(), original);
}

#[test]
fn remove_and_undo_preflight_all_outputs_before_deleting_any() {
    use std::fs;
    for case in ["edited", "replaced", "unverified", "symlink"] {
        let env = Env::new(&format!("remove-{case}"));
        let r = env.runner();
        let a = env.track("a", 300.0, 21.0);
        let b = env.track("b", 320.0, 25.0);
        let id = r.add(&[tracks_item(&[a.clone(), b])]).unwrap()[0];
        idle(&r);
        r.write(id, true).unwrap();
        let out = files_in(&env.out());
        assert_eq!(out.len(), 2);
        assert!(r.outputs_intact(id));
        let mut bytes = fs::read(&out[1]).unwrap();
        match case {
            "edited" => {
                bytes[50] ^= 1;
                fs::write(&out[1], &bytes).unwrap();
            }
            "replaced" => {
                fs::rename(&out[1], env.dir.join("old.wav")).unwrap();
                fs::write(&out[1], &bytes).unwrap();
            }
            "unverified" => {
                fs::remove_file(env.dir.join(format!("data/outputs/{id}.json"))).unwrap()
            }
            #[cfg(unix)]
            "symlink" => {
                fs::remove_file(&out[1]).unwrap();
                std::os::unix::fs::symlink(&a, &out[1]).unwrap();
                bytes = fs::read(&a).unwrap();
            }
            _ => continue,
        }
        assert!(!r.outputs_intact(id), "{case}");
        assert!(r.remove_job(id, true).is_err(), "{case}");
        assert!(r.undo(id).is_err(), "{case}");
        assert!(r.job(id).is_ok());
        assert!(r.history()[0].undone_ms.is_none());
        assert!(out[0].exists());
        assert_eq!(fs::read(&out[1]).unwrap(), bytes);
        assert!(a.exists());
        r.remove_job(id, false).unwrap();
        assert!(out[0].exists());
    }
}

#[test]
fn change_release_refuses_a_removed_original_before_touching_outputs() {
    let env = Env::new("change-missing");
    let r = env.runner();
    let a = env.track("a", 300.0, 21.0);
    let b = env.track("b", 320.0, 25.0);
    let id = r.add(&[tracks_item(&[a, b.clone()])]).unwrap()[0];
    idle(&r);
    r.write(id, false).unwrap();
    let outputs = || {
        files_in(&env.out())
            .into_iter()
            .map(|p| (p.clone(), std::fs::read(p).unwrap()))
            .collect::<Vec<_>>()
    };
    let before = outputs();
    assert_eq!(before.len(), 2);
    let history = r.history();
    let jobs = r.jobs();
    std::fs::remove_file(&b).unwrap();
    for replacement in ["missing", "corrupt", "another recording"] {
        match replacement {
            "missing" => {}
            "corrupt" => std::fs::write(&b, b"not readable audio").unwrap(),
            _ => {
                env.track("b", 740.0, 25.0);
                assert!(crate::audio::probe_path(&b).is_ok());
            }
        }
        assert!(matches!(r.change_release(id), Err(JobError::Invalid(_))));
        assert_eq!(r.history(), history);
        assert_eq!(r.jobs(), jobs);
        assert_eq!(outputs(), before);
    }
}

#[test]
fn interrupted_write_never_claims_an_unverified_or_replaced_output() {
    use std::fs;
    let env = Env::new("recover-replaced");
    let root = env.dir.join("data");
    let src = env.long_file();
    let mut plan = split_plan(&src, &env.out().join("first.wav"));
    for name in ["second.wav", "third.wav"] {
        let mut f = plan.files[0].clone();
        f.dest = env.out().join(name);
        plan.files.push(f);
    }
    let first = &plan.files[0].dest;
    let second = &plan.files[1].dest;
    let third = &plan.files[2].dest;
    // Simulate process death at the start of track three. The first two
    // ownership records must already be on disk before execute returns.
    let stopped = std::panic::catch_unwind(|| {
        let _ = write::execute(
            &plan,
            &Settings::default(),
            None,
            &root,
            &env.out(),
            12,
            &mut |done, _| {
                if done == 2 {
                    panic!("interrupted");
                }
            },
        );
    });
    assert!(stopped.is_err());
    assert!(first.exists() && second.exists() && !third.exists());
    fs::rename(second, env.dir.join("original-output.wav")).unwrap();
    fs::write(second, b"another app's output").unwrap();
    fs::write(third, b"no matching ownership evidence").unwrap();
    save_journal(
        &root,
        13,
        &Journal {
            written: vec![third.display().to_string()],
            ..Default::default()
        },
    )
    .unwrap();
    let r = env.runner();
    assert!(!first.exists());
    assert_eq!(fs::read(second).unwrap(), b"another app's output");
    assert_eq!(fs::read(third).unwrap(), b"no matching ownership evidence");
    assert!(r.lock().store.trash().is_empty());
}

#[test]
fn interrupted_copy_clears_the_partial_name_but_never_a_replacement() {
    use std::fs;
    for replace in [false, true] {
        let env = Env::new("copy-stopped");
        let root = env.dir.join("data");
        let dest = env.out().join("song.wav");
        fs::create_dir_all(env.out()).unwrap();
        save_journal(&root, 21, &Journal::default()).unwrap();
        publication::stopped_copy(&root, 21, &dest);
        if replace {
            fs::rename(&dest, env.dir.join("moved")).unwrap();
            fs::write(&dest, b"other music").unwrap();
        }
        let r = env.runner();
        assert!(r.lock().store.trash().is_empty());
        if replace {
            assert_eq!(fs::read(&dest).unwrap(), b"other music");
            assert_eq!(files_in(&env.out()), [dest]);
        } else {
            assert!(files_in(&env.out()).is_empty());
            let plan = split_plan(&env.long_file(), &dest);
            write::execute(
                &plan,
                &Settings::default(),
                None,
                &root,
                &env.out(),
                21,
                &mut |_, _| {},
            )
            .unwrap();
            assert_eq!(tags::read(&dest).unwrap().title.as_deref(), Some("A Side"));
        }
    }
}

#[test]
fn failed_write_never_publishes_partial_audio_and_can_retry() {
    use std::io::Write;
    let env = Env::new("write-full");
    let root = env.dir.join("data");
    let dest = env.out().join("song.wav");
    std::fs::create_dir_all(env.out()).unwrap();
    save_journal(&root, 1, &Journal::default()).unwrap();
    let result = publication::write(
        &root,
        1,
        &dest,
        |_, mut out| {
            out.write_all(b"half").unwrap();
            Err(JobError::Io("No space left on device".into()))
        },
        |_| panic!("a partial file was published"),
    );
    assert!(result.is_err());
    assert!(files_in(&env.out()).is_empty());
    let plan = split_plan(&env.long_file(), &dest);
    write::execute(
        &plan,
        &Settings::default(),
        None,
        &root,
        &env.out(),
        1,
        &mut |_, _| {},
    )
    .unwrap();
    assert_eq!(tags::read(&dest).unwrap().title.as_deref(), Some("A Side"));
}

#[test]
fn repeated_failed_writes_do_not_accumulate_private_audio() {
    let env = Env::new("failed-album");
    let root = env.dir.join("data");
    let mut plan = split_plan(&env.long_file(), &env.out().join("first.wav"));
    let mut second = plan.files[0].clone();
    second.dest = env.out().join("second.wav");
    second.span = Some((500, 300));
    plan.files.push(second);
    for id in 1..=3 {
        let (journal, _) = write::execute(
            &plan,
            &Settings::default(),
            None,
            &root,
            &env.out(),
            id,
            &mut |_, _| {},
        )
        .unwrap_err();
        assert_eq!(journal.written.len(), 1);
        assert!(!plan.files[1].dest.exists());
        let r = env.runner();
        assert!(r.lock().store.trash().is_empty());
        assert!(files_in(&env.out()).is_empty());
        assert!(files_in(&root)
            .iter()
            .all(|p| p.extension().is_none_or(|e| e == "json")));
    }
}

#[test]
fn committed_history_protects_the_last_copy_from_stale_recovery() {
    use std::fs;
    for keep in [false, true] {
        let env = Env::new("committed-removal");
        let root = env.dir.join("data");
        let original = env.track("a", 300.0, 21.0);
        let r = env.runner();
        let id = r
            .add(&[tracks_item(std::slice::from_ref(&original))])
            .unwrap()[0];
        idle(&r);
        r.write(id, true).unwrap();
        let output = files_in(&env.out()).remove(0);
        let bytes = fs::read(&output).unwrap();
        let history = r.history();
        assert!(r.write_cleanup_complete(id));
        assert!(r.outputs_intact(id));
        save_journal(&root, id, &Journal::default()).unwrap();
        assert!(!r.outputs_intact(id));
        write::drop_journal(&root, id);
        assert!(r.outputs_intact(id));
        if keep {
            r.remove_job(id, false).unwrap();
        } else {
            // The final queue save can lag the History commit.
            let mut job = r.job(id).unwrap();
            job.state = JobState::Writing {
                progress: Progress { done: 1, total: 1 },
            };
            r.lock().put(job).unwrap();
        }
        fs::remove_file(original).unwrap();
        let j = Journal {
            written: vec![output.display().to_string()],
            ..Default::default()
        };
        save_journal(&root, id, &j).unwrap();
        assert!(!r.write_cleanup_complete(id));
        let stage = publication::stale_copy_marker(&root, id, &output);
        drop(r);
        let r = env.runner();
        assert!(r.write_cleanup_complete(id));
        assert_eq!(r.history(), history);
        assert_eq!(fs::read(&output).unwrap(), bytes);
        assert!(!stage.exists());
        assert_eq!(outputs::recoverable(&root, id, &j.written), j.written);
        if keep {
            assert!(r.jobs().is_empty());
        } else {
            assert!(matches!(state(&r, id), JobState::Done { .. }));
        }
        // A stale publication marker on its own must also fail the eligibility
        // check until restart cleans it without rolling back the destination.
        let stage = publication::stale_copy_marker(&root, id, &output);
        assert!(!r.write_cleanup_complete(id));
        assert!(!r.outputs_intact(id));
        drop(r);
        let r = env.runner();
        assert!(r.write_cleanup_complete(id));
        assert!(!stage.exists());
        assert_eq!(fs::read(&output).unwrap(), bytes);
        assert_eq!(r.history(), history);
    }
}

#[test]
fn replacing_a_published_file_before_recording_never_claims_it() {
    use std::fs;
    use std::io::Write;
    for name in ["track.wav", "cover.jpg", "mix.txt"] {
        let env = Env::new("swap-at-publication");
        let root = env.dir.join("data");
        let path = env.out().join(name);
        fs::create_dir_all(env.out()).unwrap();
        let result = publication::write(
            &root,
            5,
            &path,
            |_, mut out| {
                out.write_all(b"recording").unwrap();
                Ok(())
            },
            |pending| {
                fs::rename(&path, env.out().join("moved")).unwrap();
                // Identical bytes under a new inode still belong to the other writer.
                fs::write(&path, b"recording").unwrap();
                outputs::save(&root, 5, &[pending.verified_output()?])
            },
        );
        assert!(result.is_err());
        assert_eq!(fs::read(&path).unwrap(), b"recording");
        let paths = [path.display().to_string()];
        assert!(!outputs::intact(&root, 5, &paths));
        assert!(outputs::delete(&root, 5, &paths).is_err());
        assert!(path.exists());
    }
}

#[test]
#[cfg(not(target_os = "android"))]
fn same_inode_edit_during_final_validation_survives() {
    use std::fs;
    let env = Env::new("edited-destination");
    let a = env.track("a", 300.0, 1.0);
    let old = tags::OldTags::take(&a).unwrap();
    let file = crate::audio::open_regular_mut(&a).unwrap();
    let result = tags::undo_verified(
        &a,
        &old,
        file,
        |_, _| Ok(()),
        || {
            fs::write(&a, b"another edit").unwrap();
            true
        },
        |_, _| Ok(()),
    );
    assert!(result.is_err());
    assert_eq!(fs::read(a).unwrap(), b"another edit");
}

#[test]
fn tagging_a_swapped_stage_only_edits_the_held_file() {
    use std::fs;
    let env = Env::new("stage-handle");
    let a = env.track("a", 300.0, 1.0);
    let bytes = fs::read(a).unwrap();
    let path = env.dir.join("output.wav");
    let other = std::cell::RefCell::new(PathBuf::new());
    let result = publication::write(
        &env.dir.join("data"),
        5,
        &path,
        |stage, mut out| {
            std::io::Write::write_all(&mut out, &bytes).unwrap();
            fs::rename(stage, env.dir.join("moved.wav")).unwrap();
            fs::write(stage, &bytes).unwrap();
            *other.borrow_mut() = stage.into();
            tags::write_handle(
                stage,
                out,
                &tags::TagValues {
                    title: Some("Edited".into()),
                    ..Default::default()
                },
                None,
                Settings::default().id3_version,
            )?;
            Ok(())
        },
        |_| panic!("published the replacement"),
    );
    assert!(result.is_err());
    assert_eq!(fs::read(other.into_inner()).unwrap(), bytes);
    assert_eq!(
        tags::read(&env.dir.join("moved.wav"))
            .unwrap()
            .title
            .as_deref(),
        Some("Edited")
    );
}

#[test]
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn user_attribute_survives_tagging_and_undo() {
    use rustix::fs::{fgetxattr, fsetxattr, XattrFlags};
    use std::fs::File;
    let env = Env::new("attributes");
    let r = env.runner();
    let a = env.track("a", 300.0, 21.0);
    fsetxattr(
        File::open(&a).unwrap(),
        "user.remixer",
        b"saved",
        XattrFlags::empty(),
    )
    .unwrap();
    let mut settings = r.settings();
    settings.tag_in_place = true;
    r.set_settings(settings).unwrap();
    let id = r.add(&[tracks_item(std::slice::from_ref(&a))]).unwrap()[0];
    idle(&r);
    r.bind_input(r.job(id).unwrap().files[0].id, &a).unwrap();
    let check = || {
        let mut buf = [0; 16];
        let n = fgetxattr(File::open(&a).unwrap(), "user.remixer", &mut buf[..]).unwrap();
        assert_eq!(&buf[..n], b"saved");
    };
    r.write_verified(id, false).unwrap();
    check();
    r.undo(id).unwrap();
    check();
}

#[test]
#[cfg(unix)]
#[cfg(not(target_os = "android"))]
fn interrupted_edit_leaves_private_audio_private() {
    use std::{io::Write, os::unix::fs::PermissionsExt};
    let env = Env::new("private-stage");
    let path = env.dir.join("private.wav");
    let mut file = tags::private_part(&path, true).unwrap();
    assert_eq!(file.metadata().unwrap().permissions().mode() & 0o077, 0);
    file.write_all(b"private").unwrap();
    drop(file);
    assert_eq!(path.metadata().unwrap().permissions().mode() & 0o077, 0);
}

#[test]
#[cfg(not(target_os = "android"))]
fn abandoned_edit_is_cleaned_only_when_the_sibling_still_matches() {
    use std::fs;
    for replace in [false, true] {
        let env = Env::new("edit-marker");
        let root = env.dir.join("data");
        let dest = env.track("a", 300.0, 1.0);
        let before = fs::read(&dest).unwrap();
        save_journal(&root, 5, &Journal::default()).unwrap();
        let stage = tags::part_path(&dest);
        let file = tags::private_part(&stage, true).unwrap();
        publication::mark_edit(&root, 5, &dest, &stage, &file).unwrap();
        drop(file);
        if replace {
            fs::rename(&stage, env.dir.join("held")).unwrap();
            fs::write(&stage, b"replacement").unwrap();
        }
        let _runner = env.runner();
        assert_eq!(stage.exists(), replace);
        assert_eq!(fs::read(dest).unwrap(), before);
        assert!(publication::marker_gone(&root, 5));
    }
}

#[test]
fn losing_a_verified_source_keeps_every_output() {
    use std::fs;
    let env = Env::new("source-removed");
    let root = env.dir.join("data");
    let input = env.track("input", 300.0, 1.0);
    let paths = [
        env.track("first", 310.0, 1.0),
        env.track("second", 320.0, 1.0),
    ];
    let proofs = paths
        .iter()
        .map(|p| outputs::capture(p).unwrap())
        .collect::<Vec<_>>();
    outputs::save(&root, 5, &proofs).unwrap();
    let inputs = [outputs::capture(&input).unwrap()];
    fs::remove_file(input).unwrap();
    let names = paths.each_ref().map(|p| p.display().to_string());
    assert!(outputs::delete_checked(&root, 5, &names, &inputs).is_err());
    assert!(paths.iter().all(|p| p.exists()));
}

#[test]
#[cfg(not(target_os = "android"))]
fn interrupted_undo_keeps_a_replacement_and_removes_only_its_own_stage() {
    use std::fs;
    for replace in [false, true] {
        let env = Env::new("undo-stage-marker");
        let root = env.dir.join("data");
        let path = env.track("input", 300.0, 1.0);
        let stage = tags::part_path(&path);
        let file = tags::private_part(&stage, true).unwrap();
        publication::mark_edit(&root, 5, &path, &stage, &file).unwrap();
        drop(file);
        if replace {
            fs::rename(&stage, env.dir.join("held")).unwrap();
            fs::write(&stage, b"replacement").unwrap();
        }
        publication::finish_committed(&root, |id| id == 5);
        assert!(path.exists());
        assert_eq!(stage.exists(), replace);
        assert!(publication::marker_gone(&root, 5));
    }
}

#[test]
#[cfg(not(target_os = "android"))]
fn consecutive_verified_edits_undo_in_reverse_across_restarts() {
    let env = Env::new("edit-chain");
    let path = env.track("a", 300.0, 21.0);
    let original = std::fs::read(&path).unwrap();
    let edit = || {
        let r = env.runner();
        r.set_settings(Settings {
            tag_in_place: true,
            ..r.settings()
        })
        .unwrap();
        let id = r.add(&[tracks_item(std::slice::from_ref(&path))]).unwrap()[0];
        idle(&r);
        r.bind_input(r.job(id).unwrap().files[0].id, &path).unwrap();
        r.write_verified(id, true).unwrap();
        r.remove_job(id, false).unwrap();
        id
    };
    let first = edit();
    let tagged = std::fs::read(&path).unwrap();
    assert_ne!(tagged, original);
    let second = edit();
    env.runner().undo(second).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), tagged);
    env.runner().undo(first).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), original);
}

#[test]
#[cfg(not(target_os = "android"))]
fn interrupted_identical_edit_can_retry_and_undo_both_jobs() {
    interrupted_identical_edit(false);
}

#[test]
#[cfg(not(target_os = "android"))]
fn interrupted_identical_edit_retries_after_previous_job_forgotten() {
    interrupted_identical_edit(true);
}

#[cfg(not(target_os = "android"))]
fn interrupted_identical_edit(disconnect: bool) {
    let env = Env::new(if disconnect {
        "disconnected-edit"
    } else {
        "identical-edit"
    });
    let path = env.track("a", 300.0, 21.0);
    let original = std::fs::read(&path).unwrap();
    let r = env.runner();
    let root = env.dir.join("data");
    r.set_settings(Settings {
        tag_in_place: true,
        ..r.settings()
    })
    .unwrap();
    let add = || {
        let id = r.add(&[tracks_item(std::slice::from_ref(&path))]).unwrap()[0];
        idle(&r);
        r.bind_input(r.job(id).unwrap().files[0].id, &path).unwrap();
        id
    };
    let first = add();
    r.write_verified(first, true).unwrap();
    r.remove_job(first, false).unwrap();
    let tagged = std::fs::read(&path).unwrap();
    let second = add();
    let job = r.job(second).unwrap();
    let mut plan = r.plan(&mut r.lock(), &job).unwrap();
    let input = outputs::load_input(&root, job.files[0].id, &path).unwrap();
    let proofs = std::collections::HashMap::from([(path.clone(), input)]);
    outputs::remember_earlier(&root, second, std::iter::once(first), &proofs).unwrap();
    plan.proofs = Some(proofs);
    write::execute(
        &plan,
        &r.settings(),
        None,
        &root,
        &env.out(),
        second,
        &mut |_, _| {},
    )
    .unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), tagged);
    drop(r);
    if disconnect {
        let folder = env.dir.join("in");
        let unplugged = env.dir.join("unavailable");
        std::fs::rename(&folder, &unplugged).unwrap();
        let r = env.runner();
        assert!(!write::journal_gone(&root, second));
        r.forget_completed().unwrap();
        assert!(r.lock().store.committed_history().is_empty());
        drop(r);
        std::fs::rename(unplugged, folder).unwrap();
    }
    let r = env.runner();
    assert!(write::journal_gone(&root, second));
    idle(&r);
    r.write_verified(second, true).unwrap();
    drop(r);
    env.runner().undo(second).unwrap();
    if disconnect {
        assert_eq!(std::fs::read(&path).unwrap(), tagged);
    } else {
        env.runner().undo(first).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), original);
    }
}

#[cfg(windows)]
#[test]
fn tagged_copy_preserves_private_permissions() {
    check_copy_acl(true);
}

#[cfg(windows)]
#[test]
fn tagged_copy_preserves_normal_permissions() {
    check_copy_acl(false);
}

#[cfg(windows)]
fn check_copy_acl(private: bool) {
    let env = Env::new(if private {
        "copy-private"
    } else {
        "copy-normal"
    });
    let path = env.track("a", 300.0, 1.0);

    let shared = env.dir.join("shared");
    std::fs::create_dir(&shared).unwrap();
    let dest = shared.join("copy.wav");
    let ps = |script: &str| {
        let result = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", script])
            .env("PRIVATE", if private { "yes" } else { "no" })
            .env("SRC", &path)
            .env("DST", &dest)
            .env("DIR", &shared)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    };
    ps(r#"
        $ErrorActionPreference = 'Stop'
        if ($env:PRIVATE -eq "yes") {
            $me = [Security.Principal.WindowsIdentity]::GetCurrent().User
            $acl = Get-Acl $env:SRC
            $acl.SetAccessRuleProtection($true, $false)
            $acl.SetAccessRule([Security.AccessControl.FileSystemAccessRule]::new($me,'FullControl','Allow'))
            Set-Acl $env:SRC $acl
            $rules = (Get-Acl $env:SRC).GetAccessRules($true,$true,[Security.Principal.SecurityIdentifier])
            if ($rules.Count -ne 1 -or $rules[0].IdentityReference -ne $me) { exit 1 }
        }
        icacls $env:DIR /grant '*S-1-1-0:(OI)(CI)R' | Out-Null
        exit $LASTEXITCODE
    "#);
    tags::tag_copy(
        &path,
        &dest,
        &tags::TagValues {
            title: Some("Copy".into()),
            ..Default::default()
        },
        None,
        Settings::default().id3_version,
    )
    .unwrap();

    ps(r#"
        $ErrorActionPreference = 'Stop'
        $rules = (Get-Acl $env:DST).GetAccessRules($true,$true,[Security.Principal.SecurityIdentifier])
        if ($env:PRIVATE -eq "yes") {
            foreach ($rule in $rules) {
                if ($rule.IdentityReference.Value -eq 'S-1-1-0' -and
                    $rule.AccessControlType -eq 'Allow' -and ($rule.FileSystemRights -band 1)) {
                    throw 'Everyone can read the tagged copy'
                }
            }
        }
        function Rules($file) {
            (Get-Acl $file).GetAccessRules($true,$true,[Security.Principal.SecurityIdentifier]) |
                ForEach-Object { "$($_.IdentityReference) $($_.AccessControlType) $($_.FileSystemRights)" }
        }
        if ((Rules $env:SRC) -join ',' -ne ((Rules $env:DST) -join ',')) { throw 'Copy ACL differs' }
    "#);
}

#[test]
#[cfg(unix)]
fn tagged_copy_preserves_private_permissions() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let env = Env::new("copy-private");
    let path = env.track("a", 300.0, 1.0);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let dest = env.dir.join("copy.wav");
    tags::tag_copy(
        &path,
        &dest,
        &tags::TagValues {
            title: Some("Copy".into()),
            ..Default::default()
        },
        None,
        Settings::default().id3_version,
    )
    .unwrap();
    assert_eq!(
        fs::metadata(dest).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

#[test]
fn preview_refuses_an_expanded_extension() {
    let values = tags::TagValues {
        title: Some("Test".into()),
        ..Default::default()
    };
    assert!(tags::file_path("Title", &values, &"İ".repeat(100).to_lowercase()).is_err());
}

#[test]
#[cfg(unix)]
fn queued_tagged_copy_is_private() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let env = Env::new("queued-private");
    let r = env.runner();
    let path = env.track("a", 300.0, 21.0);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let id = r.add(&[tracks_item(std::slice::from_ref(&path))]).unwrap()[0];
    idle(&r);
    r.bind_input(r.job(id).unwrap().files[0].id, &path).unwrap();
    r.write_verified(id, true).unwrap();
    let files = files_in(&env.out());
    assert!(!files.is_empty());
    for file in files {
        assert_eq!(fs::metadata(file).unwrap().permissions().mode() & 0o077, 0);
    }
}

#[test]
fn redirected_music_always_gets_a_fresh_copy_and_undo_keeps_sources() {
    let env = Env::new("fresh-library");
    let mut config = env.config();
    let music = env.out().join("Musica");
    config.music_dir = Some(music.clone());
    let r = Runner::open(config, env.fake.clone()).unwrap();
    let mut settings = r.settings();
    settings.tag_in_place = true;
    r.set_settings(settings).unwrap();
    let path = music.join("Band/Album One (2008)/01 Alpha.wav");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::rename(env.track("a", 300., 21.), &path).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let id = r.add(&[tracks_item(std::slice::from_ref(&path))]).unwrap()[0];
    idle(&r);
    r.bind_input(r.job(id).unwrap().files[0].id, &path).unwrap();
    assert!(!r.tag_preview(id).unwrap().in_place);
    let w = r.write_verified(id, false).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    let copy = path.with_file_name("01 Alpha (2).wav");
    assert!(copy.is_file(), "{:?}", files_in(&music));
    r.undo(w.history_id).unwrap();
    assert!(!copy.exists());
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
}

#[test]
fn clear_history_keeps_audio_queue_and_recovery_evidence() {
    use std::fs;
    let env = Env::new("clear-history");
    let root = env.dir.join("data");
    let original = env.track("a", 300.0, 21.0);
    let source = fs::read(&original).unwrap();
    let r = env.runner();
    let id = r
        .add(&[tracks_item(std::slice::from_ref(&original))])
        .unwrap()[0];
    idle(&r);
    r.write(id, true).unwrap();
    let output = files_in(&env.out()).remove(0);
    let bytes = fs::read(&output).unwrap();
    let jobs = r.jobs();
    r.clear_history(&[id]).unwrap();
    assert!(r.history().is_empty());
    assert_eq!(r.jobs(), jobs);
    assert!(r.undo(id).is_err());
    assert!(r.change_release(id).is_err());
    assert!(r.outputs_intact(id));
    r.remove_job(id, false).unwrap();
    save_journal(
        &root,
        id,
        &Journal {
            written: vec![output.display().to_string()],
            ..Default::default()
        },
    )
    .unwrap();
    drop(r);
    let r = env.runner();
    assert!(r.history().is_empty());
    assert!(r.jobs().is_empty());
    assert!(r.generated_audio_filter()(&output, None));
    assert_eq!(fs::read(original).unwrap(), source);
    assert_eq!(fs::read(output).unwrap(), bytes);
}

#[test]
fn album_timings_replace_manual_points_and_keep_order_after_restart() {
    let env = Env::new("timings");
    let r = env.runner();
    manual(&r);
    let id = r
        .add(&[long_item(&env.track("gapless", 440.0, 67.0))])
        .unwrap()[0];
    idle(&r);
    r.set_split_points_and_end(
        id,
        vec![SplitPoint {
            id: 321,
            at_ms: 12000,
            check: false,
            starts_side: true,
            gap_from_ms: None,
        }],
        Some(60000),
    )
    .unwrap();
    idle(&r);
    r.use_release_keep_splits(id, R3).unwrap();
    idle(&r);
    let before = r.job(id).unwrap();
    assert_eq!(before.split_points[0].at_ms, 12000);
    assert_eq!(before.end_ms, Some(60000));
    assert!(r.use_album_timings(id, R3).is_err());
    assert_eq!(r.job(id).unwrap(), before);
    r.use_release_keep_splits(id, R1).unwrap();
    idle(&r);
    drop(r);
    env.fake.offline.store(1, Ordering::SeqCst);
    let r = env.runner();
    assert!(r.run_next());
    assert!(r
        .candidates(id)
        .unwrap()
        .candidates
        .iter()
        .any(|c| c.release.id == R1));
    let calls = env.fake.lookups.load(Ordering::SeqCst);
    assert!(r.complete_tracklist(id, R1));
    r.use_album_timings(id, R1).unwrap();
    idle(&r);
    let check = |r: &Runner| {
        let job = r.job(id).unwrap();
        // The album's lengths replace the cuts and the last track's typed end with them.
        assert_eq!(job.end_ms, None);
        assert_eq!(
            job.split_points
                .iter()
                .map(|p| (p.at_ms, p.check))
                .collect::<Vec<_>>(),
            [(21000, true), (46000, true)]
        );
        assert_eq!(
            r.segments(id)
                .unwrap()
                .into_iter()
                .map(|s| s.title)
                .collect::<Vec<_>>(),
            ["Alpha", "Beta", "Gamma"]
        );
        assert!(!r.candidates(id).unwrap().auto_picked);
    };
    check(&r);
    drop(r);
    env.fake.release_offline.store(1, Ordering::SeqCst);
    let r = env.runner();
    assert!(r.run_next());
    assert!(matches!(
        state(&r, id),
        JobState::Failed { retries: true, .. }
    ));
    idle(&r);
    check(&r);
    let mut points = r.job(id).unwrap().split_points;
    points[0].at_ms += 300;
    for p in &mut points {
        p.check = false;
    }
    r.set_split_points(id, points).unwrap();
    idle(&r);
    assert_eq!(state(&r, id), JobState::ReadyToWrite);
    let tags = r.tag_preview(id).unwrap();
    assert_eq!(
        tags.tracks.into_iter().map(|t| t.title).collect::<Vec<_>>(),
        ["Alpha", "Beta", "Gamma"]
    );
    assert_eq!(env.fake.lookups.load(Ordering::SeqCst), calls);
    let cuts = r.job(id).unwrap().split_points;
    r.restore_splits(id, before.split_points, None, true, None)
        .unwrap();
    assert!(!r.job(id).unwrap().album_timings);
    r.restore_splits(id, cuts.clone(), Some(R1), true, None)
        .unwrap();
    idle(&r);
    assert!(r.job(id).unwrap().album_timings);
    assert_eq!(r.segments(id).unwrap()[2].title, "Gamma");
    r.restore_splits(id, cuts, Some(R2), true, None).unwrap();
    assert!(!r.job(id).unwrap().album_timings);
    assert_eq!(r.job(id).unwrap().release_id.as_deref(), Some(R1));
}

#[test]
fn album_timings_snap_independently_and_protect_cue_imports() {
    let env = Env::new("timing-snaps");
    let r = env.runner();
    let path = env.dir.join("in/offset.wav");
    wav(&path, &[(440.0, 23.0), (0.0, 2.0), (550.0, 42.0)]);
    let item = long_item(&path);
    let id = r.add(std::slice::from_ref(&item)).unwrap()[0];
    let cue = crate::cue::CueImport {
        file: "offset.wav".into(),
        tracks: vec![],
    };
    let imported = r
        .add_with_cues(&[item], &HashMap::from([(900, cue)]))
        .unwrap()[0];
    idle(&r);
    r.use_release_keep_splits(imported, R1).unwrap();
    idle(&r);
    let original = r.job(imported).unwrap();
    assert!(r.use_album_timings(imported, R1).is_err());
    assert_eq!(r.job(imported).unwrap(), original);
    r.use_album_timings(id, R1).unwrap();
    idle(&r);
    let points = r.job(id).unwrap().split_points;
    assert_eq!(points.len(), 2);
    assert!(points[0].at_ms.abs_diff(24000) <= 10);
    assert!(!points[0].check);
    assert_eq!(points[1].at_ms, 46000);
    assert!(points[1].check);
}

#[test]
fn album_timings_reject_a_matching_subtotal_before_offering_to_split() {
    let mut env = Env::new("partial-list");
    Arc::get_mut(&mut env.fake).unwrap().releases[0] = mb_release(
        R1,
        "g1",
        "Album One",
        &[("a", "Alpha", 21), ("b", "Beta", 46)],
    );
    Arc::get_mut(&mut env.fake).unwrap().releases[0].media[0].track_count = 3;
    let r = env.runner();
    let id = r
        .add(&[long_item(&env.track("gapless", 440.0, 67.0))])
        .unwrap()[0];
    idle(&r);
    let shown = r.release_details(id, R1).unwrap();
    assert!(crate::split::album_fits(67000, &shown.tracks));
    assert!(!r.complete_tracklist(id, R1));
    assert!(r.use_album_timings(id, R1).is_err());
    r.use_release_keep_splits(id, R1).unwrap();
}

#[test]
fn album_timings_leave_room_for_short_tracks_and_reject_partial_media() {
    let mut release = mb_release(
        R1,
        "g",
        "Short",
        &[("a", "One", 100), ("b", "Two", 1), ("c", "Three", 1)],
    );
    release.media[0].track_count += 1;
    assert!(pipeline::album_tracks(&release).is_err());
    let mut tracks = crate::identify::to_model(&release).tracks;
    tracks[1].length_ms = 1;
    tracks[2].length_ms = 1;
    let a = Analysis {
        sample_rate: 1000,
        samples: 99500,
        peaks: vec![],
        overview: vec![],
        db: vec![-10.; 9950],
    };
    let cuts = crate::split::album_points(&a, &tracks, -50).unwrap();
    assert_eq!(
        cuts.iter().map(|p| p.at_ms).collect::<Vec<_>>(),
        [99498, 99499]
    );
}

#[test]
fn album_timings_keep_titles_when_reviewing_the_same_release() {
    let mut env = Env::new("review-order");
    Arc::get_mut(&mut env.fake).unwrap().releases[0] = mb_release(
        R1,
        "g1",
        "Album One",
        &[("a", "Alpha", 180), ("b", "Beta", 188)],
    );
    let r = env.runner();
    let path = env.dir.join("in/offset.wav");
    wav(&path, &[(440.0, 187.0), (0.0, 2.0), (550.0, 179.0)]);
    let id = r.add(&[long_item(&path)]).unwrap()[0];
    idle(&r);
    r.use_album_timings(id, R1).unwrap();
    idle(&r);
    let cuts = r.job(id).unwrap().split_points;
    assert_eq!(cuts.len(), 1);
    assert!(cuts[0].at_ms.abs_diff(188000) <= 10);
    r.use_release_keep_splits(id, R1).unwrap();
    idle(&r);
    assert_eq!(r.job(id).unwrap().split_points, cuts);
    let tags = r.tag_preview(id).unwrap();
    assert_eq!(
        tags.tracks.into_iter().map(|t| t.title).collect::<Vec<_>>(),
        ["Alpha", "Beta"]
    );
}

#[test]
fn album_timings_reidentify_replacement_cuts_until_undo() {
    let env = Env::new("replace-order");
    let r = env.runner();
    let id = r
        .add(&[long_item(&env.track("gapless", 440.0, 67.0))])
        .unwrap()[0];
    idle(&r);
    r.use_album_timings(id, R1).unwrap();
    idle(&r);
    let cuts = r.job(id).unwrap().split_points;
    let calls = env.fake.lookups.load(Ordering::SeqCst);
    let mut fresh = cuts.clone();
    for (p, at) in fresh.iter_mut().zip([16000, 38000]) {
        p.id += 1000;
        p.at_ms = at;
    }
    r.set_split_points(id, fresh).unwrap();
    idle(&r);
    assert!(!r.job(id).unwrap().album_timings);
    assert!(env.fake.lookups.load(Ordering::SeqCst) > calls);
    r.restore_splits(id, cuts, Some(R1), true, None).unwrap();
    idle(&r);
    assert!(r.job(id).unwrap().album_timings);
    assert_eq!(r.segments(id).unwrap()[2].title, "Gamma");
}

#[test]
fn keep_one_track_across_undo_and_offline_restart_despite_quiet_gaps() {
    let env = Env::new("one-cut");
    let r = env.runner();
    manual(&r);
    let id = r.add(&[long_item(&env.long_file())]).unwrap()[0];
    idle(&r);
    let detected = r.job(id).unwrap().split_points;
    assert_eq!(detected.len(), 2);
    r.set_split_points(id, vec![]).unwrap();
    idle(&r);
    r.use_release_keep_splits(id, R1).unwrap();
    idle(&r);
    assert_eq!(r.segments(id).unwrap().len(), 1);
    r.restore_splits(id, detected, None, true, None).unwrap();
    idle(&r);
    assert_eq!(r.segments(id).unwrap().len(), 3);
    r.restore_splits(id, vec![], None, true, None).unwrap();
    idle(&r);
    drop(r);
    for (offline, open_cuts) in [(0, false), (1, false), (1, true)] {
        env.fake.offline.store(offline, Ordering::SeqCst);
        let r = env.runner();
        if open_cuts {
            r.split_analysis(id).unwrap();
        }
        assert!(r.run_next());
        let job = r.job(id).unwrap();
        assert_eq!(job.release_id.as_deref(), Some(R1));
        assert!(job.split_points.is_empty());
        assert_eq!(r.segments(id).unwrap().len(), 1);
        assert!(r
            .candidates(id)
            .unwrap()
            .candidates
            .iter()
            .any(|c| c.release.id == R1));
    }
}

#[test]
fn album_timings_reject_missing_or_repeated_numbered_discs() {
    let mut release = mb_release(R1, "g", "Two discs", &[("a", "One", 60)]);
    let mut second = release.media[0].clone();
    second.position = 2;
    release.media.push(second);
    assert!(pipeline::complete_tracklist(&release));
    for position in [3, 1] {
        release.media[1].position = position;
        let tracks = crate::identify::to_model(&release).tracks;
        assert!(crate::split::album_fits(120000, &tracks));
        assert!(pipeline::album_tracks(&release).is_err());
    }
}

#[test]
fn album_timings_reject_missing_or_repeated_track_positions() {
    let mut release = mb_release(R1, "g", "Album", &[("a", "One", 60), ("b", "Two", 60)]);
    for position in [3, 1] {
        release.media[0].tracks[1].position = position;
        let tracks = crate::identify::to_model(&release).tracks;
        assert!(crate::split::album_fits(120000, &tracks));
        assert!(pipeline::album_tracks(&release).is_err());
    }
}

#[test]
fn forget_completed_preserves_failed_and_waiting_jobs_but_discards_old_tags() {
    let env = Env::new("forget-in-place");
    let r = env.runner();
    r.set_settings(Settings {
        tag_in_place: true,
        ..r.settings()
    })
    .unwrap();
    let source = env.track("edit", 300., 21.);
    let id = r
        .add(&[tracks_item(std::slice::from_ref(&source))])
        .unwrap()[0];
    idle(&r);
    r.write(id, true).unwrap();
    let tagged = std::fs::read(&source).unwrap();
    let tags = env.dir.join(format!("data/data/history/{id}.json"));
    assert!(tags.exists());
    let failed = r
        .add(&[tracks_item(&[env.track("failed", 240., 21.)])])
        .unwrap()[0];
    let mut job = r.job(failed).unwrap();
    job.state = JobState::Failed {
        cause: "test".into(),
        next_step: "retry".into(),
        retries: false,
    };
    r.lock().put(job.clone()).unwrap();
    let waiting = r
        .add(&[tracks_item(&[env.track("waiting", 380., 21.)])])
        .unwrap()[0];
    let expected = vec![job, r.job(waiting).unwrap()];
    r.clear_history(&[id]).unwrap();
    r.forget_completed().unwrap();
    r.forget_completed().unwrap();
    assert_eq!(r.jobs(), expected);
    drop(r);
    let r = env.runner();
    assert_eq!(r.jobs(), expected);
    assert!(!tags.exists());
    assert!(r.lock().store.committed_history().is_empty());
    assert!(r.undo(id).is_err());
    assert_eq!(std::fs::read(source).unwrap(), tagged);
}

#[test]
fn restart_prunes_only_orphan_inputs_after_queue_save() {
    let env = Env::new("forget-inputs");
    let root = env.dir.join("data");
    let r = env.runner();
    let source = env.track("finished", 300., 21.);
    let id = r
        .add(&[tracks_item(std::slice::from_ref(&source))])
        .unwrap()[0];
    idle(&r);
    r.write(id, true).unwrap();
    let active = env.track("waiting", 270., 21.);
    let mut next = tracks_item(std::slice::from_ref(&active));
    next.files[0].id = 801;
    r.add(&[next]).unwrap();
    r.bind_input(800, &source).unwrap();
    r.bind_input(801, &active).unwrap();
    // Simulate interruption between st.save(pending) and forgetting input 800.
    let pending = r.jobs().into_iter().filter(|j| j.id != id).collect();
    r.lock().save(pending).unwrap();
    drop(r);
    let r = env.runner();
    assert!(!root.join("outputs/800.input.json").exists());
    outputs::load_input(&root, 801, &active).unwrap();
    r.forget_completed().unwrap();
    outputs::load_input(&root, 801, &active).unwrap();
    assert!(source.exists());
}

#[test]
fn forget_completed_retains_commit_until_stale_journal_is_resolved() {
    let env = Env::new("forget-recovery");
    let root = env.dir.join("data");
    let r = env.runner();
    let source = env.track("a", 300., 21.);
    let id = r
        .add(&[tracks_item(std::slice::from_ref(&source))])
        .unwrap()[0];
    r.bind_input(800, &source).unwrap();
    idle(&r);
    r.write(id, true).unwrap();
    let output = files_in(&env.out()).remove(0);
    let bytes = std::fs::read(&output).unwrap();
    save_journal(
        &root,
        id,
        &Journal {
            written: vec![output.display().to_string()],
            ..Default::default()
        },
    )
    .unwrap();
    r.forget_completed().unwrap();
    assert!(r.jobs().is_empty());
    outputs::load_input(&root, 800, &source).unwrap();
    assert_eq!(r.lock().store.committed_history().len(), 1);
    drop(r);
    let r = env.runner();
    assert!(!root.join("outputs/800.input.json").exists());
    r.forget_completed().unwrap();
    assert!(r.lock().store.committed_history().is_empty());
    assert!(r.generated_audio_filter()(&output, None));
    assert_eq!(std::fs::read(output).unwrap(), bytes);
}

#[test]
fn forget_completed_retries_an_unreadable_manifest() {
    let env = Env::new("digest-retry");
    let r = env.runner();
    let id = r.add(&[tracks_item(&[env.track("a", 300., 21.)])]).unwrap()[0];
    idle(&r);
    r.write(id, true).unwrap();
    let output = files_in(&env.out()).remove(0);
    let manifest = env.dir.join(format!("data/outputs/{id}.json"));
    let saved = std::fs::read(&manifest).unwrap();
    std::fs::write(&manifest, b"[").unwrap();
    assert!(r.forget_completed().is_err());
    assert_eq!(std::fs::read(&manifest).unwrap(), b"[");
    assert_eq!(r.lock().store.committed_history().len(), 1);
    std::fs::write(&manifest, saved).unwrap();
    drop(r);
    let r = env.runner();
    r.forget_completed().unwrap();
    assert!(!manifest.exists());
    assert!(r.lock().store.committed_history().is_empty());
    assert!(r.generated_audio_filter()(&output, None));
}

#[test]
fn manual_tracklist_keeps_neighboring_unknown_tracks() {
    let env = Env::new("manual-unknown");
    let r = env.runner();
    manual(&r);
    r.pause_all();
    let id = r
        .add(&[long_item(&env.track("unknown", 440.0, 36.0))])
        .unwrap()[0];

    r.set_split_points(
        id,
        [12000, 24000]
            .into_iter()
            .map(|at_ms| SplitPoint {
                id: at_ms,
                at_ms,
                check: false,
                starts_side: false,
                gap_from_ms: None,
            })
            .collect(),
    )
    .unwrap();
    r.set_tracklist_only(id, true).unwrap();

    let text = r.export_tracklist(id).unwrap();
    assert_eq!(
        text.lines().collect::<Vec<_>>(),
        ["00:00 Unknown", "00:12 Unknown", "00:24 Unknown"]
    );
    r.resume_all();
    idle(&r);
    assert_eq!(r.export_tracklist(id).unwrap(), text);
    r.pause_all();
    let mut cuts = r.job(id).unwrap().split_points;
    cuts[0].at_ms = 13000;
    r.set_split_points(id, cuts).unwrap();
    let text = text.replace("00:12", "00:13");
    assert_eq!(r.export_tracklist(id).unwrap(), text);
    r.resume_all();
    idle(&r);
    r.write(id, false).unwrap();
    assert_eq!(
        std::fs::read_to_string(&files_in(&env.out())[0]).unwrap(),
        text
    );
}

#[test]
fn manual_cuts_survive_failed_lookup_then_hints_or_release_pick() {
    for pick in [false, true] {
        let env = Env::new(if pick { "retry-pick" } else { "retry-hints" });
        let r = env.runner();
        let mut settings = r.settings();
        settings.trim_silence = false;
        r.set_settings(settings).unwrap();
        let id = r
            .add(&[long_item(&env.track("continuous", 440.0, 67.0))])
            .unwrap()[0];
        idle(&r);
        let draft = r.job(id).unwrap().split_points;
        let points = [20000, 45000]
            .into_iter()
            .map(|at_ms| SplitPoint {
                id: at_ms,
                at_ms,
                check: false,
                starts_side: false,
                gap_from_ms: None,
            })
            .collect();
        r.apply_manual_cuts(id, points, None, &draft, 67000)
            .unwrap();
        env.fake.offline.store(1, Ordering::SeqCst);
        assert!(r.run_next());
        assert!(matches!(state(&r, id), JobState::Failed { .. }));
        if !pick {
            r.set_hints(id, Hints::default()).unwrap();
            idle(&r);
            assert_eq!(r.lock().work(id).segments.len(), 3);
        }
        r.use_release_keep_splits(id, R1).unwrap();
        idle(&r);
        assert_eq!(r.write(id, false).unwrap().files, 3);
        let mut lengths: Vec<_> = files_in(&env.out())
            .iter()
            .map(|p| crate::audio::probe_path(p).unwrap().length_ms)
            .collect();
        lengths.sort_unstable();
        assert_eq!(lengths, [20000, 22000, 25000]);
    }
}

/// Set end times (§4): a track with an end stops there; the audio up to the next start, and after the last end, goes
/// into no file. Ends that no longer fit the cuts are dropped.
#[test]
fn manual_end_times_leave_gaps_out_of_every_file() {
    let env = Env::new("manual-ends");
    let r = env.runner();
    let mut settings = r.settings();
    settings.trim_silence = false;
    r.set_settings(settings).unwrap();
    let id = r
        .add(&[long_item(&env.track("continuous", 440.0, 67.0))])
        .unwrap()[0];
    idle(&r);
    let draft = r.job(id).unwrap().split_points;
    let point = |at_ms, gap_from_ms| SplitPoint {
        id: at_ms,
        at_ms,
        check: false,
        starts_side: false,
        gap_from_ms,
    };
    let points = vec![point(20000, None), point(45000, Some(40000))];
    r.apply_manual_cuts(id, points, Some(60000), &draft, 67000)
        .unwrap();
    let job = r.job(id).unwrap();
    assert_eq!(job.split_points[1].gap_from_ms, Some(40000));
    assert_eq!(job.end_ms, Some(60000));
    let (_, segments, length) = r.split_snapshot(id).unwrap();
    assert_eq!(length, 67000);
    let spans: Vec<_> = segments.iter().map(|s| (s.start_ms, s.length_ms)).collect();
    assert_eq!(spans, [(0, 20000), (20000, 20000), (45000, 15000)]);
    r.use_release_keep_splits(id, R1).unwrap();
    idle(&r);
    assert_eq!(r.write(id, false).unwrap().files, 3);
    let mut lengths: Vec<_> = files_in(&env.out())
        .iter()
        .map(|p| crate::audio::probe_path(p).unwrap().length_ms)
        .collect();
    lengths.sort_unstable();
    assert_eq!(lengths, [15000, 20000, 20000]);

    // A gap or an end outside its track is refused; moving a cut past its gap drops the gap.
    let now = r.job(id).unwrap().split_points;
    for (points, end) in [
        (vec![point(20000, None), point(45000, Some(20000))], None),
        (vec![point(20000, None), point(45000, Some(45000))], None),
        (vec![point(20000, None), point(45000, None)], Some(45000)),
        (vec![point(20000, None), point(45000, None)], Some(67000)),
    ] {
        assert!(r.apply_manual_cuts(id, points, end, &now, 67000).is_err());
    }
}

#[cfg(target_os = "macos")]
#[test]
fn picker_metadata_change_allows_read_only_use_of_the_same_recording() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    let env = Env::new("picker-attribute");
    let path = env.track("picker", 440.0, 3.0);
    let proof = outputs::capture(&path).unwrap();
    let mode = fs::metadata(&path).unwrap().permissions().mode();
    fs::set_permissions(&path, fs::Permissions::from_mode(mode ^ 0o100)).unwrap();
    proof.checked_handle(false).unwrap();
    assert!(proof.checked_handle(true).is_err());
    fs::rename(&path, env.dir.join("original.wav")).unwrap();
    fs::copy(env.dir.join("original.wav"), &path).unwrap();
    assert!(proof.checked_handle(false).is_err());
}

#[test]
fn automatic_and_explicit_tracklists_keep_their_mode_on_restart() {
    let env = Env::new("unknown-restart");
    let path = env.dir.join("in/short.wav");
    wav(&path, &[(440.0, 12.0), (0.0, 2.0), (550.0, 12.0)]);
    let r = env.runner();
    let id = r.add(&[long_item(&path)]).unwrap()[0];
    idle(&r);
    let points = r.job(id).unwrap().split_points;
    assert!(!points.is_empty());
    let auto = r.export_tracklist(id).unwrap();
    assert_eq!(auto.lines().count(), 1);
    drop(r);
    let r = env.runner();
    idle(&r);
    assert_eq!(r.export_tracklist(id).unwrap(), auto);
    let length = r.split_analysis(id).unwrap().length_ms();
    r.apply_manual_cuts(id, points.clone(), None, &points, length)
        .unwrap();
    let manual = r.export_tracklist(id).unwrap();
    assert_eq!(manual.lines().count(), points.len() + 1);
    r.restore_splits(id, points.clone(), None, false, None)
        .unwrap();
    assert_eq!(r.export_tracklist(id).unwrap(), auto);
    r.restore_splits(id, points, None, true, None).unwrap();
    assert_eq!(r.export_tracklist(id).unwrap(), manual);
    drop(r);
    let r = env.runner();
    idle(&r);
    assert_eq!(r.export_tracklist(id).unwrap(), manual);
}

#[test]
fn undo_during_identification_counts_the_restored_tracks() {
    let env = Env::new("undo-progress");
    let r = env.runner();
    manual(&r);
    let id = r.add(&[long_item(&env.long_file())]).unwrap()[0];
    idle(&r);
    let detected = r.job(id).unwrap().split_points;
    assert_eq!(detected.len(), 2);
    r.set_split_points(id, vec![]).unwrap();
    idle(&r);
    r.restore_splits(id, detected, None, true, None).unwrap();
    // The worker starts identifying the three tracks, then the user presses Undo.
    let (running, gen, _) = r.shared.next().unwrap();
    assert_eq!(running, id);
    r.shared.progress(id, gen, Phase::Fingerprinting, 0, 3);
    r.restore_splits(id, vec![], None, true, None).unwrap();
    assert_eq!(
        state(&r, id),
        JobState::Fingerprinting {
            progress: Progress { done: 0, total: 1 }
        }
    );
}

/// B41: Windows flushes a file only through a handle that may write; through a read-only one it denies access. The
/// recovery journal (saved over an earlier one) and a staged track are both flushed before they are renamed.
#[test]
fn journal_and_staged_track_are_flushed_through_writable_handles() {
    use std::io::Write;
    let env = Env::new("flush-handles");
    let root = env.dir.join("data");
    save_journal(&root, 41, &Journal::default()).unwrap();
    save_journal(&root, 41, &Journal::default()).unwrap();
    std::fs::create_dir_all(env.out()).unwrap();
    let dest = env.out().join("flushed.wav");
    super::publication::write(
        &root,
        41,
        &dest,
        |_, mut file| {
            file.write_all(b"staged audio")
                .map_err(|e| JobError::Io(e.to_string()))
        },
        |_| Ok(()),
    )
    .unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), b"staged audio");
}

/// B134: a planned path joins the output folder and the naming pattern's folders ("Artist/Album (Year)/NN Title")
/// with the platform's own separator only. On Windows it read `C:\...\out\Artist/Album (2008)/01 Title.wav`.
#[test]
fn planned_paths_use_only_the_platforms_separator() {
    let env = Env::new("separators");
    let path = env.track("a", 300.0, 21.0);
    let r = env.runner();
    let id = r.add(&[tracks_item(std::slice::from_ref(&path))]).unwrap()[0];
    idle(&r);
    let job = r.job(id).unwrap();
    let plan = r.plan(&mut r.lock(), &job).unwrap();
    let foreign = if cfg!(windows) { '/' } else { '\\' };
    assert!(!plan.files.is_empty());
    for f in &plan.files {
        let dest = f.dest.display().to_string();
        assert!(f.dest.starts_with(env.out()), "{dest}");
        assert!(!dest.contains(foreign), "{dest}");
        // The pattern's folders are real path components, not one name with slashes in it.
        assert!(
            f.dest.strip_prefix(env.out()).unwrap().components().count() >= 3,
            "{dest}"
        );
    }
}

/// B210: where the volume has no exclusive rename, a track is published by copying into a new file. That copy is
/// private too.
#[test]
#[cfg(unix)]
fn queued_copy_fallback_is_private() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let env = Env::new("queued-copy-private");
    let r = env.runner();
    let path = env.track("a", 300.0, 21.0);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let id = r.add(&[tracks_item(std::slice::from_ref(&path))]).unwrap()[0];
    idle(&r);
    r.bind_input(r.job(id).unwrap().files[0].id, &path).unwrap();
    super::publication::NO_EXCLUSIVE_RENAME.with(|c| c.set(true));
    let written = r.write_verified(id, true);
    super::publication::NO_EXCLUSIVE_RENAME.with(|c| c.set(false));
    written.unwrap();
    assert!(
        super::publication::COPIED.with(|c| c.get()) > 0,
        "the copy fallback ran"
    );
    let files = files_in(&env.out());
    assert!(!files.is_empty());
    for file in files {
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o077,
            0,
            "{}",
            file.display()
        );
    }
}

/// B208: Undo writes the recording's old tags into a temporary file and puts it over the recording. Windows replaces
/// a file (ReplaceFileW) only with a temporary file nobody holds open for writing, so Undo lets go of its own handle
/// first.
#[test]
fn undo_lets_go_of_its_temporary_file_before_replacing_the_recording() {
    let env = Env::new("undo-replace");
    let r = env.runner();
    let a = env.track("a", 300.0, 21.0);
    let before = std::fs::read(&a).unwrap();
    let mut settings = r.settings();
    settings.tag_in_place = true;
    r.set_settings(settings).unwrap();
    let id = r.add(&[tracks_item(std::slice::from_ref(&a))]).unwrap()[0];
    idle(&r);
    r.bind_input(r.job(id).unwrap().files[0].id, &a).unwrap();
    r.write_verified(id, false).unwrap();
    assert_ne!(std::fs::read(&a).unwrap(), before, "tagged in place");
    r.undo(id).unwrap();
    assert_eq!(std::fs::read(&a).unwrap(), before);
}

// ---------- tagging by hand (MT3) ----------

/// Two tracks already tagged by another app, the queue offline: no identification and no release.
fn offline_tracks(env: &Env) -> (Runner, Id, Vec<PathBuf>) {
    env.fake.offline.store(1_000, Ordering::SeqCst);
    let a = env.track("a", 300., 3.);
    let b = env.track("b", 500., 3.);
    for (p, n) in [(&a, 1), (&b, 2)] {
        let old = tags::TagValues {
            title: Some(format!("Old {n}")),
            artist: Some("Old Artist".into()),
            label: Some("Kept Label".into()),
            track: Some(n),
            ..Default::default()
        };
        tags::write(p, &old, None, crate::model::Id3Version::V24).unwrap();
    }
    let r = env.runner();
    let id = r.add(&[tracks_item(&[a.clone(), b.clone()])]).unwrap()[0];
    // One try: offline, it waits to retry.
    assert!(r.run_next());
    assert!(matches!(
        state(&r, id),
        JobState::Failed { retries: true, .. }
    ));
    (r, id, vec![a, b])
}

fn set(v: &str) -> FieldEdit {
    FieldEdit::Set(v.into())
}

fn album_draft(job: &Job) -> ManualDraft {
    let mut d = ManualDraft::default();
    d.shared.album = set("Hand Album");
    d.shared.album_artist = set("Various Artists");
    d.shared.date = set("2001");
    for (n, f) in job.files.iter().enumerate() {
        let mut row = ManualRow::new(RowSource::File(f.id));
        row.title = set(&format!("Song {}", n + 1));
        row.track = set(&(n + 1).to_string());
        d.rows.push(row);
    }
    d
}

#[test]
fn a_job_with_no_release_is_tagged_by_hand_end_to_end() {
    let env = Env::new("manual-no-release");
    let (r, id, sources) = offline_tracks(&env);
    let before: Vec<Vec<u8>> = sources.iter().map(|p| std::fs::read(p).unwrap()).collect();
    let job = r.job(id).unwrap();
    assert!(job.release_id.is_none());
    assert!(
        r.tag_preview(id).is_err(),
        "no release: the automatic path stops"
    );
    r.start_manual(id, vec![]).unwrap();
    assert_eq!(r.job(id).unwrap().state, JobState::ReadyToWrite);
    r.set_manual(id, album_draft(&job)).unwrap();
    let preview = r.tag_preview(id).unwrap();
    let names: Vec<_> = preview.tracks.iter().map(|t| t.file_name.clone()).collect();
    assert_eq!(preview.tracks.len(), 2);
    assert_eq!(preview.tracks[0].title, "Song 1");
    assert!(preview.tracks.iter().all(|t| !t.unmatched && !t.stale_ids));
    let written = r.write(id, false).unwrap();
    assert_eq!(written.files, 2);
    let outs = wavs_in(&env.out());
    assert_eq!(outs.len(), 2, "{outs:?}");
    for (n, out) in outs.iter().enumerate() {
        // The preview named the very files the write made.
        assert!(names.contains(&out.file_name().unwrap().to_string_lossy().into_owned()));
        let v = tags::read(out).unwrap();
        assert_eq!(v.title.as_deref(), Some(format!("Song {}", n + 1).as_str()));
        assert_eq!(v.track, Some(n as u32 + 1));
        assert_eq!(v.album.as_deref(), Some("Hand Album"));
        assert_eq!(v.album_artist.as_deref(), Some("Various Artists"));
        assert_eq!(v.date.as_deref(), Some("2001"));
        // Fields the draft kept stay as the file had them; no ID is made up.
        assert_eq!(v.artist.as_deref(), Some("Old Artist"));
        assert_eq!(v.label.as_deref(), Some("Kept Label"));
        assert!(
            v.mb_release_id.is_none() && v.mb_recording_id.is_none() && v.acoustid_id.is_none()
        );
    }
    let after: Vec<Vec<u8>> = sources.iter().map(|p| std::fs::read(p).unwrap()).collect();
    assert_eq!(before, after, "the originals are untouched");
}

fn wavs_in(dir: &Path) -> Vec<PathBuf> {
    files_in(dir)
        .into_iter()
        .filter(|p| p.extension().is_some_and(|x| x == "wav"))
        .collect()
}

#[test]
fn a_hand_draft_survives_a_restart_and_stops_the_lookups() {
    let env = Env::new("manual-restart");
    let (r, id, _) = offline_tracks(&env);
    let draft = album_draft(&r.job(id).unwrap());
    r.start_manual(id, vec![]).unwrap();
    r.set_manual(id, draft.clone()).unwrap();
    let asked = env.fake.lookups.load(Ordering::SeqCst);
    assert!(!r.run_next(), "a job tagged by hand isn't looked up again");
    drop(r);
    let r = env.runner();
    let job = r.job(id).unwrap();
    assert_eq!(job.manual.as_ref(), Some(&draft));
    assert_eq!(job.state, JobState::ReadyToWrite);
    idle(&r);
    assert_eq!(env.fake.lookups.load(Ordering::SeqCst), asked);
    assert_eq!(r.tag_preview(id).unwrap().tracks[1].title, "Song 2");
    // Back to automatic: the draft goes and the lookups start again.
    r.discard_manual(id).unwrap();
    assert!(r.job(id).unwrap().manual.is_none());
    assert!(r.run_next());
}

#[test]
fn kept_ids_are_flagged_when_a_file_changes_identity_and_removed_on_request() {
    let env = Env::new("manual-ids");
    let (r, id, sources) = offline_tracks(&env);
    let old = tags::TagValues {
        title: Some("Old 1".into()),
        mb_recording_id: Some("00000000-0000-4000-8000-000000000001".into()),
        mb_release_id: Some("00000000-0000-4000-8000-000000000002".into()),
        ..Default::default()
    };
    tags::write(&sources[0], &old, None, crate::model::Id3Version::V24).unwrap();
    let job = r.job(id).unwrap();
    r.start_manual(id, vec![]).unwrap();
    let mut d = ManualDraft::default();
    for f in &job.files {
        let mut row = ManualRow::new(RowSource::File(f.id));
        row.title = set("New Title");
        d.rows.push(row);
    }
    r.set_manual(id, d.clone()).unwrap();
    let stale: Vec<bool> = r
        .tag_preview(id)
        .unwrap()
        .tracks
        .iter()
        .map(|t| t.stale_ids)
        .collect();
    assert_eq!(stale, [true, false], "only the file with IDs is flagged");
    d.ids = IdsEdit::Remove;
    r.set_manual(id, d).unwrap();
    assert!(r
        .tag_preview(id)
        .unwrap()
        .tracks
        .iter()
        .all(|t| !t.stale_ids));
    r.write(id, false).unwrap();
    for out in wavs_in(&env.out()) {
        let v = tags::read(&out).unwrap();
        assert!(
            v.mb_recording_id.is_none() && v.mb_release_id.is_none(),
            "{out:?}"
        );
    }
}

#[test]
fn files_left_out_of_the_selection_are_not_written() {
    let env = Env::new("manual-selection");
    let (r, id, _) = offline_tracks(&env);
    let job = r.job(id).unwrap();
    let first = job.files[0].id;
    assert!(
        r.start_manual(id, vec![12_345]).is_err(),
        "only the job's own files"
    );
    r.start_manual(id, vec![first]).unwrap();
    let mut d = album_draft(&job);
    d.selection = vec![first];
    r.set_manual(id, d).unwrap();
    assert_eq!(r.tag_preview(id).unwrap().tracks.len(), 1);
    assert_eq!(r.write(id, false).unwrap().files, 1);
    assert_eq!(wavs_in(&env.out()).len(), 1);
}

#[test]
fn a_draft_refuses_values_it_cannot_write() {
    let env = Env::new("manual-bad");
    let (r, id, _) = offline_tracks(&env);
    let job = r.job(id).unwrap();
    r.start_manual(id, vec![]).unwrap();
    let mut d = album_draft(&job);
    d.rows[0].track = set("two");
    r.set_manual(id, d.clone()).unwrap();
    assert!(r.tag_preview(id).is_err());
    d.rows[0].track = set("1");
    d.shared.album = set("  ");
    r.set_manual(id, d.clone()).unwrap();
    assert!(
        r.tag_preview(id).is_err(),
        "a blank value is neither kept nor removed"
    );
    d.shared.album = FieldEdit::Remove;
    d.rows.push(ManualRow::new(RowSource::Segment(0)));
    assert!(
        r.set_manual(id, d).is_err(),
        "a track has no long-file parts"
    );
    assert!(r.set_manual_cover(id, b"not a picture").is_err());
    assert!(r.set_manual_cover(id, DARK).is_ok());
    assert_eq!(r.job(id).unwrap().manual.unwrap().cover, CoverEdit::Picked);
}

#[test]
fn a_long_file_tagged_by_hand_before_its_analysis_ends_still_gets_its_parts() {
    let env = Env::new("manual-long");
    let r = env.runner();
    let id = r.add(&[long_item(&env.long_file())]).unwrap()[0];
    // Edit Tags while the analysis is still to come.
    r.start_manual(id, vec![]).unwrap();
    let mut d = r.job(id).unwrap().manual.unwrap();
    d.shared.album = set("Hand Long");
    r.set_manual(id, d).unwrap();
    idle(&r);
    let job = r.job(id).unwrap();
    assert!(job.manual.is_some());
    let preview = r.tag_preview(id).unwrap();
    assert!(preview.splits && !preview.tracks.is_empty());
    assert!(preview.tracks.iter().all(|t| !t.unmatched));
    assert_eq!(
        r.write(id, true).unwrap().files as usize,
        preview.tracks.len()
    );
    for out in wavs_in(&env.out()) {
        assert_eq!(
            tags::read(&out).unwrap().album.as_deref(),
            Some("Hand Long")
        );
    }
}

#[test]
fn a_hand_tagged_job_stopped_while_writing_reopens_ready_without_a_lookup() {
    let env = Env::new("manual-writing");
    let (r, id, _) = offline_tracks(&env);
    r.start_manual(id, vec![]).unwrap();
    drop(r);
    // The app stopped mid-write (no journal left, as after its files were put back).
    let mut store = crate::store::Store::open(&env.config().root).unwrap();
    let mut jobs = store.queue().to_vec();
    jobs[0].state = JobState::Writing {
        progress: Progress { done: 0, total: 2 },
    };
    store.save_queue(jobs).unwrap();
    drop(store);
    let asked = env.fake.lookups.load(Ordering::SeqCst);
    let r = env.runner();
    assert_eq!(state(&r, id), JobState::ReadyToWrite);
    assert!(!r.run_next());
    assert_eq!(env.fake.lookups.load(Ordering::SeqCst), asked);
}

#[test]
fn a_long_file_tagged_by_hand_writes_after_a_restart_offline() {
    // Analysed online before the app closed, or never analysed at all.
    for analysed_first in [true, false] {
        let env = Env::new(if analysed_first {
            "manual-long-off-a"
        } else {
            "manual-long-off-b"
        });
        if !analysed_first {
            env.fake.offline.store(1_000, Ordering::SeqCst);
        }
        let r = env.runner();
        let id = r.add(&[long_item(&env.long_file())]).unwrap()[0];
        if analysed_first {
            idle(&r);
        }
        r.start_manual(id, vec![]).unwrap();
        let mut d = r.job(id).unwrap().manual.unwrap();
        d.shared.album = set("Hand Long");
        r.set_manual(id, d).unwrap();
        if !analysed_first {
            assert!(r.run_next());
        }
        drop(r);
        env.fake.offline.store(1_000, Ordering::SeqCst);
        let asked = env.fake.lookups.load(Ordering::SeqCst);
        let r = env.runner();
        for _ in 0..5 {
            if !r.run_next() {
                break;
            }
        }
        assert_eq!(
            env.fake.lookups.load(Ordering::SeqCst),
            asked,
            "{analysed_first}"
        );
        assert!(
            matches!(
                state(&r, id),
                JobState::ReadyToWrite | JobState::NeedsYourPick { .. }
            ),
            "{analysed_first}: {:?}",
            state(&r, id)
        );
        let preview = r.tag_preview(id).unwrap();
        assert!(
            preview.splits && preview.tracks.len() > 1,
            "{analysed_first}"
        );
        assert_eq!(
            r.write(id, true).unwrap().files as usize,
            preview.tracks.len()
        );
        for out in wavs_in(&env.out()) {
            assert_eq!(
                tags::read(&out).unwrap().album.as_deref(),
                Some("Hand Long")
            );
        }
    }
}

#[test]
fn a_long_file_kept_whole_by_hand_stays_one_track_after_a_restart_offline() {
    let env = Env::new("manual-long-whole");
    let r = env.runner();
    let id = r.add(&[long_item(&env.long_file())]).unwrap()[0];
    idle(&r);
    r.set_split_points(id, vec![]).unwrap();
    idle(&r);
    r.start_manual(id, vec![]).unwrap();
    let mut d = r.job(id).unwrap().manual.unwrap();
    d.shared.album = set("Whole");
    r.set_manual(id, d).unwrap();
    drop(r);
    env.fake.offline.store(1_000, Ordering::SeqCst);
    let r = env.runner();
    for _ in 0..5 {
        if !r.run_next() {
            break;
        }
    }
    assert!(r.job(id).unwrap().split_points.is_empty());
    assert_eq!(r.tag_preview(id).unwrap().tracks.len(), 1);
}

#[test]
fn a_hand_tagged_long_file_retried_live_offline_still_fails_and_waits() {
    let env = Env::new("manual-long-retry");
    env.fake.offline.store(1_000, Ordering::SeqCst);
    let r = env.runner();
    let id = r.add(&[long_item(&env.long_file())]).unwrap()[0];
    r.start_manual(id, vec![]).unwrap();
    assert!(r.run_next());
    // A live retry (not a reopen) still needs the network.
    r.retry(id).unwrap();
    assert!(r.run_next());
    assert!(
        matches!(state(&r, id), JobState::Failed { retries: true, .. }),
        "{:?}",
        state(&r, id)
    );
}

#[test]
fn a_long_file_tagged_by_hand_before_its_first_stage_writes_after_a_restart_offline() {
    let env = Env::new("manual-long-waiting");
    let r = env.runner();
    let id = r.add(&[long_item(&env.long_file())]).unwrap()[0];
    r.start_manual(id, vec![]).unwrap();
    let mut d = r.job(id).unwrap().manual.unwrap();
    d.shared.album = set("Early");
    r.set_manual(id, d).unwrap();
    drop(r);
    // Saved before its first stage ran: Waiting, with no cuts yet.
    let mut store = crate::store::Store::open(&env.config().root).unwrap();
    let mut jobs = store.queue().to_vec();
    jobs[0].state = JobState::Waiting;
    jobs[0].split_points.clear();
    jobs[0].hand_points = false;
    store.save_queue(jobs).unwrap();
    drop(store);
    env.fake.offline.store(1_000, Ordering::SeqCst);
    let asked = env.fake.lookups.load(Ordering::SeqCst);
    let r = env.runner();
    assert!(r.run_next());
    assert_eq!(env.fake.lookups.load(Ordering::SeqCst), asked);
    assert!(
        matches!(
            state(&r, id),
            JobState::ReadyToWrite | JobState::NeedsYourPick { .. }
        ),
        "{:?}",
        state(&r, id)
    );
    assert!(r.tag_preview(id).unwrap().tracks.len() > 1);
}

/// MT9: a source moved away and put back unchanged is the same recording on every platform (Linux refused it: a
/// rename changes the status time), while one whose audio changed meanwhile is still refused.
#[test]
#[cfg(not(target_os = "android"))]
fn a_source_put_back_unchanged_is_written_and_a_changed_one_refused() {
    let env = Env::new("put-back");
    let r = env.runner();
    let a = env.track("a", 300., 21.);
    let id = r.add(&[tracks_item(std::slice::from_ref(&a))]).unwrap()[0];
    idle(&r);
    r.bind_input(r.job(id).unwrap().files[0].id, &a).unwrap();
    let away = a.with_extension("moved");
    std::fs::rename(&a, &away).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::rename(&away, &a).unwrap();
    r.write_verified(id, false).unwrap();

    let b = env.track("b", 320., 25.);
    let id = r.add(&[tracks_item(std::slice::from_ref(&b))]).unwrap()[0];
    idle(&r);
    r.bind_input(r.job(id).unwrap().files[0].id, &b).unwrap();
    let mut bytes = std::fs::read(&b).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    let modified = std::fs::metadata(&b).unwrap().modified().unwrap();
    let away = b.with_extension("moved");
    std::fs::rename(&b, &away).unwrap();
    std::fs::write(&away, &bytes).unwrap();
    // Same size and modification time as before: only the checksum can tell the audio changed.
    std::fs::File::options()
        .write(true)
        .open(&away)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    std::fs::rename(&away, &b).unwrap();
    assert_eq!(std::fs::metadata(&b).unwrap().modified().unwrap(), modified);
    let refused = r.write_verified(id, false).unwrap_err().to_string();
    assert!(
        refused.contains("changed or cannot be verified"),
        "{refused}"
    );
}

// ---------- lyrics (E145, §5.4) ----------

fn song(id: u64, words: &str) -> crate::lyrics::Song {
    crate::lyrics::Song {
        id,
        artist: "Artist".into(),
        title: "Alpha".into(),
        album: None,
        duration_s: 21.0,
        plain: words.into(),
        instrumental: false,
    }
}

/// A one-track job at Ready to Write, lyrics lookup on or off, LRCLIB answering `answer`.
fn lyrics_job(env: &mut Env, on: bool, answer: crate::lyrics::Outcome) -> (Runner, Id, PathBuf) {
    *env.fake.lyrics.lock().unwrap() = answer;
    let r = env.runner();
    let a = env.track("a", 300., 21.);
    let mut settings = r.settings();
    settings.lyrics_lookup = on;
    r.set_settings(settings).unwrap();
    let id = r.add(&[tracks_item(std::slice::from_ref(&a))]).unwrap()[0];
    idle(&r);
    assert_eq!(r.job(id).unwrap().state, JobState::ReadyToWrite);
    r.bind_input(r.job(id).unwrap().files[0].id, &a).unwrap();
    (r, id, a)
}

fn written_lyrics(env: &Env) -> Option<String> {
    let out = files_in(&env.out())
        .into_iter()
        .find(|p| p.extension().is_some_and(|e| e == "wav"))
        .expect("a written track");
    tags::read(&out).unwrap().lyrics
}

fn lyrics_kind(r: &Runner, id: Id) -> Option<crate::model::LyricsKind> {
    r.tag_preview(id).unwrap().tracks[0]
        .lyrics
        .as_ref()
        .map(|l| l.kind)
}

#[test]
fn lyrics_off_asks_nothing_and_writes_none() {
    let mut env = Env::new("lyrics-off");
    let (r, id, _) = lyrics_job(
        &mut env,
        false,
        crate::lyrics::Outcome::Found(song(1, "la la")),
    );
    assert_eq!(lyrics_kind(&r, id), None);
    r.write_verified(id, false).unwrap();
    assert_eq!(env.fake.lyrics_asked.load(Ordering::SeqCst), 0);
    assert_eq!(written_lyrics(&env), None);
}

#[test]
fn found_lyrics_are_looked_up_before_write_and_written_once() {
    let mut env = Env::new("lyrics-found");
    let (r, id, _) = lyrics_job(
        &mut env,
        true,
        crate::lyrics::Outcome::Found(song(1, "la la")),
    );
    assert_eq!(lyrics_kind(&r, id), Some(crate::model::LyricsKind::Found));
    // Settled: the idle worker doesn't ask again.
    idle(&r);
    r.write_verified(id, false).unwrap();
    assert_eq!(env.fake.lyrics_asked.load(Ordering::SeqCst), 1);
    assert_eq!(written_lyrics(&env).as_deref(), Some("la la"));
}

#[test]
fn lyrics_a_file_has_are_kept_and_not_asked_for() {
    let env = Env::new("lyrics-kept");
    *env.fake.lyrics.lock().unwrap() = crate::lyrics::Outcome::Found(song(1, "theirs"));
    let a = env.track("a", 300., 21.);
    let own = tags::TagValues {
        lyrics: Some("mine".into()),
        ..Default::default()
    };
    tags::write(&a, &own, None, crate::model::Id3Version::V24).unwrap();
    let r = env.runner();
    let mut settings = r.settings();
    settings.lyrics_lookup = true;
    r.set_settings(settings).unwrap();
    let id = r.add(&[tracks_item(std::slice::from_ref(&a))]).unwrap()[0];
    idle(&r);
    r.bind_input(r.job(id).unwrap().files[0].id, &a).unwrap();
    assert_eq!(lyrics_kind(&r, id), Some(crate::model::LyricsKind::Kept));
    r.write_verified(id, false).unwrap();
    assert_eq!(env.fake.lyrics_asked.load(Ordering::SeqCst), 0);
    assert_eq!(written_lyrics(&env).as_deref(), Some("mine"));
}

#[test]
fn unsure_lyrics_are_written_only_once_chosen() {
    let mut env = Env::new("lyrics-choose");
    let choices = vec![song(1, "studio words"), song(2, "live words")];
    let (r, id, _) = lyrics_job(&mut env, true, crate::lyrics::Outcome::Choose(choices));
    let view = r.tag_preview(id).unwrap().tracks[0].lyrics.clone().unwrap();
    assert_eq!(view.kind, crate::model::LyricsKind::Choose);
    assert_eq!(view.songs.iter().map(|s| s.id).collect::<Vec<_>>(), [1, 2]);
    assert!(
        r.choose_lyrics(id, 0, Some(9)).is_err(),
        "not one of the choices"
    );
    r.choose_lyrics(id, 0, Some(2)).unwrap();
    let view = r.tag_preview(id).unwrap().tracks[0].lyrics.clone().unwrap();
    assert_eq!(
        (view.kind, view.chosen),
        (crate::model::LyricsKind::Chosen, Some(2))
    );
    r.write_verified(id, false).unwrap();
    assert_eq!(written_lyrics(&env).as_deref(), Some("live words"));
    assert_eq!(env.fake.lyrics_asked.load(Ordering::SeqCst), 1);
}

#[test]
fn unsure_lyrics_left_unchosen_or_refused_write_nothing() {
    for refuse in [false, true] {
        let mut env = Env::new(if refuse {
            "lyrics-none"
        } else {
            "lyrics-unchosen"
        });
        let choices = vec![song(1, "studio words"), song(2, "live words")];
        let (r, id, _) = lyrics_job(&mut env, true, crate::lyrics::Outcome::Choose(choices));
        if refuse {
            r.choose_lyrics(id, 0, Some(1)).unwrap();
            r.choose_lyrics(id, 0, None).unwrap();
            assert_eq!(
                lyrics_kind(&r, id),
                Some(crate::model::LyricsKind::NoLyrics)
            );
        }
        r.write_verified(id, false).unwrap();
        assert_eq!(written_lyrics(&env), None);
    }
}

/// Turned on at the last moment: a certain match is still written, an unsure one isn't.
#[test]
fn a_track_unsettled_at_write_gets_only_certain_lyrics() {
    for (answer, want) in [
        (crate::lyrics::Outcome::Found(song(1, "sure")), Some("sure")),
        (
            crate::lyrics::Outcome::Choose(vec![song(1, "a"), song(2, "b")]),
            None,
        ),
    ] {
        let mut env = Env::new("lyrics-late");
        let (r, id, _) = lyrics_job(&mut env, false, answer);
        let mut settings = r.settings();
        settings.lyrics_lookup = true;
        r.set_settings(settings).unwrap();
        r.write_verified(id, false).unwrap();
        assert_eq!(env.fake.lyrics_asked.load(Ordering::SeqCst), 1);
        assert_eq!(written_lyrics(&env).as_deref(), want);
    }
}

#[test]
fn a_changed_title_asks_again() {
    let mut env = Env::new("lyrics-stale");
    let (r, id, _) = lyrics_job(&mut env, true, crate::lyrics::Outcome::Found(song(1, "la")));
    assert_eq!(env.fake.lyrics_asked.load(Ordering::SeqCst), 1);
    let plan = {
        let mut st = r.lock();
        let job = st.job(id).unwrap();
        r.plan(&mut st, &job).unwrap()
    };
    let old = lyrics::query(&plan, 0);
    let saved = lyrics::load(&env.dir.join("data"), id);
    assert!(lyrics::current(&saved, 0, &old.key()).is_some());
    let moved = crate::lyrics::Query {
        title: "Alpha (Live)".into(),
        ..old
    };
    assert!(lyrics::current(&saved, 0, &moved.key()).is_none());
}

/// No network: the track says LRCLIB wasn't reached and is asked again later, not written as having no lyrics.
#[test]
fn lyrics_wait_for_lrclib_when_it_cant_be_reached() {
    let mut env = Env::new("lyrics-offline");
    env.fake.lyrics_offline.store(1, Ordering::SeqCst);
    let mut cfg_retry = env.config();
    cfg_retry.retry_after = Duration::from_secs(3600);
    *env.fake.lyrics.lock().unwrap() = crate::lyrics::Outcome::Found(song(1, "la"));
    let r = Runner::open(cfg_retry, env.fake.clone()).unwrap();
    let a = env.track("a", 300., 21.);
    let mut settings = r.settings();
    settings.lyrics_lookup = true;
    r.set_settings(settings).unwrap();
    let id = r.add(&[tracks_item(std::slice::from_ref(&a))]).unwrap()[0];
    idle(&r);
    assert_eq!(env.fake.lyrics_asked.load(Ordering::SeqCst), 1);
    assert_eq!(
        lyrics_kind(&r, id),
        Some(crate::model::LyricsKind::Unreachable)
    );
    // It waits: the idle worker doesn't ask again before the retry time.
    idle(&r);
    assert_eq!(env.fake.lyrics_asked.load(Ordering::SeqCst), 1);
    r.lock().work(id).lyrics_retry_at = None;
    idle(&r);
    assert_eq!(lyrics_kind(&r, id), Some(crate::model::LyricsKind::Found));
}

/// A server error is an outage too: LRCLIB not reached, asked again later, never No lyrics on LRCLIB; and Write
/// doesn't ask while the retry waits.
#[test]
fn a_server_error_waits_like_an_outage_and_write_does_not_wait_on_it() {
    let mut env = Env::new("lyrics-500");
    env.fake.lyrics_500.store(true, Ordering::SeqCst);
    env.fake.lyrics_offline.store(u32::MAX, Ordering::SeqCst);
    let mut cfg = env.config();
    cfg.retry_after = Duration::from_secs(3600);
    *env.fake.lyrics.lock().unwrap() = crate::lyrics::Outcome::Found(song(1, "la"));
    let r = Runner::open(cfg, env.fake.clone()).unwrap();
    let a = env.track("a", 300., 21.);
    let mut settings = r.settings();
    settings.lyrics_lookup = true;
    r.set_settings(settings).unwrap();
    let id = r.add(&[tracks_item(std::slice::from_ref(&a))]).unwrap()[0];
    idle(&r);
    assert_eq!(env.fake.lyrics_asked.load(Ordering::SeqCst), 1);
    assert_eq!(
        lyrics_kind(&r, id),
        Some(crate::model::LyricsKind::Unreachable)
    );
    r.bind_input(r.job(id).unwrap().files[0].id, &a).unwrap();
    r.write_verified(id, false).unwrap();
    assert_eq!(
        env.fake.lyrics_asked.load(Ordering::SeqCst),
        1,
        "Write asks nothing while the retry waits"
    );
    assert_eq!(written_lyrics(&env), None);
}
