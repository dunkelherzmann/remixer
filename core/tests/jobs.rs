//! The job runner (R16; SPECIFICATION.md §1, §6, §8, §9, §11), end to end on the proof's audio.
//!
//! Each test adds files as the Import screen does, runs the queue until it waits for the user, writes, checks the
//! files written (their lengths and tags), then undoes and checks that everything is as it was. The answers are the
//! ones R12 recorded from AcoustID and MusicBrainz (tests/fixtures/identify/), served by a local server copied from
//! core/tests/identify.rs; the audio is fetched once into the cache those tests share.
//!
//! Recording again: `HRX_RECORD=1 cargo test -p hrx-core --test jobs -- --test-threads=1` saves each test's
//! answers to tests/fixtures/jobs/ (the AcoustID key from ~/Library/Application Support/herbs-remixer/acoustid.env,
//! never kept); a file there is then served before the identify one of the same name.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use hrx_core::acoustid::{self, AcoustId, Keys};
use hrx_core::audio::probe_path;
use hrx_core::identify::Services;
use hrx_core::jobs::{Config, Runner};
use hrx_core::model::{
    AddWay, AddedItem, AddedWhat, AudioFile, Done, FileKind, Hints, JobKind, JobState, PickReason,
};
use hrx_core::musicbrainz::MusicBrainz;
use hrx_core::net::{Connectivity, Net, NetConfig, Network};
use hrx_core::tags;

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

const SLIP_TITLES: [&str; 10] = [
    "999,999",
    "1,000,000",
    "Letting You",
    "Discipline",
    "Echoplex",
    "Head Down",
    "Lights in the Sky",
    "Corona Radiata",
    "The Four of Us Are Dying",
    "Demon Seed",
];

// ---------- the test's own helpers ----------

/// A folder of its own under the temp folder, removed at the end.
struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Temp {
        let dir = std::env::temp_dir().join(format!("hrx-jobs-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Temp(dir)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn file(id: u64, path: &Path, kind: FileKind) -> AudioFile {
    AudioFile {
        id,
        uri: path.display().to_string(),
        name: path.file_name().unwrap().to_string_lossy().into_owned(),
        kind,
        length_ms: probe_path(path).unwrap().length_ms,
        hints: Hints::default(),
    }
}

fn item(id: u64, way: AddWay, what: AddedWhat, files: Vec<AudioFile>) -> AddedItem {
    AddedItem {
        id,
        way,
        label: files[0].name.clone(),
        what,
        length_ms: files.iter().map(|f| f.length_ms).sum(),
        hints: Hints::default(),
        files,
    }
}

/// The runner over `answers`, its data in `tmp/data` and its output under `tmp/out`.
fn runner(tmp: &Temp, answers: &[&str], in_place: bool) -> (Runner, Live) {
    let l = live(answers);
    let r = Runner::open(
        Config::new(tmp.0.join("data"), tmp.0.join("out")),
        l.services.clone(),
    )
    .unwrap();
    let mut s = r.settings();
    s.tag_in_place = in_place;
    r.set_settings(s).unwrap();
    (r, l)
}

/// Runs the queue until nothing is left to do, then picks for the user where a job asks: the best candidate when
/// it asks for a release; every job ends ready to write (or with split points to check, which write's
/// split_anyway answers).
fn settle(r: &Runner) {
    loop {
        while r.run_next() {}
        let mut picked = false;
        for job in r.jobs() {
            if let JobState::NeedsYourPick {
                reason: PickReason::Release { .. },
            } = job.state
            {
                let best = r.candidates(job.id).unwrap().candidates[0]
                    .release
                    .id
                    .clone();
                r.use_release(job.id, &best).unwrap();
                picked = true;
            }
        }
        if !picked {
            break;
        }
    }
    for job in r.jobs() {
        assert!(
            matches!(
                job.state,
                JobState::ReadyToWrite
                    | JobState::NeedsYourPick {
                        reason: PickReason::SplitPoints { .. }
                    }
            ),
            "{}: {:?}",
            job.title,
            job.state
        );
    }
}

/// Every file under `dir`, sorted.
fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(files_under(&p));
            } else {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

fn title_of(path: &Path) -> String {
    tags::read(path).unwrap().title.unwrap_or_default()
}

// ---------- the proofs ----------

/// The Slip as one long file: identified, split into its ten tracks named and tagged from the release, each within
/// 3 s of the real track's length (untrimmed); Undo removes them, and the source is never changed.
#[test]
fn a_long_file_goes_from_added_to_written_and_back() {
    let tmp = Temp::new("long");
    let (path, real) = album();
    let before = std::fs::read(path).unwrap();
    let (r, l) = runner(&tmp, &["slip-long-file"], false);
    // Untrimmed, each track is its split points' span (Trim Silence would cut a fade-out; the unit tests trim).
    let mut s = r.settings();
    s.trim_silence = false;
    r.set_settings(s).unwrap();
    let ids = r
        .add(&[item(
            1,
            AddWay::SplitLongFile,
            AddedWhat::LongFile,
            vec![file(2, path, FileKind::LongFile)],
        )])
        .unwrap();
    assert_eq!(ids.len(), 1);
    settle(&r);
    l.server.finish();
    let job = r.job(ids[0]).unwrap();
    assert_eq!(job.kind, JobKind::SplitLongFile);
    assert_eq!(job.split_points.len(), 9);
    let preview = r.tag_preview(ids[0]).unwrap();
    assert_eq!(preview.album, "The Slip");
    assert!(preview.splits);
    let done = r.write(ids[0], true).unwrap();
    assert_eq!(done.files, 10);
    let out = files_under(&tmp.0.join("out"));
    let tracks: Vec<&PathBuf> = out
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "mp3"))
        .collect();
    assert_eq!(tracks.len(), 10, "{out:?}");
    for (i, t) in tracks.iter().enumerate() {
        let v = tags::read(t).unwrap();
        assert_eq!(v.title.as_deref(), Some(SLIP_TITLES[i]), "{t:?}");
        assert_eq!(v.album.as_deref(), Some("The Slip"));
        assert_eq!(v.track, Some(i as u32 + 1));
        let len = probe_path(t).unwrap().length_ms;
        assert!(
            len.abs_diff(real[i]) < 3_000,
            "track {}: {len} ms, real {} ms",
            i + 1,
            real[i]
        );
    }
    assert!(
        tracks[0]
            .to_string_lossy()
            .contains("Nine Inch Nails/The Slip (2008)/01 999,999.mp3"),
        "{:?}",
        tracks[0]
    );
    assert!(matches!(
        r.job(ids[0]).unwrap().state,
        JobState::Done { .. }
    ));
    let history = r.history();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].what, Done::Split { tracks: 10 });

    r.undo(done.history_id).unwrap();
    assert!(
        files_under(&tmp.0.join("out")).is_empty(),
        "{:?}",
        files_under(&tmp.0.join("out"))
    );
    assert!(r.history()[0].undone_ms.is_some());
    assert_eq!(std::fs::read(path).unwrap(), before, "the source changed");
}

/// Six of The Slip's tracks as single tracks, tagged in place: one job, every file tagged from the release; Undo
/// puts each file back byte for byte.
#[test]
fn six_single_tracks_tagged_in_place_and_put_back() {
    let tmp = Temp::new("six");
    let dir = tmp.0.join("tracks");
    std::fs::create_dir_all(&dir).unwrap();
    let paths: Vec<PathBuf> = SLIP[..6]
        .iter()
        .map(|t| {
            // archive.org's own files, whose ID3v2.3 tags are unsynchronised (bugs.md's tag bug, fixed in R40).
            let to = dir.join(format!("{t}.mp3"));
            std::fs::copy(slip(t), &to).unwrap();
            to
        })
        .collect();
    let originals: Vec<Vec<u8>> = paths.iter().map(|p| std::fs::read(p).unwrap()).collect();
    let (r, l) = runner(&tmp, &["six-tracks", "batch"], true);
    let files = paths
        .iter()
        .enumerate()
        .map(|(i, p)| file(10 + i as u64, p, FileKind::Track))
        .collect();
    let ids = r
        .add(&[item(
            1,
            AddWay::TagTracks,
            AddedWhat::Tracks { count: 6 },
            files,
        )])
        .unwrap();
    settle(&r);
    l.server.finish();
    let jobs = r.jobs();
    assert_eq!(jobs.len(), 1, "one album, one job");
    assert_eq!(jobs[0].id, ids[0]);
    let done = r.write(ids[0], false).unwrap();
    assert_eq!(done.files, 6);
    for (i, p) in paths.iter().enumerate() {
        assert_eq!(title_of(p), SLIP_TITLES[i]);
        assert_eq!(tags::read(p).unwrap().album.as_deref(), Some("The Slip"));
    }
    assert_eq!(r.history()[0].what, Done::TaggedInPlace { tracks: 6 });
    assert!(
        files_under(&tmp.0.join("out")).is_empty(),
        "in place writes no copies"
    );

    r.undo(done.history_id).unwrap();
    for (p, o) in paths.iter().zip(&originals) {
        assert!(std::fs::read(p).unwrap() == *o, "{p:?} isn't as it was");
    }
}

/// A folder mixing The Slip as one long file and two Brad Sucks tracks: the long file becomes its own split job, the
/// tracks one job for their album; both are written (the tracks as tagged copies) and both undone.
#[test]
fn a_mixed_folder_goes_from_added_to_written_and_back() {
    let tmp = Temp::new("mixed");
    let (album_path, _) = album();
    let brads: Vec<PathBuf> = BRAD.iter().map(|t| brad(t)).collect();
    let (r, l) = runner(&tmp, &["slip-long-file", "batch"], false);
    let mut files = vec![file(2, album_path, FileKind::LongFile)];
    files.extend(
        brads
            .iter()
            .enumerate()
            .map(|(i, p)| file(3 + i as u64, p, FileKind::Track)),
    );
    let what = AddedWhat::Batch {
        tracks: 2,
        long_files: 1,
        folders: 1,
    };
    r.add(&[item(1, AddWay::Batch, what, files)]).unwrap();
    settle(&r);
    l.server.finish();
    let jobs = r.jobs();
    assert_eq!(
        jobs.len(),
        2,
        "{:?}",
        jobs.iter().map(|j| &j.title).collect::<Vec<_>>()
    );
    let long = jobs
        .iter()
        .find(|j| j.kind == JobKind::SplitLongFile)
        .unwrap();
    let tracks = jobs.iter().find(|j| j.kind == JobKind::TagTracks).unwrap();
    assert_eq!(tracks.files.len(), 2);
    let a = r.write(long.id, true).unwrap();
    let b = r.write(tracks.id, false).unwrap();
    assert_eq!((a.files, b.files), (10, 2));
    let out = files_under(&tmp.0.join("out"));
    assert_eq!(out.len(), 12, "{out:?}");
    let copies: Vec<String> = out
        .iter()
        .filter(|p| p.to_string_lossy().contains("Out of It"))
        .map(|p| title_of(p))
        .collect();
    assert_eq!(copies, vec!["Bad Sign", "Total Breakdown"]);
    for p in &brads {
        assert_ne!(title_of(p), "", "the source keeps its own tags");
    }

    r.undo(a.history_id).unwrap();
    r.undo(b.history_id).unwrap();
    assert!(files_under(&tmp.0.join("out")).is_empty());
}

// ---------- the audio and the recorded answers (as core/tests/identify.rs) ----------

/// The Slip as one 320 kb/s MP3 (the file core/tests/split.rs makes) and its ten tracks' lengths.
fn album() -> &'static (PathBuf, Vec<u64>) {
    static ALBUM: std::sync::OnceLock<(PathBuf, Vec<u64>)> = std::sync::OnceLock::new();
    ALBUM.get_or_init(|| {
        let tracks: Vec<PathBuf> = SLIP.iter().map(|t| slip(t)).collect();
        let path = cached(cache().join("test-slip-album.mp3"), |tmp| {
            let list = cache().join("album-list-jobs.txt");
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
        let lens = tracks
            .iter()
            .map(|t| probe_path(t).unwrap().length_ms)
            .collect();
        (path, lens)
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
    /// Serves the answers recorded in `names` (fixtures/identify/NAME.json), the first file's first; recording,
    /// saves the run's answers to fixtures/jobs/NAME.json for the first name.
    fn start(names: &[&str]) -> Server {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let file = dir.join(format!("jobs/{}.json", names[0]));
        let mut recorded: Vec<Answer> = Vec::new();
        if !recording() {
            for name in names {
                let jobs = dir.join(format!("jobs/{name}.json"));
                let path = if jobs.is_file() {
                    jobs
                } else {
                    dir.join(format!("identify/{name}.json"))
                };
                let mut more: Vec<Answer> = serde_json::from_str(
                    &std::fs::read_to_string(&path).expect("recorded answers"),
                )
                .unwrap();
                recorded.append(&mut more);
            }
        }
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
                } else if path.starts_with("/release/") {
                    // The Cover Art Archive: no cover (pictures aren't kept with the answers; R13 tests covers).
                    (404, String::new())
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
    services: Arc<Services>,
    server: Server,
    dir: PathBuf,
}

impl Drop for Live {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn live(names: &[&str]) -> Live {
    let server = Server::start(names);
    let dir = std::env::temp_dir().join(format!("hrx-jobs-{}-{}", names[0], std::process::id()));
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
        services: Arc::new(services),
        server,
        dir,
    }
}
