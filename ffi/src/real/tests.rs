//! The real backend on the real core, with lookups answered from memory (no network) and WAVs made on the spot.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use hrx_core::acoustid::{self, Recording};
use hrx_core::model::{
    CoverEdit, FieldEdit, Id3Version, JobState, PickReason, QueueSection, RowSource,
};
use hrx_core::musicbrainz as mb;
use hrx_core::musicbrainz::pairing::PairReason;

use super::*;

const RATE: u32 = 11_025;
const REL: &str = "11111111-1111-1111-1111-111111111111";
/// A reissue of Album One with a bonus disc whose first track is also numbered 1.
const REISSUE: &str = "22222222-2222-2222-2222-222222222222";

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
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, b).unwrap();
}

fn release() -> mb::Release {
    mb::Release {
        id: REL.into(),
        title: "Album One".into(),
        artist: "Band".into(),
        artists: vec![],
        release_group: mb::ReleaseGroup {
            id: "g1".into(),
            title: Some("Album One".into()),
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
            track_count: 1,
            tracks: vec![mb::Track {
                id: "t-a".into(),
                recording_id: "a".into(),
                position: 1,
                number: "1".into(),
                title: "Alpha".into(),
                artist: "Band".into(),
                artists: vec![],
                length_ms: Some(21_000),
                isrcs: vec![],
            }],
        }],
        genres: vec![],
        tags: vec![],
        has_front_cover: Some(false),
        score: None,
    }
}

/// The reissue: Album One's disc plus a bonus disc, both starting at track 1.
fn reissue() -> mb::Release {
    let mut r = release();
    r.id = REISSUE.into();
    r.title = "Album One (Deluxe)".into();
    r.date = Some("2018-05-05".into());
    r.year = Some(2018);
    let mut bonus = r.media[0].clone();
    bonus.position = 2;
    bonus.tracks[0].id = "t-b".into();
    bonus.tracks[0].recording_id = "b".into();
    bonus.tracks[0].title = "Alpha (Live)".into();
    r.media.push(bonus);
    r
}

/// Lookups from memory: a recording of 15–28 s is track 1 of Album One (and of its reissue, when `reissue` is
/// set); nothing else is known.
#[derive(Default)]
struct Fake {
    reissue: AtomicBool,
    #[cfg(not(target_os = "android"))]
    musicbrainz: AtomicBool,
    applied: Mutex<Vec<(Option<String>, bool)>>,
    /// Edit Tags' searches go to a local test server (`mb_server`).
    services: Mutex<Option<Arc<Services>>>,
}

impl Lookups for Fake {
    fn acoustid(&self, _: &str, duration_s: u32) -> Result<Vec<Match>, IdentifyError> {
        if !(15..=28).contains(&duration_s) {
            return Ok(vec![]);
        }
        Ok(vec![Match {
            id: "a-a".into(),
            score: 0.95,
            recordings: vec![Recording {
                id: "a".into(),
                title: Some("Alpha".into()),
                duration_ms: None,
                artists: vec![],
                release_groups: vec![acoustid::ReleaseGroup {
                    id: "g1".into(),
                    title: Some("Album One".into()),
                    kind: Some("Album".into()),
                    secondary_kinds: vec![],
                    artists: vec![],
                    releases: std::iter::once(acoustid::Release {
                        id: REL.into(),
                        country: None,
                        year: None,
                        track_count: Some(1),
                        medium_count: Some(1),
                    })
                    .chain(
                        self.reissue
                            .load(Ordering::SeqCst)
                            .then(|| acoustid::Release {
                                id: REISSUE.into(),
                                country: None,
                                year: None,
                                track_count: Some(2),
                                medium_count: Some(2),
                            }),
                    )
                    .collect(),
                }],
            }],
        }])
    }
    fn release(&self, id: &str) -> Result<mb::Release, IdentifyError> {
        if id == REL {
            Ok(release())
        } else if id == REISSUE && self.reissue.load(Ordering::SeqCst) {
            Ok(reissue())
        } else {
            Err(IdentifyError::MusicBrainz(mb::MusicBrainzError::NotFound {
                id: id.into(),
            }))
        }
    }
    fn search(&self, _: Option<&str>, _: Option<&str>) -> Result<Vec<mb::Release>, IdentifyError> {
        Ok(vec![])
    }
    fn toc_lookup(&self, _: &[u64]) -> Result<Vec<mb::Release>, IdentifyError> {
        Ok(vec![])
    }
}

impl Outside for Fake {}

impl Keyed for Fake {
    #[cfg(not(target_os = "android"))]
    fn musicbrainz(&self) -> &AtomicBool {
        &self.musicbrainz
    }
    fn services(&self) -> Option<Arc<Services>> {
        self.services.lock().unwrap().clone()
    }
    fn apply(&self, s: &Settings) {
        self.applied
            .lock()
            .unwrap()
            .push((s.acoustid_api_key.clone(), s.wifi_only));
    }
}

struct Env {
    dir: PathBuf,
    fake: Arc<Fake>,
    real: Real,
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

impl Env {
    fn new(name: &str) -> Env {
        let dir = std::env::temp_dir().join(format!("hrx-real-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let fake = Arc::new(Fake::default());
        let f = fake.clone();
        let real = Real::open_with(dir.join("app"), dir.join("shared"), move |_| f).unwrap();
        Env { dir, fake, real }
    }

    fn file(&self, rel: &str, parts: &[(f32, f32)]) -> String {
        let p = self.dir.join("in").join(rel);
        wav(&p, parts);
        p.display().to_string()
    }

    /// Waits for job `id` to reach a state `done` accepts.
    fn wait(&self, id: u64, done: impl Fn(&JobState) -> bool) -> Job {
        let until = Instant::now() + Duration::from_secs(60);
        loop {
            let job = self.real.job(id).unwrap();
            if done(&job.state) {
                return job;
            }
            assert!(Instant::now() < until, "still {:?}", job.state);
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// A long file of four tones with 2 s of silence between them, 3 s of silence at each end.
    fn long_job(&self) -> u64 {
        let tone = |hz| (hz, 20.0);
        let parts = [
            (0.0, 3.0),
            tone(440.0),
            (0.0, 2.0),
            tone(550.0),
            (0.0, 2.0),
            tone(660.0),
            (0.0, 2.0),
            tone(770.0),
            (0.0, 3.0),
        ];
        let f = self.file("Band - Long (2008).wav", &parts);
        self.real.add(vec![f], AddWay::SplitLongFile).unwrap();
        let ids = self.real.start().unwrap();
        self.real.pause_job(ids[0]).unwrap();
        ids[0]
    }
}

struct Seen(Mutex<Vec<Change>>, AtomicBool);

impl Listener for Seen {
    fn changed(&self, change: Change) {
        self.1.store(true, Ordering::SeqCst);
        self.0.lock().unwrap().push(change);
    }
}

#[test]
fn add_reads_each_file_and_start_makes_the_jobs() {
    let env = Env::new("add");
    let seen = Arc::new(Seen(Mutex::new(vec![]), AtomicBool::new(false)));
    env.real.set_listener(Some(seen.clone()));
    let a = env.file("Band - Album One/01 Alpha.wav", &[(440.0, 21.0)]);
    let b = env.file("Band - Album One/02 Beta.wav", &[(550.0, 4.0)]);
    let items = env
        .real
        .add(
            vec![format!("file://{}", a.replace(' ', "%20")), b],
            AddWay::TagTracks,
        )
        .unwrap();
    assert_eq!(items.len(), 1);
    let item = &items[0];
    assert_eq!(item.what, AddedWhat::Tracks { count: 2 });
    assert_eq!(item.files[0].name, "01 Alpha.wav");
    assert_eq!(item.files[0].kind, FileKind::Track);
    assert!(item.files[0].length_ms.abs_diff(21_000) < 50);
    assert_eq!(
        item.length_ms,
        item.files[0].length_ms + item.files[1].length_ms
    );
    assert_eq!(
        item.hints.artist.as_ref().map(|g| g.text.as_str()),
        Some("Band"),
        "the folder's name gives the artist"
    );
    assert_eq!(item.label, "Album One");
    assert_ne!(item.files[0].id, item.files[1].id);
    assert_eq!(env.real.added(), items);
    assert!(seen.0.lock().unwrap().contains(&Change::Added));

    let ids = env.real.start().unwrap();
    assert_eq!(ids.len(), 1);
    assert!(env.real.added().is_empty());
    let job = env.real.job(ids[0]).unwrap();
    assert_eq!(job.kind, JobKind::TagTracks);
    assert!(env.real.split(ids[0]).is_err());
    assert_eq!(job.files.len(), 2);
    assert!(env.real.start().is_err(), "nothing left to start");
}

#[cfg(not(target_os = "android"))]
#[test]
fn failed_and_unstarted_imports_leave_no_input_manifests() {
    let env = Env::new("pending-proofs");
    let good = env.file("good.wav", &[(440.0, 1.0)]);
    let bad = env.dir.join("in/bad.wav");
    fs::write(&bad, b"not audio").unwrap();
    let outputs = env.dir.join("app/outputs");
    let no_manifests = || {
        if outputs.exists() {
            assert!(fs::read_dir(&outputs).unwrap().all(|entry| !entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".input.json")));
        }
    };
    assert!(env
        .real
        .add(vec![good.clone(), bad.display().to_string()], AddWay::Batch)
        .is_err());
    assert!(env.real.side().proofs.is_empty());
    no_manifests();
    let item = env
        .real
        .add(vec![good], AddWay::TagTracks)
        .unwrap()
        .remove(0);
    assert!(env.real.side().proofs.contains_key(&item.files[0].id));
    no_manifests();
    env.real.remove_added(item.id).unwrap();
    assert!(env.real.side().proofs.is_empty());
}

#[test]
fn add_refuses_what_it_cant_open() {
    let env = Env::new("refuse");
    let e = env
        .real
        .add(
            vec!["content://media/external/audio/1".into()],
            AddWay::TagTracks,
        )
        .unwrap_err();
    assert!(
        matches!(
            &e,
            BackendError::Invalid {
                code: InvalidCode::NotAFile { uri },
                ..
            } if uri == "content://media/external/audio/1"
        ),
        "{e:?}"
    );
    let junk = env.dir.join("in/junk.mp3");
    fs::create_dir_all(junk.parent().unwrap()).unwrap();
    fs::write(&junk, b"not audio").unwrap();
    let e = env
        .real
        .add(vec![junk.display().to_string()], AddWay::TagTracks)
        .unwrap_err();
    assert!(e.to_string().contains("junk.mp3"), "{e}");
    assert!(
        matches!(&e, BackendError::Invalid { code: InvalidCode::Unreadable { name }, .. } if name == "junk.mp3"),
        "{e:?}"
    );
    assert_eq!(
        env.real.add(vec![], AddWay::TagTracks).unwrap_err(),
        BackendError::coded(InvalidCode::NothingPicked)
    );
    assert!(env.real.added().is_empty());
    assert!(matches!(
        env.real.remove_added(7),
        Err(BackendError::NotFound { .. })
    ));
}

#[cfg(not(target_os = "android"))]
#[test]
fn desktop_tag_folder_keeps_long_songs_whole_while_batch_splits_them() {
    let env = Env::new("folder_modes");
    let song = env.file("Collection/Band - Album One/01 Alpha.wav", &[(440., 3.)]);
    let long = env.file("Collection/Other - Album Two/01 Live.wav", &[]);
    // A sparse 16-minute WAV avoids synthesising millions of silent samples.
    let mut header = fs::read(&long).unwrap();
    let size = RATE * 16 * 60 * 2;
    header[4..8].copy_from_slice(&(size + 36).to_le_bytes());
    header[40..44].copy_from_slice(&size.to_le_bytes());
    fs::write(&long, header).unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&long)
        .unwrap()
        .set_len(u64::from(size + 44))
        .unwrap();
    let dir = env.dir.join("in/Collection").display().to_string();
    let paths = vec![dir, song];
    let tags = env
        .real
        .add(paths.clone(), AddWay::TagTracks)
        .unwrap()
        .remove(0);
    assert_eq!(tags.what, AddedWhat::Tracks { count: 2 });
    assert!(tags.files.iter().all(|f| f.kind == FileKind::Track));
    assert!(tags.files[1].length_ms > LONG_FILE_MS);
    assert_eq!(tags.label, "Collection");
    assert!(tags.hints.album.is_none());
    assert!(tags.hints.artist.is_none());
    env.real.clear_added();

    let batch = env.real.add(paths, AddWay::Batch).unwrap().remove(0);
    assert_eq!(
        batch.what,
        AddedWhat::Batch {
            tracks: 1,
            long_files: 1,
            folders: 1
        }
    );
    assert_eq!(batch.files[1].kind, FileKind::LongFile);
    env.real.pause_all();
    let ids = env.real.start().unwrap();
    assert_eq!(ids.len(), 2);
    assert_eq!(env.real.job(ids[0]).unwrap().files[0].uri, long);
    assert_eq!(env.real.job(ids[1]).unwrap().files[0].kind, FileKind::Track);
}

#[test]
fn a_batch_walks_its_folder_and_sorts_long_files_from_tracks() {
    let env = Env::new("batch");
    env.file("Batch/A/01 One.wav", &[(440.0, 3.0)]);
    env.file("Batch/A/02 Two.wav", &[(550.0, 3.0)]);
    env.file("Batch/.hidden/x.wav", &[(550.0, 3.0)]);
    fs::write(env.dir.join("in/Batch/A/cover.jpg"), b"jpg").unwrap();
    let dir = env.dir.join("in/Batch").display().to_string();
    let items = env.real.add(vec![dir], AddWay::Batch).unwrap();
    assert_eq!(
        items[0].what,
        AddedWhat::Batch {
            tracks: 2,
            long_files: 0,
            folders: 1
        }
    );
    assert_eq!(items[0].label, "Batch");
    let empty = env.dir.join("in/Empty");
    fs::create_dir_all(&empty).unwrap();
    assert_eq!(
        env.real
            .add(vec![empty.display().to_string()], AddWay::Batch)
            .unwrap_err(),
        BackendError::coded(InvalidCode::NoAudioInFolder)
    );
}

#[cfg(unix)]
#[test]
fn batch_skips_links_and_rejects_lossy_names() {
    use std::os::unix::fs::symlink;
    let env = Env::new("batch-links");
    let source = env.file("Music/File.wav", &[(440.0, 3.0)]);
    let dir = env.dir.join("in/Music");
    symlink(&dir, dir.join("loop")).unwrap();
    symlink(&source, dir.join("linked.wav")).unwrap();
    let pipe = std::process::Command::new("mkfifo")
        .arg(dir.join("pipe.wav"))
        .status();
    assert!(
        pipe.unwrap().success(),
        "a pipe must not be queued or opened"
    );
    let mut found = Vec::new();
    audio_in(&dir, &mut found, &mut Vec::new()).unwrap();
    assert_eq!(found, vec![PathBuf::from(&source)]);
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::ffi::OsStrExt;
        let malformed = dir.join(std::ffi::OsStr::from_bytes(b"invalid-\xff.wav"));
        fs::copy(source, malformed).unwrap();
        assert!(env
            .real
            .add(vec![dir.display().to_string()], AddWay::Batch)
            .is_err());
    }
    assert!(path_of("file:///bad-%ff.wav").is_err());
}

fn written_copy(env: &Env) -> (u64, PathBuf, String, Vec<u8>) {
    let src = env.file("Band - Album One/01 Alpha.wav", &[(440.0, 21.0)]);
    let before = fs::read(&src).unwrap();
    env.real.add(vec![src.clone()], AddWay::TagTracks).unwrap();
    let id = env.real.start().unwrap()[0];
    let job = env.wait(id, |s| {
        matches!(
            s,
            JobState::ReadyToWrite | JobState::NeedsYourPick { .. } | JobState::Failed { .. }
        )
    });
    if let JobState::NeedsYourPick {
        reason: PickReason::Release { .. },
    } = job.state
    {
        let v = env.real.candidates(id).unwrap();
        assert_eq!(v.candidates[0].release.id, REL);
        env.real.use_release(id, REL.into()).unwrap();
        env.wait(id, |s| matches!(s, JobState::ReadyToWrite));
    } else {
        assert_eq!(job.state, JobState::ReadyToWrite);
    }
    let queue = env.real.queue();
    assert!(queue.groups.iter().all(|g| !g.jobs.is_empty()));
    let preview = env.real.tag_preview(id).unwrap();
    assert_eq!(preview.tracks[0].title, "Alpha");
    let pairs = env.real.compare_lengths(id, REL.into()).unwrap();
    assert_eq!(pairs[0].release_ms, Some(21_000));
    assert!(env.real.match_by_index(id, 0, "stale", Some(0)).is_err());
    assert!(env.real.match_by_index(id, 0, REL, Some(1)).is_err());

    let out = env.real.write(id, false).unwrap();
    assert_eq!(out.files, 1);
    assert!(
        out.folder.starts_with("Music/Band/Album One"),
        "{}",
        out.folder
    );
    let written = env
        .dir
        .join("shared")
        .join(&out.folder)
        .join("01 Alpha.wav");
    assert!(written.exists(), "{}", written.display());
    assert_eq!(
        fs::read(&src).unwrap(),
        before,
        "the source is never changed"
    );
    assert_eq!(env.real.history()[0].id, out.history_id);
    assert_eq!(
        env.real
            .queue()
            .groups
            .iter()
            .find(|g| g.section == QueueSection::Done)
            .map(|g| g.jobs.len()),
        Some(1)
    );

    assert!(
        matches!(
            env.real.export_history_cue(out.history_id),
            Err(BackendError::Invalid { .. })
        ),
        "tagged tracks have no cue sheet"
    );
    assert!(matches!(
        env.real.export_history_cue(4242),
        Err(BackendError::NotFound { .. })
    ));
    (id, written, src, before)
}

/// B53: the editor shows the version the user chose, not the release it is grouped under, and a track picked from
/// the bonus disc is that track, not the first one with the same number.
#[test]
fn a_chosen_reissue_shows_its_own_details_and_matches_by_disc() {
    let env = Env::new("reissue");
    env.fake.reissue.store(true, Ordering::SeqCst);
    let src = env.file("Band - Album One/01 Alpha.wav", &[(440.0, 21.0)]);
    env.real.add(vec![src], AddWay::TagTracks).unwrap();
    let id = env.real.start().unwrap()[0];
    env.wait(id, |s| {
        matches!(
            s,
            JobState::ReadyToWrite | JobState::NeedsYourPick { .. } | JobState::Failed { .. }
        )
    });
    let v = env.real.candidates(id).unwrap();
    let grouped = v.candidates.iter().find(|c| {
        [REL, REISSUE]
            .iter()
            .all(|r| c.release.id == *r || c.versions.iter().any(|v| v.release_id == *r))
    });
    assert!(
        grouped.is_some(),
        "the two versions share a candidate: {v:?}"
    );
    for (rid, title, tracks) in [(REL, "Album One", 1), (REISSUE, "Album One (Deluxe)", 2)] {
        let shown = env.real.release_details(id, rid).unwrap();
        assert_eq!((shown.id.as_str(), shown.title.as_str()), (rid, title));
        assert_eq!(shown.tracks.len(), tracks);
    }

    env.real.use_release(id, REISSUE.into()).unwrap();
    env.wait(id, |s| matches!(s, JobState::ReadyToWrite));
    let bonus = env.real.release_details(id, REISSUE).unwrap().tracks[1].clone();
    assert_eq!((bonus.disc, bonus.number.as_str()), (2, "1"));
    env.real.match_by_index(id, 0, REISSUE, Some(1)).unwrap();
    let preview = env.real.tag_preview(id).unwrap();
    assert_eq!(preview.tracks[0].title, "Alpha (Live)");
    env.real.match_by_index(id, 0, REISSUE, Some(0)).unwrap();
    assert_eq!(env.real.tag_preview(id).unwrap().tracks[0].title, "Alpha");
}

#[test]
fn a_track_is_identified_tagged_and_written_as_a_copy() {
    let env = Env::new("write");
    let (id, written, src, before) = written_copy(&env);
    env.real.undo(id).unwrap();
    assert!(!written.exists(), "Undo removes the copy");
    assert_eq!(fs::read(src).unwrap(), before);
    assert!(!env.real.history()[0].can_undo());
}

#[test]
fn removing_a_job_keeps_the_source_and_only_deletes_outputs_on_request() {
    for delete in [false, true] {
        let env = Env::new(if delete {
            "delete-output"
        } else {
            "keep-output"
        });
        let (id, written, src, before) = written_copy(&env);
        env.real.remove_job(id, delete).unwrap();
        assert!(env.real.job(id).is_err());
        assert!(env.real.queue().groups.is_empty());
        assert_eq!(written.exists(), !delete);
        assert_eq!(fs::read(&src).unwrap(), before);
        assert_eq!(env.real.history()[0].can_undo(), !delete);
        if !delete {
            env.real.undo(id).unwrap();
            assert!(!written.exists());
            assert_eq!(fs::read(src).unwrap(), before);
        }
    }
}

#[test]
fn manual_cuts_use_decoded_duration_even_before_a_lookup() {
    let env = Env::new("manual-duration");
    env.real.pause_all();
    let path = env.file("Mix.wav", &[(440.0, 21.0)]);
    env.real.add(vec![path], AddWay::SplitLongFile).unwrap();
    // Simulate a container claiming more audio than its decoder delivers.
    env.real.side().added[0].files[0].length_ms = 25_000;
    let id = env.real.start().unwrap()[0];
    assert_eq!(env.real.job(id).unwrap().files[0].length_ms, 25_000);
    assert_eq!(env.real.split(id).unwrap().length_ms, 25_000);
    // Taps and drags while a waveform is pending must not start another decode.
    let added = env.real.add_split_point(id, 5000).unwrap();
    assert_eq!(added.length_ms, 25_000);
    let point = added.points[0].id;
    let moved = env.real.move_split_point(id, point, 8000).unwrap();
    assert_eq!(moved.length_ms, 25_000);
    env.real.remove_split_point(id, point).unwrap();
    let view = env.real.manual_split(id).unwrap();
    assert_eq!(view.length_ms, 21_000);
    assert_eq!(view.segments[0].length_ms, view.length_ms);
    assert!(env
        .real
        .set_manual_cuts(id, view.clone(), vec![22_000], vec![])
        .is_err());
    assert_eq!(env.real.split(id).unwrap(), view);
    let current = env
        .real
        .set_manual_cuts(id, view.clone(), vec![12_000], vec![])
        .unwrap();
    assert_eq!(current.segments[1].length_ms, 9000);
    assert!(env.real.set_manual_cuts(id, view, vec![], vec![]).is_err());
    assert_eq!(env.real.split(id).unwrap(), current);
}

#[test]
fn manual_cuts_are_one_edit_and_invalid_lists_leave_history_alone() {
    let env = Env::new("manual");
    let id = env.long_job();
    let whole = env
        .real
        .set_manual_cuts(id, env.real.split(id).unwrap(), vec![], vec![])
        .unwrap();
    assert!(env.real.job(id).unwrap().hand_points);
    assert_eq!(whole.segments.len(), 1);
    assert!(whole.can_undo);
    env.real.undo_split(id).unwrap();
    assert!(!env.real.job(id).unwrap().hand_points);
    assert_eq!(env.real.redo_split(id).unwrap(), whole);
    assert!(env.real.job(id).unwrap().hand_points);
    let view = env
        .real
        .set_manual_cuts(id, whole, vec![12345, 45678], vec![])
        .unwrap();
    assert_eq!(view.segments[1].length_ms, 33333);
    assert_eq!(view.segments[2].start_ms, 45678);
    assert!(view.points.iter().all(|p| !p.check));
    assert_eq!(
        env.real
            .set_manual_cuts(id, view.clone(), vec![12345, 45678], vec![])
            .unwrap(),
        view
    );
    let undone = env.real.undo_split(id).unwrap();
    assert!(undone.points.is_empty() && undone.can_redo && undone.can_undo);
    for bad in [
        vec![0],
        vec![view.length_ms],
        vec![u64::MAX],
        vec![55, 55],
        vec![55, 54],
        (1..=9999).collect(),
    ] {
        assert!(env
            .real
            .set_manual_cuts(id, undone.clone(), bad, vec![])
            .is_err());
        assert_eq!(env.real.split(id).unwrap(), undone);
    }
    assert_eq!(env.real.redo_split(id).unwrap(), view);
    let side = view.points[1].id;
    env.real.set_side_start(id, side, true).unwrap();
    let moved = env
        .real
        .set_manual_cuts(id, env.real.split(id).unwrap(), vec![12345, 46000], vec![])
        .unwrap();
    assert_eq!(moved.points[1].id, side);
    assert!(moved.points[1].starts_side);
    let inserted = env
        .real
        .set_manual_cuts(id, moved.clone(), vec![12345, 12346, 46000], vec![])
        .unwrap();
    assert_eq!(inserted.points[2], moved.points[1]);
    assert_eq!(inserted.segments[1].length_ms, 1);

    // Set end times (§4): an end before the next start leaves a gap; one at the next start is none; undo restores.
    let cuts = vec![12345, 46000];
    let ended = env
        .real
        .set_manual_cuts(
            id,
            inserted.clone(),
            cuts.clone(),
            vec![None, Some(40000), Some(50000)],
        )
        .unwrap();
    assert_eq!(ended.points[1].gap_from_ms, Some(40000));
    assert_eq!(ended.end_ms, Some(50000));
    assert_eq!(ended.segments[1].length_ms, 40000 - 12345);
    assert_eq!(ended.segments[2].length_ms, 4000);
    let follows = vec![Some(12345), Some(46000), Some(ended.length_ms)];
    let plain = env
        .real
        .set_manual_cuts(id, ended.clone(), cuts.clone(), follows)
        .unwrap();
    assert!(plain.points.iter().all(|p| p.gap_from_ms.is_none()));
    assert_eq!(plain.end_ms, None);
    assert_eq!(env.real.undo_split(id).unwrap().end_ms, Some(50000));
    let back = env.real.split(id).unwrap();
    for ends in [
        vec![Some(0), None, None],
        vec![None, Some(46001), None],
        vec![None, None, Some(46000)],
        vec![None, None],
    ] {
        assert!(env
            .real
            .set_manual_cuts(id, back.clone(), cuts.clone(), ends)
            .is_err());
    }
}

#[test]
fn manual_cuts_reach_the_written_tracks() {
    let env = Env::new("manual-write");
    env.real
        .set_settings(Settings {
            trim_silence: false,
            ..env.real.settings()
        })
        .unwrap();
    let id = env.long_job();
    env.real
        .set_manual_cuts(id, env.real.split(id).unwrap(), vec![30200], vec![])
        .unwrap();
    env.real.resume_job(id).unwrap();
    let wait = |s: &JobState| {
        matches!(
            s,
            JobState::ReadyToWrite | JobState::NeedsYourPick { .. } | JobState::Failed { .. }
        )
    };
    env.wait(id, wait);
    env.real.use_release(id, REL.into()).unwrap();
    env.wait(id, wait);
    let output = env.real.write(id, false).unwrap();
    assert_eq!(output.files, 2);
    let mut lengths: Vec<_> = fs::read_dir(env.dir.join("shared").join(output.folder))
        .unwrap()
        .filter_map(|file| {
            probe_path(&file.unwrap().path())
                .ok()
                .map(|info| info.length_ms)
        })
        .collect();
    lengths.sort_unstable();
    // The test WAV's 11025 Hz rate places this cut between samples.
    assert_eq!(lengths.len(), 2);
    assert!(
        lengths[0].abs_diff(30200) <= 1 && lengths[1].abs_diff(61800) <= 1,
        "{lengths:?}"
    );
    let cue = env.real.export_history_cue(id).unwrap();
    assert!(cue.contains("INDEX 01 00:30:15"), "{cue}");
    assert!(env
        .real
        .set_manual_cuts(id, env.real.split(id).unwrap(), vec![], vec![])
        .is_err());
}

/// Detect Silence and Set Track Count replace every cut, and the last track's typed End goes with the old cuts, so
/// no audio at the recording's end is left out unseen (the Reviewer found it kept). Undo brings it back.
#[test]
fn replacing_the_cuts_drops_the_last_end() {
    let env = Env::new("replace-end");
    let id = env.long_job();
    let view = env.real.split(id).unwrap();
    let ended = env
        .real
        .set_manual_cuts(id, view, vec![30_000], vec![None, Some(80_000)])
        .unwrap();
    assert_eq!(ended.end_ms, Some(80_000));
    let v = env.real.detect_silence(id, -50, 1500).unwrap();
    assert_eq!(v.end_ms, None);
    let last = v.segments.last().unwrap();
    assert_eq!(last.start_ms + last.length_ms, v.length_ms);
    assert_eq!(env.real.undo_split(id).unwrap().end_ms, Some(80_000));
    let v = env.real.set_track_count(id, 3).unwrap();
    assert_eq!(v.end_ms, None);
}

#[test]
fn split_edits_undo_and_redo() {
    let env = Env::new("split");
    let id = env.long_job();
    let v = env.real.split(id).unwrap();
    assert!(v.length_ms.abs_diff(92_000) < 50);
    assert!(!v.can_undo);

    let v = env.real.detect_silence(id, -50, 1500).unwrap();
    let at: Vec<u64> = v.points.iter().map(|p| p.at_ms).collect();
    assert_eq!(at.len(), 3, "{at:?}");
    for (got, want) in at.iter().zip([24_000, 46_000, 68_000]) {
        assert!(got.abs_diff(want) < 100, "{at:?}");
    }
    assert!(v.can_undo);
    assert_eq!(v.segments.len(), 4);

    let v = env.real.set_track_count(id, 3).unwrap();
    assert_eq!(v.points.len(), 2);
    assert!(env.real.set_track_count(id, 9).is_err(), "only 4 tracks");

    let first = v.points[0].id;
    let v = env.real.move_split_point(id, first, 30_000).unwrap();
    assert_eq!(v.points[0].at_ms, 30_000);
    let v = env.real.snap_to_silence(id, first).unwrap();
    assert!(v.points[0].at_ms.abs_diff(24_000) < 100, "{:?}", v.points);
    assert!(env
        .real
        .add_split_point(id, v.points[0].at_ms + 500)
        .is_err());
    assert!(env.real.add_split_point(id, 0).is_err());
    let v = env.real.add_split_point(id, 10_000).unwrap();
    assert_eq!(v.points.len(), 3);
    let added = v.points[0].id;
    let v = env.real.set_side_start(id, added, true).unwrap();
    assert!(v.points[0].starts_side);
    let v = env.real.remove_split_point(id, added).unwrap();
    assert_eq!(v.points.len(), 2);

    // A change that changes nothing isn't a step.
    let before = env.real.split(id).unwrap();
    let v = env.real.mark_checked(id, first).unwrap();
    assert_eq!(v, before);

    let v = env.real.undo_split(id).unwrap();
    assert_eq!(v.points.len(), 3, "the side start back");
    assert!(v.can_redo);
    let v = env.real.redo_split(id).unwrap();
    assert_eq!(v.points.len(), 2);
    assert!(!v.can_redo);
    while env.real.split(id).unwrap().can_undo {
        env.real.undo_split(id).unwrap();
    }
    assert!(env.real.split(id).unwrap().points.is_empty());
    assert!(env.real.undo_split(id).is_err());

    let w = env.real.waveform(id, 0, 92_000, 100).unwrap();
    assert_eq!(w.peaks.len(), 100);
    assert!(w.peaks[0] < 5 && w.peaks[10] > 100, "{:?}", &w.peaks[..12]);
    assert!(env.real.waveform(id, 5_000, 5_000, 10).is_err());

    let tracks = env.long_job_tracks_only(id);
    assert!(tracks.is_err(), "a job of tracks has no split points");
}

// B514: a waveform cached from the recording must not appear once its path is a pipe.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn cached_waveform_is_refused_after_the_recording_becomes_a_pipe() {
    let env = Env::new("waveform-pipe");
    let id = env.long_job();
    assert!(env.real.waveform(id, 0, 92_000, 100).is_ok());
    let path = env.dir.join("in").join("Band - Long (2008).wav");
    fs::remove_file(&path).unwrap();
    let made = std::process::Command::new("mkfifo").arg(&path).status();
    assert!(made.unwrap().success());
    // The check opens without blocking, so no writer is needed.
    assert!(
        env.real.waveform(id, 0, 92_000, 100).is_err(),
        "the cached waveform was shown"
    );
}

impl Env {
    fn long_job_tracks_only(&self, _long: u64) -> Result<SplitView, BackendError> {
        let f = self.file("x/01 T.wav", &[(440.0, 3.0)]);
        self.real.add(vec![f], AddWay::TagTracks).unwrap();
        let id = self.real.start().unwrap()[0];
        self.real.split(id)
    }
}

#[test]
fn settings_are_checked_and_reach_the_lookups() {
    let env = Env::new("settings");
    let mut s = env.real.settings();
    assert_eq!(s, Settings::default());
    s.padding_ms = 1_000_000;
    assert!(matches!(
        env.real.set_settings(s),
        Err(BackendError::Invalid { .. })
    ));
    let mut s = env.real.settings();
    s.acoustid_api_key = Some("UserKey1".into());
    s.wifi_only = true;
    env.real.set_settings(s.clone()).unwrap();
    assert_eq!(env.real.settings(), s);
    assert_eq!(
        env.fake.applied.lock().unwrap().last(),
        Some(&(Some("UserKey1".into()), true))
    );
}

#[test]
fn clear_cache_empties_the_lookup_cache() {
    let env = Env::new("clear-cache");
    let cache = env.real.runner.cache_dir();
    fs::create_dir_all(cache.join("mb")).unwrap();
    fs::write(cache.join("mb/x.json"), [0u8; 100]).unwrap();
    assert_eq!(env.real.cache_bytes(), 100);
    env.real.clear_cache();
    assert_eq!(env.real.cache_bytes(), 0);
}

#[test]
fn errors_name_their_cause() {
    let env = Env::new("errors");
    assert!(matches!(
        env.real.job(42),
        Err(BackendError::NotFound { .. })
    ));
    assert!(matches!(
        env.real.split(42),
        Err(BackendError::NotFound { .. })
    ));
    assert!(matches!(
        env.real.undo(42),
        Err(BackendError::NotFound { .. })
    ));
    assert!(path_of("file:///a%20b/c.mp3").unwrap() == Path::new("/a b/c.mp3"));
}

#[test]
fn the_fake_exports_a_cue_sheet_from_history() {
    let fake = crate::fake::Fake::new();
    let split = fake
        .history()
        .into_iter()
        .find(|h| matches!(h.what, Done::Split { .. }))
        .unwrap();
    let cue = fake.export_history_cue(split.id).unwrap();
    assert!(cue.contains(&format!("TITLE \"{}\"", split.title)), "{cue}");
    assert!(cue.contains("TRACK 01 AUDIO"), "{cue}");
    let tagged = fake
        .history()
        .into_iter()
        .find(|h| matches!(h.what, Done::TaggedAsCopies { .. }))
        .unwrap();
    assert!(fake.export_history_cue(tagged.id).is_err());
}

const SHEET: &str = r#"FILE "Mix.wav" WAVE
  TRACK 01 AUDIO
    TITLE "Opening"
    INDEX 01 00:00:00
  TRACK 02 AUDIO
    TITLE "Finale"
    INDEX 01 00:20:15
"#;

#[test]
fn cue_cuts_and_titles_survive_identification_and_write() {
    let env = Env::new("cue-pair");
    let audio = env.file("recording/Mix.wav", &[(440.0, 42.0)]);
    let sheet = env.dir.join("in/playlist.cue");
    fs::write(&sheet, SHEET).unwrap();
    let rows = env
        .real
        .add(
            vec![audio, sheet.display().to_string()],
            AddWay::SplitLongFile,
        )
        .unwrap();
    assert_eq!(rows[0].files.len(), 1);
    let id = env.real.start().unwrap()[0];
    let view = env.real.split(id).unwrap();
    assert_eq!(view.points.len(), 1);
    assert!(env
        .real
        .set_manual_cuts(id, env.real.split(id).unwrap(), vec![], vec![])
        .is_err());
    assert_eq!(view.points[0].at_ms, 20200);
    assert_eq!(view.segments[0].title, "Opening");
    assert_eq!(view.segments[1].title, "Finale");
    let wait = |s: &JobState| {
        matches!(
            s,
            JobState::ReadyToWrite | JobState::NeedsYourPick { .. } | JobState::Failed { .. }
        )
    };
    env.wait(id, wait);
    env.real.use_release(id, REL.into()).unwrap();
    env.wait(id, wait);
    let preview = env.real.tag_preview(id).unwrap();
    assert_eq!(preview.album, "Album One");
    assert_eq!(preview.tracks[0].title, "Opening");
    assert_eq!(preview.tracks[1].title, "Finale");
    assert!(env.real.export_tracklist(id).unwrap().contains("Finale"));
    let out = env.real.write(id, false).unwrap();
    assert_eq!(out.files, 2);
    let cue = env.real.export_history_cue(id).unwrap();
    assert!(cue.contains("INDEX 01 00:20:15"), "{cue}");
    assert!(cue.contains("TITLE \"Finale\""), "{cue}");
}

#[test]
fn cue_siblings_work_from_either_pick_and_invalid_pairs_leave_no_row() {
    let env = Env::new("cue-sibling");
    let audio = env.file("Mix.wav", &[(440.0, 42.0)]);
    let sheet = env.dir.join("in/Mix.CUE");
    fs::write(&sheet, SHEET).unwrap();
    let path = sheet.display().to_string();
    for pick in [&audio, &path] {
        env.real
            .add(vec![pick.clone()], AddWay::SplitLongFile)
            .unwrap();
        let id = env.real.start().unwrap()[0];
        assert_eq!(env.real.split(id).unwrap().segments[1].title, "Finale");
    }
    for bad in [
        SHEET.replace("20:15", "59:15"),
        SHEET.replace("Mix.wav", "Other.wav"),
        SHEET.repeat(2),
        String::from("invalid"),
    ] {
        fs::write(&sheet, bad).unwrap();
        assert!(env
            .real
            .add(vec![path.clone(), audio.clone()], AddWay::SplitLongFile)
            .is_err());
        assert!(env.real.added().is_empty());
    }
}

#[cfg(not(target_os = "android"))]
#[test]
fn desktop_musicbrainz_opt_in_is_session_only_and_never_enables_acoustid() {
    struct Offline(AtomicBool);
    impl Connectivity for Offline {
        fn network(&self) -> Network {
            self.0.store(true, Ordering::Relaxed);
            Network::None
        }
    }
    let env = Env::new("opt_in");
    let offline = Arc::new(Offline(AtomicBool::new(false)));
    let open = || {
        Real::open(
            env.dir.join("public"),
            env.dir.join("out"),
            "",
            offline.clone(),
        )
        .unwrap()
    };
    let real = open();
    assert!(!real.musicbrainz_enabled());
    assert!(real
        .live
        .search(Some("Band"), Some("Album"))
        .unwrap()
        .is_empty());
    assert!(real.live.toc_lookup(&[120_000]).unwrap().is_empty());
    assert!(real.artwork(REL, CoverSize::Px1200).unwrap().is_none());
    assert!(real.live.release(REL).is_err());
    assert!(!offline.0.load(Ordering::Relaxed));

    real.set_musicbrainz_enabled(true);
    assert!(real.musicbrainz_enabled());
    assert!(real.live.acoustid("test", 120).unwrap().is_empty());
    assert!(!offline.0.load(Ordering::Relaxed));
    assert!(real.live.search(Some("Band"), Some("Album")).is_err());
    assert!(offline.0.swap(false, Ordering::Relaxed));
    assert!(real.live.toc_lookup(&[120_000]).is_err());
    assert!(offline.0.swap(false, Ordering::Relaxed));
    real.set_musicbrainz_enabled(false);
    assert!(real.live.search(None, Some("Album")).unwrap().is_empty());
    assert!(!offline.0.load(Ordering::Relaxed));
    real.set_musicbrainz_enabled(true);
    drop(real);
    assert!(!open().musicbrainz_enabled());
}

#[cfg(not(target_os = "android"))]
#[test]
fn desktop_search_off_restores_a_saved_release_from_disk_without_a_request() {
    struct Offline(AtomicBool);
    impl Connectivity for Offline {
        fn network(&self) -> Network {
            self.0.store(true, Ordering::Relaxed);
            Network::None
        }
    }
    const ID: &str = "49f17519-45ae-4ad9-bc7a-28afd7e97141";
    let env = Env::new("saved_release");
    let offline = Arc::new(Offline(AtomicBool::new(false)));
    let root = env.dir.join("public");
    let real = Real::open(root.clone(), env.dir.join("out"), "", offline.clone()).unwrap();
    assert!(!real.musicbrainz_enabled());
    assert!(real.live.release(ID).is_err());
    // An answer saved by an earlier online lookup, in the cache's file format.
    let url = format!(
        "{}/release/{ID}?inc=recordings+artist-credits+labels+release-groups+isrcs+genres+tags&fmt=json",
        mb::MUSICBRAINZ_URL
    );
    let name = url.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    let mut data = b"HRX1".to_vec();
    data.extend_from_slice(&(url.len() as u32).to_le_bytes());
    data.extend_from_slice(url.as_bytes());
    data.extend_from_slice(include_bytes!(
        "../../../core/src/musicbrainz/fixtures/rel-outofit.json"
    ));
    let cache = root.join("data").join("cache");
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join(format!("{name:016x}.answer")), data).unwrap();
    assert_eq!(real.live.release(ID).unwrap().id, ID);
    assert!(
        !offline.0.load(Ordering::Relaxed),
        "no request was attempted"
    );
}

#[cfg(not(target_os = "android"))]
#[test]
fn desktop_scan_skips_verified_outputs_but_keeps_originals_and_explicit_picks() {
    let env = Env::new("scan_outputs");
    let (id, written, src, _) = written_copy(&env);
    env.real.remove_job(id, false).unwrap();
    let folder = written.parent().unwrap();
    let original = folder.join("original.wav");
    fs::copy(&src, &original).unwrap();
    let root = env.dir.join("shared").display().to_string();
    let pick = written.display().to_string();

    let items = env.real.add(vec![root.clone()], AddWay::Batch).unwrap();
    assert_eq!(items[0].files.len(), 1);
    assert_eq!(items[0].files[0].name, "original.wav");
    let warnings = Backend::take_import_warnings(&env.real);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains(&pick));
    env.real.clear_added();

    let items = env
        .real
        .add(vec![root.clone(), pick], AddWay::TagTracks)
        .unwrap();
    assert_eq!(items[0].files.len(), 2);
    assert!(env.real.take_import_warnings().is_empty());
    env.real.clear_added();

    // A user file at a former output path is not a Remixer output.
    fs::copy(&src, &written).unwrap();
    let items = env.real.add(vec![root], AddWay::TagTracks).unwrap();
    assert_eq!(items[0].files.len(), 2);
    assert!(env.real.take_import_warnings().is_empty());
}

#[cfg(not(target_os = "android"))]
#[test]
fn desktop_scan_reports_broken_audio_and_explicit_errors_still_abort() {
    let env = Env::new("scan_broken");
    env.file("Music/good.wav", &[(440., 3.)]);
    let root = env.dir.join("in/Music");
    let broken = root.join("broken.mp3");
    fs::write(&broken, b"bad").unwrap();
    let dir = root.display().to_string();
    let pick = broken.display().to_string();
    let items = env.real.add(vec![dir.clone()], AddWay::Batch).unwrap();
    assert_eq!(items[0].files.len(), 1);
    let warnings = Backend::take_import_warnings(&env.real);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains(&pick));
    assert!(env.real.take_import_warnings().is_empty());
    env.real.clear_added();
    assert!(env
        .real
        .add(vec![dir.clone(), pick], AddWay::Batch)
        .is_err());
    assert!(env.real.added().is_empty());
    fs::remove_file(root.join("good.wav")).unwrap();
    assert!(env.real.add(vec![dir], AddWay::TagTracks).is_err());
    assert_eq!(env.real.take_import_warnings().len(), 1);
}

#[cfg(not(target_os = "android"))]
#[test]
fn desktop_start_selected_preserves_other_files_proofs_and_cues_even_on_failure() {
    let env = Env::new("start_selected");
    let a = env.file("Collection/First.wav", &[(440., 4.)]);
    let b = env.file("Collection/Second.wav", &[(550., 3.)]);
    let mix = env.file("Mix.wav", &[(440., 42.)]);
    fs::write(env.dir.join("in/Mix.cue"), SHEET).unwrap();
    let real = &env.real;
    real.pause_all();
    let batch = real.add(vec![a, b], AddWay::Batch).unwrap().remove(0);
    let cue = real
        .add(vec![mix], AddWay::SplitLongFile)
        .unwrap()
        .remove(0);
    let before = real.added();
    let first = batch.files[0].id;
    let second = batch.files[1].id;
    let selected = BTreeSet::from([first]);
    assert!(real.start_selected(&BTreeSet::new()).is_err());
    assert!(real.start_selected(&BTreeSet::from([first, 0])).is_err());
    let outputs = env.dir.join("app/outputs");
    fs::create_dir_all(&outputs).unwrap();
    let blocker = outputs.join(format!("{first}.input.json"));
    fs::create_dir(&blocker).unwrap();
    assert!(real.start_selected(&selected).is_err());
    assert_eq!(real.added(), before);
    assert_eq!(real.side().proofs.len(), 3);
    assert!(real.queue().groups.is_empty());
    fs::remove_dir(&blocker).unwrap();

    let ids = Backend::start_selected(real, vec![first]).unwrap();
    assert_eq!(ids.len(), 1);
    assert_eq!(
        real.job(ids[0]).unwrap().files,
        vec![batch.files[0].clone()]
    );
    let pending = real.added();
    assert_eq!(pending.len(), 2);
    assert_eq!(
        pending[0].what,
        AddedWhat::Batch {
            tracks: 1,
            long_files: 0,
            folders: 0
        }
    );
    assert_eq!(pending[0].id, batch.id);
    assert_eq!(pending[0].length_ms, batch.files[1].length_ms);
    assert_eq!(pending[0].files[0].id, second);
    assert_eq!(pending[1], cue);
    assert_eq!(real.side().proofs.len(), 2);
    assert!(real.side().cues.contains_key(&cue.files[0].id));
    assert!(!outputs.join(format!("{second}.input.json")).exists());
    let rest = real.start().unwrap();
    assert_eq!(rest.len(), 2);
    assert!(outputs.join(format!("{second}.input.json")).exists());
    assert_eq!(real.split(rest[1]).unwrap().segments[1].title, "Finale");
    assert_eq!(
        real.queued_files()
            .into_iter()
            .map(|file| file.id)
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([first, second, cue.files[0].id])
    );
    assert!(real.added().is_empty());
}

#[cfg(all(unix, not(target_os = "android")))]
#[test]
fn desktop_scan_skips_unreadable_descendants_but_explicit_picks_are_strict() {
    use std::os::unix::fs::PermissionsExt;
    let env = Env::new("scan_permissions");
    env.file("Music/good.wav", &[(440., 3.)]);
    let denied = env.file("Music/denied.wav", &[(440., 3.)]);
    env.file("Music/private/hidden.wav", &[(440., 3.)]);
    let dir = env.dir.join("in/Music");
    let private = dir.join("private");
    let private = private.display().to_string();
    let root = dir.display().to_string();
    fs::set_permissions(&denied, fs::Permissions::from_mode(0o000)).unwrap();
    fs::set_permissions(&private, fs::Permissions::from_mode(0o000)).unwrap();
    // Privileged test runners can read even mode 000.
    let restricted = fs::File::open(&denied).is_err() && fs::read_dir(&private).is_err();
    let result = env.real.add(vec![root.clone()], AddWay::Batch);
    let warnings = env.real.take_import_warnings();
    env.real.clear_added();
    let file_pick = env
        .real
        .add(vec![root.clone(), denied.clone()], AddWay::TagTracks);
    let folder_pick = env.real.add(vec![root, private.clone()], AddWay::Batch);
    fs::set_permissions(&private, fs::Permissions::from_mode(0o700)).unwrap();
    fs::set_permissions(&denied, fs::Permissions::from_mode(0o600)).unwrap();
    if restricted {
        let items = result.unwrap();
        assert_eq!(items[0].files.len(), 1);
        assert_eq!(items[0].files[0].name, "good.wav");
        assert_eq!(warnings.len(), 2);
        for path in [&denied, &private] {
            assert!(warnings.iter().any(|w| w.contains(path)), "{warnings:?}");
        }
        assert!(file_pick.is_err());
        assert!(folder_pick.is_err());
        assert!(env.real.added().is_empty());
    }
}

#[test]
fn forget_completed_after_restart_or_prompt_keeps_audio_and_excludes_only_exact_outputs() {
    for restart in [false, true] {
        let env = Env::new("forget");
        let (id, output, src, before) = written_copy(&env);
        let bytes = fs::read(&output).unwrap();
        assert!(env.real.outputs_intact(id));
        if !restart {
            Backend::forget_completed(&env.real).unwrap();
            assert!(env.real.queue().groups.is_empty());
            assert!(env.real.history().is_empty());
        }
        env.real.runner.stop();
        let other = Real::open_with(env.dir.join("app"), env.dir.join("shared"), |_| {
            env.fake.clone()
        })
        .unwrap();
        assert!(other.queue().groups.is_empty());
        assert!(other.history().is_empty());
        assert!(other.undo(id).is_err());
        assert_eq!(fs::read(src).unwrap(), before);
        assert_eq!(fs::read(&output).unwrap(), bytes);
        let copy = output.with_file_name("copy.wav");
        fs::copy(&output, &copy).unwrap();
        let filter = other.runner.generated_audio_filter();
        assert!(filter(&output, None));
        assert!(!filter(&copy, None));
        fs::write(&output, b"replaced").unwrap();
        assert!(!filter(&output, None));
        assert!(!env.dir.join(format!("app/outputs/{id}.json")).exists());
    }
}

#[test]
fn a_coded_refusal_says_its_code_in_english() {
    let e = BackendError::coded(InvalidCode::TracksMissing {
        found: 3,
        missing: 2,
    });
    assert_eq!(
        e.to_string(),
        "Only 3 tracks found: add the other 2 split points by hand"
    );
    let e = BackendError::other("that was undone already");
    assert!(matches!(
        &e,
        BackendError::Invalid {
            code: InvalidCode::Other,
            ..
        }
    ));
    assert_eq!(e.to_string(), "that was undone already");
}

/// The header of a `width`×`height` JPEG (enough for its facts; no pixels).
fn jpeg(width: u16, height: u16) -> Vec<u8> {
    let mut p = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00];
    p.extend([0xFF, 0xC0, 0x00, 0x11, 0x08]);
    p.extend(height.to_be_bytes());
    p.extend(width.to_be_bytes());
    p.extend([0x03, 0x01, 0x22, 0x00, 0x02, 0x11, 0x01, 0x03, 0x11, 0x01]);
    p.extend([0xFF, 0xDA, 0x00, 0x02, 0xFF, 0xD9]);
    p
}

/// The header of a `width`×`height` PNG.
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut p = b"\x89PNG\r\n\x1a\n".to_vec();
    p.extend([0, 0, 0, 13]);
    p.extend(b"IHDR");
    p.extend(width.to_be_bytes());
    p.extend(height.to_be_bytes());
    p.extend([8, 2, 0, 0, 0, 0, 0, 0, 0]);
    p.extend([0, 0, 0, 0]);
    p.extend(b"IEND");
    p.extend([0xAE, 0x42, 0x60, 0x82]);
    p
}

#[test]
fn edit_tags_on_import_keeps_checked_songs_together_and_starts_from_their_values() {
    let env = Env::new("together");
    let real = &env.real;
    let a = env.file("Band - Album One/01 Alpha.wav", &[(440., 3.)]);
    let b = env.file("Other/Beta.wav", &[(550., 2.)]);
    let c = env.file("Other/Gamma.wav", &[(660., 2.)]);
    let mix = env.file("Mix.wav", &[(440., 5.)]);
    let cover = jpeg(40, 30);
    let alpha = tags::TagValues {
        title: Some("Alpha".into()),
        artist: Some("Band".into()),
        album: Some("Album One".into()),
        date: Some("2008".into()),
        genres: vec!["Rock".into()],
        track: Some(1),
        track_total: Some(12),
        disc: Some(2),
        disc_total: Some(2),
        ..Default::default()
    };
    tags::write(Path::new(&a), &alpha, Some(&cover), Id3Version::V24).unwrap();
    let beta = tags::TagValues {
        artist: Some("Guest".into()),
        album: Some("Album One".into()),
        genres: vec!["Jazz".into()],
        ..Default::default()
    };
    tags::write(Path::new(&b), &beta, None, Id3Version::V24).unwrap();
    let one = real.add(vec![a], AddWay::TagTracks).unwrap().remove(0);
    let two = real.add(vec![b, c], AddWay::TagTracks).unwrap().remove(0);
    let long = real
        .add(vec![mix], AddWay::SplitLongFile)
        .unwrap()
        .remove(0);
    let (a, b) = (one.files[0].clone(), two.files[0].clone());
    let before = real.added();
    assert!(Backend::start_together(real, vec![]).is_err());
    assert!(Backend::start_together(real, vec![a.id, long.files[0].id]).is_err());
    assert_eq!(real.added(), before, "a refusal leaves Import as it was");

    let id = Backend::start_together(real, vec![a.id, b.id]).unwrap();
    let job = real.job(id).unwrap();
    assert_eq!(job.kind, JobKind::TagTracks);
    assert_eq!(
        job.files,
        vec![a.clone(), b.clone()],
        "one job, in Import's order"
    );
    assert!(job.manual.is_some(), "tagged by hand from the start");
    let rest = real.added();
    assert_eq!(rest.len(), 2, "the unchecked song and the long file stay");
    assert_eq!(rest[0].files, vec![two.files[1].clone()]);
    assert_eq!(rest[1], long);
    std::thread::sleep(Duration::from_millis(500));
    let job = real.job(id).unwrap();
    assert_eq!(job.state, JobState::ReadyToWrite, "nothing is looked up");
    assert_eq!(job.release_id, None);

    let values = real.manual_values(id).unwrap();
    assert_eq!(values.songs.len(), 2);
    let (first, second) = (&values.songs[0], &values.songs[1]);
    assert_eq!(first.source, RowSource::File(a.id));
    assert_eq!(first.file_name, "01 Alpha.wav");
    assert_eq!(first.tags.title.as_deref(), Some("Alpha"));
    assert_eq!(first.tags.genre.as_deref(), Some("Rock"));
    assert_eq!(first.tags.date.as_deref(), Some("2008"));
    assert_eq!(
        (
            first.tags.track,
            first.tags.track_total,
            first.tags.disc,
            first.tags.disc_total
        ),
        (Some(1), Some(12), Some(2), Some(2))
    );
    assert_eq!(
        first.suggested_title, None,
        "a song with a title gets no suggestion"
    );
    let facts = first.cover.clone().expect("the file's cover");
    assert_eq!(
        (
            facts.format.as_str(),
            facts.width,
            facts.height,
            facts.bytes
        ),
        ("JPEG", 40, 30, cover.len() as u64)
    );
    assert_eq!(second.tags.title, None);
    assert_eq!(second.suggested_title.as_deref(), Some("Beta"));
    assert_eq!(second.tags.artist.as_deref(), Some("Guest"));
    assert_eq!(second.cover, None);
    assert_eq!(values.picked_cover, None);
    assert_eq!(real.manual_cover(id, Some(a.id)).unwrap(), Some(cover));
    assert!(real.manual_cover(id, Some(9999)).is_err());

    let mut draft = job.manual.clone().unwrap();
    draft.shared.album = FieldEdit::Set("Album Two".into());
    real.set_manual(id, draft).unwrap();
    let picked = png(7, 5);
    real.set_manual_cover(id, picked.clone()).unwrap();
    let after = real.manual_values(id).unwrap();
    assert_eq!(
        after.songs, values.songs,
        "the values are where the draft starts, not its result"
    );
    let facts = after.picked_cover.expect("the picked cover");
    assert_eq!(
        (facts.format.as_str(), facts.width, facts.height),
        ("PNG", 7, 5)
    );
    assert_eq!(real.manual_cover(id, None).unwrap(), Some(picked));
    real.discard_manual(id).unwrap();
    assert_eq!(real.manual_cover(id, None).unwrap(), None);
}

#[test]
fn edit_tags_starts_a_looked_up_track_from_its_release() {
    let env = Env::new("values-release");
    let src = env.file("Band - Album One/01 Alpha.wav", &[(440.0, 21.0)]);
    env.real.add(vec![src], AddWay::TagTracks).unwrap();
    let id = env.real.start().unwrap()[0];
    let job = env.wait(id, |s| {
        matches!(s, JobState::ReadyToWrite | JobState::NeedsYourPick { .. })
    });
    if matches!(job.state, JobState::NeedsYourPick { .. }) {
        env.real.use_release(id, REL.into()).unwrap();
        env.wait(id, |s| matches!(s, JobState::ReadyToWrite));
    }
    env.real.start_manual(id, vec![]).unwrap();
    let song = env.real.manual_values(id).unwrap().songs.remove(0);
    assert_eq!(
        song.tags.title.as_deref(),
        Some("Alpha"),
        "the release's title, not the file's empty one"
    );
    assert_eq!(song.tags.album.as_deref(), Some("Album One"));
    assert_eq!(song.tags.track, Some(1));
    assert_eq!(song.suggested_title, None);
}

#[test]
fn edit_tags_on_a_long_file_has_a_row_per_part_with_its_cue_title() {
    let env = Env::new("values-cue");
    let audio = env.file("recording/Mix.wav", &[(440.0, 42.0)]);
    let sheet = env.dir.join("in/playlist.cue");
    fs::write(&sheet, SHEET).unwrap();
    env.real
        .add(
            vec![audio, sheet.display().to_string()],
            AddWay::SplitLongFile,
        )
        .unwrap();
    let id = env.real.start().unwrap()[0];
    env.wait(id, |s| {
        matches!(
            s,
            JobState::ReadyToWrite | JobState::NeedsYourPick { .. } | JobState::Failed { .. }
        )
    });
    env.real.start_manual(id, vec![]).unwrap();
    let job = env.real.job(id).unwrap();
    let values = env.real.manual_values(id).unwrap();
    let sources: Vec<_> = values.songs.iter().map(|s| s.source).collect();
    assert_eq!(
        sources,
        vec![
            RowSource::Segment(0),
            RowSource::Segment(job.split_points[0].id)
        ]
    );
    let titles: Vec<_> = values
        .songs
        .iter()
        .map(|s| s.tags.title.clone().or(s.suggested_title.clone()))
        .collect();
    assert_eq!(titles, vec![Some("Opening".into()), Some("Finale".into())]);
    assert!(values
        .songs
        .iter()
        .all(|s| s.file_name == "Mix.wav" && s.file_id == job.files[0].id));
    let total: u64 = values.songs.iter().map(|s| s.length_ms).sum();
    assert!(total.abs_diff(42_000) < 1_000, "{total}");
}

// ---------------------------------------------------------------------------------------------------------------
// Edit Tags ▸ Search MusicBrainz and cover search, against a local test server

const MB_SEARCH: &str = include_str!("../../../core/src/musicbrainz/fixtures/search-outofit.json");
const MB_OUT_OF_IT: &str = include_str!("../../../core/src/musicbrainz/fixtures/rel-outofit.json");
const OUT_OF_IT_ID: &str = "49f17519-45ae-4ad9-bc7a-28afd7e97141";

/// A local server answering every GET with `answer(path and query)`, as core's MusicBrainz tests do. It records each
/// request's target before answering.
struct MbServer {
    url: String,
    targets: Arc<Mutex<Vec<String>>>,
}

impl MbServer {
    fn start(answer: impl Fn(&str) -> (u16, Vec<u8>) + Send + Sync + 'static) -> MbServer {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let targets = Arc::new(Mutex::new(Vec::new()));
        let seen = targets.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut first = String::new();
                reader.read_line(&mut first).unwrap();
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                        break;
                    }
                }
                let target = first.split(' ').nth(1).unwrap_or("").to_string();
                seen.lock().unwrap().push(target.clone());
                let (status, body) = answer(&target);
                let mut out = stream;
                let _ = write!(
                    out,
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = out.write_all(&body);
            }
        });
        MbServer { url, targets }
    }

    fn targets(&self) -> Vec<String> {
        self.targets.lock().unwrap().clone()
    }
}

struct Online;

impl Connectivity for Online {
    fn network(&self) -> Network {
        Network::Wifi
    }
}

impl Env {
    /// Edit Tags' searches go to `server` (no rate limit), with the session's MusicBrainz switch `on`.
    fn search_at(&self, server: &MbServer, on: bool) {
        let mut c = NetConfig::new("0.0.0", self.dir.join("mb-cache"));
        c.limits.clear();
        c.max_retries = 0;
        c.timeout = Duration::from_secs(5);
        let net = Arc::new(Net::new(c, Arc::new(Online)));
        *self.fake.services.lock().unwrap() = Some(Arc::new(Services {
            acoustid: AcoustId::new(net.clone(), Keys::new("", None)),
            musicbrainz: MusicBrainz::new(net)
                .with_urls(&format!("{}/ws/2", server.url), &server.url),
        }));
        self.fake.musicbrainz.store(on, Ordering::SeqCst);
    }

    /// A job of one song tagged by hand (Edit Tags on Import).
    fn manual_job(&self) -> u64 {
        let f = self.file("Some Song.wav", &[(440.0, 3.0)]);
        let items = self.real.add(vec![f], AddWay::TagTracks).unwrap();
        let ids: BTreeSet<u64> = items[0].files.iter().map(|f| f.id).collect();
        self.real.start_together(&ids).unwrap()
    }
}

fn barcode(code: &str) -> Query {
    Query {
        barcode: code.into(),
        ..Query::default()
    }
}

#[cfg(not(target_os = "android"))]
#[test]
fn a_search_answer_arriving_after_set_manual_is_dropped_and_the_typed_draft_stays() {
    use std::sync::mpsc;
    let env = Env::new("mt6b_late");
    let (arrived, wait_arrived) = mpsc::channel::<()>();
    let (release, wait_release) = mpsc::channel::<()>();
    let (arrived, wait_release) = (Mutex::new(arrived), Mutex::new(wait_release));
    let first = AtomicBool::new(true);
    let server = MbServer::start(move |_| {
        // The first answer waits until the test has edited the draft.
        if first.swap(false, Ordering::SeqCst) {
            arrived.lock().unwrap().send(()).unwrap();
            wait_release.lock().unwrap().recv().unwrap();
        }
        (200, MB_SEARCH.as_bytes().to_vec())
    });
    env.search_at(&server, true);
    let id = env.manual_job();
    let real = &env.real;
    let searching = std::thread::scope(|scope| {
        let search = scope.spawn(|| real.manual_search(id, barcode("093624969556"), 0));
        wait_arrived.recv().unwrap();
        let mut typed = real.job(id).unwrap().manual.unwrap();
        typed.shared.album = FieldEdit::Set("Typed by hand".into());
        real.set_manual(id, typed).unwrap();
        release.send(()).unwrap();
        search.join().unwrap()
    });
    assert_eq!(searching, Ok(None), "the late answer is dropped");
    assert_eq!(
        real.job(id).unwrap().manual.unwrap().shared.album,
        FieldEdit::Set("Typed by hand".into())
    );
    // A search made after the edit is answered.
    let page = real
        .manual_search(id, barcode("093624969556"), 0)
        .unwrap()
        .unwrap();
    assert!(!page.editions.is_empty());
    assert_eq!(server.targets().len(), 2);
}

#[cfg(not(target_os = "android"))]
#[test]
fn desktop_with_lookups_off_sends_no_search_and_takes_no_cover() {
    let env = Env::new("mt6b_off");
    let server = MbServer::start(|_| (200, MB_SEARCH.as_bytes().to_vec()));
    env.search_at(&server, false);
    let id = env.manual_job();
    let r = &env.real;
    assert!(r.manual_search(id, barcode("093624969556"), 0).is_err());
    assert!(r.manual_edition(id, OUT_OF_IT_ID.into()).is_err());
    assert!(r.manual_cover_images(id, OUT_OF_IT_ID.into()).is_err());
    assert!(r
        .manual_cover_thumbnail(id, OUT_OF_IT_ID.into(), None)
        .is_err());
    assert!(r.take_manual_cover(id, OUT_OF_IT_ID.into(), None).is_err());
    assert_eq!(server.targets(), Vec::<String>::new(), "nothing was sent");
    assert_eq!(r.job(id).unwrap().manual.unwrap().cover, CoverEdit::Keep);
}

#[cfg(not(target_os = "android"))]
#[test]
fn a_cover_from_the_archive_is_taken_into_the_draft_and_missing_art_leaves_it_alone() {
    let env = Env::new("mt6b_cover");
    let picture = crate::fake::sample_picture("rumours-gb-1977", false);
    let shown = picture.clone();
    let server = MbServer::start(move |target| {
        let listing = format!("/release/{OUT_OF_IT_ID}");
        if target == listing {
            let body = r#"{"images":[{"id":1001,"front":true,"types":["Front"],"image":"http://x/1001.jpg"},{"id":1002,"front":false,"types":["Back"],"comment":" ","image":"http://x/1002.gif"}]}"#;
            (200, body.as_bytes().to_vec())
        } else if target.starts_with(&listing) {
            (200, shown.clone())
        } else {
            (404, Vec::new())
        }
    });
    env.search_at(&server, true);
    let id = env.manual_job();
    let r = &env.real;
    let images = r
        .manual_cover_images(id, OUT_OF_IT_ID.into())
        .unwrap()
        .unwrap();
    assert_eq!(images.len(), 2);
    assert!(images[0].front);
    assert_eq!(images[1].extension, None);
    assert_eq!(
        r.manual_cover_thumbnail(id, OUT_OF_IT_ID.into(), Some(images[0].clone()))
            .unwrap()
            .as_deref(),
        Some(&picture[..])
    );
    // A release the archive has no art for: nothing taken, the cover kept.
    let other = "22222222-2222-2222-2222-222222222222";
    assert_eq!(r.take_manual_cover(id, other.into(), None), Ok(false));
    assert_eq!(r.job(id).unwrap().manual.unwrap().cover, CoverEdit::Keep);
    // The front at Settings' cover size (500 px) becomes the draft's cover.
    assert_eq!(
        r.take_manual_cover(id, OUT_OF_IT_ID.into(), Some(images[0].clone())),
        Ok(true)
    );
    assert_eq!(r.job(id).unwrap().manual.unwrap().cover, CoverEdit::Picked);
    assert_eq!(r.manual_cover(id, None).unwrap(), Some(picture));
    assert!(server
        .targets()
        .contains(&format!("/release/{OUT_OF_IT_ID}/1001-500.jpg")));
}

#[cfg(not(target_os = "android"))]
#[test]
fn a_selected_edition_pairs_the_song_and_its_import_is_only_a_preview() {
    let env = Env::new("mt6b_edition");
    let server = MbServer::start(|target| {
        if target.starts_with(&format!("/ws/2/release/{OUT_OF_IT_ID}")) {
            (200, MB_OUT_OF_IT.as_bytes().to_vec())
        } else {
            (404, Vec::new())
        }
    });
    env.search_at(&server, true);
    let id = env.manual_job();
    let r = &env.real;
    assert!(
        r.manual_pair(id, RowSource::File(0), None).is_err(),
        "no edition yet"
    );
    let view = r.manual_edition(id, OUT_OF_IT_ID.into()).unwrap().unwrap();
    assert_eq!(view.edition.id, OUT_OF_IT_ID);
    let song = r.manual_values(id).unwrap().songs[0].source;
    assert_eq!(view.pairing.pairs.len(), 1);
    assert_eq!(view.pairing.pairs[0].source, song);
    // The user pairs the song with the second track, then imports its title.
    let second = view.discs[0].tracks[1].clone();
    let pairing = r
        .manual_pair(
            id,
            song,
            Some(TrackRef {
                disc: view.discs[0].position,
                position: second.position,
                id: second.id.clone(),
            }),
        )
        .unwrap();
    assert_eq!(pairing.pairs[0].reason, PairReason::Chosen);
    let before = r.job(id).unwrap().manual.unwrap();
    let imported = r
        .manual_import(
            id,
            ImportFields {
                titles: true,
                album: true,
                ..ImportFields::default()
            },
        )
        .unwrap();
    assert_eq!(
        imported.draft.row(song).unwrap().title,
        FieldEdit::Set(second.title)
    );
    assert_eq!(
        imported.draft.shared.album,
        FieldEdit::Set(view.edition.title)
    );
    assert_eq!(
        r.job(id).unwrap().manual.unwrap(),
        before,
        "nothing saved yet"
    );
}
