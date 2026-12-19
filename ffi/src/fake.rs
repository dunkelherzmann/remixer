//! The fake backend (R02): the mockups' sample data (design/mockups.py: Rumours, Kind of Blue, Abbey Road, Blue…),
//! held in memory and changed by the calls the way the real backend will change it, so every screen can be built,
//! tested and drawn before the core is real. Nothing touches a file or the network. Its clock stands still at
//! 2026-12-06 09:30 UTC, so screen pictures don't change from run to run.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, MutexGuard};

use hrx_core::model::{
    auto_pick, track_numbers, AddWay, AddedItem, AddedWhat, AudioFile, Candidate, CoverEdit,
    CoverFacts, CurrentTags, Done, FileKind, Guess, HintSource, Hints, HistoryEntry, Job, JobKind,
    JobState, LyricsChoice, LyricsKind, LyricsView, ManualDraft, ManualSong, ManualValues,
    MediaHint, PickReason, Progress, Release, RowSource, Segment, Settings, SplitPoint, TagChange,
    TagPreview, TagSet, Track, Version, SNAP_WINDOW_MS,
};

use crate::api::{
    Backend, BackendError, CandidatesView, Change, EditionView, InvalidCode, JobCard, LengthPair,
    Listener, Picked, QueueGroup, QueueView, SplitView, TrackPairing, Waveform, WriteOutcome,
};
use hrx_core::musicbrainz::cover::CoverImage;
use hrx_core::musicbrainz::pairing::{self, ImportFields, Imported, TrackRef};
use hrx_core::musicbrainz::search::{self, Appearance, Page, Query, Song, PAGE_SIZE};
use hrx_core::musicbrainz::{self as mb};

/// The fake's "now": 2026-12-06 09:30 UTC.
pub const NOW_MS: u64 = 1_796_549_400_000;
const MIN: u64 = 60_000;
const SEC: u64 = 1_000;

pub struct Fake {
    state: Mutex<State>,
}

struct State {
    next_id: u64,
    listener: Option<Arc<dyn Listener>>,
    added: Vec<AddedItem>,
    jobs: Vec<FakeJob>,
    paused_all: bool,
    history: Vec<HistoryEntry>,
    settings: Settings,
    cache_bytes: u64,
}

struct FakeJob {
    job: Job,
    /// A long file's whole length, and where its quiet gaps really are (what Detect Silence and Snap find).
    length_ms: u64,
    gaps: Vec<u64>,
    candidates: Vec<Candidate>,
    auto_picked: bool,
    undo: Vec<(Vec<SplitPoint>, bool)>,
    redo: Vec<(Vec<SplitPoint>, bool)>,
    /// The sample tag rows of a job of tracks.
    tracks: Vec<TagSet>,
    /// Match to Track… answers, by row: Some(number) matched by hand, None left unmatched.
    matches: HashMap<u32, Option<String>>,
    /// Rows the sample leaves unmatched until matched by hand.
    unmatched: Vec<u32>,
    /// The gaps long enough to be a side break (the vinyl flip).
    side_gaps: Vec<u64>,
    /// The picture Edit Tags picked as the cover.
    picked: Option<Vec<u8>>,
    /// The edition Search MusicBrainz selected, with its pairing.
    edition: Option<Picked>,
    /// Lyrics chosen on the Tags step, by row: Some(song) or None (No lyrics).
    lyrics_chosen: HashMap<u32, Option<u64>>,
}

impl Default for Fake {
    fn default() -> Self {
        Self::new()
    }
}

impl Fake {
    fn start_import(
        &self,
        selected: Option<BTreeSet<u64>>,
        together: bool,
    ) -> Result<Vec<u64>, BackendError> {
        let ids = {
            let mut st = self.lock();
            if st.added.is_empty() {
                return Err(invalid("Nothing added yet"));
            }
            let added = if let Some(ids) = selected {
                let found = st
                    .added
                    .iter()
                    .flat_map(|i| &i.files)
                    .filter(|f| ids.contains(&f.id))
                    .count();
                if ids.is_empty() || found != ids.len() {
                    return Err(coded(InvalidCode::NotInImportList));
                }
                let long = st
                    .added
                    .iter()
                    .flat_map(|i| &i.files)
                    .any(|f| ids.contains(&f.id) && f.kind != FileKind::Track);
                if together && long {
                    return Err(invalid(
                        "Edit Tags keeps songs together: start a long file on its own",
                    ));
                }
                let roots = st
                    .added
                    .iter()
                    .flat_map(|i| &i.files)
                    .map(|f| (f.id, 1))
                    .collect();
                let rows = std::mem::take(&mut st.added);
                st.added = rows
                    .iter()
                    .filter_map(|row| crate::real::subset(row, &ids, false, &roots))
                    .collect();
                let chosen: Vec<_> = rows
                    .iter()
                    .filter_map(|row| crate::real::subset(row, &ids, true, &roots))
                    .collect();
                if together {
                    crate::real::together_item(chosen)
                } else {
                    chosen
                }
            } else {
                std::mem::take(&mut st.added)
            };
            let mut ids = vec![];
            for item in added {
                let id = st.id();
                let kind = match item.what {
                    AddedWhat::LongFile | AddedWhat::Sides { .. } => JobKind::SplitLongFile,
                    _ => JobKind::TagTracks,
                };
                let title = item
                    .hints
                    .album
                    .as_ref()
                    .map_or(item.label.clone(), |g| g.text.clone());
                let mut j = job(id, kind, &title, "", item.files.clone(), JobState::Waiting);
                j.added_ms = NOW_MS + id;
                let mut fj = FakeJob::new(j);
                fj.length_ms = item.length_ms;
                fj.tracks = item
                    .files
                    .iter()
                    .enumerate()
                    .map(|(i, f)| TagSet {
                        number: (i + 1).to_string(),
                        title: f.name.clone(),
                        length_ms: f.length_ms,
                        file_name: f.name.clone(),
                        stale_ids: false,
                        lyrics: None,
                        unmatched: false,
                        changes: vec![],
                    })
                    .collect();
                fj.job.subtitle = fj.subtitle();
                st.jobs.push(fj);
                ids.push(id);
            }
            ids
        };
        self.tell(&[Change::Added, Change::Queue]);
        Ok(ids)
    }

    pub fn new() -> Self {
        Fake {
            state: Mutex::new(State::sample()),
        }
    }

    /// Test support: sample jobs 1 (a long file) and 3 (tracks) as a lookup that found no album leaves them.
    pub fn without_matches() -> Self {
        let fake = Self::new();
        for fj in &mut fake.lock().jobs {
            if matches!(fj.job.id, 1 | 3) {
                fj.candidates.clear();
                fj.job.release_id = None;
                fj.job.state = JobState::NeedsYourPick {
                    reason: PickReason::Release { candidates: 0 },
                };
            }
        }
        fake
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Tells the listener, outside the lock, so it may call back at once.
    fn tell(&self, changes: &[Change]) {
        let listener = self.lock().listener.clone();
        if let Some(l) = listener {
            for c in changes {
                l.changed(c.clone());
            }
        }
    }

    /// Runs `f` on one job, then tells the listener the job and the queue changed.
    fn with_job<T>(
        &self,
        id: u64,
        f: impl FnOnce(&mut FakeJob, &Settings) -> Result<T, BackendError>,
    ) -> Result<T, BackendError> {
        self.with_job_ids(id, |job, settings, _| f(job, settings))
    }

    fn with_job_ids<T>(
        &self,
        id: u64,
        f: impl FnOnce(&mut FakeJob, &Settings, &mut u64) -> Result<T, BackendError>,
    ) -> Result<T, BackendError> {
        let out = {
            let mut st = self.lock();
            let State {
                jobs,
                settings,
                next_id,
                ..
            } = &mut *st;
            let fj = jobs
                .iter_mut()
                .find(|j| j.job.id == id)
                .ok_or_else(|| not_found("Job"))?;
            f(fj, settings, next_id)?
        };
        self.tell(&[Change::Job { id }, Change::Queue]);
        Ok(out)
    }

    /// Changes a job's split points (keeping the old ones for Undo) and gives the Split step's new view.
    fn edit_split(
        &self,
        id: u64,
        f: impl FnOnce(&mut FakeJob, &mut u64) -> Result<(), BackendError>,
    ) -> Result<SplitView, BackendError> {
        self.with_job_ids(id, |fj, _, next_id| {
            long_file(fj)?;
            let before = (fj.job.split_points.clone(), fj.job.hand_points);
            f(fj, next_id)?;
            fj.job.split_points.sort_by_key(|p| p.at_ms);
            if fj.job.split_points != before.0 || fj.job.hand_points != before.1 {
                fj.job.hand_points = true;
                fj.undo.push(before);
                fj.redo.clear();
                fj.after_split_change();
            }
            Ok(fj.split_view())
        })
    }
}

fn not_found(what: &str) -> BackendError {
    BackendError::NotFound { what: what.into() }
}

/// A refusal the real backend words in the core (its text is the reason).
fn invalid(message: impl Into<String>) -> BackendError {
    BackendError::other(message)
}

/// A refusal the real backend codes.
fn coded(code: InvalidCode) -> BackendError {
    BackendError::coded(code)
}

fn long_file(fj: &FakeJob) -> Result<(), BackendError> {
    if fj.job.kind == JobKind::SplitLongFile {
        Ok(())
    } else {
        Err(coded(InvalidCode::NotLongFile))
    }
}

/// "0:04", "1:02:03".
fn clock(ms: u64) -> String {
    let s = ms / SEC;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

impl FakeJob {
    fn new(job: Job) -> Self {
        FakeJob {
            job,
            length_ms: 0,
            gaps: vec![],
            candidates: vec![],
            auto_picked: false,
            undo: vec![],
            redo: vec![],
            tracks: vec![],
            matches: HashMap::new(),
            unmatched: vec![],
            side_gaps: vec![],
            picked: None,
            edition: None,
            lyrics_chosen: HashMap::new(),
        }
    }

    fn release(&self) -> Option<&Release> {
        let id = self.job.release_id.as_deref()?;
        self.candidates.iter().find_map(|c| {
            (c.release.id == id || c.versions.iter().any(|v| v.release_id == id))
                .then_some(&c.release)
        })
    }

    fn to_check(&self) -> u32 {
        self.job.split_points.iter().filter(|p| p.check).count() as u32
    }

    fn segments(&self) -> Vec<Segment> {
        let release = self.release();
        let vinyl = release.is_some_and(|r| r.media.contains("Vinyl"));
        let numbers = track_numbers(&self.job.split_points, vinyl);
        let mut bounds = vec![0];
        bounds.extend(self.job.split_points.iter().map(|p| p.at_ms));
        bounds.push(self.length_ms);
        // Each track's end (Set end times, §4): its next point's gap, or the job's end for the last.
        let ends: Vec<Option<u64>> = self
            .job
            .split_points
            .iter()
            .map(|p| p.gap_from_ms)
            .chain([self.job.end_ms])
            .collect();
        let rel_tracks = release
            .map(|r| &r.tracks)
            .filter(|t| t.len() == numbers.len());
        bounds
            .windows(2)
            .enumerate()
            .map(|(i, w)| {
                let track = rel_tracks.map(|t| &t[i]);
                Segment {
                    number: numbers[i].clone(),
                    title: track.map_or_else(|| format!("Track {}", i + 1), |t| t.title.clone()),
                    start_ms: w[0],
                    length_ms: ends[i].filter(|&e| e > w[0] && e < w[1]).unwrap_or(w[1]) - w[0],
                    release_length_ms: track.map(|t| t.length_ms),
                }
            })
            .collect()
    }

    fn split_view(&self) -> SplitView {
        SplitView {
            length_ms: self.length_ms,
            points: self.job.split_points.clone(),
            end_ms: self.job.end_ms,
            segments: self.segments(),
            can_undo: !self.undo.is_empty(),
            can_redo: !self.redo.is_empty(),
        }
    }

    /// After the split points change: a job that waited only for split points to check is ready once none are left.
    fn after_split_change(&mut self) {
        // Once the release is picked, the split points decide what the job waits for next.
        if matches!(
            self.job.state,
            JobState::ReadyToWrite
                | JobState::NeedsYourPick {
                    reason: PickReason::SplitPoints { .. } | PickReason::Unmatched { .. }
                }
        ) {
            self.job.state = self.after_pick();
        }
        self.job.subtitle = self.subtitle();
    }

    /// The state once the release is picked: what still waits for the user, else Ready to write.
    fn after_pick(&self) -> JobState {
        let unmatched = self.unmatched_rows();
        if self.to_check() > 0 {
            JobState::NeedsYourPick {
                reason: PickReason::SplitPoints {
                    to_check: self.to_check(),
                },
            }
        } else if unmatched > 0 {
            JobState::NeedsYourPick {
                reason: PickReason::Unmatched { tracks: unmatched },
            }
        } else {
            JobState::ReadyToWrite
        }
    }

    fn subtitle(&self) -> String {
        let artist = self
            .release()
            .map(|r| r.artist.clone())
            .or_else(|| self.job.hints.artist.as_ref().map(|g| g.text.clone()));
        let what = match self.job.kind {
            JobKind::SplitLongFile if self.job.files.len() > 1 => {
                format!("{} sides", self.job.files.len())
            }
            JobKind::SplitLongFile => "long file".into(),
            JobKind::TagTracks => match self.job.files.len() {
                1 => "1 track".into(),
                n => format!("{n} tracks"),
            },
        };
        match artist {
            Some(a) => format!("{a} · {what}"),
            None => what,
        }
    }

    fn unmatched_rows(&self) -> u32 {
        self.preview_rows(&Settings::default())
            .iter()
            .filter(|t| t.unmatched)
            .count() as u32
    }

    fn folder(&self, settings: &Settings) -> String {
        match self.release() {
            Some(r) => match r.year {
                Some(y) => format!("{}/{}/{} ({y})/", settings.output_folder, r.artist, r.title),
                None => format!("{}/{}/{}/", settings.output_folder, r.artist, r.title),
            },
            None => format!("{}/", settings.output_folder),
        }
    }

    fn preview_rows(&self, settings: &Settings) -> Vec<TagSet> {
        let mut rows = if self.job.kind == JobKind::SplitLongFile {
            self.long_file_rows(settings)
        } else {
            self.tracks.clone()
        };
        let release = self.release();
        for (i, row) in rows.iter_mut().enumerate() {
            let i = i as u32;
            match self.matches.get(&i) {
                Some(Some(number)) => {
                    if let Some(t) =
                        release.and_then(|r| r.tracks.iter().find(|t| &t.number == number))
                    {
                        row.number = t.number.clone();
                        row.title = t.title.clone();
                        row.file_name = format!("{} {}.mp3", two_digits(t, release), t.title);
                        row.changes = changes_for(t, release, settings, None);
                    }
                    row.unmatched = false;
                }
                Some(None) => row.unmatched = true,
                None => row.unmatched = self.unmatched.contains(&i),
            }
            if row.unmatched {
                row.changes.clear();
            }
        }
        rows
    }

    fn long_file_rows(&self, settings: &Settings) -> Vec<TagSet> {
        let release = self.release();
        self.segments()
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let track = release
                    .and_then(|r| r.tracks.get(i))
                    .filter(|_| s.release_length_ms.is_some());
                let unmatched = self.unmatched.contains(&(i as u32)) || track.is_none();
                let title = if unmatched {
                    format!("Track {}", i + 1)
                } else {
                    s.title.clone()
                };
                TagSet {
                    number: s.number.clone(),
                    title: title.clone(),
                    length_ms: s.length_ms,
                    file_name: format!("{:02} {title}.mp3", i + 1),
                    stale_ids: false,
                    lyrics: None,
                    unmatched,
                    changes: track
                        .map_or_else(Vec::new, |t| changes_for(t, release, settings, None)),
                }
            })
            .collect()
    }
}

fn two_digits(t: &Track, release: Option<&Release>) -> String {
    let n = release
        .and_then(|r| r.tracks.iter().position(|x| x.id == t.id))
        .map_or(1, |i| i + 1);
    format!("{n:02}")
}

/// A track's changes, old → new. `old` gives the file's own title when it had one.
fn changes_for(
    t: &Track,
    release: Option<&Release>,
    settings: &Settings,
    old: Option<&str>,
) -> Vec<TagChange> {
    let ch = |field: &str, old: Option<&str>, new: Option<String>| TagChange {
        field: field.into(),
        old: old.map(str::to_string),
        new,
    };
    let total = release.map_or(0, |r| r.tracks.len());
    let pos = release
        .and_then(|r| r.tracks.iter().position(|x| x.id == t.id))
        .map_or(0, |i| i + 1);
    let cover = settings.cover_size.px().map_or_else(
        || "Original, from the release".to_string(),
        |px| format!("{px} px, from the release"),
    );
    vec![
        ch("Title", old, Some(t.title.clone())),
        ch("Artist", None, Some(t.artist.clone())),
        ch("Album", None, release.map(|r| r.title.clone())),
        ch("Track", None, Some(format!("{pos} of {total}"))),
        ch(
            "Date",
            None,
            release.and_then(|r| r.date.clone().or(r.year.map(|y| y.to_string()))),
        ),
        ch("Cover", None, Some(cover)),
    ]
}

// ---------------------------------------------------------------------------------------------------------------
// The sample data

fn track(release: &str, n: &str, title: &str, artist: &str, secs: u64) -> Track {
    Track {
        id: format!("{release}-t{n}"),
        recording_id: format!("{release}-r{n}"),
        number: n.into(),
        title: title.into(),
        artist: artist.into(),
        length_ms: secs * SEC,
        disc: 1,
    }
}

fn release(
    id: &str,
    title: &str,
    artist: &str,
    year: u16,
    media: &str,
    tracks: Vec<Track>,
) -> Release {
    Release {
        id: id.into(),
        release_group_id: format!("{id}-group"),
        title: title.into(),
        artist: artist.into(),
        year: Some(year),
        date: Some(year.to_string()),
        country: None,
        label: None,
        catalog_number: None,
        barcode: None,
        media: media.into(),
        tracks,
        cover_url: None,
    }
}

fn version(id: &str, country: &str, year: u16, label: &str, cat: &str, media: &str) -> Version {
    Version {
        release_id: id.into(),
        country: Some(country.into()),
        year: Some(year),
        label: Some(label.into()),
        catalog_number: Some(cat.into()),
        barcode: None,
        media: media.into(),
    }
}

fn guess(text: &str, confidence: u8) -> Option<Guess> {
    Some(Guess {
        text: text.into(),
        confidence,
    })
}

fn hints(
    artist: &str,
    album: &str,
    year: Option<u16>,
    media: Option<MediaHint>,
    source: HintSource,
) -> Hints {
    Hints {
        artist: guess(artist, 90),
        album: guess(album, 90),
        year,
        media,
        side: None,
        artists_in_batch: vec![],
        source: Some(source),
    }
}

fn file(id: u64, name: &str, kind: FileKind, length_ms: u64, hints: Hints) -> AudioFile {
    AudioFile {
        id,
        uri: format!(
            "content://com.android.externalstorage.documents/document/primary%3AMusic%2F{id}"
        ),
        name: name.into(),
        kind,
        length_ms,
        hints,
    }
}

fn job(
    id: u64,
    kind: JobKind,
    title: &str,
    subtitle: &str,
    files: Vec<AudioFile>,
    state: JobState,
) -> Job {
    let hints = files.first().map(|f| f.hints.clone()).unwrap_or_default();
    Job {
        id,
        kind,
        title: title.into(),
        subtitle: subtitle.into(),
        files,
        hints,
        state,
        paused: false,
        split_points: vec![],
        end_ms: None,
        cue_titles: None,
        manual: None,
        album_timings: false,
        hand_points: false,
        release_id: None,
        tracklist_only: false,
        added_ms: NOW_MS - 30 * MIN + id * SEC,
    }
}

/// Search MusicBrainz's sample editions of Rumours: the GB and US vinyl (sides A and B) and a CD remaster.
fn sample_editions() -> Vec<mb::Release> {
    let edition = |id: &str,
                   date: &str,
                   country: &str,
                   format: &str,
                   catalog: &str,
                   barcode: Option<&str>| {
        let vinyl = format.contains("Vinyl");
        let tracks: Vec<mb::Track> = RUMOURS
            .iter()
            .enumerate()
            .map(|(i, (side, title, rel, _))| mb::Track {
                id: format!("{id}-track-{}", i + 1),
                recording_id: format!("rumours-recording-{}", i + 1),
                position: i as u32 + 1,
                number: if vinyl {
                    side.to_string()
                } else {
                    (i + 1).to_string()
                },
                title: title.to_string(),
                artist: "Fleetwood Mac".into(),
                artists: vec![],
                length_ms: Some(rel * SEC),
                isrcs: vec![],
            })
            .collect();
        mb::Release {
            id: id.into(),
            title: "Rumours".into(),
            artist: "Fleetwood Mac".into(),
            artists: vec![],
            release_group: mb::ReleaseGroup {
                id: "rumours-group".into(),
                title: Some("Rumours".into()),
                kind: Some("Album".into()),
                secondary_kinds: vec![],
                first_release_date: Some("1977-02-04".into()),
            },
            date: Some(date.into()),
            year: date.get(..4).and_then(|y| y.parse().ok()),
            country: Some(country.into()),
            status: Some("Official".into()),
            barcode: barcode.map(String::from),
            labels: vec![mb::Label {
                id: None,
                name: Some("Warner Bros. Records".into()),
                catalog_number: Some(catalog.into()),
            }],
            media: vec![mb::Medium {
                position: 1,
                format: Some(format.into()),
                title: None,
                track_count: tracks.len() as u32,
                tracks,
            }],
            genres: vec!["Rock".into(), "Pop".into()],
            tags: vec![],
            has_front_cover: Some(id != "rumours-us-1977"),
            score: Some(100),
        }
    };
    vec![
        edition(
            "rumours-gb-1977",
            "1977-02-04",
            "GB",
            "12\" Vinyl",
            "K 56344",
            None,
        ),
        edition(
            "rumours-us-1977",
            "1977-02-04",
            "US",
            "12\" Vinyl",
            "BSK 3010",
            None,
        ),
        edition(
            "rumours-cd-2004",
            "2004-03-22",
            "XE",
            "CD",
            "8122-73734-2",
            Some("081227373421"),
        ),
    ]
}

/// A 16 × 16 PNG in one colour: the edition's own, darker for a picture that isn't the front.
pub(crate) fn sample_picture(release_id: &str, back: bool) -> Vec<u8> {
    let rgb: [u8; 3] = match release_id {
        "rumours-gb-1977" => [0x8a, 0x5a, 0x3c],
        "rumours-cd-2004" => [0xc9, 0xa2, 0x4d],
        _ => [0x2f, 0x4f, 0x6f],
    };
    let rgb = rgb.map(|c| if back { c / 2 } else { c });
    let side = 16u32;
    // Each row: filter byte 0 (none), then its pixels.
    let row: Vec<u8> = std::iter::once(0)
        .chain(std::iter::repeat_n(rgb, side as usize).flatten())
        .collect();
    let raw = row.repeat(side as usize);
    // zlib with one stored (uncompressed) block.
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    let mut zlib = vec![0x78, 0x01, 0x01];
    zlib.extend((raw.len() as u16).to_le_bytes());
    zlib.extend((!(raw.len() as u16)).to_le_bytes());
    zlib.extend(&raw);
    zlib.extend(((b << 16) | a).to_be_bytes());
    let chunk = |out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]| {
        out.extend((data.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend(kind);
        out.extend(data);
        let mut crc = !0u32;
        for &x in &out[start..] {
            crc ^= x as u32;
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        out.extend((!crc).to_be_bytes());
    };
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend(side.to_be_bytes());
    ihdr.extend(side.to_be_bytes());
    ihdr.extend([8, 2, 0, 0, 0]); // 8-bit RGB
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &zlib);
    chunk(&mut png, b"IEND", &[]);
    png
}

/// A 500 × 500 baseline JPEG in one colour: the first file's own cover in Edit Tags. Every 8 × 8 block is flat, so
/// each carries only its DC value; quantisation is 1 and the Huffman tables hold just the codes it uses.
pub(crate) fn sample_jpeg() -> Vec<u8> {
    let side: u16 = 500;
    let (r, g, b) = (0x6b as f32, 0x4f as f32, 0x8a as f32);
    let ycc = [
        0.299 * r + 0.587 * g + 0.114 * b,
        128. - 0.168_736 * r - 0.331_264 * g + 0.5 * b,
        128. + 0.5 * r - 0.418_688 * g - 0.081_312 * b,
    ];
    // A flat block's DC coefficient is 8 × (value − 128).
    let dc = ycc.map(|v| (8. * (v.round() - 128.)) as i32);
    let category = |v: i32| 32 - v.unsigned_abs().leading_zeros();
    let mut dc_symbols: Vec<u8> = std::iter::once(0)
        .chain(dc.iter().map(|&v| category(v) as u8))
        .collect();
    dc_symbols.sort_unstable();
    dc_symbols.dedup();
    let segment = |out: &mut Vec<u8>, marker: u8, data: &[u8]| {
        out.extend([0xFF, marker]);
        out.extend((data.len() as u16 + 2).to_be_bytes());
        out.extend(data);
    };
    let mut jpg = vec![0xFF, 0xD8];
    segment(&mut jpg, 0xE0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
    let mut dqt = vec![0];
    dqt.extend([1u8; 64]);
    segment(&mut jpg, 0xDB, &dqt);
    let mut sof = vec![8];
    sof.extend(side.to_be_bytes());
    sof.extend(side.to_be_bytes());
    sof.extend([3, 1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0]);
    segment(&mut jpg, 0xC0, &sof);
    // DC: every symbol 3 bits long (never the all-ones code); AC: end of block alone, 2 bits ("00").
    let mut dht = vec![0x00, 0, 0, dc_symbols.len() as u8];
    dht.extend([0u8; 13]);
    dht.extend(&dc_symbols);
    dht.extend([0x10, 0, 1]);
    dht.extend([0u8; 14]);
    dht.push(0x00);
    segment(&mut jpg, 0xC4, &dht);
    segment(&mut jpg, 0xDA, &[3, 1, 0x00, 2, 0x00, 3, 0x00, 0, 63, 0]);
    let mut bits: Vec<bool> = Vec::new();
    let mut put = |bits: &mut Vec<bool>, value: u32, len: u32| {
        bits.extend((0..len).rev().map(|i| value >> i & 1 == 1));
    };
    let blocks = side.div_ceil(8) as usize;
    for n in 0..blocks * blocks {
        for &v in &dc {
            let diff = if n == 0 { v } else { 0 };
            let c = category(diff);
            let code = dc_symbols.iter().position(|&s| s as u32 == c).unwrap() as u32;
            put(&mut bits, code, 3);
            let extra = if diff < 0 { diff - 1 } else { diff };
            put(&mut bits, extra as u32 & ((1u32 << c) - 1), c);
            put(&mut bits, 0, 2);
        }
    }
    bits.resize(bits.len().div_ceil(8) * 8, true);
    for byte in bits.chunks(8) {
        let byte = byte.iter().fold(0u8, |a, &b| a << 1 | b as u8);
        jpg.push(byte);
        if byte == 0xFF {
            jpg.push(0);
        }
    }
    jpg.extend([0xFF, 0xD9]);
    jpg
}

/// Rumours as one vinyl rip (the mockups' sample): 11 tracks, Side B after A6, a 12 s flip, and split point 3 with no
/// quiet point near the release's offset. A6 runs 24 s longer than the release says and stays unmatched.
const RUMOURS: [(&str, &str, u64, u64); 11] = [
    ("A1", "Second Hand News", 163, 163),
    ("A2", "Dreams", 254, 254),
    ("A3", "Never Going Back Again", 122, 122),
    ("A4", "Don't Stop", 191, 191),
    ("A5", "Go Your Own Way", 218, 218),
    ("A6", "Songbird", 200, 224),
    ("B1", "The Chain", 270, 270),
    ("B2", "You Make Loving Fun", 211, 211),
    ("B3", "I Don't Want to Know", 195, 195),
    ("B4", "Oh Daddy", 234, 234),
    ("B5", "Gold Dust Woman", 291, 291),
];

fn rumours_job(id: u64, points_from: u64) -> FakeJob {
    let (lead, flip, tail) = (4 * SEC, 12 * SEC, 5 * SEC);
    let mut t = lead;
    let mut cuts = vec![];
    for (n, _, _, in_file) in &RUMOURS[..10] {
        t += in_file * SEC;
        if *n == "A6" {
            t += flip / 2;
            cuts.push(t);
            t += flip / 2;
        } else {
            cuts.push(t);
        }
    }
    let length = t + RUMOURS[10].3 * SEC + tail;
    let points = cuts
        .iter()
        .enumerate()
        .map(|(i, &at)| SplitPoint {
            id: points_from + i as u64,
            at_ms: at,
            check: i == 2,
            starts_side: i == 5,
            gap_from_ms: None,
        })
        .collect();
    let name = "Fleetwood Mac - Rumours (1977) [Vinyl Rip].mp3";
    let h = hints(
        "Fleetwood Mac",
        "Rumours",
        Some(1977),
        Some(MediaHint::Vinyl),
        HintSource::FileName,
    );
    let mut j = job(
        id,
        JobKind::SplitLongFile,
        "Rumours",
        "Fleetwood Mac · long file",
        vec![file(id * 100, name, FileKind::LongFile, length, h)],
        JobState::NeedsYourPick {
            reason: PickReason::SplitPoints { to_check: 1 },
        },
    );
    j.split_points = points;
    j.release_id = Some("rumours-gb-1977".into());
    let fm = "Fleetwood Mac";
    let tracks = RUMOURS
        .iter()
        .map(|(n, title, rel, _)| track("rumours-gb-1977", n, title, fm, *rel))
        .collect();
    let mut best = release("rumours-gb-1977", "Rumours", fm, 1977, "12″ Vinyl", tracks);
    best.date = Some("1977-02-04".into());
    best.country = Some("GB".into());
    best.label = Some("Warner Bros.".into());
    best.catalog_number = Some("K 56344".into());
    let deluxe = release(
        "rumours-deluxe-2013",
        "Rumours (Super Deluxe)",
        fm,
        2013,
        "3 CD + DVD + 12″",
        vec![],
    );
    let hits = release(
        "greatest-hits-1988",
        "Greatest Hits",
        fm,
        1988,
        "CD",
        vec![],
    );
    let single = release("dreams-1977", "Dreams", fm, 1977, "7″ single", vec![]);
    let mut fj = FakeJob::new(j);
    fj.length_ms = length;
    // Every cut but the third sits in a real gap.
    fj.gaps = cuts
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != 2)
        .map(|(_, &c)| c)
        .collect();
    fj.side_gaps = vec![cuts[5]];
    fj.candidates = vec![
        Candidate {
            release: best,
            score: 96,
            versions: vec![
                version(
                    "rumours-gb-1977",
                    "GB",
                    1977,
                    "Warner Bros.",
                    "K 56344",
                    "12″ Vinyl",
                ),
                version(
                    "rumours-us-1977",
                    "US",
                    1977,
                    "Warner Bros.",
                    "BSK 3010",
                    "12″ Vinyl",
                ),
                version(
                    "rumours-de-1977",
                    "DE",
                    1977,
                    "Warner Bros.",
                    "WB 56 344",
                    "12″ Vinyl",
                ),
                version(
                    "rumours-us-1987",
                    "US",
                    1987,
                    "Warner Bros.",
                    "3010-2",
                    "CD",
                ),
            ],
        },
        Candidate {
            release: deluxe,
            score: 71,
            versions: vec![],
        },
        Candidate {
            release: hits,
            score: 34,
            versions: vec![],
        },
        Candidate {
            release: single,
            score: 22,
            versions: vec![],
        },
    ];
    fj.auto_picked = true;
    fj.unmatched = vec![5];
    fj
}

fn kind_of_blue_job(id: u64) -> FakeJob {
    let md = "Miles Davis";
    let mut a = hints(
        md,
        "Kind of Blue",
        None,
        Some(MediaHint::Vinyl),
        HintSource::FolderName,
    );
    a.side = Some("A".into());
    let mut b = a.clone();
    b.side = Some("B".into());
    let files = vec![
        file(
            id * 100,
            "Side A.mp3",
            FileKind::LongFile,
            23 * MIN + 2 * SEC,
            a,
        ),
        file(
            id * 100 + 1,
            "Side B.mp3",
            FileKind::LongFile,
            22 * MIN + 42 * SEC,
            b,
        ),
    ];
    let j = job(
        id,
        JobKind::SplitLongFile,
        "Kind of Blue",
        "Miles Davis · 2 sides",
        files,
        JobState::NeedsYourPick {
            reason: PickReason::Release { candidates: 3 },
        },
    );
    let tracks = [
        ("A1", "So What", 562),
        ("A2", "Freddie Freeloader", 586),
        ("A3", "Blue in Green", 337),
        ("B1", "All Blues", 693),
        ("B2", "Flamenco Sketches", 566),
    ];
    let mk = |id: &str, year, media: &str, country: &str, label: &str, cat: &str, score| {
        let mut r = release(
            id,
            "Kind of Blue",
            md,
            year,
            media,
            tracks
                .iter()
                .map(|(n, t, s)| track(id, n, t, md, *s))
                .collect(),
        );
        r.country = Some(country.into());
        r.label = Some(label.into());
        r.catalog_number = Some(cat.into());
        Candidate {
            versions: vec![version(id, country, year, label, cat, media)],
            release: r,
            score,
        }
    };
    let mut fj = FakeJob::new(j);
    fj.length_ms = 45 * MIN + 44 * SEC;
    fj.candidates = vec![
        mk(
            "kob-us-1959",
            1959,
            "12″ Vinyl",
            "US",
            "Columbia",
            "CL 1355",
            88,
        ),
        mk(
            "kob-gb-1959",
            1959,
            "12″ Vinyl",
            "GB",
            "Philips",
            "BBL 7430",
            86,
        ),
        mk("kob-us-1997", 1997, "CD", "US", "Columbia", "CK 64935", 81),
    ];
    // Side A's three tracks, then Side B (its file joins at 23:02).
    let starts = [562, 562 + 586, 23 * 60 + 2, 23 * 60 + 2 + 693];
    fj.job.split_points = starts
        .iter()
        .enumerate()
        .map(|(i, s)| SplitPoint {
            id: id * 1000 + i as u64,
            at_ms: s * SEC,
            check: false,
            starts_side: i == 2,
            gap_from_ms: None,
        })
        .collect();
    fj.gaps = starts.iter().map(|s| s * SEC).collect();
    fj.side_gaps = vec![starts[2] * SEC];
    fj
}

/// The Beatles' Abbey Road: six loose tracks being fingerprinted, with the Tags step's sample rows.
const BEATLES: [(&str, &str, u64); 6] = [
    ("1", "Come Together", 260),
    ("2", "Something", 183),
    ("3", "Maxwell's Silver Hammer", 207),
    ("7", "Here Comes the Sun", 185),
    ("10", "Sun King", 146),
    ("16", "The End", 140),
];

fn abbey_road_job(id: u64) -> FakeJob {
    let b = "The Beatles";
    let files = BEATLES
        .iter()
        .enumerate()
        .map(|(i, (n, t, s))| {
            let h = hints("Beatles", "", None, None, HintSource::Tags);
            let name = if i == 0 {
                "come together.mp3".into()
            } else {
                format!("{n:0>2} {t}.mp3")
            };
            file(id * 100 + i as u64, &name, FileKind::Track, s * SEC, h)
        })
        .collect();
    let mut j = job(
        id,
        JobKind::TagTracks,
        "Abbey Road",
        "The Beatles · 6 tracks",
        files,
        JobState::Fingerprinting {
            progress: Progress { done: 4, total: 6 },
        },
    );
    j.release_id = Some("abbey-road-gb-1969".into());
    let all = [
        ("1", "Come Together", 260),
        ("2", "Something", 183),
        ("3", "Maxwell's Silver Hammer", 207),
        ("4", "Oh! Darling", 207),
        ("5", "Octopus's Garden", 171),
        ("6", "I Want You (She's So Heavy)", 467),
        ("7", "Here Comes the Sun", 185),
        ("8", "Because", 165),
        ("9", "You Never Give Me Your Money", 242),
        ("10", "Sun King", 146),
        ("11", "Mean Mr. Mustard", 66),
        ("12", "Polythene Pam", 72),
        ("13", "She Came In Through the Bathroom Window", 118),
        ("14", "Golden Slumbers", 91),
        ("15", "Carry That Weight", 96),
        ("16", "The End", 140),
        ("17", "Her Majesty", 23),
    ];
    let id_r = "abbey-road-gb-1969";
    let mut r = release(
        id_r,
        "Abbey Road",
        b,
        1969,
        "12″ Vinyl",
        all.iter()
            .map(|(n, t, s)| track(id_r, n, t, b, *s))
            .collect(),
    );
    r.date = Some("1969-09-26".into());
    r.country = Some("GB".into());
    let mut fj = FakeJob::new(j);
    let settings = Settings::default();
    fj.tracks = BEATLES
        .iter()
        .enumerate()
        .map(|(i, (n, title, s))| {
            let t = r
                .tracks
                .iter()
                .find(|t| t.number == *n)
                .expect("a sample track");
            let mut changes =
                changes_for(t, Some(&r), &settings, (i == 0).then_some("come together"));
            if i == 0 {
                changes[1].old = Some("Beatles".into());
                changes[3].old = Some("01".into());
                changes[4].old = Some("2009".into());
            }
            TagSet {
                number: n.to_string(),
                title: title.to_string(),
                length_ms: s * SEC,
                file_name: format!("{n:0>2} {title}.mp3"),
                stale_ids: false,
                lyrics: None,
                unmatched: false,
                changes,
            }
        })
        .collect();
    fj.candidates = vec![Candidate {
        versions: vec![version(
            id_r,
            "GB",
            1969,
            "Apple Records",
            "PCS 7088",
            "12″ Vinyl",
        )],
        release: r,
        score: 97,
    }];
    fj.auto_picked = true;
    fj
}

fn simple_tracks_job(
    id: u64,
    title: &str,
    subtitle: &str,
    names: &[(&str, u64)],
    state: JobState,
) -> FakeJob {
    let files = names
        .iter()
        .enumerate()
        .map(|(i, (n, s))| {
            file(
                id * 100 + i as u64,
                n,
                FileKind::Track,
                s * SEC,
                Hints::default(),
            )
        })
        .collect();
    let mut fj = FakeJob::new(job(id, JobKind::TagTracks, title, subtitle, files, state));
    fj.tracks = names
        .iter()
        .enumerate()
        .map(|(i, (n, s))| TagSet {
            number: (i + 1).to_string(),
            title: n.trim_end_matches(".mp3").to_string(),
            length_ms: s * SEC,
            file_name: n.to_string(),
            stale_ids: false,
            lyrics: None,
            unmatched: false,
            changes: vec![],
        })
        .collect();
    fj
}

fn history_entry(
    id: u64,
    title: &str,
    artist: &str,
    what: Done,
    when_ms: u64,
    folder: &str,
) -> HistoryEntry {
    HistoryEntry {
        id,
        title: title.into(),
        artist: artist.into(),
        what,
        when_ms,
        folder: folder.into(),
        undone_ms: None,
    }
}

impl State {
    fn sample() -> State {
        let queen = simple_tracks_job(
            4,
            "Greatest Hits",
            "Queen · 4 tracks",
            &[
                ("Bohemian Rhapsody.mp3", 355),
                ("Another One Bites the Dust.mp3", 215),
                ("Killer Queen.mp3", 181),
                ("Fat Bottomed Girls.mp3", 202),
            ],
            JobState::Waiting,
        );
        let lone = simple_tracks_job(
            5,
            "1 track",
            "track07.mp3 · 3:58",
            &[("track07.mp3", 238)],
            JobState::Failed {
                cause: "No network".into(),
                next_step: "Waiting to retry".into(),
                retries: true,
            },
        );
        let blue = simple_tracks_job(
            101,
            "Blue",
            "Joni Mitchell · 10 tracks",
            &[
                ("All I Want.mp3", 214),
                ("My Old Man.mp3", 214),
                ("Little Green.mp3", 207),
                ("Carey.mp3", 182),
                ("Blue.mp3", 180),
                ("California.mp3", 228),
                ("This Flight Tonight.mp3", 170),
                ("River.mp3", 242),
                ("A Case of You.mp3", 260),
                ("The Last Time I Saw Richard.mp3", 255),
            ],
            JobState::Done {
                folder: "Music/Joni Mitchell".into(),
            },
        );
        let mut thriller = history_entry(
            105,
            "Thriller",
            "Michael Jackson",
            Done::Split { tracks: 9 },
            1_795_863_600_000 - 3 * 86_400_000,
            "Music/Michael Jackson/Thriller (1982)/",
        );
        thriller.undone_ms = Some(1_795_863_600_000);
        let history = vec![
            history_entry(
                101,
                "Blue",
                "Joni Mitchell",
                Done::TaggedAsCopies { tracks: 10 },
                1_796_548_500_000,
                "Music/Joni Mitchell/Blue (1971)/",
            ),
            history_entry(
                102,
                "Purple Rain",
                "Prince",
                Done::Split { tracks: 9 },
                1_796_496_000_000,
                "Music/Prince/Purple Rain (1984)/",
            ),
            history_entry(
                103,
                "Back in Black",
                "AC/DC",
                Done::TaggedInPlace { tracks: 10 },
                1_796_328_600_000,
                "Music/Rock/Back in Black/",
            ),
            history_entry(
                104,
                "Late Night Mix",
                "Various",
                Done::TracklistOnly { lines: 24 },
                1_796_162_400_000,
                "Music/Mixes/Late Night Mix.txt",
            ),
            thriller,
        ];
        let mut added = vec![
            AddedItem {
                id: 301,
                way: AddWay::SplitLongFile,
                label: "Fleetwood Mac - Rumours (1977) [Vinyl Rip].mp3".into(),
                what: AddedWhat::LongFile,
                length_ms: 41 * MIN + 30 * SEC,
                hints: hints(
                    "Fleetwood Mac",
                    "Rumours",
                    Some(1977),
                    Some(MediaHint::Vinyl),
                    HintSource::FileName,
                ),
                files: vec![],
            },
            AddedItem {
                id: 302,
                way: AddWay::SplitLongFile,
                label: "Kind of Blue / Side A.mp3, Side B.mp3".into(),
                what: AddedWhat::Sides { count: 2 },
                length_ms: 45 * MIN + 44 * SEC,
                hints: hints(
                    "Miles Davis",
                    "Kind of Blue",
                    None,
                    Some(MediaHint::Vinyl),
                    HintSource::FolderName,
                ),
                files: vec![],
            },
            AddedItem {
                id: 303,
                way: AddWay::Batch,
                label: "Music/To sort".into(),
                what: AddedWhat::Batch {
                    tracks: 23,
                    long_files: 0,
                    folders: 3,
                },
                length_ms: 37 * MIN + 51 * SEC,
                hints: Hints {
                    artists_in_batch: vec!["The Beatles".into(), "Queen".into(), "ABBA".into()],
                    source: Some(HintSource::Tags),
                    ..Hints::default()
                },
                files: vec![],
            },
            AddedItem {
                id: 304,
                way: AddWay::TagTracks,
                label: "track07.mp3".into(),
                what: AddedWhat::Tracks { count: 1 },
                length_ms: 3 * MIN + 58 * SEC,
                hints: Hints {
                    source: Some(HintSource::None),
                    ..Hints::default()
                },
                files: vec![],
            },
        ];
        for (item, count) in added.iter_mut().zip([1u64, 2, 23, 1]) {
            for n in 1..=count {
                let name = match count {
                    1 => item.label.clone(),
                    2 => format!("Side {n}.mp3"),
                    _ => format!("Track {n:02}.mp3"),
                };
                let kind = if item.way == AddWay::SplitLongFile {
                    FileKind::LongFile
                } else {
                    FileKind::Track
                };
                item.files.push(file(
                    item.id * 100 + n,
                    &name,
                    kind,
                    item.length_ms / count,
                    item.hints.clone(),
                ));
            }
        }
        State {
            next_id: 1_000_000,
            listener: None,
            added,
            jobs: vec![
                kind_of_blue_job(1),
                rumours_job(2, 2000),
                abbey_road_job(3),
                queen,
                lone,
                blue,
            ],
            paused_all: false,
            history,
            settings: Settings::default(),
            cache_bytes: 12_400_000,
        }
    }

    fn id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }
}

/// Artist, album and year from a name like "Pink Floyd - The Wall (1979) [Full Album].mp3" (a rough stand-in for
/// R08's reading).
fn hints_from_name(name: &str) -> Hints {
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    let mut year = None;
    let mut clean = String::new();
    let mut depth = 0;
    let mut inner = String::new();
    for ch in stem.chars() {
        match ch {
            '(' | '[' => {
                depth += 1;
                inner.clear();
            }
            ')' | ']' => {
                depth -= 1;
                if let Ok(y) = inner.trim().parse::<u16>() {
                    if (1900..=2100).contains(&y) {
                        year = Some(y);
                    }
                }
            }
            c if depth > 0 => inner.push(c),
            c => clean.push(c),
        }
    }
    match clean.split_once(" - ") {
        Some((artist, album)) => Hints {
            artist: guess(artist.trim(), 70),
            album: guess(album.trim(), 70),
            year,
            source: Some(HintSource::FileName),
            ..Hints::default()
        },
        None => Hints {
            year,
            source: Some(if year.is_some() {
                HintSource::FileName
            } else {
                HintSource::None
            }),
            ..Hints::default()
        },
    }
}

fn name_of(uri: &str) -> String {
    let last = uri.rsplit(['/', ':']).next().unwrap_or(uri);
    let last = last.rsplit("%2F").next().unwrap_or(last);
    last.replace("%20", " ")
}

/// The waveform's loudness at `t`: quiet in the lead-in, the tail and each real gap, loud elsewhere, with a steady
/// made-up wobble so the picture looks like music.
fn level(fj: &FakeJob, t: u64) -> u8 {
    if t < 3 * SEC || t + 4 * SEC > fj.length_ms {
        return 4;
    }
    if fj.gaps.iter().any(|g| g.abs_diff(t) < 1_500) {
        return 6;
    }
    let mut x = (t / 100).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 29;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 32;
    let phrase = ((t / 4_000) % 5) * 12;
    (110 + phrase + x % 80).min(255) as u8
}

// ---------------------------------------------------------------------------------------------------------------

impl Backend for Fake {
    fn set_listener(&self, listener: Option<Arc<dyn Listener>>) {
        self.lock().listener = listener;
    }

    fn add(&self, uris: Vec<String>, way: AddWay) -> Result<Vec<AddedItem>, BackendError> {
        if uris.is_empty() {
            return Err(coded(InvalidCode::NothingPicked));
        }
        let item = {
            let mut st = self.lock();
            let id = st.id();
            let names: Vec<String> = uris.iter().map(|u| name_of(u)).collect();
            let files = uris
                .iter()
                .zip(&names)
                .map(|(uri, name)| {
                    let kind = if way == AddWay::SplitLongFile {
                        FileKind::LongFile
                    } else {
                        FileKind::Track
                    };
                    let length_ms = if kind == FileKind::LongFile {
                        42 * MIN
                    } else {
                        3 * MIN + 30 * SEC
                    };
                    let fid = st.id();
                    AudioFile {
                        id: fid,
                        uri: uri.clone(),
                        name: name.clone(),
                        kind,
                        length_ms,
                        hints: hints_from_name(name),
                    }
                })
                .collect::<Vec<_>>();
            let count = files.len() as u32;
            let (what, label) = match way {
                AddWay::SplitLongFile if count == 1 => (AddedWhat::LongFile, names[0].clone()),
                AddWay::SplitLongFile => (AddedWhat::Sides { count }, names.join(", ")),
                AddWay::TagTracks => (AddedWhat::Tracks { count }, names.join(", ")),
                AddWay::Batch => (
                    AddedWhat::Batch {
                        tracks: count,
                        long_files: 0,
                        folders: 1,
                    },
                    uris[0]
                        .rsplit_once('/')
                        .map_or(names[0].clone(), |(dir, _)| name_of(dir)),
                ),
            };
            let item = AddedItem {
                id,
                way,
                label,
                what,
                length_ms: files.iter().map(|f| f.length_ms).sum(),
                hints: files[0].hints.clone(),
                files,
            };
            st.added.push(item.clone());
            item
        };
        self.tell(&[Change::Added]);
        Ok(vec![item])
    }

    fn added(&self) -> Vec<AddedItem> {
        self.lock().added.clone()
    }

    fn remove_added(&self, id: u64) -> Result<(), BackendError> {
        {
            let mut st = self.lock();
            let before = st.added.len();
            st.added.retain(|a| a.id != id);
            if st.added.len() == before {
                return Err(not_found("File"));
            }
        }
        self.tell(&[Change::Added]);
        Ok(())
    }

    fn clear_added(&self) {
        self.lock().added.clear();
        self.tell(&[Change::Added]);
    }

    fn start(&self) -> Result<Vec<u64>, BackendError> {
        self.start_import(None, false)
    }

    fn start_selected(&self, selected: Vec<u64>) -> Result<Vec<u64>, BackendError> {
        self.start_import(Some(selected.into_iter().collect()), false)
    }

    fn start_together(&self, selected: Vec<u64>) -> Result<u64, BackendError> {
        let ids = self.start_import(Some(selected.into_iter().collect()), true)?;
        let id = ids[0];
        self.start_manual(id, vec![])?;
        Ok(id)
    }

    fn take_import_warnings(&self) -> Vec<String> {
        Vec::new()
    }

    fn queued_files(&self) -> Vec<AudioFile> {
        self.lock()
            .jobs
            .iter()
            .flat_map(|item| item.job.files.iter().cloned())
            .collect()
    }

    fn queue(&self) -> QueueView {
        let st = self.lock();
        let mut groups: Vec<QueueGroup> = vec![];
        let mut jobs: Vec<&FakeJob> = st.jobs.iter().collect();
        jobs.sort_by_key(|j| (j.job.state.section(), j.job.added_ms));
        for fj in jobs {
            let section = fj.job.state.section();
            let card = JobCard {
                id: fj.job.id,
                kind: fj.job.kind,
                title: fj.job.title.clone(),
                subtitle: fj.job.subtitle.clone(),
                state: fj.job.state.clone(),
                paused: fj.job.paused || st.paused_all,
                cover_url: fj.release().and_then(|r| r.cover_url.clone()),
            };
            match groups.last_mut() {
                Some(g) if g.section == section => g.jobs.push(card),
                _ => groups.push(QueueGroup {
                    section,
                    jobs: vec![card],
                }),
            }
        }
        let waiting_for_you = st
            .jobs
            .iter()
            .filter(|j| j.job.state.waits_for_user())
            .count() as u32;
        QueueView {
            groups,
            waiting_for_you,
            paused: st.paused_all,
        }
    }

    fn job(&self, id: u64) -> Result<Job, BackendError> {
        let st = self.lock();
        let fj = st
            .jobs
            .iter()
            .find(|j| j.job.id == id)
            .ok_or_else(|| not_found("Job"))?;
        let mut job = fj.job.clone();
        job.paused |= st.paused_all;
        Ok(job)
    }

    fn pause_all(&self) {
        self.lock().paused_all = true;
        self.tell(&[Change::Queue]);
    }

    fn resume_all(&self) {
        {
            let mut st = self.lock();
            st.paused_all = false;
            for j in &mut st.jobs {
                j.job.paused = false;
            }
        }
        self.tell(&[Change::Queue]);
    }

    fn pause_job(&self, id: u64) -> Result<(), BackendError> {
        self.with_job(id, |fj, _| {
            if fj.job.state.is_finished() {
                return Err(invalid("A finished job can't be paused"));
            }
            fj.job.paused = true;
            Ok(())
        })
    }

    fn resume_job(&self, id: u64) -> Result<(), BackendError> {
        self.with_job(id, |fj, _| {
            fj.job.paused = false;
            Ok(())
        })
    }

    fn outputs_intact(&self, id: u64) -> bool {
        let _ = id;
        false
    }

    fn cancel_job(&self, id: u64) -> Result<(), BackendError> {
        self.remove_job(id, false)
    }

    fn remove_job(&self, id: u64, delete_outputs: bool) -> Result<(), BackendError> {
        {
            let mut st = self.lock();
            let index = st
                .jobs
                .iter()
                .position(|j| j.job.id == id)
                .ok_or_else(|| not_found("Job"))?;
            match st.jobs[index].job.state {
                JobState::Writing { .. } => {
                    return Err(invalid("A job that is writing can't be removed"))
                }
                JobState::Done { .. } if delete_outputs => {
                    if let Some(entry) = st.history.iter_mut().find(|h| h.id == id) {
                        if entry.can_undo() && !matches!(entry.what, Done::TaggedInPlace { .. }) {
                            entry.undone_ms = Some(NOW_MS);
                        }
                    }
                }
                _ => {}
            }
            st.jobs.remove(index);
        }
        self.tell(&[Change::Queue, Change::History]);
        Ok(())
    }

    fn move_to_album(&self, file_id: u64, to_job: Option<u64>) -> Result<u64, BackendError> {
        let target = {
            let mut st = self.lock();
            let from = st
                .jobs
                .iter()
                .position(|j| {
                    j.job.kind == JobKind::TagTracks && j.job.files.iter().any(|f| f.id == file_id)
                })
                .ok_or_else(|| not_found("Track"))?;
            if let Some(t) = to_job {
                let ok = st
                    .jobs
                    .iter()
                    .any(|j| j.job.id == t && j.job.kind == JobKind::TagTracks);
                if !ok {
                    return Err(not_found("Album"));
                }
                if st.jobs[from].job.id == t {
                    return Err(invalid("The track is already in that album"));
                }
            }
            let src = &mut st.jobs[from];
            let i = src
                .job
                .files
                .iter()
                .position(|f| f.id == file_id)
                .expect("found above");
            let f = src.job.files.remove(i);
            let row = (i < src.tracks.len()).then(|| src.tracks.remove(i));
            src.job.subtitle = src.subtitle();
            if src.job.files.is_empty() {
                st.jobs.remove(from);
            }
            let target = match to_job {
                Some(t) => t,
                None => {
                    let id = st.id();
                    let mut fj = FakeJob::new(job(
                        id,
                        JobKind::TagTracks,
                        "1 track",
                        "",
                        vec![],
                        JobState::Waiting,
                    ));
                    fj.job.added_ms = NOW_MS + id;
                    st.jobs.push(fj);
                    id
                }
            };
            let dst = st
                .jobs
                .iter_mut()
                .find(|j| j.job.id == target)
                .expect("checked above");
            dst.job.files.push(f);
            dst.tracks.extend(row);
            dst.job.subtitle = dst.subtitle();
            target
        };
        self.tell(&[Change::Queue]);
        Ok(target)
    }

    fn manual_split(&self, job_id: u64) -> Result<SplitView, BackendError> {
        self.split(job_id)
    }

    fn split(&self, job_id: u64) -> Result<SplitView, BackendError> {
        let st = self.lock();
        let fj = st
            .jobs
            .iter()
            .find(|j| j.job.id == job_id)
            .ok_or_else(|| not_found("Job"))?;
        long_file(fj)?;
        Ok(fj.split_view())
    }

    fn waveform(
        &self,
        job_id: u64,
        from_ms: u64,
        to_ms: u64,
        buckets: u32,
    ) -> Result<Waveform, BackendError> {
        let st = self.lock();
        let fj = st
            .jobs
            .iter()
            .find(|j| j.job.id == job_id)
            .ok_or_else(|| not_found("Job"))?;
        long_file(fj)?;
        let to_ms = to_ms.min(fj.length_ms);
        if from_ms >= to_ms || buckets == 0 || buckets > 20_000 {
            return Err(coded(InvalidCode::WaveformRange));
        }
        let span = to_ms - from_ms;
        let peaks = (0..buckets as u64)
            .map(|b| {
                let a = from_ms + span * b / buckets as u64;
                let z = from_ms + span * (b + 1) / buckets as u64;
                let step = ((z - a) / 8).max(1);
                (a..z.max(a + 1))
                    .step_by(step as usize)
                    .map(|t| level(fj, t))
                    .max()
                    .unwrap_or(0)
            })
            .collect();
        Ok(Waveform {
            from_ms,
            to_ms,
            peaks,
        })
    }

    fn set_manual_cuts(
        &self,
        job_id: u64,
        original: SplitView,
        cuts_ms: Vec<u64>,
        ends_ms: Vec<Option<u64>>,
    ) -> Result<SplitView, BackendError> {
        self.edit_split(job_id, |fj, next_id| {
            if fj.job.split_points != original.points
                || fj.job.end_ms != original.end_ms
                || fj.length_ms != original.length_ms
            {
                return Err(coded(InvalidCode::CutsChanged));
            }
            (fj.job.split_points, fj.job.end_ms) =
                crate::api::manual_points(&fj.job, fj.length_ms, &cuts_ms, &ends_ms, || {
                    *next_id += 1;
                    *next_id
                })?;
            fj.job.hand_points = true;
            Ok(())
        })
    }

    fn add_split_point(&self, job_id: u64, at_ms: u64) -> Result<SplitView, BackendError> {
        let id = self.lock().id();
        self.edit_split(job_id, |fj, _| {
            if at_ms == 0 || at_ms >= fj.length_ms {
                return Err(coded(InvalidCode::PointOutside));
            }
            if fj
                .job
                .split_points
                .iter()
                .any(|p| p.at_ms.abs_diff(at_ms) < SEC)
            {
                return Err(coded(InvalidCode::PointTooClose));
            }
            fj.job.split_points.push(SplitPoint {
                id,
                at_ms,
                check: false,
                starts_side: false,
                gap_from_ms: None,
            });
            Ok(())
        })
    }

    fn remove_split_point(&self, job_id: u64, point_id: u64) -> Result<SplitView, BackendError> {
        self.edit_split(job_id, |fj, _| {
            let before = fj.job.split_points.len();
            fj.job.split_points.retain(|p| p.id != point_id);
            if fj.job.split_points.len() == before {
                return Err(not_found("Split point"));
            }
            Ok(())
        })
    }

    fn move_split_point(
        &self,
        job_id: u64,
        point_id: u64,
        at_ms: u64,
    ) -> Result<SplitView, BackendError> {
        self.edit_split(job_id, |fj, _| {
            if at_ms == 0 || at_ms >= fj.length_ms {
                return Err(coded(InvalidCode::PointOutside));
            }
            if fj
                .job
                .split_points
                .iter()
                .any(|p| p.id != point_id && p.at_ms.abs_diff(at_ms) < SEC)
            {
                return Err(coded(InvalidCode::PointTooClose));
            }
            let p = fj
                .job
                .split_points
                .iter_mut()
                .find(|p| p.id == point_id)
                .ok_or_else(|| not_found("Split point"))?;
            p.at_ms = at_ms;
            p.check = false;
            Ok(())
        })
    }

    fn snap_to_silence(&self, job_id: u64, point_id: u64) -> Result<SplitView, BackendError> {
        self.edit_split(job_id, |fj, _| {
            let gaps = fj.gaps.clone();
            let p = fj
                .job
                .split_points
                .iter_mut()
                .find(|p| p.id == point_id)
                .ok_or_else(|| not_found("Split point"))?;
            let near = gaps
                .iter()
                .filter(|g| g.abs_diff(p.at_ms) <= SNAP_WINDOW_MS)
                .min_by_key(|g| g.abs_diff(p.at_ms))
                .ok_or_else(|| coded(InvalidCode::NoQuietPoint))?;
            p.at_ms = *near;
            p.check = false;
            Ok(())
        })
    }

    fn set_side_start(
        &self,
        job_id: u64,
        point_id: u64,
        on: bool,
    ) -> Result<SplitView, BackendError> {
        self.edit_split(job_id, |fj, _| {
            let p = fj
                .job
                .split_points
                .iter_mut()
                .find(|p| p.id == point_id)
                .ok_or_else(|| not_found("Split point"))?;
            p.starts_side = on;
            Ok(())
        })
    }

    fn mark_checked(&self, job_id: u64, point_id: u64) -> Result<SplitView, BackendError> {
        self.edit_split(job_id, |fj, _| {
            let p = fj
                .job
                .split_points
                .iter_mut()
                .find(|p| p.id == point_id)
                .ok_or_else(|| not_found("Split point"))?;
            p.check = false;
            Ok(())
        })
    }

    fn detect_silence(
        &self,
        job_id: u64,
        threshold_db: i16,
        min_silence_ms: u32,
    ) -> Result<SplitView, BackendError> {
        let probe = Settings {
            silence_threshold_db: threshold_db,
            min_silence_ms,
            ..Settings::default()
        };
        probe.validate().map_err(|e| invalid(e.to_string()))?;
        // One id per point from the shared counter, so ids are never reused.
        let ids: Vec<u64> = {
            let mut st = self.lock();
            let n = st
                .jobs
                .iter()
                .find(|j| j.job.id == job_id)
                .map_or(0, |j| j.gaps.len());
            (0..n).map(|_| st.id()).collect()
        };
        self.edit_split(job_id, |fj, _| {
            let sides = fj.side_gaps.clone();
            // The fake's gaps last 3 s: a minimum longer than that finds none.
            let found: Vec<u64> = if min_silence_ms > 3_000 {
                vec![]
            } else {
                fj.gaps.clone()
            };
            fj.job.split_points = found
                .iter()
                .enumerate()
                .map(|(i, &at)| SplitPoint {
                    id: ids[i],
                    at_ms: at,
                    check: false,
                    starts_side: sides.contains(&at),
                    gap_from_ms: None,
                })
                .collect();
            // New cuts take the typed last end with them, as in the real backend.
            fj.job.end_ms = None;
            Ok(())
        })
    }

    fn set_track_count(&self, job_id: u64, count: u32) -> Result<SplitView, BackendError> {
        self.edit_split(job_id, |fj, _| {
            let want = count
                .checked_sub(1)
                .ok_or_else(|| coded(InvalidCode::AtLeastOneTrack))?
                as usize;
            let have = fj.job.split_points.len();
            if want > have {
                return Err(coded(InvalidCode::TracksMissing {
                    found: (have + 1) as u32,
                    missing: (want - have) as u32,
                }));
            }
            fj.job.split_points.truncate(want);
            fj.job.end_ms = None;
            Ok(())
        })
    }

    fn undo_split(&self, job_id: u64) -> Result<SplitView, BackendError> {
        self.with_job(job_id, |fj, _| {
            long_file(fj)?;
            let prev = fj
                .undo
                .pop()
                .ok_or_else(|| coded(InvalidCode::NothingToUndo))?;
            fj.redo.push((
                std::mem::replace(&mut fj.job.split_points, prev.0),
                std::mem::replace(&mut fj.job.hand_points, prev.1),
            ));
            fj.after_split_change();
            Ok(fj.split_view())
        })
    }

    fn redo_split(&self, job_id: u64) -> Result<SplitView, BackendError> {
        self.with_job(job_id, |fj, _| {
            long_file(fj)?;
            let next = fj
                .redo
                .pop()
                .ok_or_else(|| coded(InvalidCode::NothingToRedo))?;
            fj.undo.push((
                std::mem::replace(&mut fj.job.split_points, next.0),
                std::mem::replace(&mut fj.job.hand_points, next.1),
            ));
            fj.after_split_change();
            Ok(fj.split_view())
        })
    }

    fn set_tracklist_only(&self, job_id: u64, on: bool) -> Result<(), BackendError> {
        self.with_job(job_id, |fj, _| {
            long_file(fj)?;
            fj.job.tracklist_only = on;
            Ok(())
        })
    }

    fn candidates(&self, job_id: u64) -> Result<CandidatesView, BackendError> {
        let st = self.lock();
        let fj = st
            .jobs
            .iter()
            .find(|j| j.job.id == job_id)
            .ok_or_else(|| not_found("Job"))?;
        Ok(candidates_view(fj, &st.settings))
    }

    fn set_hints(
        &self,
        job_id: u64,
        artist: Option<String>,
        album: Option<String>,
    ) -> Result<CandidatesView, BackendError> {
        self.with_job(job_id, |fj, settings| {
            let clean =
                |s: Option<String>| s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
            fj.job.hints.artist = clean(artist).map(|text| Guess {
                text,
                confidence: 100,
            });
            fj.job.hints.album = clean(album).map(|text| Guess {
                text,
                confidence: 100,
            });
            Ok(candidates_view(fj, settings))
        })
    }

    fn start_manual(&self, job_id: u64, selection: Vec<u64>) -> Result<ManualDraft, BackendError> {
        self.with_job(job_id, |fj, _| {
            let mut draft = fj.job.manual.clone().unwrap_or_default();
            if !selection.is_empty() {
                draft.selection = selection;
            }
            fj.job.manual = Some(draft.clone());
            fj.job.state = JobState::ReadyToWrite;
            Ok(draft)
        })
    }

    fn set_manual(&self, job_id: u64, draft: ManualDraft) -> Result<(), BackendError> {
        self.with_job(job_id, |fj, _| {
            fj.job.manual = Some(draft);
            Ok(())
        })
    }

    fn set_manual_cover(&self, job_id: u64, picture: Vec<u8>) -> Result<(), BackendError> {
        self.with_job(job_id, |fj, _| {
            if let Some(draft) = fj.job.manual.as_mut() {
                draft.cover = CoverEdit::Picked;
                fj.picked = Some(picture);
            }
            Ok(())
        })
    }

    /// Sample values that vary: the album and artist from the hints, Jazz on the second song (Folk on the others),
    /// no title on the last (its file name is offered), a 500 px JPEG on the first file only (`sample_jpeg`, whose facts
    /// are read from its bytes).
    fn manual_values(&self, job_id: u64) -> Result<ManualValues, BackendError> {
        self.with_job(job_id, |fj, _| {
            let job = &fj.job;
            let sources: Vec<(RowSource, usize)> = if job.kind == JobKind::SplitLongFile {
                std::iter::once(0)
                    .chain(job.split_points.iter().map(|p| p.id))
                    .map(|k| (RowSource::Segment(k), 0))
                    .collect()
            } else {
                job.files
                    .iter()
                    .enumerate()
                    .map(|(n, f)| (RowSource::File(f.id), n))
                    .collect()
            };
            let rows = sources.len();
            let picked_cover = job
                .manual
                .as_ref()
                .filter(|d| d.cover == CoverEdit::Picked)
                .and(fj.picked.as_deref())
                .and_then(crate::real::cover_facts);
            let songs = sources
                .into_iter()
                .enumerate()
                .map(|(n, (source, file))| {
                    let audio = &job.files[file];
                    let stem = audio
                        .name
                        .rsplit_once('.')
                        .map_or(audio.name.clone(), |(s, _)| s.to_owned());
                    let last = n + 1 == rows && rows > 1;
                    let title = match source {
                        RowSource::Segment(k) => job
                            .cue_titles
                            .as_ref()
                            .and_then(|t| t.get(&k).cloned())
                            .or_else(|| Some(format!("Track {}", n + 1))),
                        RowSource::File(_) => Some(stem.clone()),
                    }
                    .filter(|_| !last);
                    ManualSong {
                        source,
                        file_id: audio.id,
                        file_name: audio.name.clone(),
                        length_ms: if job.kind == JobKind::SplitLongFile {
                            fj.length_ms / rows as u64
                        } else {
                            audio.length_ms
                        },
                        tags: CurrentTags {
                            title,
                            artist: job.hints.artist.as_ref().map(|g| g.text.clone()),
                            album: job.hints.album.as_ref().map(|g| g.text.clone()),
                            album_artist: None,
                            date: job.hints.year.map(|y| y.to_string()),
                            genre: Some(if n == 1 { "Jazz" } else { "Folk" }.into()),
                            track: Some(n as u32 + 1),
                            track_total: None,
                            disc: Some(1),
                            disc_total: None,
                        },
                        suggested_title: last.then_some(stem),
                        cover: (file == 0)
                            .then(|| CoverFacts::of(&sample_jpeg()))
                            .flatten(),
                    }
                })
                .collect();
            Ok(ManualValues {
                songs,
                picked_cover,
            })
        })
    }

    fn manual_cover(
        &self,
        job_id: u64,
        file_id: Option<u64>,
    ) -> Result<Option<Vec<u8>>, BackendError> {
        self.with_job(job_id, |fj, _| {
            Ok(match file_id {
                None => fj.picked.clone().filter(|_| {
                    fj.job
                        .manual
                        .as_ref()
                        .is_some_and(|d| d.cover == CoverEdit::Picked)
                }),
                Some(id) => (fj.job.files.first().map(|f| f.id) == Some(id)).then(sample_jpeg),
            })
        })
    }

    fn discard_manual(&self, job_id: u64) -> Result<(), BackendError> {
        self.with_job(job_id, |fj, _| {
            fj.job.manual = None;
            fj.picked = None;
            fj.edition = None;
            Ok(())
        })
    }

    /// Rumours' three sample editions: any filled field must appear in an edition's title, artist or barcode; a song
    /// finds the Rumours tracks whose title holds it, each on all three editions.
    fn manual_search(
        &self,
        job_id: u64,
        query: Query,
        offset: u32,
    ) -> Result<Option<Page>, BackendError> {
        self.job(job_id)?;
        let editions = sample_editions();
        let has =
            |text: &str, part: &str| text.to_lowercase().contains(&part.trim().to_lowercase());
        let page = |found: usize| Page {
            editions: Vec::new(),
            songs: Vec::new(),
            total: found as u32,
            offset,
        };
        let window =
            |n: usize| (offset as usize).min(n)..(offset as usize + PAGE_SIZE as usize).min(n);
        if !query.link.trim().is_empty() {
            let e = editions
                .iter()
                .find(|r| query.link.contains(&r.id))
                .ok_or_else(|| {
                    BackendError::other(format!(
                        "Not a MusicBrainz release link or ID: {}",
                        query.link.trim()
                    ))
                })?;
            return Ok(Some(Page {
                editions: vec![search::edition(e)],
                offset: 0,
                ..page(1)
            }));
        }
        if !query.song.trim().is_empty() {
            let songs: Vec<Song> = RUMOURS
                .iter()
                .enumerate()
                .filter(|(_, (_, title, _, _))| has(title, &query.song))
                .map(|(i, (_, title, rel, _))| Song {
                    recording_id: format!("rumours-recording-{}", i + 1),
                    title: title.to_string(),
                    artist: "Fleetwood Mac".into(),
                    length_ms: Some(rel * SEC),
                    score: Some(100),
                    appearances: editions
                        .iter()
                        .map(|r| {
                            let m = &r.media[0];
                            let t = &m.tracks[i];
                            Appearance {
                                release_id: r.id.clone(),
                                release_title: r.title.clone(),
                                year: r.year,
                                country: r.country.clone(),
                                format: m.format.clone(),
                                disc: 1,
                                discs: 1,
                                track: t.position,
                                number: t.number.clone(),
                                tracks_on_disc: m.track_count,
                                track_id: t.id.clone(),
                                title: t.title.clone(),
                                length_ms: t.length_ms,
                                kind: Some("Album".into()),
                            }
                        })
                        .collect(),
                })
                .collect();
            let n = songs.len();
            return Ok(Some(Page {
                songs: songs[window(n)].to_vec(),
                ..page(n)
            }));
        }
        let terms = [&query.artist, &query.album, &query.barcode];
        if terms.iter().all(|t| t.trim().is_empty()) {
            return Ok(Some(Page::default()));
        }
        let found: Vec<_> = editions
            .iter()
            .filter(|r| {
                terms.iter().all(|t| {
                    t.trim().is_empty()
                        || has(&r.title, t)
                        || has(&r.artist, t)
                        || r.barcode.as_deref().is_some_and(|b| b == t.trim())
                })
            })
            .map(search::edition)
            .collect();
        let n = found.len();
        Ok(Some(Page {
            editions: found[window(n)].to_vec(),
            ..page(n)
        }))
    }

    fn manual_edition(
        &self,
        job_id: u64,
        release_id: String,
    ) -> Result<Option<EditionView>, BackendError> {
        let release = sample_editions()
            .into_iter()
            .find(|r| r.id == release_id)
            .ok_or_else(|| not_found(&format!("Release {release_id}")))?;
        let mut local = crate::api::local_tracks(&self.manual_values(job_id)?, |_| (None, None));
        // A long file's parts as long as its cuts make them (manual_values' sample shares the length out evenly).
        if self.job(job_id)?.kind == JobKind::SplitLongFile {
            let parts = self.split(job_id)?.segments;
            for (l, part) in local.iter_mut().zip(&parts) {
                l.length_ms = Some(part.length_ms);
            }
        }
        self.with_job(job_id, |fj, _| {
            let picked = Picked::new(release, local);
            let view = picked.view();
            fj.edition = Some(picked);
            Ok(Some(view))
        })
    }

    fn manual_pair(
        &self,
        job_id: u64,
        source: RowSource,
        track: Option<TrackRef>,
    ) -> Result<TrackPairing, BackendError> {
        self.with_job(job_id, |fj, _| {
            fj.edition
                .as_mut()
                .ok_or_else(|| not_found("Edition"))?
                .assign(source, track)
        })
    }

    fn manual_import(&self, job_id: u64, fields: ImportFields) -> Result<Imported, BackendError> {
        self.with_job(job_id, |fj, _| {
            let draft = fj
                .job
                .manual
                .as_ref()
                .ok_or_else(|| BackendError::other("Start Edit Tags first"))?;
            let picked = fj.edition.as_ref().ok_or_else(|| not_found("Edition"))?;
            Ok(picked.import(draft, fields))
        })
    }

    fn manual_import_song(
        &self,
        job_id: u64,
        source: RowSource,
        artist: String,
        appearance: Appearance,
        fields: ImportFields,
    ) -> Result<Imported, BackendError> {
        if !self
            .manual_values(job_id)?
            .songs
            .iter()
            .any(|s| s.source == source)
        {
            return Err(not_found("Row"));
        }
        self.with_job(job_id, |fj, _| {
            let draft = fj
                .job
                .manual
                .as_ref()
                .ok_or_else(|| BackendError::other("Start Edit Tags first"))?;
            Ok(pairing::import_song(
                draft,
                source,
                &artist,
                &appearance,
                fields,
            ))
        })
    }

    /// The GB vinyl has a front and a back, the CD a front, the US vinyl none.
    fn manual_cover_images(
        &self,
        job_id: u64,
        release_id: String,
    ) -> Result<Option<Vec<CoverImage>>, BackendError> {
        self.job(job_id)?;
        let image = |id: &str, kind: &str| CoverImage {
            id: id.into(),
            front: kind == "Front",
            types: vec![kind.into()],
            comment: None,
            extension: Some("jpg".into()),
        };
        Ok(Some(match release_id.as_str() {
            "rumours-gb-1977" => vec![image("1001", "Front"), image("1002", "Back")],
            "rumours-cd-2004" => vec![image("2001", "Front")],
            _ => vec![],
        }))
    }

    /// A small square in the edition's own colour.
    fn manual_cover_thumbnail(
        &self,
        job_id: u64,
        release_id: String,
        image: Option<CoverImage>,
    ) -> Result<Option<Vec<u8>>, BackendError> {
        let images = self
            .manual_cover_images(job_id, release_id.clone())?
            .unwrap_or_default();
        let shown = match &image {
            None => images.iter().find(|i| i.front),
            Some(i) => images.iter().find(|k| k.id == i.id),
        };
        Ok(shown.map(|i| sample_picture(&release_id, !i.front)))
    }

    fn take_manual_cover(
        &self,
        job_id: u64,
        release_id: String,
        image: Option<CoverImage>,
    ) -> Result<bool, BackendError> {
        let Some(picture) = self.manual_cover_thumbnail(job_id, release_id, image)? else {
            return Ok(false);
        };
        self.with_job(job_id, |fj, _| {
            let draft = fj
                .job
                .manual
                .as_mut()
                .ok_or_else(|| BackendError::other("Start Edit Tags first"))?;
            draft.cover = CoverEdit::Picked;
            fj.picked = Some(picture);
            Ok(true)
        })
    }

    fn compare_lengths(
        &self,
        job_id: u64,
        release_id: String,
    ) -> Result<Vec<LengthPair>, BackendError> {
        let st = self.lock();
        let fj = st
            .jobs
            .iter()
            .find(|j| j.job.id == job_id)
            .ok_or_else(|| not_found("Job"))?;
        let r = fj
            .candidates
            .iter()
            .find(|c| {
                c.release.id == release_id || c.versions.iter().any(|v| v.release_id == release_id)
            })
            .map(|c| &c.release)
            .ok_or_else(|| not_found("Release"))?;
        let file_lengths: Vec<u64> = if fj.job.kind == JobKind::SplitLongFile {
            fj.segments().iter().map(|s| s.length_ms).collect()
        } else {
            fj.job.files.iter().map(|f| f.length_ms).collect()
        };
        let n = r.tracks.len().max(file_lengths.len());
        Ok((0..n)
            .map(|i| {
                let t = r.tracks.get(i);
                LengthPair {
                    number: t.map_or_else(|| (i + 1).to_string(), |t| t.number.clone()),
                    title: t.map_or_else(|| format!("Track {}", i + 1), |t| t.title.clone()),
                    release_ms: t.map(|t| t.length_ms),
                    file_ms: file_lengths.get(i).copied(),
                }
            })
            .collect())
    }

    fn use_release(&self, job_id: u64, release_id: String) -> Result<(), BackendError> {
        self.with_job(job_id, |fj, _| {
            let known = fj.candidates.iter().any(|c| {
                c.release.id == release_id || c.versions.iter().any(|v| v.release_id == release_id)
            });
            if !known {
                return Err(not_found("Release"));
            }
            let old = fj.job.release_id.replace(release_id);
            let old_matches = std::mem::take(&mut fj.matches);
            let next = fj.after_pick();
            if let Err(e) = fj.job.state.go_to(next) {
                fj.job.release_id = old;
                fj.matches = old_matches;
                return Err(invalid(format!(
                    "{e}: wait until it has finished {}",
                    fj.job.state.name().to_lowercase()
                )));
            }
            if let Some(r) = fj.release() {
                fj.job.title = r.title.clone();
            }
            fj.job.subtitle = fj.subtitle();
            Ok(())
        })
    }

    fn choose_lyrics(
        &self,
        job_id: u64,
        track: u32,
        song_id: Option<u64>,
    ) -> Result<(), BackendError> {
        self.with_job(job_id, |fj, settings| {
            let rows = fj.preview_rows(settings);
            let row = rows.get(track as usize).ok_or_else(|| not_found("Track"))?;
            let view = sample_lyrics(track, row, None);
            if !choosable(track) || song_id.is_some_and(|id| !view.songs.iter().any(|s| s.id == id))
            {
                return Err(not_found("Lyrics to choose"));
            }
            fj.lyrics_chosen.insert(track, song_id);
            Ok(())
        })
    }

    fn tag_preview(&self, job_id: u64) -> Result<TagPreview, BackendError> {
        let st = self.lock();
        let fj = st
            .jobs
            .iter()
            .find(|j| j.job.id == job_id)
            .ok_or_else(|| not_found("Job"))?;
        Ok(preview(fj, &st.settings))
    }

    fn match_to_track(
        &self,
        job_id: u64,
        index: u32,
        track_number: Option<String>,
    ) -> Result<TagPreview, BackendError> {
        self.with_job(job_id, |fj, settings| {
            let rows = fj.preview_rows(settings).len() as u32;
            if index >= rows {
                return Err(not_found("Track"));
            }
            if let Some(n) = &track_number {
                let ok = fj
                    .release()
                    .is_some_and(|r| r.tracks.iter().any(|t| &t.number == n));
                if !ok {
                    return Err(not_found("Track on the release"));
                }
            }
            fj.matches.insert(index, track_number);
            if let JobState::NeedsYourPick {
                reason: PickReason::Unmatched { .. },
            } = fj.job.state
            {
                fj.job.state = fj.after_pick();
            }
            Ok(preview(fj, settings))
        })
    }

    fn write(&self, job_id: u64, split_anyway: bool) -> Result<WriteOutcome, BackendError> {
        let outcome = {
            let mut st = self.lock();
            let history_id = job_id;
            let State {
                jobs,
                settings,
                history,
                ..
            } = &mut *st;
            let fj = jobs
                .iter_mut()
                .find(|j| j.job.id == job_id)
                .ok_or_else(|| not_found("Job"))?;
            match &fj.job.state {
                JobState::ReadyToWrite
                | JobState::NeedsYourPick {
                    reason: PickReason::SplitPoints { .. } | PickReason::Unmatched { .. },
                } => {}
                JobState::NeedsYourPick {
                    reason: PickReason::Release { .. },
                } => return Err(invalid("Pick a release first")),
                other => return Err(invalid(format!("{}: not ready to write", other.name()))),
            }
            if fj.release().is_none() {
                return Err(invalid("Pick a release first"));
            }
            let to_check = fj.to_check();
            if to_check > 0 && !split_anyway {
                return Err(BackendError::SplitPointsToCheck { count: to_check });
            }
            let rows = fj.preview_rows(settings);
            let files = rows.len() as u32;
            let folder = fj.folder(settings).trim_end_matches('/').to_string();
            let (title, artist) = fj
                .release()
                .map(|r| (r.title.clone(), r.artist.clone()))
                .expect("checked above");
            let what = match (fj.job.kind, fj.job.tracklist_only, settings.tag_in_place) {
                (JobKind::SplitLongFile, true, _) => Done::TracklistOnly { lines: files },
                (JobKind::SplitLongFile, false, _) => Done::Split { tracks: files },
                (JobKind::TagTracks, _, true) => Done::TaggedInPlace { tracks: files },
                (JobKind::TagTracks, _, false) => Done::TaggedAsCopies { tracks: files },
            };
            // The fake writes at once, but through the same states as the real queue: Split anyway first accepts
            // the marked points (Ready to write), then Writing, then Done.
            let total = files.max(1);
            for next in [
                JobState::ReadyToWrite,
                JobState::Writing {
                    progress: Progress { done: 0, total },
                },
                JobState::Done {
                    folder: folder.clone(),
                },
            ] {
                fj.job
                    .state
                    .go_to(next)
                    .map_err(|e| invalid(e.to_string()))?;
            }
            history.insert(
                0,
                history_entry(
                    history_id,
                    &title,
                    &artist,
                    what,
                    NOW_MS,
                    &format!("{folder}/"),
                ),
            );
            WriteOutcome {
                history_id,
                files,
                folder,
            }
        };
        self.tell(&[Change::Job { id: job_id }, Change::Queue, Change::History]);
        Ok(outcome)
    }

    fn export_cue(&self, job_id: u64) -> Result<String, BackendError> {
        let st = self.lock();
        let fj = st
            .jobs
            .iter()
            .find(|j| j.job.id == job_id)
            .ok_or_else(|| not_found("Job"))?;
        long_file(fj)?;
        let r = fj.release();
        let performer = r.map_or("Unknown", |r| r.artist.as_str());
        let mut cue = format!(
            "PERFORMER \"{performer}\"\nTITLE \"{}\"\nFILE \"{}\" MP3\n",
            r.map_or(fj.job.title.as_str(), |r| r.title.as_str()),
            fj.job.files.first().map_or("", |f| f.name.as_str())
        );
        for (i, s) in fj.segments().iter().enumerate() {
            let frames = s.start_ms * 75 / SEC;
            cue += &format!(
                "  TRACK {:02} AUDIO\n    TITLE \"{}\"\n    PERFORMER \"{performer}\"\n    INDEX 01 {:02}:{:02}:{:02}\n",
                i + 1,
                s.title,
                frames / 75 / 60,
                frames / 75 % 60,
                frames % 75
            );
        }
        Ok(cue)
    }

    fn export_tracklist(&self, job_id: u64) -> Result<String, BackendError> {
        let st = self.lock();
        let fj = st
            .jobs
            .iter()
            .find(|j| j.job.id == job_id)
            .ok_or_else(|| not_found("Job"))?;
        long_file(fj)?;
        let rows = fj.preview_rows(&st.settings);
        let artist = fj
            .release()
            .map_or("Unknown".to_string(), |r| r.artist.clone());
        let segs = fj.segments();
        let long = fj.length_ms >= 3_600 * SEC;
        Ok(segs
            .iter()
            .zip(&rows)
            .map(|(s, row)| {
                let at = if long {
                    let x = s.start_ms / SEC;
                    format!("{}:{:02}:{:02}", x / 3600, x / 60 % 60, x % 60)
                } else {
                    clock(s.start_ms)
                };
                if row.unmatched {
                    format!("{at} Unknown")
                } else {
                    format!("{at} {artist} – {}", row.title)
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
            + "\n")
    }

    fn forget_completed(&self) -> Result<(), BackendError> {
        let mut st = self.lock();
        st.jobs
            .retain(|item| !matches!(item.job.state, JobState::Done { .. }));
        st.history.clear();
        drop(st);
        self.tell(&[Change::Queue, Change::History]);
        Ok(())
    }

    fn history(&self) -> Vec<HistoryEntry> {
        self.lock().history.clone()
    }

    fn clear_history(&self, ids: Vec<u64>) -> Result<(), BackendError> {
        let ids: std::collections::HashSet<_> = ids.into_iter().collect();
        self.lock().history.retain(|entry| !ids.contains(&entry.id));
        self.tell(&[Change::History]);
        Ok(())
    }

    fn export_history_cue(&self, history_id: u64) -> Result<String, BackendError> {
        let st = self.lock();
        let h = st
            .history
            .iter()
            .find(|h| h.id == history_id)
            .ok_or_else(|| not_found("History entry"))?;
        let tracks = match h.what {
            Done::Split { tracks } => tracks,
            Done::TracklistOnly { lines } => lines,
            _ => return Err(coded(InvalidCode::NoCueSheet)),
        };
        // The sample's parts: four minutes each.
        let mut cue = format!(
            "PERFORMER \"{}\"\nTITLE \"{}\"\nFILE \"{}.mp3\" MP3\n",
            h.artist, h.title, h.title
        );
        for i in 0..tracks {
            let min = i * 4;
            cue += &format!(
                "  TRACK {:02} AUDIO\n    TITLE \"Track {}\"\n    INDEX 01 {:02}:00:00\n",
                i + 1,
                i + 1,
                min
            );
        }
        Ok(cue)
    }

    fn undo(&self, history_id: u64) -> Result<(), BackendError> {
        {
            let mut st = self.lock();
            let h = st
                .history
                .iter_mut()
                .find(|h| h.id == history_id)
                .ok_or_else(|| not_found("History entry"))?;
            if !h.can_undo() {
                return Err(invalid("Already undone"));
            }
            h.undone_ms = Some(NOW_MS);
        }
        self.tell(&[Change::History]);
        Ok(())
    }

    fn change_release(&self, history_id: u64) -> Result<u64, BackendError> {
        let id = {
            let mut st = self.lock();
            let h = st
                .history
                .iter()
                .find(|h| h.id == history_id)
                .ok_or_else(|| not_found("History entry"))?
                .clone();
            if !h.can_undo() {
                return Err(invalid("This job has been undone"));
            }
            let id = st.id();
            let kind = if matches!(h.what, Done::Split { .. } | Done::TracklistOnly { .. }) {
                JobKind::SplitLongFile
            } else {
                JobKind::TagTracks
            };
            let candidates = vec![
                Candidate {
                    release: release(&format!("{id}-a"), &h.title, &h.artist, 1980, "CD", vec![]),
                    score: 90,
                    versions: vec![],
                },
                Candidate {
                    release: release(&format!("{id}-b"), &h.title, &h.artist, 2011, "CD", vec![]),
                    score: 84,
                    versions: vec![],
                },
            ];
            let mut j = job(
                id,
                kind,
                &h.title,
                &h.artist,
                vec![],
                JobState::Done {
                    folder: h.folder.clone(),
                },
            );
            j.added_ms = NOW_MS + id;
            j.release_id = Some(format!("{id}-a"));
            let mut fj = FakeJob::new(j);
            fj.candidates = candidates;
            fj.job
                .state
                .go_to(JobState::NeedsYourPick {
                    reason: PickReason::Release { candidates: 2 },
                })
                .map_err(|e| invalid(e.to_string()))?;
            st.jobs.push(fj);
            id
        };
        self.tell(&[Change::Queue]);
        Ok(id)
    }

    fn settings(&self) -> Settings {
        self.lock().settings.clone()
    }

    fn set_settings(&self, settings: Settings) -> Result<(), BackendError> {
        settings.validate().map_err(|e| invalid(e.to_string()))?;
        self.lock().settings = settings;
        self.tell(&[Change::Settings]);
        Ok(())
    }

    fn cache_bytes(&self) -> u64 {
        self.lock().cache_bytes
    }

    fn clear_cache(&self) {
        self.lock().cache_bytes = 0;
        self.tell(&[Change::Settings]);
    }
}

fn candidates_view(fj: &FakeJob, settings: &Settings) -> CandidatesView {
    let mut candidates = fj.candidates.clone();
    candidates.sort_by_key(|c| std::cmp::Reverse(c.score));
    let auto = auto_pick(
        &candidates,
        settings.auto_best_match,
        settings.best_match_level,
        settings.best_match_lead,
    )
    .map(|c| c.release.id.clone());
    // Only while the pick is still the one the best match made: a pick of the user's own isn't automatic.
    let auto_picked = fj.auto_picked && auto.is_some() && auto == fj.job.release_id;
    CandidatesView {
        hints: fj.job.hints.clone(),
        candidates,
        picked_release_id: fj.job.release_id.clone(),
        auto_picked,
    }
}

fn preview(fj: &FakeJob, settings: &Settings) -> TagPreview {
    let r = fj.release();
    let subtitle = r.map_or_else(String::new, |r| {
        [
            Some(r.artist.clone()),
            r.year.map(|y| y.to_string()),
            r.country.clone(),
            Some(r.media.clone()),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
    });
    TagPreview {
        album: r.map_or(fj.job.title.clone(), |r| r.title.clone()),
        subtitle,
        folder: fj.folder(settings),
        cover_url: r.and_then(|r| r.cover_url.clone()),
        cover_px: settings.cover_size.px(),
        tracks: fj
            .preview_rows(settings)
            .into_iter()
            .enumerate()
            .map(|(i, mut t)| {
                if settings.lyrics_lookup {
                    t.lyrics = Some(sample_lyrics(
                        i as u32,
                        &t,
                        fj.lyrics_chosen.get(&(i as u32)),
                    ));
                }
                t
            })
            .collect(),
        split_points_to_check: fj.to_check(),
        splits: fj.job.kind == JobKind::SplitLongFile,
        in_place: settings.tag_in_place,
    }
}

/// The sample lyrics of a Tags row: the second row is unsure (a studio and a live take), the third has its own,
/// the fourth isn't on LRCLIB, the fifth didn't reach it, the sixth is still looking, the seventh is instrumental and
/// the rest are found (with a long first line).
/// Rows whose lyrics the user chooses: 1 waits for a choice, 7 starts with the best song chosen, 8 with No lyrics.
fn choosable(row: u32) -> bool {
    matches!(row, 1 | 7 | 8)
}

/// The fake's lyrics per Tags row: 1 Choose, 2 Kept, 3 NotFound, 4 Unreachable, 5 Looking, 6 Instrumental, 7 Chosen,
/// 8 No lyrics (your choice), the rest Found. The songs carry the track's own artist and album, and their words are
/// made up (real lyrics are under copyright).
fn sample_lyrics(row: u32, t: &TagSet, chosen: Option<&Option<u64>>) -> LyricsView {
    let tag = |field: &str| {
        t.changes
            .iter()
            .find(|c| c.field == field)
            .and_then(|c| c.new.clone().or(c.old.clone()))
    };
    let artist = tag("Artist").unwrap_or_else(|| "Unknown artist".into());
    let album = tag("Album");
    let song = |id: u64, album: Option<String>, extra_s: u32, preview: String| LyricsChoice {
        id,
        artist: artist.clone(),
        title: t.title.clone(),
        album,
        duration_s: (t.length_ms / 1000) as u32 + extra_s,
        preview,
    };
    let words = |n: u64| {
        format!(
            "Made-up words for {} ({n}), the first line long enough to run past the New column\nand a second line under it",
            t.title
        )
    };
    let base = 100 * u64::from(row);
    let (kind, songs, picked) = if choosable(row) {
        let songs = vec![
            song(base + 1, album.clone(), 0, words(1)),
            song(base + 2, Some("Live recordings".into()), 14, words(2)),
        ];
        let default = match row {
            7 => Some(Some(base + 1)),
            8 => Some(None),
            _ => None,
        };
        match chosen.copied().or(default) {
            None => (LyricsKind::Choose, songs, None),
            Some(None) => (LyricsKind::NoLyrics, songs, None),
            Some(Some(id)) => (LyricsKind::Chosen, songs, Some(id)),
        }
    } else {
        match row {
            2 => (LyricsKind::Kept, vec![], None),
            3 => (LyricsKind::NotFound, vec![], None),
            4 => (LyricsKind::Unreachable, vec![], None),
            5 => (LyricsKind::Looking, vec![], None),
            6 => (LyricsKind::Instrumental, vec![], None),
            _ => (
                LyricsKind::Found,
                vec![song(base + 1, album.clone(), 0, words(1))],
                None,
            ),
        }
    };
    LyricsView {
        kind,
        songs,
        chosen: picked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hrx_core::model::QueueSection;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const KIND_OF_BLUE: u64 = 1;
    const RUMOURS_JOB: u64 = 2;
    const ABBEY_ROAD: u64 = 3;
    const QUEEN: u64 = 4;

    struct Count(AtomicUsize, Mutex<Vec<Change>>);
    impl Listener for Count {
        fn changed(&self, change: Change) {
            self.0.fetch_add(1, Ordering::SeqCst);
            self.1.lock().unwrap().push(change);
        }
    }

    #[test]
    fn search_musicbrainz_has_sample_editions_songs_pairing_and_covers() {
        let f = Fake::new();
        let id = RUMOURS_JOB;
        f.start_manual(id, vec![]).unwrap();
        let q = |f: fn(&mut Query)| {
            let mut q = Query::default();
            f(&mut q);
            q
        };
        let page = f
            .manual_search(id, q(|q| q.album = "rumours".into()), 0)
            .unwrap()
            .unwrap();
        assert_eq!((page.total, page.editions.len()), (3, 3));
        assert_eq!(page.editions[2].barcode.as_deref(), Some("081227373421"));
        let by_barcode = f
            .manual_search(id, q(|q| q.barcode = "081227373421".into()), 0)
            .unwrap()
            .unwrap();
        assert_eq!(by_barcode.editions.len(), 1);
        let songs = f
            .manual_search(id, q(|q| q.song = "dreams".into()), 0)
            .unwrap()
            .unwrap();
        assert_eq!(songs.songs.len(), 1);
        assert_eq!(songs.songs[0].appearances.len(), 3);
        assert!(f
            .manual_search(id, Query::default(), 0)
            .unwrap()
            .unwrap()
            .editions
            .is_empty());

        let view = f
            .manual_edition(id, "rumours-gb-1977".into())
            .unwrap()
            .unwrap();
        assert_eq!(view.discs[0].tracks.len(), 11);
        assert_eq!(view.discs[0].tracks[6].number, "B1");
        assert_eq!(view.pairing.pairs.len(), 11, "one pair per part");
        // A6 runs 24 s longer than the edition says: it stays unmatched and its track is left over.
        let matched: Vec<bool> = view
            .pairing
            .pairs
            .iter()
            .map(|p| p.track.is_some())
            .collect();
        assert_eq!(matched.iter().filter(|m| **m).count(), 10);
        assert!(!matched[5]);
        assert_eq!(view.pairing.unused.len(), 1);
        assert_eq!(view.pairing.unused[0].position, 6);
        let imported = f.manual_import(id, ImportFields::all()).unwrap();
        assert_eq!(
            imported.draft.shared.album,
            hrx_core::model::FieldEdit::Set("Rumours".into())
        );
        assert_eq!(
            f.job(id).unwrap().manual.unwrap().shared.album,
            hrx_core::model::FieldEdit::Keep
        );

        let images = f
            .manual_cover_images(id, "rumours-gb-1977".into())
            .unwrap()
            .unwrap();
        assert_eq!(images.len(), 2);
        let thumb = f
            .manual_cover_thumbnail(id, "rumours-gb-1977".into(), None)
            .unwrap()
            .unwrap();
        assert_eq!(
            hrx_core::musicbrainz::cover::check_cover(thumb).map(|c| (c.kind, c.width)),
            Ok(("png", 16))
        );
        assert_eq!(
            f.take_manual_cover(id, "rumours-us-1977".into(), None),
            Ok(false)
        );
        assert_eq!(
            f.take_manual_cover(id, "rumours-gb-1977".into(), None),
            Ok(true)
        );
        assert_eq!(f.job(id).unwrap().manual.unwrap().cover, CoverEdit::Picked);
    }

    #[test]
    fn edit_tags_on_import_makes_one_job_with_values_that_vary() {
        let f = Fake::new();
        let a = f
            .add(vec!["content://x/A.flac".into()], AddWay::TagTracks)
            .unwrap();
        let b = f
            .add(
                vec!["content://x/B.flac".into(), "content://x/C.flac".into()],
                AddWay::TagTracks,
            )
            .unwrap();
        let long = f
            .add(vec!["content://x/Mix.flac".into()], AddWay::SplitLongFile)
            .unwrap();
        assert!(f.start_together(vec![long[0].files[0].id]).is_err());
        let ids = vec![a[0].files[0].id, b[0].files[0].id, b[0].files[1].id];
        let id = f.start_together(ids.clone()).unwrap();
        let job = f.job(id).unwrap();
        assert_eq!(job.files.iter().map(|x| x.id).collect::<Vec<_>>(), ids);
        assert!(job.manual.is_some());
        assert_eq!(
            f.added().last(),
            long.last(),
            "the long file stays in Import"
        );
        assert!(f
            .added()
            .iter()
            .all(|i| i.files.iter().all(|x| !ids.contains(&x.id))));
        let v = f.manual_values(id).unwrap();
        assert_eq!(v.songs.len(), 3);
        assert_ne!(
            v.songs[0].tags.genre, v.songs[1].tags.genre,
            "a field that varies"
        );
        assert_eq!(v.songs[2].tags.title, None);
        assert_eq!(v.songs[2].suggested_title.as_deref(), Some("C"));
        assert!(v.songs[0].cover.is_some() && v.songs[1].cover.is_none());
        let own = f
            .manual_cover(id, Some(v.songs[0].file_id))
            .unwrap()
            .unwrap();
        assert_eq!(
            CoverFacts::of(&own),
            v.songs[0].cover,
            "the facts are the picture's own"
        );
        let facts = v.songs[0].cover.clone().unwrap();
        assert_eq!(
            (facts.format.as_str(), facts.width, facts.height),
            ("JPEG", 500, 500)
        );
        assert_eq!(f.manual_cover(id, Some(v.songs[1].file_id)).unwrap(), None);
        assert_eq!(f.manual_cover(id, None).unwrap(), None);
        let jpg = vec![0xFF, 0xD8, 0xFF, 0xD9];
        f.set_manual_cover(id, jpg.clone()).unwrap();
        assert_eq!(f.manual_cover(id, None).unwrap(), Some(jpg));
        assert_eq!(
            f.manual_values(id).unwrap().picked_cover.unwrap().format,
            "JPEG"
        );
    }

    #[test]
    fn the_queue_matches_the_mockup() {
        let f = Fake::new();
        let q = f.queue();
        let sections: Vec<_> = q.groups.iter().map(|g| (g.section, g.jobs.len())).collect();
        assert_eq!(
            sections,
            [
                (QueueSection::WaitingForYou, 2),
                (QueueSection::Running, 1),
                (QueueSection::Next, 2),
                (QueueSection::Done, 1)
            ]
        );
        assert_eq!(q.groups[0].jobs[0].title, "Kind of Blue");
        assert_eq!(q.groups[0].jobs[1].title, "Rumours");
        assert_eq!(q.waiting_for_you, 2);
        assert!(!q.paused);
        assert_eq!(f.added().len(), 4);
        assert_eq!(f.history().len(), 5);
        assert_eq!(f.settings(), Settings::default());
    }

    #[test]
    fn rumours_has_eleven_tracks_side_b_and_one_split_point_to_check() {
        let f = Fake::new();
        let v = f.split(RUMOURS_JOB).unwrap();
        assert_eq!(v.points.len(), 10);
        assert_eq!(v.segments.len(), 11);
        let numbers: Vec<_> = v.segments.iter().map(|s| s.number.as_str()).collect();
        assert_eq!(
            numbers,
            ["A1", "A2", "A3", "A4", "A5", "A6", "B1", "B2", "B3", "B4", "B5"]
        );
        assert_eq!(v.points.iter().filter(|p| p.check).count(), 1);
        assert!(v.points[2].check && v.points[5].starts_side);
        assert_eq!(v.segments[6].title, "The Chain");
        assert!(v.segments[5].length_differs(), "A6 runs long");
        assert_eq!(
            v.segments.iter().map(|s| s.length_ms).sum::<u64>(),
            v.length_ms
        );
        let w = f.waveform(RUMOURS_JOB, 0, v.length_ms, 400).unwrap();
        assert_eq!(w.peaks.len(), 400);
        assert_eq!(
            w.peaks,
            f.waveform(RUMOURS_JOB, 0, v.length_ms, 400).unwrap().peaks,
            "steady"
        );
        let gap = v.points[0].at_ms;
        let quiet = f.waveform(RUMOURS_JOB, gap - 500, gap + 500, 4).unwrap();
        assert!(quiet.peaks.iter().all(|&p| p < 10), "{:?}", quiet.peaks);
        assert!(
            f.waveform(ABBEY_ROAD, 0, 1000, 10).is_err(),
            "tracks have no waveform"
        );
    }

    #[test]
    fn checking_the_last_split_point_makes_the_job_wait_for_the_unmatched_track() {
        let f = Fake::new();
        let p3 = f.split(RUMOURS_JOB).unwrap().points[2].clone();
        assert!(matches!(
            f.snap_to_silence(RUMOURS_JOB, p3.id),
            Err(BackendError::Invalid { .. })
        ));
        let v = f
            .move_split_point(RUMOURS_JOB, p3.id, p3.at_ms + 2_000)
            .unwrap();
        assert!(v.points.iter().all(|p| !p.check) && v.can_undo);
        assert_eq!(
            f.job(RUMOURS_JOB).unwrap().state,
            JobState::NeedsYourPick {
                reason: PickReason::Unmatched { tracks: 1 }
            }
        );
        let v = f.undo_split(RUMOURS_JOB).unwrap();
        assert!(v.points[2].check && v.can_redo);
        assert_eq!(
            f.job(RUMOURS_JOB).unwrap().state,
            JobState::NeedsYourPick {
                reason: PickReason::SplitPoints { to_check: 1 }
            }
        );
        f.redo_split(RUMOURS_JOB).unwrap();
        let t = f.tag_preview(RUMOURS_JOB).unwrap();
        assert_eq!(t.tracks.iter().filter(|t| t.unmatched).count(), 1);
        assert_eq!(t.tracks[5].file_name, "06 Track 6.mp3");
        f.match_to_track(RUMOURS_JOB, 5, Some("A6".into())).unwrap();
        assert_eq!(f.job(RUMOURS_JOB).unwrap().state, JobState::ReadyToWrite);
        let t = f.tag_preview(RUMOURS_JOB).unwrap();
        assert_eq!(t.tracks[5].title, "Songbird");
        assert_eq!(t.folder, "Music/Fleetwood Mac/Rumours (1977)/");
    }

    #[test]
    fn split_anyway_is_asked_while_a_split_point_is_marked() {
        let f = Fake::new();
        assert_eq!(
            f.write(RUMOURS_JOB, false),
            Err(BackendError::SplitPointsToCheck { count: 1 })
        );
        assert_eq!(f.tag_preview(RUMOURS_JOB).unwrap().split_points_to_check, 1);
        let out = f.write(RUMOURS_JOB, true).unwrap();
        assert_eq!(out.files, 11);
        assert_eq!(out.folder, "Music/Fleetwood Mac/Rumours (1977)");
        assert!(matches!(
            f.job(RUMOURS_JOB).unwrap().state,
            JobState::Done { .. }
        ));
        let h = &f.history()[0];
        assert_eq!(
            (h.id, h.what.clone()),
            (out.history_id, Done::Split { tracks: 11 })
        );
        assert!(
            matches!(
                f.write(RUMOURS_JOB, true),
                Err(BackendError::Invalid { .. })
            ),
            "written once"
        );
    }

    #[test]
    fn kind_of_blue_waits_for_a_release_and_versions_can_be_picked() {
        let f = Fake::new();
        let c = f.candidates(KIND_OF_BLUE).unwrap();
        assert_eq!(c.candidates.len(), 3);
        assert!(!c.auto_picked && c.picked_release_id.is_none());
        assert!(matches!(
            f.write(KIND_OF_BLUE, true),
            Err(BackendError::Invalid { .. })
        ));
        let pairs = f
            .compare_lengths(KIND_OF_BLUE, "kob-us-1959".into())
            .unwrap();
        assert_eq!(pairs.len(), 5);
        assert_eq!(pairs[3].title, "All Blues");
        assert!(f.use_release(KIND_OF_BLUE, "nope".into()).is_err());
        f.use_release(KIND_OF_BLUE, "kob-gb-1959".into()).unwrap();
        assert_eq!(f.job(KIND_OF_BLUE).unwrap().state, JobState::ReadyToWrite);
        let v = f.split(KIND_OF_BLUE).unwrap();
        let numbers: Vec<_> = v.segments.iter().map(|s| s.number.as_str()).collect();
        assert_eq!(numbers, ["A1", "A2", "A3", "B1", "B2"]);
        assert_eq!(f.queue().waiting_for_you, 1);
    }

    #[test]
    fn abbey_road_shows_old_and_new_tags_and_refuses_a_pick_while_fingerprinting() {
        let f = Fake::new();
        let t = f.tag_preview(ABBEY_ROAD).unwrap();
        assert_eq!(t.tracks.len(), 6);
        assert!(!t.splits && !t.in_place);
        assert_eq!(t.subtitle, "The Beatles · 1969 · GB · 12″ Vinyl");
        let first = &t.tracks[0].changes;
        assert_eq!(first[0].old.as_deref(), Some("come together"));
        assert_eq!(first[0].new.as_deref(), Some("Come Together"));
        assert_eq!(first[3].new.as_deref(), Some("1 of 17"));
        assert_eq!(first[5].new.as_deref(), Some("500 px, from the release"));
        assert!(f.candidates(ABBEY_ROAD).unwrap().auto_picked);
        let err = f
            .use_release(ABBEY_ROAD, "abbey-road-gb-1969".into())
            .unwrap_err();
        assert!(err.to_string().contains("fingerprinting"), "{err}");
        assert!(f.split(ABBEY_ROAD).is_err());
    }

    #[test]
    fn manual_cuts_validate_before_allocating_and_undo_together() {
        let f = Fake::new();
        let before = f.split(RUMOURS_JOB).unwrap();
        let next = f.lock().next_id;
        assert!(f
            .set_manual_cuts(RUMOURS_JOB, before.clone(), vec![1, 0], vec![])
            .is_err());
        assert_eq!(f.lock().next_id, next);
        let after = f
            .set_manual_cuts(RUMOURS_JOB, before.clone(), vec![12345, 45678], vec![])
            .unwrap();
        assert_eq!(after.segments.len(), 3);
        assert_eq!(f.undo_split(RUMOURS_JOB).unwrap().points, before.points);
        assert_eq!(f.redo_split(RUMOURS_JOB).unwrap(), after);
    }

    /// As in the real backend, Detect Silence and Set Track Count drop the last track's typed End.
    #[test]
    fn replacing_the_cuts_drops_the_last_end() {
        let f = Fake::new();
        for replace in [true, false] {
            let view = f.split(RUMOURS_JOB).unwrap();
            let cut = view.length_ms / 2;
            let end = view.length_ms - 1000;
            let ended = f
                .set_manual_cuts(RUMOURS_JOB, view, vec![cut], vec![None, Some(end)])
                .unwrap();
            assert_eq!(ended.end_ms, Some(end));
            let v = if replace {
                f.detect_silence(RUMOURS_JOB, -50, 1500).unwrap()
            } else {
                f.set_track_count(RUMOURS_JOB, 1).unwrap()
            };
            assert_eq!(v.end_ms, None);
        }
    }

    #[test]
    fn detected_split_points_take_ids_from_the_counter() {
        let f = Fake::new();
        let v = f.detect_silence(RUMOURS_JOB, -50, 1500).unwrap();
        let next = f.lock().next_id;
        assert!(
            v.points.iter().all(|p| p.id <= next),
            "ids from outside the counter"
        );
        let added = f.add_split_point(RUMOURS_JOB, 60_000).unwrap();
        let mut ids: Vec<_> = added.points.iter().map(|p| p.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), added.points.len());
    }

    #[test]
    fn a_job_ready_to_write_takes_another_release() {
        let f = Fake::new();
        f.use_release(KIND_OF_BLUE, "kob-gb-1959".into()).unwrap();
        assert_eq!(f.job(KIND_OF_BLUE).unwrap().state, JobState::ReadyToWrite);
        f.use_release(KIND_OF_BLUE, "kob-us-1959".into()).unwrap();
        let j = f.job(KIND_OF_BLUE).unwrap();
        assert_eq!(j.state, JobState::ReadyToWrite);
        assert_eq!(j.release_id.as_deref(), Some("kob-us-1959"));
    }

    #[test]
    fn a_pick_of_the_users_own_is_not_automatic() {
        let f = Fake::new();
        assert!(f.candidates(RUMOURS_JOB).unwrap().auto_picked);
        f.use_release(RUMOURS_JOB, "rumours-deluxe-2013".into())
            .unwrap();
        let c = f.candidates(RUMOURS_JOB).unwrap();
        assert_eq!(c.picked_release_id.as_deref(), Some("rumours-deluxe-2013"));
        assert!(!c.auto_picked);
        f.use_release(RUMOURS_JOB, "rumours-gb-1977".into())
            .unwrap();
        assert!(f.candidates(RUMOURS_JOB).unwrap().auto_picked);
    }

    #[test]
    fn a_refused_pick_keeps_the_track_matches() {
        let f = Fake::new();
        let set = |f: &Fake| {
            let mut st = f.lock();
            let fj = st.jobs.iter_mut().find(|j| j.job.id == ABBEY_ROAD).unwrap();
            fj.matches.insert(0, Some("1".into()));
        };
        set(&f);
        assert!(f
            .use_release(ABBEY_ROAD, "abbey-road-gb-1969".into())
            .is_err());
        let st = f.lock();
        let fj = st.jobs.iter().find(|j| j.job.id == ABBEY_ROAD).unwrap();
        assert_eq!(fj.matches.get(&0), Some(&Some("1".to_string())));
    }

    #[test]
    fn writing_goes_through_the_queue_states() {
        let f = Fake::new();
        f.use_release(KIND_OF_BLUE, "kob-gb-1959".into()).unwrap();
        f.write(KIND_OF_BLUE, false).unwrap();
        assert!(matches!(
            f.job(KIND_OF_BLUE).unwrap().state,
            JobState::Done { .. }
        ));
    }

    #[test]
    fn split_edits_refuse_what_makes_no_sense() {
        let f = Fake::new();
        let v = f.split(RUMOURS_JOB).unwrap();
        let p = &v.points[0];
        assert!(
            f.add_split_point(RUMOURS_JOB, p.at_ms + 500).is_err(),
            "too close"
        );
        assert!(
            f.add_split_point(RUMOURS_JOB, v.length_ms).is_err(),
            "past the end"
        );
        assert!(f.remove_split_point(RUMOURS_JOB, 9).is_err());
        assert!(f.undo_split(RUMOURS_JOB).is_err(), "nothing to undo yet");
        let v2 = f.add_split_point(RUMOURS_JOB, 60_000).unwrap();
        assert_eq!(v2.points.len(), 11);
        assert!(v2.points.windows(2).all(|w| w[0].at_ms < w[1].at_ms));
        assert!(f.set_track_count(RUMOURS_JOB, 20).is_err());
        assert_eq!(f.set_track_count(RUMOURS_JOB, 4).unwrap().segments.len(), 4);
        let d = f.detect_silence(RUMOURS_JOB, -50, 1500).unwrap();
        assert_eq!(d.points.len(), 9, "split point 3 has no silence");
        assert!(d.points.iter().any(|p| p.starts_side));
        assert!(
            f.detect_silence(RUMOURS_JOB, 0, 1500).is_err(),
            "threshold out of range"
        );
        assert!(f
            .detect_silence(RUMOURS_JOB, -50, 5000)
            .unwrap()
            .points
            .is_empty());
        let side = f.detect_silence(RUMOURS_JOB, -50, 1500).unwrap().points[0].id;
        assert!(f.set_side_start(RUMOURS_JOB, side, true).unwrap().points[0].starts_side);
    }

    #[test]
    fn exports_give_the_cue_sheet_and_the_tracklist() {
        let f = Fake::new();
        let cue = f.export_cue(RUMOURS_JOB).unwrap();
        assert!(cue.starts_with("PERFORMER \"Fleetwood Mac\"\nTITLE \"Rumours\"\n"));
        assert_eq!(cue.matches("TRACK ").count(), 11);
        assert!(cue.contains("INDEX 01 00:00:00"));
        let list = f.export_tracklist(RUMOURS_JOB).unwrap();
        let lines: Vec<_> = list.lines().collect();
        assert_eq!(lines.len(), 11);
        assert_eq!(lines[0], "00:00 Fleetwood Mac – Second Hand News");
        assert!(lines[5].ends_with(" Unknown"), "{}", lines[5]);
        assert!(f.export_cue(ABBEY_ROAD).is_err());
    }

    #[test]
    fn selected_start_uses_file_ids_and_preserves_unchecked_tracks() {
        let f = Fake::new();
        f.clear_added();
        let row = f
            .add(
                vec!["/music/a.wav".into(), "/music/b.wav".into()],
                AddWay::TagTracks,
            )
            .unwrap()
            .remove(0);
        assert!(f.start_selected(vec![]).is_err());
        assert!(f.start_selected(vec![row.id]).is_err());
        let jobs = f.start_selected(vec![row.files[1].id]).unwrap();
        assert_eq!(f.job(jobs[0]).unwrap().files, vec![row.files[1].clone()]);
        assert_eq!(f.added()[0].files, vec![row.files[0].clone()]);
        assert!(f.take_import_warnings().is_empty());
    }

    #[test]
    fn adding_and_starting_makes_jobs() {
        let f = Fake::new();
        let n = Arc::new(Count(AtomicUsize::new(0), Mutex::new(vec![])));
        f.set_listener(Some(n.clone()));
        assert!(f.add(vec![], AddWay::TagTracks).is_err());
        let item = f
            .add(
                vec!["content://x/Music%2FPink Floyd - The Wall (1979) [Full Album].mp3".into()],
                AddWay::SplitLongFile,
            )
            .unwrap()
            .remove(0);
        assert_eq!(item.label, "Pink Floyd - The Wall (1979) [Full Album].mp3");
        assert_eq!(item.what, AddedWhat::LongFile);
        assert_eq!(item.hints.artist.as_ref().unwrap().text, "Pink Floyd");
        assert_eq!(item.hints.album.as_ref().unwrap().text, "The Wall");
        assert_eq!(item.hints.year, Some(1979));
        let tracks = f
            .add(
                vec!["/a/1.mp3".into(), "/a/2.mp3".into()],
                AddWay::TagTracks,
            )
            .unwrap();
        assert_eq!(tracks[0].what, AddedWhat::Tracks { count: 2 });
        f.remove_added(301).unwrap();
        assert!(f.remove_added(301).is_err());
        let ids = f.start().unwrap();
        assert_eq!(ids.len(), 5);
        assert!(f.added().is_empty());
        assert!(f.start().is_err());
        let wall = f.job(ids[3]).unwrap();
        assert_eq!(
            (wall.title.as_str(), wall.kind),
            ("The Wall", JobKind::SplitLongFile)
        );
        assert_eq!(wall.subtitle, "Pink Floyd · long file");
        assert_eq!(f.job(ids[4]).unwrap().subtitle, "2 tracks");
        assert_eq!(
            f.queue().groups[2].jobs.len(),
            7,
            "new jobs wait under Next"
        );
        assert!(n.0.load(Ordering::SeqCst) >= 5);
        assert!(n.1.lock().unwrap().contains(&Change::Queue));
        f.set_listener(None);
        f.clear_added();
        assert_eq!(n.0.load(Ordering::SeqCst), n.1.lock().unwrap().len());
    }

    #[test]
    fn pause_cancel_and_move_to_album() {
        let f = Fake::new();
        f.pause_all();
        assert!(
            f.queue().paused
                && f.queue()
                    .groups
                    .iter()
                    .all(|g| g.jobs.iter().all(|j| j.paused))
        );
        f.resume_all();
        assert!(!f.queue().paused);
        f.pause_job(QUEEN).unwrap();
        assert!(f.job(QUEEN).unwrap().paused);
        assert!(f.pause_job(101).is_err(), "Blue is done");
        f.resume_job(QUEEN).unwrap();
        let file = f.job(QUEEN).unwrap().files[0].id;
        let own = f.move_to_album(file, None).unwrap();
        assert_eq!(f.job(QUEEN).unwrap().subtitle, "3 tracks");
        assert_eq!(f.job(own).unwrap().subtitle, "1 track");
        assert!(f.move_to_album(file, Some(own)).is_err(), "already there");
        f.move_to_album(file, Some(QUEEN)).unwrap();
        assert!(f.job(own).is_err(), "an emptied job goes");
        f.cancel_job(QUEEN).unwrap();
        assert!(f.job(QUEEN).is_err());
        assert!(f.cancel_job(QUEEN).is_err());
    }

    #[test]
    fn remove_job_preserves_history_and_respects_the_file_choice() {
        for delete in [false, true] {
            let f = Fake::new();
            f.remove_job(101, delete).unwrap();
            assert!(f.job(101).is_err());
            assert!(f.remove_job(101, delete).is_err());
            assert_eq!(f.history()[0].can_undo(), !delete);
        }
    }

    #[test]
    fn clear_history_preserves_the_queue_and_other_entries() {
        let f = Fake::new();
        let queue = f.queue();
        let mut entries = f.history();
        entries.retain(|entry| entry.id != 101 && entry.id != 105);
        f.clear_history(vec![101, 105]).unwrap();
        assert_eq!(f.queue(), queue);
        assert_eq!(f.history(), entries);
        assert!(f.undo(101).is_err());
        assert!(f.change_release(101).is_err());
        f.remove_job(101, true).unwrap();
        f.clear_history(entries.iter().map(|entry| entry.id).collect())
            .unwrap();
        assert!(f.history().is_empty());
    }

    #[test]
    fn undo_marks_history_and_prevents_another_undo_or_release_change() {
        let f = Fake::new();
        f.undo(101).unwrap();
        assert!(f.undo(101).is_err());
        assert!(!f.history()[0].can_undo());
        f.undo(103).unwrap();
        assert!(!f.history()[2].can_undo());
        let id = f.change_release(102).unwrap();
        assert_eq!(
            f.job(id).unwrap().state,
            JobState::NeedsYourPick {
                reason: PickReason::Release { candidates: 2 }
            }
        );
        assert!(f.change_release(105).is_err(), "Thriller was undone");
    }

    #[test]
    fn settings_are_checked_and_applied() {
        let f = Fake::new();
        let bad = Settings {
            match_threshold: 120,
            ..Settings::default()
        };
        let err = f.set_settings(bad).unwrap_err();
        assert_eq!(err.to_string(), "Match threshold must be between 0 and 100");
        let mine = Settings {
            tag_in_place: true,
            cover_size: hrx_core::model::CoverSize::Px1200,
            ..Settings::default()
        };
        f.set_settings(mine.clone()).unwrap();
        assert_eq!(f.settings(), mine);
        assert_eq!(f.tag_preview(ABBEY_ROAD).unwrap().cover_px, Some(1200));
        assert!(f.tag_preview(ABBEY_ROAD).unwrap().in_place);
        assert!(f.cache_bytes() > 0);
        f.clear_cache();
        assert_eq!(f.cache_bytes(), 0);
    }

    #[test]
    fn hints_can_be_corrected_on_the_release_step() {
        let f = Fake::new();
        let c = f
            .set_hints(
                KIND_OF_BLUE,
                Some(" Miles Davis Quintet ".into()),
                Some("".into()),
            )
            .unwrap();
        assert_eq!(c.hints.artist.unwrap().text, "Miles Davis Quintet");
        assert!(c.hints.album.is_none());
    }
}
