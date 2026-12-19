//! The job runner (R16; SPECIFICATION.md §1, §6, §8, §9, §11): one queue of jobs (a long file to split, a group of
//! tracks to tag) worked through in the background with the eight states of §8.
//!
//! - [`Runner::add`] makes jobs from what the Import screen added: each long file its own split job, the tracks of
//!   one add one job, grouped by album once looked up (each further album becomes a job of its own, §6).
//! - The worker ([`Runner::start`], or [`Runner::run_next`] one stage at a time) takes the first job with work to
//!   do that isn't paused: Waiting ▸ Fingerprinting ▸ Looking up ▸ Needs your pick (a release to pick, split points
//!   to check, unmatched tracks) or Ready to write. A job waiting for the user doesn't hold up the rest. A lookup
//!   that fails for want of network is Failed with "waiting to retry" and runs again after
//!   [`Config::retry_after`]; any other failure says its cause and the next step.
//! - The user's choices ([`Runner::use_release`], [`Runner::set_split_points`], [`Runner::set_hints`],
//!   [`Runner::match_to_track`], [`Runner::move_to_album`], [`Runner::set_tracklist_only`]) send the job back to
//!   the worker for only what they change; network work stays on the worker.
//! - [`Runner::write`]: Split and Write Tags (refused with [`JobError::SplitPointsToCheck`] unless `split_anyway`),
//!   Write Tags (copies, or in place keeping the old tags), Tracklist only. Then a History entry.
//! - [`Runner::undo`] (History ▸ Undo) and [`Runner::change_release`] (undo, then the Release step again).
//! - Pause, resume and cancel per job and for all; [`Notice`] for the progress notification; [`Event`]s for the
//!   screens.
//!
//! The queue is saved with every change (R15's store), so jobs survive the app closing: at the next start a job
//! that was working runs again from its start (lookups are cached), and a write cut off by a kill is put back from
//! its journal (`write.rs`). Pause All lasts while the app runs.

mod lyrics;
mod manual;
mod outputs;
mod pipeline;
mod publication;
mod write;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::audio::Analysis;
use crate::cue::{CueSheet, CueTrackIn};
use crate::cut::CutError;
use crate::identify::{Identified, IdentifyError, Lookups, Phase, Segment, Services, TrackMatch};
use crate::model::{
    self, track_numbers, AddedItem, Candidate, CoverSize, Done, FileKind, Hints, HistoryEntry, Id,
    Job, JobKind, JobState, MediaHint, PickReason, Progress, QueueSection, Settings, SplitPoint,
    TagPreview,
};
use crate::store::{HistoryRecord, Store, StoreError};
use crate::tags::TagError;

use pipeline::{path_of, Input, Need, Output};
use write::{How, Plan, PlanInput};

/// Everything a job asks of the outside: R12's lookups and the release's front cover.
pub trait Outside: Lookups + Send + Sync {
    /// The front cover at `size`; `None` when the release has none.
    fn front_cover(
        &self,
        release_id: &str,
        size: CoverSize,
    ) -> Result<Option<Vec<u8>>, IdentifyError> {
        let _ = (release_id, size);
        Ok(None)
    }

    /// A finished track's lyrics on LRCLIB (§5.4), asked only while Settings ▸ Look up lyrics is on.
    fn lyrics(
        &self,
        query: &crate::lyrics::Query,
    ) -> Result<crate::lyrics::Outcome, crate::lyrics::LyricsError> {
        let _ = query;
        Ok(crate::lyrics::Outcome::NotFound)
    }
}

impl Outside for Services {
    fn front_cover(
        &self,
        release_id: &str,
        size: CoverSize,
    ) -> Result<Option<Vec<u8>>, IdentifyError> {
        Ok(self.musicbrainz.front_cover(release_id, size)?)
    }
}

/// Where the runner keeps its data and writes its files.
#[derive(Clone, Debug)]
pub struct Config {
    /// The app's data folder (R15's store, and the write journals).
    pub root: PathBuf,
    /// What a relative output folder (Settings ▸ Output folder, "Music") is relative to.
    pub output_base: PathBuf,
    /// The desktop system music directory, which can be localized or redirected.
    pub music_dir: Option<PathBuf>,
    /// How long a job that failed for want of network waits before it runs again.
    pub retry_after: Duration,
}

impl Config {
    pub fn new(root: impl Into<PathBuf>, output_base: impl Into<PathBuf>) -> Config {
        Config {
            root: root.into(),
            output_base: output_base.into(),
            music_dir: None,
            retry_after: Duration::from_secs(60),
        }
    }
}

/// What changed, so a screen reads its view again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Queue,
    Job(Id),
    History,
    Settings,
}

/// Called with every change, from any thread (the worker's too): keep it short and post to the main thread.
pub type Listener = Arc<dyn Fn(Event) + Send + Sync>;

/// The progress notification (§8): the job working now, how many are left and how many wait for the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub current: Option<(String, JobState)>,
    /// Jobs not finished and not waiting for the user, the current one included.
    pub left: u32,
    pub waiting_for_you: u32,
    pub paused: bool,
}

/// The Release step's view.
#[derive(Clone, Debug, PartialEq)]
pub struct CandidatesView {
    pub hints: Hints,
    pub candidates: Vec<Candidate>,
    pub picked_release_id: Option<String>,
    pub auto_picked: bool,
}

/// What a write did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub history_id: Id,
    pub files: u32,
    /// "Music/Nine Inch Nails/The Slip (2008)".
    pub folder: String,
}

#[derive(Debug, thiserror::Error)]
pub enum JobError {
    #[error("{0} not found")]
    NotFound(String),
    #[error("{0}")]
    Invalid(String),
    /// Split and Write Tags with split points still marked: the screen asks "Split anyway?".
    #[error("{0} split points not checked")]
    SplitPointsToCheck(u32),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Tags(#[from] TagError),
    #[error(transparent)]
    Cut(#[from] CutError),
    #[error(transparent)]
    Identify(#[from] IdentifyError),
    #[error("{0}")]
    Io(String),
}

/// Where Settings ▸ Output folder points. A plain folder ("Music") is under `base`, the phone's shared storage. A tree
/// URI from Android's folder picker is the folder it names: on the phone's own storage
/// (`content://com.android.externalstorage.documents/tree/primary%3AMusic`) under `base`, on a memory card
/// (`…/tree/1234-ABCD%3AMusic`) under `/storage/1234-ABCD`. `..` in it goes nowhere.
pub fn output_dir(base: &Path, folder: &str) -> PathBuf {
    const TREE: &str = "content://com.android.externalstorage.documents/tree/";
    let within = |top: PathBuf, rel: &str| {
        rel.split('/')
            .filter(|p| !p.is_empty() && *p != "." && *p != "..")
            .fold(top, |dir, p| dir.join(p))
    };
    let Some(rest) = folder.strip_prefix(TREE) else {
        return within(base.to_path_buf(), folder);
    };
    let id = percent_decoded(rest.split('/').next().unwrap_or(""));
    match id.split_once(':') {
        Some(("primary", rel)) => within(base.to_path_buf(), rel),
        Some((volume, rel)) if !volume.is_empty() && !volume.contains(['/', '.']) => {
            within(Path::new("/storage").join(volume), rel)
        }
        _ => within(base.to_path_buf(), &id),
    }
}

/// `%XX` escapes as bytes, read as UTF-8.
fn percent_decoded(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = b
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok());
        match (b[i], hex.and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(v)) => {
                out.push(v);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn invalid(why: &str) -> JobError {
    JobError::Invalid(why.into())
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// What the runner knows of a job besides the saved [`Job`]: its lookups, kept in memory only.
#[derive(Default)]
struct Work {
    // Older queues did not distinguish automatic cuts from user edits.
    // Preserve restored positions without changing tracklist merge policy.
    restored_points: bool,
    /// Set by [`Runner::open`] and cleared by the job's next stage, which alone may treat the job as reopened.
    reopened: bool,
    /// Changes with every edit: a stage's result for an older one is dropped.
    gen: u64,
    need: Option<Need>,
    retry_at: Option<Instant>,
    analysis: Option<Arc<Analysis>>,
    segments: Vec<Segment>,
    identified: Option<Identified>,
    matches: Vec<TrackMatch>,
    auto_picked: bool,
    cover: Option<(String, CoverSize, Vec<u8>)>,
    /// The job and settings its lyrics were last settled for: nothing to ask until either changes.
    lyrics_seen: Option<(Job, Settings)>,
    /// LRCLIB couldn't be reached: the next lookup waits until then.
    lyrics_retry_at: Option<Instant>,
}

struct State {
    root: PathBuf,
    store: Store,
    work: HashMap<Id, Work>,
    paused_all: bool,
    stopping: bool,
    running: Option<Id>,
}

struct Shared {
    cfg: Config,
    outside: Arc<dyn Outside>,
    state: Mutex<State>,
    wake: Condvar,
    listener: Mutex<Option<Listener>>,
}

/// The queue and its worker.
pub struct Runner {
    shared: Arc<Shared>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl State {
    fn jobs(&self) -> &[Job] {
        self.store.queue()
    }

    fn job(&self, id: Id) -> Result<Job, JobError> {
        self.jobs()
            .iter()
            .find(|j| j.id == id)
            .cloned()
            .ok_or_else(|| JobError::NotFound(format!("job {id}")))
    }

    /// A store error leaves its memory possibly behind the disk (R15): read the data again.
    fn kept<T>(&mut self, r: Result<T, StoreError>) -> Result<T, JobError> {
        if r.is_err() {
            if let Ok(store) = Store::open(&self.root) {
                self.store = store;
            }
        }
        Ok(r?)
    }

    fn save(&mut self, jobs: Vec<Job>) -> Result<(), JobError> {
        let r = self.store.save_queue(jobs);
        self.kept(r)
    }

    /// Replaces the job of the same id and saves the queue.
    fn put(&mut self, job: Job) -> Result<(), JobError> {
        let mut jobs = self.jobs().to_vec();
        let at = jobs
            .iter()
            .position(|j| j.id == job.id)
            .ok_or_else(|| JobError::NotFound(format!("job {}", job.id)))?;
        jobs[at] = job;
        self.save(jobs)
    }

    fn new_id(&mut self) -> Result<Id, JobError> {
        let r = self.store.new_id();
        self.kept(r)
    }

    fn work(&mut self, id: Id) -> &mut Work {
        self.work.entry(id).or_default()
    }

    /// True while a stage runs for the job or one is asked for: its lookups may change under an edit, so the
    /// stage's end settles the job (from the job's fields as they are then), not the edit.
    fn busy(&self, id: Id) -> bool {
        self.running == Some(id) || self.work.get(&id).is_some_and(|w| w.need.is_some())
    }

    /// Asks the worker for `need`, dropping any stage running for an older edit.
    fn ask(&mut self, id: Id, need: Need) {
        let w = self.work(id);
        w.gen += 1;
        w.need = Some(need);
        w.retry_at = None;
    }
}

/// The state a job's lookups put it in: what it waits for, or ready to write.
/// Drops the ends (§4, Set end times) that no longer fall inside their tracks: a point's `gap_from_ms` must come after
/// the point before it and before its own; the last track's end after the last point and before the recording's end.
fn fit_ends(points: &mut [SplitPoint], end_ms: &mut Option<u64>, length_ms: Option<u64>) {
    let mut prev = 0;
    for p in points.iter_mut() {
        p.gap_from_ms = p.gap_from_ms.filter(|&g| g > prev && g < p.at_ms);
        prev = p.at_ms;
    }
    *end_ms = end_ms.filter(|&e| e > prev && length_ms.is_none_or(|l| e < l));
}

fn settled(job: &Job, w: &Work) -> JobState {
    if job.manual.is_some() {
        return manual::ready(job);
    }
    let Some(found) = &w.identified else {
        return JobState::NeedsYourPick {
            reason: PickReason::Release { candidates: 0 },
        };
    };
    if job.tracklist_only {
        return JobState::ReadyToWrite;
    }
    if job.release_id.is_none() {
        return JobState::NeedsYourPick {
            reason: PickReason::Release {
                candidates: found.candidates.len() as u32,
            },
        };
    }
    let to_check = job.split_points.iter().filter(|p| p.check).count() as u32;
    if to_check > 0 {
        return JobState::NeedsYourPick {
            reason: PickReason::SplitPoints { to_check },
        };
    }
    let unmatched = w.matches.iter().filter(|m| m.unmatched).count() as u32;
    if unmatched > 0 {
        return JobState::NeedsYourPick {
            reason: PickReason::Unmatched { tracks: unmatched },
        };
    }
    JobState::ReadyToWrite
}

/// Moves the job to `to` when the states allow it, through Looking up when they allow only that.
fn go(job: &mut Job, to: JobState) -> bool {
    if job.state.can_go_to(&to) {
        job.state = to;
        return true;
    }
    if job.state.can_go_to(&JobState::LookingUp) && JobState::LookingUp.can_go_to(&to) {
        job.state = to;
        return true;
    }
    false
}

/// A failed stage's state: cause and next step, and whether it runs again by itself.
fn failed(e: &IdentifyError) -> JobState {
    let text = e.to_string();
    if e.retries() {
        let cause = text
            .strip_suffix(": waiting to retry")
            .or_else(|| text.strip_suffix(", waiting to retry"))
            .unwrap_or(&text)
            .to_string();
        JobState::Failed {
            cause,
            next_step: "Waiting to retry".into(),
            retries: true,
        }
    } else {
        JobState::Failed {
            cause: text,
            next_step: "Check the file, then add it again".into(),
            retries: false,
        }
    }
}

/// The release a job's tracks are matched on.
fn release_of<'a>(job: &Job, w: &'a Work) -> Option<&'a crate::musicbrainz::Release> {
    let found = w.identified.as_ref()?;
    let id = job.release_id.as_deref()?;
    found.releases.iter().find(|r| r.id == id)
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn emit(&self, events: &[Event]) {
        let l = self
            .listener
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if let Some(l) = l {
            for e in events {
                l(e.clone());
            }
        }
    }

    fn output_dir(&self, st: &State) -> PathBuf {
        let folder = &st.store.settings().output_folder;
        if folder == "Music" {
            if let Some(music) = &self.cfg.music_dir {
                return music.clone();
            }
        }
        output_dir(&self.cfg.output_base, folder)
    }

    /// Picks the next job with work and starts its stage: (id, gen, input).
    fn next(&self) -> Option<(Id, u64, Input)> {
        let mut st = self.lock();
        if st.paused_all || st.stopping || st.running.is_some() {
            return None;
        }
        let now = Instant::now();
        let pick = st.jobs().iter().find(|j| {
            !j.paused
                && st
                    .work
                    .get(&j.id)
                    .is_some_and(|w| w.need.is_some() && w.retry_at.is_none_or(|t| t <= now))
        })?;
        let mut job = pick.clone();
        let settings = st.store.settings().clone();
        let w = st.work.get_mut(&job.id)?;
        let need = w.need.take()?;
        w.retry_at = None;
        let input = Input {
            kind: job.kind,
            need,
            paths: job.files.iter().map(|f| path_of(&f.uri)).collect(),
            hints: job.hints.clone(),
            points: job.split_points.clone(),
            end_ms: job.end_ms,
            hand_points: job.hand_points
                || job.cue_titles.is_some()
                || (w.restored_points && !job.split_points.is_empty()),
            analysis: w.analysis.clone(),
            segments: w.segments.clone(),
            release_id: job.release_id.clone(),
            album_timings: job.album_timings,
            known: if job.album_timings {
                w.identified.clone()
            } else {
                None
            },
            settings,
            manual: job.manual.is_some(),
            reopened: std::mem::take(&mut w.reopened),
        };
        let gen = w.gen;
        if let JobState::Failed { .. } = job.state {
            job.state = JobState::Waiting;
        }
        let first = match need {
            Need::Start | Need::Lookup | Need::Segments => JobState::Fingerprinting {
                progress: Progress { done: 0, total: 1 },
            },
            Need::Score | Need::Pick => JobState::LookingUp,
        };
        go(&mut job, first);
        let id = job.id;
        st.running = Some(id);
        let _ = st.put(job);
        drop(st);
        self.emit(&[Event::Job(id), Event::Queue]);
        Some((id, gen, input))
    }

    fn progress(&self, id: Id, gen: u64, phase: Phase, done: usize, total: usize) {
        let mut st = self.lock();
        if st.work.get(&id).map(|w| w.gen) != Some(gen) {
            return;
        }
        let Ok(mut job) = st.job(id) else { return };
        let to = match phase {
            Phase::Fingerprinting => JobState::Fingerprinting {
                progress: Progress {
                    done: done as u32,
                    total: total.max(1) as u32,
                },
            },
            Phase::LookingUp => JobState::LookingUp,
        };
        if job.state != to && job.state.can_go_to(&to) {
            job.state = to;
            let _ = st.put(job);
            drop(st);
            self.emit(&[Event::Job(id)]);
        }
    }

    /// Takes a stage's result in.
    fn finish(&self, id: Id, gen: u64, result: Result<Output, IdentifyError>) {
        let mut st = self.lock();
        st.running = None;
        let mut events = vec![Event::Job(id), Event::Queue];
        let current = st.work.get(&id).map(|w| w.gen) == Some(gen);
        if let (true, Ok(mut job)) = (current, st.job(id)) {
            match result {
                Ok(out) => {
                    if let Err(e) = self.take_in(&mut st, &mut job, out) {
                        job.state = JobState::Failed {
                            cause: e.to_string(),
                            next_step: "Check the app's data, then add the files again".into(),
                            retries: false,
                        };
                    }
                }
                Err(e) => {
                    let state = failed(&e);
                    let retry = e.retries();
                    go(&mut job, state);
                    let after = self.cfg.retry_after;
                    let w = st.work(id);
                    if retry {
                        w.need = Some(w.need.unwrap_or(Need::Lookup));
                        w.retry_at = Some(Instant::now() + after);
                    }
                }
            }
            let _ = st.put(job);
        }
        drop(st);
        self.wake.notify_all();
        events.push(Event::Queue);
        self.emit(&events);
    }

    fn take_in(&self, st: &mut State, job: &mut Job, out: Output) -> Result<(), JobError> {
        let id = job.id;
        if let Some(points) = &out.points {
            let mut kept = Vec::with_capacity(points.len());
            for p in points {
                // A point already there keeps its id (and the user's "checked").
                let old = job.split_points.iter().find(|o| o.at_ms == p.at_ms);
                kept.push(SplitPoint {
                    id: match old {
                        Some(o) => o.id,
                        None => st.new_id()?,
                    },
                    at_ms: p.at_ms,
                    check: old.map_or(p.check, |o| o.check),
                    starts_side: p.starts_side,
                    gap_from_ms: p.gap_from_ms,
                });
            }
            job.split_points = kept;
            let length = out.analysis.as_ref().map(|a| a.length_ms());
            fit_ends(&mut job.split_points, &mut job.end_ms, length);
        }
        // Tracks of other albums become jobs of their own, right after this one.
        let mut more: Vec<(Job, Work)> = Vec::new();
        let mut segments = out.segments;
        if let Some(first) = &out.first {
            for g in &out.groups {
                let new = st.new_id()?;
                let files: Vec<_> = g.files.iter().map(|&i| job.files[i].clone()).collect();
                let title = files[0].name.clone();
                let j = Job {
                    id: new,
                    title,
                    subtitle: String::new(),
                    hints: files[0].hints.clone(),
                    files,
                    split_points: Vec::new(),
                    release_id: None,
                    state: JobState::LookingUp,
                    ..job.clone()
                };
                let w = Work {
                    need: Some(Need::Score),
                    segments: g.files.iter().map(|&i| segments[i].clone()).collect(),
                    ..Work::default()
                };
                more.push((j, w));
            }
            job.files = first.iter().map(|&i| job.files[i].clone()).collect();
            segments = first.iter().map(|&i| segments[i].clone()).collect();
        }
        let picked = out.identified.picked.clone();
        let w = st.work(id);
        w.analysis = out.analysis.or(w.analysis.take());
        w.segments = segments;
        w.matches = out.matches;
        w.auto_picked = out.auto_picked;
        w.cover = out.cover;
        w.identified = Some(out.identified);
        if job.release_id.is_none() {
            job.release_id = picked;
        }
        name(job, w);
        let to = settled(job, w);
        go(job, to);
        if !more.is_empty() {
            let mut jobs = st.jobs().to_vec();
            let at = jobs
                .iter()
                .position(|j| j.id == id)
                .map_or(jobs.len(), |p| p + 1);
            for (n, (j, w)) in more.into_iter().enumerate() {
                st.work.insert(j.id, w);
                jobs.insert(at + n, j);
            }
            st.save(jobs)?;
        }
        Ok(())
    }

    /// The plan, with the files named (`names`) or each left at its source (Edit Tags' starting values, which a
    /// song without a title can't be named by yet).
    fn plan_named(&self, st: &mut State, job: &Job, names: bool) -> Result<Plan, JobError> {
        let settings = st.store.settings().clone();
        let output_dir = self.output_dir(st);
        let w = st.work(job.id);
        let sources: Vec<PathBuf> = job.files.iter().map(|f| path_of(&f.uri)).collect();
        let cfg = &self.cfg;
        let music = cfg
            .music_dir
            .clone()
            .unwrap_or_else(|| cfg.output_base.join("Music"));
        let mut protected = vec![music, output_dir.clone()];
        #[cfg(target_os = "android")]
        if let Some(parent) = cfg.root.parent() {
            protected.push(parent.join("imports"));
        }
        let roots: Vec<_> = protected
            .iter()
            .filter_map(|p| p.canonicalize().ok())
            .collect();
        protected.extend(roots);
        let library = sources.iter().any(|source| {
            let within = |path: &Path| {
                protected.iter().any(|root| {
                    path.starts_with(root)
                        || (cfg!(any(windows, target_os = "macos", target_os = "android"))
                            && Path::new(&path.to_string_lossy().to_lowercase())
                                .starts_with(root.to_string_lossy().to_lowercase()))
                })
            };
            within(source) || source.canonicalize().is_ok_and(|p| within(&p))
        });
        let how = match (
            job.kind,
            job.tracklist_only,
            settings.tag_in_place && !library,
        ) {
            (JobKind::SplitLongFile, true, _) => How::Tracklist,
            (JobKind::SplitLongFile, false, _) => How::Split,
            (JobKind::TagTracks, _, true) => How::InPlace,
            (JobKind::TagTracks, _, false) => How::Copies,
        };
        if job.kind == JobKind::SplitLongFile && w.segments.is_empty() {
            return Err(invalid("Wait for the current cuts to be analysed"));
        }
        let draft = job.manual.as_ref().filter(|_| how != How::Tracklist);
        if w.identified.is_none() && draft.is_none() {
            return Err(invalid("the job hasn't been identified yet"));
        }
        let release = release_of(job, w);
        if release.is_none() && how != How::Tracklist && draft.is_none() {
            return Err(invalid("pick a release first"));
        }
        let vinyl = job.hints.media == Some(MediaHint::Vinyl);
        let numbers = if job.kind == JobKind::SplitLongFile {
            track_numbers(&job.split_points, vinyl)
        } else {
            Vec::new()
        };
        let input = PlanInput {
            job,
            how,
            sources: &sources,
            segments: &w.segments,
            matches: &w.matches,
            release,
            analysis: w.analysis.as_deref(),
            numbers: &numbers,
            settings: &settings,
            output_dir: &output_dir,
        };
        let mut plan = match draft {
            None => write::plan(&input)?,
            Some(draft) => {
                // A long file's parts, or a release's values for looked-up tracks, are where the draft starts.
                let base = if how == How::Split || (release.is_some() && !w.segments.is_empty()) {
                    Some(write::plan(&input)?)
                } else {
                    None
                };
                manual::plan(job, draft, how, base, &settings, &output_dir, names)?
            }
        };
        if names && library && matches!(how, How::Copies | How::Split) {
            write::fresh_paths(&mut plan)?;
        }
        Ok(plan)
    }

    /// Settles one track's lyrics (§5.4) for the first job at Ready to Write that has one unsettled: records lyrics
    /// its file already has, or asks LRCLIB. False when no job has any, or Look up lyrics is off.
    fn lyrics_next(&self) -> bool {
        let root = self.cfg.root.clone();
        let (id, n, query) = {
            let mut st = self.lock();
            let settings = st.store.settings().clone();
            if st.paused_all || st.stopping || st.running.is_some() || !settings.lyrics_lookup {
                return false;
            }
            let now = Instant::now();
            let ready: Vec<Job> = st
                .jobs()
                .iter()
                .filter(|j| !j.paused && j.state == JobState::ReadyToWrite && !st.busy(j.id))
                .filter(|j| {
                    st.work.get(&j.id).is_none_or(|w| {
                        w.lyrics_retry_at.is_none_or(|t| t <= now)
                            && w.lyrics_seen
                                .as_ref()
                                .is_none_or(|(job, s)| job != *j || *s != settings)
                    })
                })
                .cloned()
                .collect();
            let mut ask = None;
            for job in ready {
                let Ok(plan) = self.plan_named(&mut st, &job, true) else {
                    let jid = job.id;
                    st.work(jid).lyrics_seen = Some((job, settings.clone()));
                    continue;
                };
                let mut saved = lyrics::load(&root, job.id);
                match lyrics::next(&plan, &saved) {
                    None => {
                        let jid = job.id;
                        st.work(jid).lyrics_seen = Some((job, settings.clone()));
                    }
                    Some(lyrics::Next::Kept(n, key)) => {
                        lyrics::set(&mut saved, n, key, crate::lyrics::LyricsState::Kept);
                        let _ = lyrics::save(&root, job.id, &saved);
                        drop(st);
                        self.emit(&[Event::Job(job.id)]);
                        return true;
                    }
                    Some(lyrics::Next::Ask(n, q)) => {
                        ask = Some((job.id, n, q));
                        break;
                    }
                }
            }
            match ask {
                Some(a) => a,
                None => return false,
            }
        };
        let outcome = self.outside.lyrics(&query);
        let mut st = self.lock();
        st.work(id).lyrics_retry_at = None;
        let state = match outcome {
            Ok(o) => crate::lyrics::LyricsState::from(o),
            Err(e) if e.retries() => {
                st.work(id).lyrics_retry_at = Some(Instant::now() + self.cfg.retry_after);
                return true;
            }
            Err(_) => crate::lyrics::LyricsState::NotFound,
        };
        // An edit while LRCLIB answered changes the key: the answer is for a track that no longer exists.
        let Ok(job) = st.job(id) else { return true };
        let key = query.key();
        let fits = job.state == JobState::ReadyToWrite
            && self
                .plan_named(&mut st, &job, true)
                .is_ok_and(|p| n < p.files.len() && lyrics::query(&p, n).key() == key);
        if fits {
            let mut saved = lyrics::load(&root, id);
            lyrics::set(&mut saved, n, key, state);
            let _ = lyrics::save(&root, id, &saved);
        }
        drop(st);
        self.emit(&[Event::Job(id)]);
        true
    }

    fn run_next(&self) -> bool {
        let Some((id, gen, input)) = self.next() else {
            return false;
        };
        let outside = self.outside.clone();
        let result = pipeline::run(&*outside, input, &mut |phase, done, total| {
            self.progress(id, gen, phase, done, total)
        });
        self.finish(id, gen, result);
        true
    }
}

/// The job's title and subtitle from its release, once it has one.
fn name(job: &mut Job, w: &Work) {
    if let Some(r) = release_of(job, w) {
        job.title = r.title.clone();
        job.subtitle = match r.year {
            Some(y) => format!("{} · {y}", r.artist),
            None => r.artist.clone(),
        };
    }
}

#[derive(Clone, Debug)]
pub struct InputProof(outputs::Output);

impl InputProof {
    pub fn capture(path: &std::path::Path) -> Result<Self, JobError> {
        outputs::capture(path).map(Self)
    }
}

fn refresh_recovered_inputs(st: &State, id: Id) -> Result<(), JobError> {
    if !cfg!(target_os = "android") {
        let history = st.store.committed_history();
        outputs::reconnect_earlier(&st.root, id, |previous| {
            history
                .iter()
                .any(|entry| entry.id == previous && entry.undone_ms.is_none())
        })?;
        if let Ok(job) = st.job(id) {
            for file in job.files {
                if let Some(proof) = outputs::restored(&st.root, id, &path_of(&file.uri))? {
                    outputs::save_input(&st.root, file.id, &proof)?;
                }
            }
        }
    }
    Ok(())
}

impl Runner {
    /// One snapshot per folder selection. Compare the full identity and checksum
    /// already captured for import, even after the job has left the queue.
    pub fn generated_audio_filter(&self) -> impl Fn(&Path, Option<&InputProof>) -> bool + 'static {
        let mut saved = HashMap::new();
        let history = self.lock().store.committed_history();
        for entry in history {
            if entry.can_undo()
                && matches!(entry.what, Done::Split { .. } | Done::TaggedAsCopies { .. })
            {
                for output in
                    outputs::generated(&self.shared.cfg.root, entry.id).unwrap_or_default()
                {
                    saved.entry(output.path.clone()).or_insert(output);
                }
            }
        }
        let digests = outputs::digests(&self.shared.cfg.root).unwrap_or_default();
        move |path, proof| {
            if digests.is_empty() && !saved.contains_key(path) {
                return false;
            }
            let matches = |actual: &outputs::Output| {
                saved.get(path) == Some(actual)
                    || (!digests.is_empty()
                        && outputs::digest(actual, path).is_some_and(|sum| digests.contains(&sum)))
            };
            match proof {
                Some(proof) => matches(&proof.0),
                None => outputs::capture(path).is_ok_and(|actual| matches(&actual)),
            }
        }
    }

    /// Capture the desktop file before reading its duration, tags or split points.
    pub fn bind_input(&self, id: Id, path: &std::path::Path) -> Result<(), JobError> {
        outputs::bind_input(&self.shared.cfg.root, id, path)
    }

    /// Recheck the file behind a desktop timing draft, including edits that
    /// preserve the length and modification date. Never hash under the queue lock.
    pub fn verify_timing_source(&self, file: &model::AudioFile) -> Result<(), JobError> {
        let path = path_of(&file.uri);
        let expected = outputs::load_input(&self.shared.cfg.root, file.id, &path)?;
        expected
            .checked_handle(false)
            .map_err(|_| invalid("The recording changed. Import it again before editing cuts."))?;
        Ok(())
    }

    pub fn save_input(&self, id: Id, proof: &InputProof) -> Result<(), JobError> {
        outputs::save_input(&self.shared.cfg.root, id, &proof.0)
    }

    pub fn forget_input(&self, id: Id) {
        outputs::forget_input(&self.shared.cfg.root, id);
    }

    /// Opens the app's data and the queue in it. Jobs that were working are set to run again; writes cut off by a
    /// kill are put back from their journals first.
    pub fn open(cfg: Config, outside: Arc<dyn Outside>) -> Result<Runner, JobError> {
        let store = Store::open(&cfg.root)?;
        let mut st = State {
            root: cfg.root.clone(),
            store,
            work: HashMap::new(),
            paused_all: false,
            stopping: false,
            running: None,
        };
        // A durable History entry commits a write, even if a kill prevented
        // clearing its journal, or Keep Files has since removed its queue row.
        let committed: HashMap<_, _> = st
            .store
            .committed_history()
            .into_iter()
            .filter(|entry| entry.undone_ms.is_none())
            .map(|entry| (entry.id, entry.folder))
            .collect();
        let mut recovered = std::collections::HashSet::new();
        for (id, j) in write::left_journals(&cfg.root) {
            if committed.contains_key(&id) {
                write::drop_journal(&cfg.root, id);
                continue;
            }
            let back = write::undo_files(&cfg.root, id, &j)
                .and_then(|_| refresh_recovered_inputs(&st, id));
            if back.is_ok() {
                write::drop_journal(&cfg.root, id);
                outputs::forget(&cfg.root, id);
                recovered.insert(id);
            }
        }
        publication::finish_committed(&cfg.root, |id| committed.contains_key(&id));
        let mut jobs = st.jobs().to_vec();
        for job in &mut jobs {
            // History may have landed just before the queue's final save.
            if let Some(folder) = committed.get(&job.id) {
                job.state = JobState::Done {
                    folder: folder.clone(),
                };
                continue;
            }
            if !write::journal_gone(&cfg.root, job.id) {
                job.state = JobState::Failed {
                    cause: "An interrupted write still needs recovery".into(),
                    next_step:
                        "Check the affected recordings and reopen Remixer to retry recovery.".into(),
                    retries: false,
                };
                continue;
            }
            if recovered.contains(&job.id)
                && matches!(&job.state,JobState::Failed{cause,..} if cause=="An interrupted write still needs recovery")
            {
                job.state = JobState::Waiting;
            }
            let need = match &job.state {
                JobState::Done { .. } | JobState::Failed { retries: false, .. } => continue,
                // Tracks tagged by hand need no lookup; a long file's parts come from its analysis.
                JobState::Waiting
                | JobState::Fingerprinting { .. }
                | JobState::LookingUp
                | JobState::NeedsYourPick { .. }
                | JobState::ReadyToWrite
                | JobState::Failed { .. }
                    if job.manual.is_some() && job.kind == JobKind::TagTracks =>
                {
                    job.state = manual::ready(job);
                    continue;
                }
                JobState::Waiting => Need::Start,
                // Its files were put back above; tracks tagged by hand need no lookup to write again.
                JobState::Writing { .. }
                    if job.manual.is_some() && job.kind == JobKind::TagTracks =>
                {
                    job.state = manual::ready(job);
                    continue;
                }
                JobState::Writing { .. } => {
                    job.state = JobState::Failed {
                        cause: "The app stopped while writing".into(),
                        next_step: "Its files were put back; write again".into(),
                        retries: true,
                    };
                    Need::Lookup
                }
                _ => Need::Lookup,
            };
            match job.state {
                JobState::Failed { .. } => job.state = JobState::Waiting,
                JobState::Fingerprinting { .. } => job.state = JobState::Waiting,
                JobState::NeedsYourPick { .. } | JobState::ReadyToWrite => {
                    job.state = JobState::LookingUp
                }
                _ => {}
            }
            let w = st.work(job.id);
            w.need = Some(need);
            // Older queues stored the points but did not record manual edits.
            w.restored_points = !job.split_points.is_empty();
            w.reopened = true;
        }
        st.save(jobs)?;
        let active = st
            .jobs()
            .iter()
            .flat_map(|job| job.files.iter().map(|f| f.id));
        let ids: Vec<Id> = st.jobs().iter().map(|j| j.id).collect();
        lyrics::keep_only(&cfg.root, &ids);
        if let Err(e) = outputs::prune_inputs(&cfg.root, active) {
            // Retry next launch without blocking access to unfinished jobs.
            eprintln!("Could not discard stale input proofs: {e}");
        }
        Ok(Runner {
            shared: Arc::new(Shared {
                cfg,
                outside,
                state: Mutex::new(st),
                wake: Condvar::new(),
                listener: Mutex::new(None),
            }),
            thread: Mutex::new(None),
        })
    }

    pub fn set_listener(&self, listener: Option<Listener>) {
        *self
            .shared
            .listener
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = listener;
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.shared.lock()
    }

    fn changed(&self, events: &[Event]) {
        self.shared.wake.notify_all();
        self.shared.emit(events);
    }

    // ---------- the worker ----------

    /// Runs the next stage of the first job with work, here and now; false when none has any (or all are paused).
    pub fn run_next(&self) -> bool {
        self.shared.run_next() || self.shared.lyrics_next()
    }

    /// Starts the worker thread (once): it runs stages until [`Runner::stop`], sleeping while there's nothing to do.
    pub fn start(&self) {
        let mut t = self.thread.lock().unwrap_or_else(|e| e.into_inner());
        if t.is_some() {
            return;
        }
        self.lock().stopping = false;
        let shared = self.shared.clone();
        *t = Some(std::thread::spawn(move || loop {
            if shared.lock().stopping {
                break;
            }
            if !shared.run_next() && !shared.lyrics_next() {
                let st = shared.lock();
                if st.stopping {
                    break;
                }
                let _ = shared
                    .wake
                    .wait_timeout(st, Duration::from_millis(500))
                    .unwrap_or_else(|e| e.into_inner());
            }
        }));
    }

    /// Stops the worker after its current stage.
    pub fn stop(&self) {
        self.lock().stopping = true;
        self.shared.wake.notify_all();
        if let Some(t) = self.thread.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = t.join();
        }
    }

    /// True while a stage runs or a job has work it may start now.
    pub fn busy(&self) -> bool {
        let st = self.lock();
        let now = Instant::now();
        st.running.is_some()
            || (!st.paused_all
                && st.jobs().iter().any(|j| {
                    !j.paused
                        && st.work.get(&j.id).is_some_and(|w| {
                            w.need.is_some() && w.retry_at.is_none_or(|t| t <= now)
                        })
                }))
    }

    // ---------- adding ----------

    /// Makes the jobs for what was added (§1, §6): each long file a split job of its own (the sides of a record
    /// too, for now), the tracks of one item one job, grouped by album once looked up. Gives the new jobs' ids.
    pub fn add(&self, items: &[AddedItem]) -> Result<Vec<Id>, JobError> {
        self.add_with_cues(items, &HashMap::new())
    }

    /// Install the picked sheets (by audio file ID) before waking the worker. Save their
    /// contents with the job so the original document grant isn't needed on restart.
    pub fn add_with_cues(
        &self,
        items: &[AddedItem],
        cues: &HashMap<Id, crate::cue::CueImport>,
    ) -> Result<Vec<Id>, JobError> {
        let mut st = self.lock();
        let mut jobs = st.jobs().to_vec();
        let mut ids = Vec::new();
        for item in items {
            let longs = item.files.iter().filter(|f| f.kind == FileKind::LongFile);
            for f in longs {
                let id = st.new_id()?;
                let mut split_points = Vec::new();
                let mut cue_titles = None;
                if let Some(cue) = cues.get(&f.id) {
                    let mut titles = HashMap::new();
                    for (n, track) in cue.tracks.iter().enumerate() {
                        let key = if n == 0 {
                            0
                        } else {
                            let key = st.new_id()?;
                            split_points.push(SplitPoint {
                                id: key,
                                at_ms: track.start_ms,
                                check: false,
                                starts_side: false,
                                gap_from_ms: None,
                            });
                            key
                        };
                        if let Some(title) = track.title.as_ref().filter(|s| !s.trim().is_empty()) {
                            titles.insert(key, title.clone());
                        }
                    }
                    cue_titles = Some(titles);
                }
                jobs.push(Job {
                    id,
                    kind: JobKind::SplitLongFile,
                    title: f.name.clone(),
                    subtitle: String::new(),
                    files: vec![f.clone()],
                    hints: if item.files.len() == 1 && f.hints.is_empty() {
                        item.hints.clone()
                    } else {
                        f.hints.clone()
                    },
                    state: JobState::Waiting,
                    paused: false,
                    split_points,
                    cue_titles,
                    manual: None,
                    end_ms: None,
                    release_id: None,
                    album_timings: false,
                    hand_points: false,
                    tracklist_only: false,
                    added_ms: now_ms(),
                });
                ids.push(id);
            }
            let tracks: Vec<_> = item
                .files
                .iter()
                .filter(|f| f.kind == FileKind::Track)
                .cloned()
                .collect();
            if !tracks.is_empty() {
                let id = st.new_id()?;
                jobs.push(Job {
                    id,
                    kind: JobKind::TagTracks,
                    title: item.label.clone(),
                    subtitle: String::new(),
                    // group() orders albums by first appearance. The first song,
                    // not a preceding recording, supplies this album's search terms.
                    hints: tracks[0].hints.clone(),
                    files: tracks,
                    state: JobState::Waiting,
                    paused: false,
                    split_points: Vec::new(),
                    cue_titles: None,
                    manual: None,
                    end_ms: None,
                    release_id: None,
                    album_timings: false,
                    hand_points: false,
                    tracklist_only: false,
                    added_ms: now_ms(),
                });
                ids.push(id);
            }
        }
        st.save(jobs)?;
        for id in &ids {
            st.ask(*id, Need::Start);
        }
        drop(st);
        self.changed(&[Event::Queue]);
        Ok(ids)
    }

    // ---------- reading ----------

    /// The queue's jobs, in order.
    pub fn jobs(&self) -> Vec<Job> {
        self.lock().jobs().to_vec()
    }

    pub fn job(&self, id: Id) -> Result<Job, JobError> {
        self.lock().job(id)
    }

    /// The queue's jobs by section (Waiting for you, Running, Next, Done), each in queue order.
    pub fn sections(&self) -> Vec<(QueueSection, Vec<Job>)> {
        let st = self.lock();
        let jobs = st.jobs();
        // Keep the job for History, but its files are no longer in the advertised folder.
        let undone: std::collections::HashSet<_> = st.store.undone_ids().collect();
        let mut out: Vec<(QueueSection, Vec<Job>)> = Vec::new();
        for s in [
            QueueSection::WaitingForYou,
            QueueSection::Running,
            QueueSection::Next,
            QueueSection::Done,
        ] {
            let these: Vec<Job> = jobs
                .iter()
                .filter(|j| j.state.section() == s && !undone.contains(&j.id))
                .cloned()
                .collect();
            if !these.is_empty() {
                out.push((s, these));
            }
        }
        out
    }

    pub fn notice(&self) -> Notice {
        let st = self.lock();
        let jobs = st.jobs();
        let current = st
            .running
            .and_then(|id| jobs.iter().find(|j| j.id == id))
            .map(|j| (j.title.clone(), j.state.clone()));
        let waiting = jobs
            .iter()
            .filter(|j| j.state.section() == QueueSection::WaitingForYou)
            .count() as u32;
        let left = jobs
            .iter()
            .filter(|j| {
                matches!(
                    j.state.section(),
                    QueueSection::Running | QueueSection::Next
                )
            })
            .count() as u32;
        Notice {
            current,
            left,
            waiting_for_you: waiting,
            paused: st.paused_all,
        }
    }

    /// The flattened release shown on screen omits the declared counts per disc.
    pub fn complete_tracklist(&self, id: Id, release_id: &str) -> bool {
        self.lock()
            .work
            .get(&id)
            .and_then(|w| w.identified.as_ref())
            .and_then(|found| found.releases.iter().find(|r| r.id == release_id))
            .is_some_and(pipeline::complete_tracklist)
    }

    /// The full version, including any bonus tracks absent from the representative release.
    pub fn release_details(&self, id: Id, release_id: &str) -> Result<model::Release, JobError> {
        let mut st = self.lock();
        st.job(id)?;
        st.work(id)
            .identified
            .as_ref()
            .and_then(|found| found.releases.iter().find(|r| r.id == release_id))
            .map(crate::identify::to_model)
            .ok_or_else(|| JobError::NotFound("Release".into()))
    }

    /// The Release step.
    pub fn candidates(&self, id: Id) -> Result<CandidatesView, JobError> {
        let mut st = self.lock();
        let job = st.job(id)?;
        let w = st.work(id);
        Ok(CandidatesView {
            hints: job.hints.clone(),
            candidates: w
                .identified
                .as_ref()
                .map(|f| f.candidates.clone())
                .unwrap_or_default(),
            picked_release_id: job.release_id.clone(),
            auto_picked: w.auto_picked,
        })
    }

    /// Reuse the worker's decode. A paused or failed job may not have one yet.
    /// Keep decoding outside the queue lock, then share it with the next lookup.
    pub fn split_analysis(&self, id: Id) -> Result<Arc<Analysis>, JobError> {
        let path = {
            let mut st = self.lock();
            let job = st.job(id)?;
            if job.kind != JobKind::SplitLongFile || job.files.is_empty() {
                return Err(invalid("only a long file has split points"));
            }
            if let Some(a) = &st.work(id).analysis {
                return Ok(a.clone());
            }
            path_of(&job.files[0].uri)
        };
        let analysis = pipeline::analysed(&path)?;
        let mut st = self.lock();
        st.job(id)?;
        Ok(st.work(id).analysis.get_or_insert(analysis).clone())
    }

    /// The Split step's tracks: each part between the split points with its number (A1, B1… when the record has
    /// sides), its matched title and the release's length beside its own.
    pub fn segments(&self, id: Id) -> Result<Vec<model::Segment>, JobError> {
        Ok(self.split_snapshot(id)?.1)
    }

    /// Take the cuts, the segments they delimit and the recording's length under one lock.
    pub fn split_snapshot(&self, id: Id) -> Result<(Job, Vec<model::Segment>, u64), JobError> {
        let mut st = self.lock();
        let job = st.job(id)?;
        let length = job.files.first().map_or(0, |f| f.length_ms);
        let w = st.work(id);
        let points: Vec<crate::split::Point> = job
            .split_points
            .iter()
            .map(|p| crate::split::Point {
                at_ms: p.at_ms,
                check: p.check,
                starts_side: p.starts_side,
                gap_from_ms: p.gap_from_ms,
            })
            .collect();
        let length = w.analysis.as_ref().map_or(length, |a| a.length_ms());
        let parts = crate::identify::segments_until(&points, length, job.end_ms);
        let vinyl = job.hints.media == Some(MediaHint::Vinyl);
        let numbers = track_numbers(&job.split_points, vinyl);
        let flat = release_of(&job, w).map(write::flat).unwrap_or_default();
        let segments = parts
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let track = w
                    .matches
                    .get(i)
                    .filter(|m| !m.unmatched)
                    .and_then(|m| m.track)
                    .and_then(|t| flat.get(t));
                model::Segment {
                    number: numbers
                        .get(i)
                        .cloned()
                        .unwrap_or_else(|| (i + 1).to_string()),
                    title: job
                        .cue_title(i)
                        .map(str::to_owned)
                        .or_else(|| track.map(|(_, t)| t.title.clone()))
                        .unwrap_or_else(|| format!("Track {}", i + 1)),
                    start_ms: s.start_ms,
                    length_ms: s.length_ms,
                    release_length_ms: track.and_then(|(_, t)| t.length_ms),
                }
            })
            .collect();
        Ok((job, segments, length))
    }

    fn plan(&self, st: &mut State, job: &Job) -> Result<Plan, JobError> {
        self.shared.plan_named(st, job, true)
    }

    fn plan_named(&self, st: &mut State, job: &Job, names: bool) -> Result<Plan, JobError> {
        self.shared.plan_named(st, job, names)
    }

    /// The Tags step: what Write Tags will write.
    pub fn tag_preview(&self, id: Id) -> Result<TagPreview, JobError> {
        let mut st = self.lock();
        let job = st.job(id)?;
        let plan = self.plan(&mut st, &job)?;
        let settings = st.store.settings().clone();
        let mut tracks = write::tag_sets(&plan)?;
        if settings.lyrics_lookup {
            let saved = lyrics::load(&st.root, id);
            let unreachable = st
                .work
                .get(&id)
                .and_then(|w| w.lyrics_retry_at)
                .is_some_and(|t| t > Instant::now());
            for (n, t) in tracks.iter_mut().enumerate() {
                let key = lyrics::query(&plan, n).key();
                let mut view = lyrics::view(lyrics::current(&saved, n, &key));
                if unreachable && view.kind == model::LyricsKind::Looking {
                    view.kind = model::LyricsKind::Unreachable;
                }
                t.lyrics = Some(view);
            }
        }
        let w = st.work(id);
        let release = release_of(&job, w);
        Ok(TagPreview {
            album: plan.album.clone(),
            subtitle: job.subtitle.clone(),
            folder: self.shown(&plan.folder),
            cover_url: release
                .filter(|_| job.manual.is_none())
                .filter(|r| r.has_front_cover != Some(false))
                .map(|r| format!("https://coverartarchive.org/release/{}/front-500", r.id)),
            cover_px: settings.cover_size.px(),
            tracks,
            split_points_to_check: job.split_points.iter().filter(|p| p.check).count() as u32,
            splits: plan.how == How::Split,
            in_place: plan.how == How::InPlace,
        })
    }

    /// Chooses a track's lyrics among the songs LRCLIB offered (§5.4): `song` is one of them, None is No lyrics.
    pub fn choose_lyrics(&self, id: Id, track: u32, song: Option<u64>) -> Result<(), JobError> {
        let mut st = self.lock();
        let job = st.job(id)?;
        let plan = self.plan(&mut st, &job)?;
        let n = track as usize;
        if n >= plan.files.len() {
            return Err(JobError::NotFound(format!("track {track}")));
        }
        let key = lyrics::query(&plan, n).key();
        let mut saved = lyrics::load(&st.root, id);
        let Some(crate::lyrics::LyricsState::Choose { songs, .. }) =
            lyrics::current(&saved, n, &key).cloned()
        else {
            return Err(invalid("this track has no lyrics to choose from"));
        };
        if song.is_some_and(|s| !songs.iter().any(|x| x.id == s)) {
            return Err(invalid("that song isn't one of the choices"));
        }
        let state = crate::lyrics::LyricsState::Choose {
            songs,
            chosen: song,
            no_lyrics: song.is_none(),
        };
        lyrics::set(&mut saved, n, key, state);
        lyrics::save(&st.root, id, &saved).map_err(|e| JobError::Io(e.to_string()))?;
        drop(st);
        self.changed(&[Event::Job(id)]);
        Ok(())
    }

    /// A folder as the screens show it: from the output folder's parent ("Music/…"), else in full.
    fn shown(&self, dir: &Path) -> String {
        dir.strip_prefix(&self.shared.cfg.output_base)
            .unwrap_or(dir)
            .display()
            .to_string()
    }

    /// Export Cue Sheet…: the .cue for a long file's job, its split points and matched titles.
    pub fn export_cue(&self, id: Id) -> Result<String, JobError> {
        {
            // A written job's sheet is the one kept with its History entry (its lookups may be gone).
            let st = self.lock();
            let done = st
                .job(id)
                .map_or(true, |j| matches!(j.state, JobState::Done { .. }));
            if let (true, Ok(record)) = (done, st.store.write_record(id)) {
                if let Some(cue) = record.cue {
                    return Ok(cue);
                }
            }
        }
        let parts = self.segments(id)?;
        let mut st = self.lock();
        let job = st.job(id)?;
        if job.kind != JobKind::SplitLongFile {
            return Err(invalid("only a long file has a cue sheet"));
        }
        let w = st.work(id);
        let release = release_of(&job, w);
        let year = release.and_then(|r| r.year).map(|y| y.to_string());
        let tracks: Vec<CueTrackIn> = parts
            .iter()
            .map(|p| CueTrackIn {
                start_ms: p.start_ms,
                title: p.title.clone(),
                performer: None,
            })
            .collect();
        let sheet = CueSheet::for_long_file(
            &job.files[0].name,
            release.map(|r| r.artist.as_str()),
            release.map(|r| r.title.as_str()),
            year.as_deref(),
            &tracks,
        );
        Ok(sheet.to_text())
    }

    /// Export Tracklist…: `MM:SS Artist – Title` lines (§9).
    pub fn export_tracklist(&self, id: Id) -> Result<String, JobError> {
        let mut st = self.lock();
        let job = st.job(id)?;
        let threshold = st.store.settings().match_threshold;
        let w = st.work(id);
        // Lookup can still describe a previous edit, or be paused indefinitely.
        let current;
        let (segments, matches) = if (job.hand_points
            || (job.kind == JobKind::SplitLongFile && w.segments.is_empty()))
            && !w
                .segments
                .iter()
                .map(|s| s.start_ms)
                .eq(std::iter::once(0).chain(job.split_points.iter().map(|p| p.at_ms)))
        {
            current = std::iter::once(0)
                .chain(job.split_points.iter().map(|p| p.at_ms))
                .map(|start_ms| Segment {
                    start_ms,
                    ..Segment::default()
                })
                .collect::<Vec<_>>();
            (current.as_slice(), &[][..])
        } else {
            (w.segments.as_slice(), w.matches.as_slice())
        };
        let entries = crate::identify::tracklist_for_job(
            segments,
            release_of(&job, w),
            matches,
            threshold,
            Some(&job),
        );
        Ok(crate::tracklist::render_tracks(&entries))
    }

    // ---------- the user's choices ----------

    /// Runs `f` on the job (which must be in one of the states `ok` allows), saves it and tells the screens.
    fn edit(
        &self,
        id: Id,
        ok: fn(&JobState) -> bool,
        f: impl FnOnce(&mut State, &mut Job) -> Result<(), JobError>,
    ) -> Result<(), JobError> {
        let mut st = self.lock();
        let mut job = st.job(id)?;
        if !ok(&job.state) {
            return Err(JobError::Invalid(format!(
                "a job that is {} can't be changed",
                job.state.name()
            )));
        }
        f(&mut st, &mut job)?;
        st.put(job)?;
        drop(st);
        self.changed(&[Event::Job(id), Event::Queue]);
        Ok(())
    }

    /// Sends the job back to the worker for `need`: Looking up when it waited for the user.
    fn redo(st: &mut State, job: &mut Job, need: Need) {
        st.ask(job.id, need);
        // The running stage's total counted the previous cuts.
        if let JobState::Fingerprinting { progress } = &mut job.state {
            *progress = Progress {
                done: 0,
                total: if job.kind == JobKind::SplitLongFile {
                    job.split_points.len() + 1
                } else {
                    job.files.len().max(1)
                } as u32,
            };
        }
        if matches!(
            job.state,
            JobState::NeedsYourPick { .. } | JobState::ReadyToWrite
        ) {
            go(job, JobState::LookingUp);
        }
    }

    fn not_writing(s: &JobState) -> bool {
        !matches!(s, JobState::Writing { .. } | JobState::Done { .. })
    }

    /// Use This Release (or one of its versions): the tracks are matched to it on the worker.
    pub fn use_release(&self, id: Id, release_id: &str) -> Result<(), JobError> {
        self.pick_release(id, release_id, false)
    }

    /// Pick the tags without replacing even automatically detected cuts.
    pub fn use_release_keep_splits(&self, id: Id, release_id: &str) -> Result<(), JobError> {
        self.pick_release(id, release_id, true)
    }

    fn pick_release(&self, id: Id, release_id: &str, keep_splits: bool) -> Result<(), JobError> {
        self.edit(id, Self::not_writing, |st, job| {
            job.album_timings &= keep_splits && job.release_id.as_deref() == Some(release_id);
            job.release_id = Some(release_id.to_string());
            let w = st.work(id);
            job.hand_points |= keep_splits;
            w.auto_picked = false;
            Self::redo(st, job, Need::Pick);
            Ok(())
        })
    }

    /// Replace the cuts and use the selected album in order. Validate before
    /// changing the job and save the cuts together with the choice for retries.
    pub fn use_album_timings(&self, id: Id, release_id: &str) -> Result<(), JobError> {
        self.edit(id, Self::not_writing, |st, job| {
            if job.kind != JobKind::SplitLongFile || job.cue_titles.is_some() || st.busy(id) {
                return Err(invalid(
                    "Album timings require an analysed long file without a cue sheet",
                ));
            }
            let threshold = st.store.settings().silence_threshold_db;
            let w = st.work(id);
            let analysis = w
                .analysis
                .as_ref()
                .ok_or_else(|| invalid("Wait for analysis to finish"))?;
            let release = w
                .identified
                .as_ref()
                .and_then(|f| f.releases.iter().find(|r| r.id == release_id))
                .ok_or_else(|| JobError::NotFound("Release".into()))?;
            let tracks = pipeline::album_tracks(release)?;
            let points =
                crate::split::album_points(analysis, &tracks, threshold).ok_or_else(|| {
                    invalid("Album lengths are incomplete or do not fit this recording")
                })?;
            job.split_points = points
                .into_iter()
                .map(|p| {
                    Ok(SplitPoint {
                        id: st.new_id()?,
                        at_ms: p.at_ms,
                        starts_side: p.starts_side,
                        gap_from_ms: None,
                        check: p.check,
                    })
                })
                .collect::<Result<_, JobError>>()?;
            // The album's lengths replace every cut, and with them the last track's typed End (§4).
            job.end_ms = None;
            job.album_timings = true;
            job.release_id = Some(release_id.to_owned());
            let w = st.work(id);
            job.hand_points = true;
            w.auto_picked = false;
            Self::redo(st, job, Need::Pick);
            Ok(())
        })
    }

    /// New hints (the Release step's Artist and Album): the candidates are scored again.
    pub fn set_hints(&self, id: Id, hints: Hints) -> Result<(), JobError> {
        self.edit(id, Self::not_writing, |st, job| {
            job.hints = hints;
            job.album_timings = false;
            job.release_id = None;
            let need = if st.work(job.id).identified.is_some() {
                Need::Score
            } else {
                Need::Lookup
            };
            Self::redo(st, job, need);
            Ok(())
        })
    }

    /// The Split step's split points, as the user left them. Moved or added points send the parts to be looked up
    /// again; only "checked" or Side B changes settle the job at once.
    pub fn set_split_points(&self, id: Id, points: Vec<SplitPoint>) -> Result<(), JobError> {
        self.change_points(id, points, None, None)
    }

    /// New cuts with the last track's end (§4): `None` lets it run to the recording's end.
    pub fn set_split_points_and_end(
        &self,
        id: Id,
        points: Vec<SplitPoint>,
        end_ms: Option<u64>,
    ) -> Result<(), JobError> {
        self.change_points(id, points, Some(end_ms), None)
    }

    /// Commit only if this is still the draft the editor opened.
    pub fn apply_manual_cuts(
        &self,
        id: Id,
        points: Vec<SplitPoint>,
        end_ms: Option<u64>,
        original: &[SplitPoint],
        length_ms: u64,
    ) -> Result<(), JobError> {
        self.change_points(id, points, Some(end_ms), Some((original, length_ms)))
    }

    /// `end`: the last track's new end (§4), or `None` to keep it.
    fn change_points(
        &self,
        id: Id,
        points: Vec<SplitPoint>,
        end: Option<Option<u64>>,
        draft: Option<(&[SplitPoint], u64)>,
    ) -> Result<(), JobError> {
        self.update_splits(id, points, end, draft, true, |job, points| {
            // Moving a cut keeps its identity. Detect Silence and Set Track Count
            // replace the cuts, even when they happen to find as many tracks.
            job.album_timings
                && points
                    .iter()
                    .map(|p| p.id)
                    .eq(job.split_points.iter().map(|p| p.id))
        })
    }

    /// Undo or redo a waveform edit. A different release may have been
    /// chosen since the edit, in which case only the cuts are restored.
    pub fn restore_splits(
        &self,
        id: Id,
        points: Vec<SplitPoint>,
        album_release_id: Option<&str>,
        manual: bool,
        end_ms: Option<u64>,
    ) -> Result<(), JobError> {
        self.update_splits(id, points, Some(end_ms), None, manual, |job, _| {
            job.cue_titles.is_none()
                && album_release_id.is_some()
                && job.release_id.as_deref() == album_release_id
        })
    }

    fn update_splits(
        &self,
        id: Id,
        points: Vec<SplitPoint>,
        end: Option<Option<u64>>,
        draft: Option<(&[SplitPoint], u64)>,
        manual: bool,
        ordered: impl FnOnce(&Job, &[SplitPoint]) -> bool,
    ) -> Result<(), JobError> {
        self.edit(id, Self::not_writing, |st, job| {
            if job.kind != JobKind::SplitLongFile {
                return Err(invalid("only a long file has split points"));
            }
            if let Some((original, length_ms)) = draft {
                if job.cue_titles.is_some()
                    || job.split_points != original
                    || st.work(id).analysis.as_ref().map(|a| a.length_ms()) != Some(length_ms)
                {
                    return Err(invalid("Cuts changed. Cancel and reopen Manual timing."));
                }
                if length_ms == 0
                    || points.len() >= 9999
                    || points.iter().any(|p| p.at_ms == 0 || p.at_ms >= length_ms)
                    || points.windows(2).any(|p| p[0].at_ms >= p[1].at_ms)
                {
                    return Err(invalid("Invalid track boundaries"));
                }
                let mut fitted = points.clone();
                let mut end_ms = end.flatten();
                fit_ends(&mut fitted, &mut end_ms, Some(length_ms));
                if fitted != points || end_ms != end.flatten() {
                    return Err(invalid("Invalid track end"));
                }
                if job.hand_points && job.split_points == points && job.end_ms == end_ms {
                    return Ok(());
                }
            }
            let mut points = points;
            points.sort_by_key(|p| p.at_ms);
            let mut end_ms = end.unwrap_or(job.end_ms);
            let length = st.work(id).analysis.as_ref().map(|a| a.length_ms());
            fit_ends(&mut points, &mut end_ms, length);
            let moved = !points
                .iter()
                .map(|p| (p.at_ms, p.gap_from_ms))
                .eq(job.split_points.iter().map(|p| (p.at_ms, p.gap_from_ms)))
                || end_ms != job.end_ms;
            job.end_ms = end_ms;
            let album_timings = ordered(job, &points);
            let order_changed = album_timings != job.album_timings;
            job.album_timings = album_timings;
            job.split_points = points;
            if moved {
                // A failed lookup may be followed by a new release pick or hints
                // before the retry. Keep candidates, never the old audio spans.
                let w = st.work(id);
                w.segments.clear();
                w.matches.clear();
            }
            // An in-flight automatic lookup can still return different cuts,
            // even when the editor confirmed the existing single track.
            let supersedes_auto = draft.is_some() && !job.hand_points && st.running == Some(id);
            job.hand_points = manual;
            if moved || order_changed || supersedes_auto {
                Self::redo(st, job, Need::Segments);
            } else if !st.busy(job.id) {
                let to = settled(job, st.work(job.id));
                go(job, to);
            }
            Ok(())
        })
    }

    /// Match to Track…: segment `segment` is `track` (an index into the release's tracks, every medium's in
    /// order), or Unmatched with `None`. A track matched elsewhere is taken from there.
    pub fn match_to_track(
        &self,
        id: Id,
        segment: usize,
        track: Option<usize>,
    ) -> Result<(), JobError> {
        self.edit(id, Self::not_writing, |st, job| {
            if st.busy(job.id) {
                return Err(invalid(
                    "the tracks are being looked up: match them once that's done",
                ));
            }
            let w = st.work(job.id);
            if segment >= w.matches.len() {
                return Err(JobError::NotFound(format!("track {}", segment + 1)));
            }
            if let Some(t) = track {
                for m in w.matches.iter_mut().filter(|m| m.track == Some(t)) {
                    *m = TrackMatch::NONE;
                }
            }
            job.album_timings = false;
            w.matches[segment] = match track {
                Some(t) => TrackMatch {
                    track: Some(t),
                    score: 100,
                    unmatched: false,
                },
                None => TrackMatch::NONE,
            };
            let to = settled(job, w);
            go(job, to);
            Ok(())
        })
    }

    /// Tracklist only (§9): a long file's job writes its tracklist and no tracks.
    pub fn set_tracklist_only(&self, id: Id, on: bool) -> Result<(), JobError> {
        self.edit(id, Self::not_writing, |st, job| {
            if job.kind != JobKind::SplitLongFile {
                return Err(invalid("only a long file has a tracklist"));
            }
            job.tracklist_only = on;
            if !st.busy(job.id) && st.work(job.id).identified.is_some() {
                let w = st.work(job.id);
                let to = settled(job, w);
                go(job, to);
            }
            Ok(())
        })
    }

    /// Move to Album… (§6): the file leaves its job for job `to`, or for a job of its own; both are looked up
    /// again. Gives the job the file is in now.
    pub fn move_to_album(&self, file_id: Id, to: Option<Id>) -> Result<Id, JobError> {
        let mut st = self.lock();
        let mut jobs = st.jobs().to_vec();
        let from = jobs
            .iter()
            .position(|j| j.kind == JobKind::TagTracks && j.files.iter().any(|f| f.id == file_id))
            .ok_or_else(|| JobError::NotFound(format!("file {file_id}")))?;
        let fits = |j: &Job| j.kind == JobKind::TagTracks && Self::not_writing(&j.state);
        if !fits(&jobs[from]) {
            return Err(invalid("the file's job is writing or done"));
        }
        if to == Some(jobs[from].id) {
            return Ok(jobs[from].id);
        }
        let at = jobs[from]
            .files
            .iter()
            .position(|f| f.id == file_id)
            .expect("found");
        // Everything that can fail comes before the first change.
        let to_at = match to {
            Some(t) => {
                let p = jobs
                    .iter()
                    .position(|j| j.id == t)
                    .ok_or_else(|| JobError::NotFound(format!("job {t}")))?;
                if !fits(&jobs[p]) {
                    return Err(invalid("that album's job is writing or done"));
                }
                Some(p)
            }
            None => None,
        };
        let new_id = match to_at {
            Some(_) => None,
            None => Some(st.new_id()?),
        };
        let file = jobs[from].files.remove(at);
        if at == 0 && !jobs[from].files.is_empty() && jobs[from].hints == file.hints {
            jobs[from].hints = jobs[from].files[0].hints.clone();
        }
        let from_id = jobs[from].id;
        let segment = {
            let w = st.work(from_id);
            (at < w.segments.len()).then(|| w.segments.remove(at))
        };
        let target = match (to_at, new_id) {
            (Some(p), _) => {
                jobs[p].files.push(file);
                p
            }
            (None, id) => {
                let id = id.expect("a new id");
                jobs.insert(
                    from + 1,
                    Job {
                        id,
                        title: file.name.clone(),
                        subtitle: String::new(),
                        hints: file.hints.clone(),
                        files: vec![file],
                        split_points: Vec::new(),
                        release_id: None,
                        state: JobState::Waiting,
                        paused: false,
                        ..jobs[from].clone()
                    },
                );
                from + 1
            }
        };
        let target_id = jobs[target].id;
        {
            let w = st.work(target_id);
            match segment {
                Some(s) if w.segments.len() + 1 == jobs[target].files.len() => w.segments.push(s),
                _ => w.segments.clear(),
            }
        }
        for i in [from, target] {
            let need = if st.work(jobs[i].id).segments.len() == jobs[i].files.len() {
                Need::Score
            } else {
                Need::Lookup
            };
            jobs[i].release_id = None;
            Self::redo(&mut st, &mut jobs[i], need);
        }
        if jobs[from].files.is_empty() {
            jobs.remove(from);
            st.work.remove(&from_id);
        }
        st.save(jobs)?;
        drop(st);
        self.changed(&[Event::Queue]);
        Ok(target_id)
    }

    // ---------- pause, resume, cancel ----------

    pub fn pause_all(&self) {
        self.lock().paused_all = true;
        self.changed(&[Event::Queue]);
    }

    pub fn resume_all(&self) {
        self.lock().paused_all = false;
        self.changed(&[Event::Queue]);
    }

    /// Pauses a job: it starts no new stage until resumed (one running ends first).
    pub fn pause_job(&self, id: Id) -> Result<(), JobError> {
        self.edit(
            id,
            |_| true,
            |_, job| {
                job.paused = true;
                Ok(())
            },
        )
    }

    pub fn resume_job(&self, id: Id) -> Result<(), JobError> {
        self.edit(
            id,
            |_| true,
            |_, job| {
                job.paused = false;
                Ok(())
            },
        )
    }

    /// Cancels a job (or clears a finished one): it leaves the queue, and a stage running for it is dropped.
    pub fn cancel_job(&self, id: Id) -> Result<(), JobError> {
        self.remove_job(id, false)
    }

    /// Before deleting an original, verify the completed job still has all its unchanged audio outputs.
    pub fn outputs_intact(&self, id: Id) -> bool {
        let (root, record) = {
            let st = self.lock();
            if !matches!(st.job(id).map(|job| job.state), Ok(JobState::Done { .. })) {
                return false;
            }
            let Ok(record) = st.store.write_record(id) else {
                return false;
            };
            (st.root.clone(), record)
        };
        self.write_cleanup_complete(id)
            && record.entry.undone_ms.is_none()
            && matches!(
                record.entry.what,
                Done::Split { .. } | Done::TaggedAsCopies { .. }
            )
            && outputs::intact(&root, id, &record.written)
    }

    /// Remove one queue entry. Keeping files leaves History usable. Deleting
    /// only applies to generated outputs and never changes in-place tags.
    pub fn remove_job(&self, id: Id, delete_outputs: bool) -> Result<(), JobError> {
        let mut st = self.lock();
        let job = st.job(id)?;
        if let JobState::Writing { .. } = job.state {
            return Err(invalid("a job that is writing can't be cancelled"));
        }
        if delete_outputs && matches!(job.state, JobState::Done { .. }) {
            let record = st.store.write_record(id)?;
            if record.entry.undone_ms.is_none()
                && !record.written.is_empty()
                && record.in_place.is_empty()
            {
                self.undo_locked(&mut st, id, &[])?;
            }
        }
        let jobs: Vec<Job> = st.jobs().iter().filter(|j| j.id != id).cloned().collect();
        st.save(jobs)?;
        st.work.remove(&id);
        lyrics::forget(&st.root, id);
        // Grouping may have moved files to another album before we acquired the queue lock.
        if !cfg!(target_os = "android") {
            for file in job.files {
                if !st
                    .jobs()
                    .iter()
                    .any(|j| j.files.iter().any(|f| f.id == file.id))
                {
                    self.forget_input(file.id);
                }
            }
        }
        drop(st);
        self.changed(&[Event::Queue, Event::History]);
        Ok(())
    }

    /// Run after recovery or after the last original-file choice. Save the
    /// queue first: a crash can leave an orphan commit, never an uncommitted
    /// write that recovery would roll back. Failed jobs stay available.
    pub fn forget_completed(&self) -> Result<(), JobError> {
        let mut st = self.lock();
        let (done, pending): (Vec<_>, Vec<_>) = st
            .jobs()
            .iter()
            .cloned()
            .partition(|job| matches!(job.state, JobState::Done { .. }));
        if !done.is_empty() {
            st.save(pending)?;
            for job in done {
                st.work.remove(&job.id);
                if !self.write_cleanup_complete(job.id) {
                    continue;
                }
                for file in job.files {
                    if !st
                        .jobs()
                        .iter()
                        .any(|j| j.files.iter().any(|f| f.id == file.id))
                    {
                        self.forget_input(file.id);
                    }
                }
            }
        }
        let commits = st.store.committed_history();
        let ids: std::collections::HashSet<_> = commits
            .iter()
            .map(|h| h.id)
            .filter(|&id| {
                !st.jobs().iter().any(|job| job.id == id) && self.write_cleanup_complete(id)
            })
            .collect();
        if !ids.is_empty() {
            // Persist removal of rollback instructions before forgetting the commit.
            #[cfg(unix)]
            for dir in [write::journal_dir(&st.root), st.root.join("outputs")] {
                match std::fs::File::open(dir).and_then(|d| d.sync_all()) {
                    Ok(()) => (),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                    Err(e) => return Err(JobError::Io(e.to_string())),
                }
            }
            outputs::keep_digests(
                &st.root,
                commits
                    .iter()
                    .filter(|h| {
                        ids.contains(&h.id)
                            && h.undone_ms.is_none()
                            && matches!(h.what, Done::Split { .. } | Done::TaggedAsCopies { .. })
                    })
                    .map(|h| h.id),
            )?;
            for &id in &ids {
                outputs::discard_proofs(&st.root, id)?;
            }
            let result = st.store.forget_commits(&ids);
            st.kept(result)?;
        }
        drop(st);
        self.changed(&[Event::Queue, Event::History]);
        Ok(())
    }

    /// Clears the finished jobs (Done, and Failed for good) from the queue.
    pub fn clear_finished(&self) -> Result<(), JobError> {
        let mut st = self.lock();
        let jobs: Vec<Job> = st
            .jobs()
            .iter()
            .filter(|j| !j.state.is_finished())
            .cloned()
            .collect();
        st.save(jobs)?;
        drop(st);
        self.changed(&[Event::Queue]);
        Ok(())
    }

    // ---------- writing ----------

    /// Split and Write Tags, Write Tags, or Tracklist only. With split points still marked it gives
    /// [`JobError::SplitPointsToCheck`] unless `split_anyway`. Runs here, the job showing Writing; a failure puts
    /// back what was written and says why.
    pub fn write(&self, id: Id, split_anyway: bool) -> Result<Written, JobError> {
        self.write_inner(id, split_anyway, false)
    }

    pub fn write_verified(&self, id: Id, split_anyway: bool) -> Result<Written, JobError> {
        self.write_inner(id, split_anyway, true)
    }

    fn write_inner(&self, id: Id, split_anyway: bool, verify: bool) -> Result<Written, JobError> {
        let (mut plan, cover, picked, settings, sources, prior_state, ask) = {
            let mut st = self.lock();
            let mut job = st.job(id)?;
            if !write::journal_gone(&st.root, id) {
                return Err(invalid(
                    "An interrupted write still needs recovery. Check the files before retrying.",
                ));
            }
            let ok = match &job.state {
                JobState::ReadyToWrite => true,
                JobState::NeedsYourPick { reason } => {
                    job.manual.is_some() || !matches!(reason, PickReason::Release { .. })
                }
                _ => false,
            };
            if !ok {
                return Err(JobError::Invalid(format!(
                    "a job that is {} can't be written",
                    job.state.name()
                )));
            }
            let to_check = job.split_points.iter().filter(|p| p.check).count() as u32;
            if to_check > 0 && !split_anyway && !job.tracklist_only {
                return Err(JobError::SplitPointsToCheck(to_check));
            }
            let mut plan = self.plan(&mut st, &job)?;
            if verify {
                let mut proofs = std::collections::HashMap::new();
                for file in &job.files {
                    let path = path_of(&file.uri);
                    let proof = outputs::load_input(&st.root, file.id, &path)?;
                    if proofs.insert(path, proof).is_some() && plan.how == How::InPlace {
                        return Err(invalid(
                            "The same recording appears twice. Write tagged copies instead.",
                        ));
                    }
                }
                if plan.how == How::InPlace {
                    outputs::remember_earlier(
                        &st.root,
                        id,
                        st.store
                            .committed_history()
                            .into_iter()
                            .filter(|h| h.undone_ms.is_none())
                            .map(|h| h.id),
                        &proofs,
                    )?;
                }
                plan.proofs = Some(proofs);
            }
            let settings = st.store.settings().clone();
            // Found and chosen lyrics go in the same write; a track still unsettled is asked below (§5.4).
            let mut ask = Vec::new();
            if settings.lyrics_lookup {
                let saved = lyrics::load(&st.root, id);
                for n in 0..plan.files.len() {
                    let q = lyrics::query(&plan, n);
                    match lyrics::current(&saved, n, &q.key()) {
                        Some(state) => {
                            plan.files[n].values.lyrics = state.words().map(str::to_owned)
                        }
                        None if !lyrics::has_own(&plan, n) => ask.push((n, q)),
                        None => {}
                    }
                }
            }
            let picked = match (&job.manual, plan.how) {
                (Some(draft), how) if how != How::Tracklist => {
                    Some(manual::cover(&st.root, id, draft)?)
                }
                _ => None,
            };
            let cover = job
                .release_id
                .as_ref()
                .filter(|_| plan.how != How::Tracklist && job.manual.is_none())
                .map(|release| {
                    let cached = st
                        .work(id)
                        .cover
                        .as_ref()
                        .filter(|(id, size, _)| id == release && *size == settings.cover_size)
                        .map(|(_, _, bytes)| bytes.clone());
                    (release.clone(), cached)
                });
            let prior_state = job.state.clone();
            job.state = JobState::Writing {
                progress: Progress {
                    done: 0,
                    total: plan.files.len().max(1) as u32,
                },
            };
            let sources = if plan.how == How::InPlace {
                Vec::new() // Undo checks the audio against the saved pre-edit tags.
            } else {
                job.files.iter().map(|f| path_of(&f.uri)).collect()
            };
            st.put(job)?;
            (plan, cover, picked, settings, sources, prior_state, ask)
        };
        self.changed(&[Event::Job(id), Event::Queue]);
        // Fetch missing or resized artwork outside the queue lock. As in lookup, a missing cover is optional.
        let cover = cover.and_then(|(release, cached)| {
            cached.or_else(|| {
                self.shared
                    .outside
                    .front_cover(&release, settings.cover_size)
                    .ok()
                    .flatten()
            })
        });
        let cover = picked.unwrap_or(cover);
        // Only a certain match is written without the user's choice; anything else leaves the track as it is.
        // Not while LRCLIB is known not to answer, and no more after the first outage: Write never waits on it.
        let waiting = self
            .lock()
            .work(id)
            .lyrics_retry_at
            .is_some_and(|t| t > Instant::now());
        for (n, q) in ask.into_iter().filter(|_| !waiting) {
            match self.shared.outside.lyrics(&q) {
                Ok(crate::lyrics::Outcome::Found(song)) => {
                    plan.files[n].values.lyrics = Some(song.plain).filter(|t| !t.trim().is_empty());
                }
                Err(e) if e.retries() => break,
                _ => {}
            }
        }
        let root = self.shared.cfg.root.clone();
        let result = outputs::remember_sources(&root, id, &sources)
            .map_err(|e| (write::Journal::default(), e))
            .and_then(|()| {
                write::execute(
                    &plan,
                    &settings,
                    cover.as_deref(),
                    &root,
                    &self.shared.cfg.output_base,
                    id,
                    &mut |done, total| {
                        let mut st = self.lock();
                        if let Ok(mut j) = st.job(id) {
                            j.state = JobState::Writing {
                                progress: Progress { done, total },
                            };
                            let _ = st.put(j);
                        }
                        drop(st);
                        self.shared.emit(&[Event::Job(id)]);
                    },
                )
            });
        // Kept with the History entry: the matched titles are gone after a restart.
        let cue = match plan.how {
            How::Split | How::Tracklist => self.export_cue(id).ok(),
            _ => None,
        };
        let mut st = self.lock();
        // The History entry is the last step: when it can't be saved, the write is put back like any failure.
        let result = match result {
            Ok(journal) => {
                let files = match plan.how {
                    How::Tracklist => 1,
                    _ => plan.files.len() as u32,
                };
                let what = match plan.how {
                    How::Split => Done::Split { tracks: files },
                    How::Copies => Done::TaggedAsCopies { tracks: files },
                    How::InPlace => Done::TaggedInPlace { tracks: files },
                    How::Tracklist => Done::TracklistOnly {
                        lines: plan
                            .tracklist
                            .as_ref()
                            .map_or(0, |(_, t)| t.lines().count() as u32),
                    },
                };
                // A tracklist Android refused in Music went to Documents: History names where it is.
                let folder = match (&plan.how, journal.written.last()) {
                    (How::Tracklist, Some(p)) => {
                        self.shown(Path::new(p).parent().unwrap_or(&plan.folder))
                    }
                    _ => self.shown(&plan.folder),
                };
                let record = HistoryRecord {
                    entry: HistoryEntry {
                        id,
                        title: plan.album.clone(),
                        artist: plan.artist.clone(),
                        what,
                        when_ms: now_ms(),
                        folder: folder.clone(),
                        undone_ms: None,
                    },
                    written: journal.written.clone(),
                    in_place: journal.in_place.clone(),
                    cue,
                };
                let r = st.store.add_history(record);
                match st.kept(r) {
                    Ok(()) => Ok((files, folder)),
                    Err(e) => Err((journal, e)),
                }
            }
            Err(x) => Err(x),
        };
        match result {
            Err((journal, e)) => {
                let back = write::undo_files(&root, id, &journal)
                    .and_then(|_| refresh_recovered_inputs(&st, id));
                if back.is_ok() {
                    write::drop_journal(&root, id);
                    outputs::forget(&root, id);
                    // A History entry saved before its save failed (a folder sync) points at nothing now.
                    if st.store.write_record(id).is_ok() {
                        let r = st.store.mark_undone(id, now_ms());
                        let _ = st.kept(r);
                    }
                }
                let mut j = st.job(id)?;
                j.state = if verify && back.is_ok() && write::journal_gone(&root, id) {
                    prior_state
                } else {
                    JobState::Failed {
                        cause: e.to_string(),
                        next_step: if back.is_ok() {
                            "Nothing was kept; fix the cause, then write again"
                        } else {
                            "Check the files before retrying. Some changes could not be undone."
                        }
                        .into(),
                        retries: false,
                    }
                };
                st.put(j)?;
                drop(st);
                self.changed(&[Event::Job(id), Event::Queue]);
                Err(e)
            }
            Ok((files, folder)) => {
                write::drop_journal(&root, id);
                lyrics::forget(&root, id);
                let mut j = st.job(id)?;
                j.state = JobState::Done {
                    folder: folder.clone(),
                };
                st.put(j)?;
                drop(st);
                self.changed(&[Event::Job(id), Event::Queue, Event::History]);
                Ok(Written {
                    history_id: id,
                    files,
                    folder,
                })
            }
        }
    }

    /// Tries a job that failed for good once more, from its lookups.
    pub fn retry(&self, id: Id) -> Result<(), JobError> {
        self.edit(
            id,
            |s| matches!(s, JobState::Failed { .. }),
            |st, job| {
                job.state = JobState::Waiting;
                st.ask(job.id, Need::Lookup);
                Ok(())
            },
        )
    }

    // ---------- History (§11) ----------

    pub fn history(&self) -> Vec<HistoryEntry> {
        self.lock().store.history()
    }

    /// Revoke History actions without removing jobs, changing audio, or losing recovery evidence.
    pub fn clear_history(&self, ids: &[Id]) -> Result<(), JobError> {
        let mut st = self.lock();
        let result = st.store.clear_history(ids);
        st.kept(result)?;
        drop(st);
        self.changed(&[Event::History]);
        Ok(())
    }

    /// History ▸ Undo: files tagged in place get their old tags back (refused, changing nothing, when one's audio
    /// changed since); split tracks, copies and the tracklist are permanently removed.
    pub fn undo(&self, history_id: Id) -> Result<(), JobError> {
        let mut st = self.lock();
        st.store.require_visible(history_id)?;
        self.undo_locked(&mut st, history_id, &[])?;
        drop(st);
        self.changed(&[Event::History, Event::Queue]);
        Ok(())
    }

    fn undo_locked(
        &self,
        st: &mut State,
        history_id: Id,
        inputs: &[outputs::Output],
    ) -> Result<(), JobError> {
        let r = st.store.write_record(history_id);
        let record = st.kept(r)?;
        if record.entry.undone_ms.is_some() {
            return Err(invalid("that was undone already"));
        }
        if !record.written.is_empty() && !record.in_place.is_empty() {
            return Err(invalid(
                "Cannot undo a mixed output and in-place history entry",
            ));
        }
        outputs::delete_checked(&st.root, history_id, &record.written, inputs)?;
        write::restore_tags(&st.root, history_id, &record.in_place)?;
        refresh_recovered_inputs(st, history_id)?;
        let r = st.store.mark_undone(history_id, now_ms());
        st.kept(r)?;
        outputs::forget(&st.root, history_id);
        Ok(())
    }

    /// Change Release on a finished job: its write is undone (generated files removed, old tags back) and the job
    /// opens again at the Release step under a new id, which is given.
    pub fn change_release(&self, history_id: Id) -> Result<Id, JobError> {
        let mut st = self.lock();
        st.store.require_visible(history_id)?;
        let mut job = st
            .job(history_id)
            .map_err(|_| JobError::NotFound("the job (cleared from the queue)".into()))?;
        if !matches!(job.state, JobState::Done { .. }) {
            return Err(invalid("only a finished job can change its release"));
        }
        // A user may have removed the originals after the write. A cached
        // lookup is no proof we can split or retag the files again.
        if job.files.is_empty()
            || job.files.iter().any(|file| {
                let path = path_of(&file.uri);
                !path.is_file() || crate::audio::probe_path(&path).is_err()
            })
        {
            return Err(invalid(
                "An original audio file is missing or unreadable. The written files were kept.",
            ));
        }
        // A readable recording at the same path can be an unrelated replacement.
        // Never undo the only surviving copy unless these are the inputs we wrote from.
        let record = st.store.write_record(history_id)?;
        let inputs = if !record.written.is_empty() {
            let paths: Vec<_> = job.files.iter().map(|f| path_of(&f.uri)).collect();
            outputs::same_sources(&st.root, history_id, &paths).ok_or_else(||invalid("An original audio file changed or cannot be verified. The written files were kept."))?
        } else {
            Vec::new()
        };
        // What can fail before the Undo comes first: the new id and the state it opens in.
        let new = st.new_id()?;
        let (candidates, known) = st.work.get(&history_id).map_or((0, false), |w| {
            let n = w.identified.as_ref().map(|f| f.candidates.len() as u32);
            (n.unwrap_or(0), n.is_some())
        });
        job.id = new;
        job.state
            .go_to(JobState::NeedsYourPick {
                reason: PickReason::Release { candidates },
            })
            .map_err(|e| JobError::Invalid(e.to_string()))?;
        if !known {
            go(&mut job, JobState::LookingUp);
        }
        self.undo_locked(&mut st, history_id, &inputs)?;
        let work = st.work.remove(&history_id).unwrap_or_default();
        st.work.insert(new, work);
        if !known {
            st.ask(new, Need::Lookup);
        }
        let jobs: Vec<Job> = st
            .jobs()
            .iter()
            .map(|j| {
                if j.id == history_id {
                    job.clone()
                } else {
                    j.clone()
                }
            })
            .collect();
        st.save(jobs)?;
        drop(st);
        self.changed(&[Event::Queue, Event::History]);
        Ok(new)
    }

    // ---------- the app's data ----------

    /// Never offer to remove originals while stale rollback instructions
    /// remain, or when their absence cannot be verified.
    pub fn write_cleanup_complete(&self, id: Id) -> bool {
        let root = &self.shared.cfg.root;
        write::journal_gone(root, id) && publication::marker_gone(root, id)
    }

    /// Back Up…: the app's data into a file (R15's store), written atomically.
    pub fn back_up_to(&self, path: &Path) -> Result<(), JobError> {
        Ok(self.lock().store.back_up_to(path)?)
    }

    /// The answer cache's folder (R05's `NetConfig::cache_dir`; Settings ▸ Clear Cache…).
    pub fn cache_dir(&self) -> PathBuf {
        self.lock().store.cache_dir()
    }

    // ---------- settings ----------

    pub fn settings(&self) -> Settings {
        self.lock().store.settings().clone()
    }

    pub fn set_settings(&self, settings: Settings) -> Result<(), JobError> {
        let mut st = self.lock();
        let r = st.store.set_settings(settings);
        st.kept(r)?;
        drop(st);
        self.changed(&[Event::Settings]);
        Ok(())
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        self.stop();
    }
}
