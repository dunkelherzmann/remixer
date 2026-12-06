//! The app's FFI contract (R02): the one `Backend` the Android screens call, and the data it hands them.
//!
//! The model's types live in hrx-core (`hrx_core::model`); they cross to Kotlin as they are, declared here with
//! `uniffi::remote` (the compiler checks each field list against the core's). The views below (`QueueView`,
//! `SplitView`…) are what one screen shows at once. Two backends implement it: `fake_backend()` (fake.rs, the
//! mockups' sample data, for screen work) and the real one on hrx-core (real.rs, R20).
//!
//! Kotlin watches for changes with a `Listener`: the backend calls `changed` after anything a screen shows has
//! changed, from any thread; the screen then reads the view again.

use std::sync::Arc;

use hrx_core::model::{
    AddWay, AddedItem, AddedWhat, AudioFile, Candidate, CoverSize, Done, FileKind, Guess,
    HintSource, Hints, HistoryEntry, Id3Version, Job, JobKind, JobState, Language, MediaHint,
    PickReason, Progress, QueueSection, Release, Segment, Settings, SplitPoint, Step, TagChange,
    TagPreview, TagSet, Track, TrashItem, TrashedBy, Version,
};

// ---------------------------------------------------------------------------------------------------------------
// The model, as hrx-core declares it (core/src/model)

#[uniffi::remote(Enum)]
pub enum AddWay {
    SplitLongFile,
    TagTracks,
    Batch,
}

#[uniffi::remote(Enum)]
pub enum FileKind {
    LongFile,
    Track,
}

#[uniffi::remote(Record)]
pub struct AudioFile {
    pub id: u64,
    pub uri: String,
    pub name: String,
    pub kind: FileKind,
    pub length_ms: u64,
    pub hints: Hints,
}

#[uniffi::remote(Record)]
pub struct AddedItem {
    pub id: u64,
    pub way: AddWay,
    pub label: String,
    pub what: AddedWhat,
    pub length_ms: u64,
    pub hints: Hints,
    pub files: Vec<AudioFile>,
}

#[uniffi::remote(Enum)]
pub enum AddedWhat {
    LongFile,
    Sides {
        count: u32,
    },
    Tracks {
        count: u32,
    },
    Batch {
        tracks: u32,
        long_files: u32,
        folders: u32,
    },
}

#[uniffi::remote(Enum)]
pub enum HintSource {
    Tags,
    FileName,
    FolderName,
    None,
}

#[uniffi::remote(Record)]
pub struct Guess {
    pub text: String,
    pub confidence: u8,
}

#[uniffi::remote(Enum)]
pub enum MediaHint {
    Vinyl,
    Cd,
    Cassette,
    Digital,
}

#[uniffi::remote(Record)]
pub struct Hints {
    pub artist: Option<Guess>,
    pub album: Option<Guess>,
    pub year: Option<u16>,
    pub media: Option<MediaHint>,
    pub side: Option<String>,
    pub artists_in_batch: Vec<String>,
    pub source: Option<HintSource>,
}

#[uniffi::remote(Record)]
pub struct Job {
    pub id: u64,
    pub kind: JobKind,
    pub title: String,
    pub subtitle: String,
    pub files: Vec<AudioFile>,
    pub hints: Hints,
    pub state: JobState,
    pub paused: bool,
    pub split_points: Vec<SplitPoint>,
    pub release_id: Option<String>,
    pub tracklist_only: bool,
    pub added_ms: u64,
}

#[uniffi::remote(Enum)]
pub enum JobKind {
    SplitLongFile,
    TagTracks,
}

#[uniffi::remote(Enum)]
pub enum Step {
    Split,
    Release,
    Tags,
}

#[uniffi::remote(Record)]
pub struct Progress {
    pub done: u32,
    pub total: u32,
}

#[uniffi::remote(Enum)]
pub enum PickReason {
    Release { candidates: u32 },
    SplitPoints { to_check: u32 },
    Unmatched { tracks: u32 },
}

#[uniffi::remote(Enum)]
pub enum JobState {
    Waiting,
    Fingerprinting {
        progress: Progress,
    },
    LookingUp,
    NeedsYourPick {
        reason: PickReason,
    },
    ReadyToWrite,
    Writing {
        progress: Progress,
    },
    Done {
        folder: String,
    },
    Failed {
        cause: String,
        next_step: String,
        retries: bool,
    },
}

#[uniffi::remote(Enum)]
pub enum QueueSection {
    WaitingForYou,
    Running,
    Next,
    Done,
}

#[uniffi::remote(Record)]
pub struct SplitPoint {
    pub id: u64,
    pub at_ms: u64,
    pub check: bool,
    pub starts_side: bool,
}

#[uniffi::remote(Record)]
pub struct Segment {
    pub number: String,
    pub title: String,
    pub start_ms: u64,
    pub length_ms: u64,
    pub release_length_ms: Option<u64>,
}

#[uniffi::remote(Record)]
pub struct Release {
    pub id: String,
    pub release_group_id: String,
    pub title: String,
    pub artist: String,
    pub year: Option<u16>,
    pub date: Option<String>,
    pub country: Option<String>,
    pub label: Option<String>,
    pub catalog_number: Option<String>,
    pub barcode: Option<String>,
    pub media: String,
    pub tracks: Vec<Track>,
    pub cover_url: Option<String>,
}

#[uniffi::remote(Record)]
pub struct Track {
    pub id: String,
    pub recording_id: String,
    pub number: String,
    pub title: String,
    pub artist: String,
    pub length_ms: u64,
    pub disc: u32,
}

#[uniffi::remote(Record)]
pub struct Candidate {
    pub release: Release,
    pub score: u8,
    pub versions: Vec<Version>,
}

#[uniffi::remote(Record)]
pub struct Version {
    pub release_id: String,
    pub country: Option<String>,
    pub year: Option<u16>,
    pub label: Option<String>,
    pub catalog_number: Option<String>,
    pub barcode: Option<String>,
    pub media: String,
}

#[uniffi::remote(Record)]
pub struct TagChange {
    pub field: String,
    pub old: Option<String>,
    pub new: Option<String>,
}

#[uniffi::remote(Record)]
pub struct TagSet {
    pub number: String,
    pub title: String,
    pub length_ms: u64,
    pub file_name: String,
    pub unmatched: bool,
    pub changes: Vec<TagChange>,
}

#[uniffi::remote(Record)]
pub struct TagPreview {
    pub album: String,
    pub subtitle: String,
    pub folder: String,
    pub cover_url: Option<String>,
    pub cover_px: Option<u32>,
    pub tracks: Vec<TagSet>,
    pub split_points_to_check: u32,
    pub splits: bool,
    pub in_place: bool,
}

#[uniffi::remote(Record)]
pub struct HistoryEntry {
    pub id: u64,
    pub title: String,
    pub artist: String,
    pub what: Done,
    pub when_ms: u64,
    pub folder: String,
    pub undone_ms: Option<u64>,
}

#[uniffi::remote(Enum)]
pub enum Done {
    Split { tracks: u32 },
    TaggedAsCopies { tracks: u32 },
    TaggedInPlace { tracks: u32 },
    TracklistOnly { lines: u32 },
}

#[uniffi::remote(Record)]
pub struct TrashItem {
    pub id: u64,
    pub title: String,
    pub files: u32,
    pub bytes: u64,
    pub folder: String,
    pub why: TrashedBy,
    pub when_ms: u64,
}

#[uniffi::remote(Enum)]
pub enum TrashedBy {
    Undo { history_id: u64 },
    Deleted,
}

#[uniffi::remote(Enum)]
pub enum Language {
    FollowPhone,
    English,
    Spanish,
}

#[uniffi::remote(Enum)]
pub enum Id3Version {
    V24,
    V23,
}

#[uniffi::remote(Enum)]
pub enum CoverSize {
    Px250,
    Px500,
    Px1200,
    Original,
}

#[uniffi::remote(Record)]
pub struct Settings {
    pub language: Language,
    pub output_folder: String,
    pub file_naming: String,
    pub tag_in_place: bool,
    pub id3_version: Id3Version,
    pub cover_size: CoverSize,
    pub save_cover_jpg: bool,
    pub trim_silence: bool,
    pub padding_ms: u32,
    pub silence_threshold_db: i16,
    pub min_silence_ms: u32,
    pub auto_best_match: bool,
    pub best_match_level: u8,
    pub best_match_lead: u8,
    pub match_threshold: u8,
    pub click_removal: bool,
    pub acoustid_api_key: Option<String>,
    pub wifi_only: bool,
}

/// The settings a fresh install starts with (spec §12).
#[uniffi::export]
pub fn default_settings() -> Settings {
    Settings::default()
}

/// The steps a job's screen shows: Split, Release, Tags for a long file; Release, Tags for tracks.
#[uniffi::export]
pub fn job_steps(kind: JobKind) -> Vec<Step> {
    kind.steps()
}

/// Whether a job in this state waits for the user (the Queue's badge counts these).
#[uniffi::export]
pub fn waits_for_user(state: &JobState) -> bool {
    state.waits_for_user()
}

/// The Queue section a job in this state shows under.
#[uniffi::export]
pub fn queue_section(state: &JobState) -> QueueSection {
    state.section()
}

// ---------------------------------------------------------------------------------------------------------------
// What one screen shows at once

/// The Queue screen (§10.5): its sections in order, each with its jobs.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct QueueView {
    pub groups: Vec<QueueGroup>,
    /// Jobs that wait for the user: the bottom bar's badge and the notification.
    pub waiting_for_you: u32,
    /// Pause All is on: the top bar shows Resume All.
    pub paused: bool,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct QueueGroup {
    pub section: QueueSection,
    pub jobs: Vec<JobCard>,
}

/// A job's card on the Queue screen.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct JobCard {
    pub id: u64,
    pub kind: JobKind,
    pub title: String,
    pub subtitle: String,
    pub state: JobState,
    pub paused: bool,
    pub cover_url: Option<String>,
}

/// The Split step (§4): the file's length, its split points and the tracks between them.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SplitView {
    pub length_ms: u64,
    pub points: Vec<SplitPoint>,
    pub segments: Vec<Segment>,
    pub can_undo: bool,
    pub can_redo: bool,
}

/// Waveform peaks of a span of a long file: `peaks[i]` (0–255) is the loudest sample of bucket i.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Waveform {
    pub from_ms: u64,
    pub to_ms: u64,
    pub peaks: Vec<u8>,
}

/// The Release step (§10.3).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct CandidatesView {
    /// The tags from the file name, editable ("Artist", "Album").
    pub hints: Hints,
    /// Best first.
    pub candidates: Vec<Candidate>,
    /// The release in use (picked by the user, or the best match used automatically).
    pub picked_release_id: Option<String>,
    /// True when the best match was used automatically: the screen shows it as one big answer.
    pub auto_picked: bool,
}

/// One row of Compare Lengths: the release's track beside the file's segment.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct LengthPair {
    pub number: String,
    pub title: String,
    pub release_ms: Option<u64>,
    pub file_ms: Option<u64>,
}

/// What Write Tags (or Split and Write Tags) did.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct WriteOutcome {
    pub history_id: u64,
    pub files: u32,
    /// "Music/Fleetwood Mac/Rumours (1977)".
    pub folder: String,
}

/// What changed, so a screen reads its view again.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum Change {
    Added,
    Queue,
    Job { id: u64 },
    History,
    Trash,
    Settings,
}

/// Watches the backend. Called from any thread; keep it short (post to the main thread).
#[uniffi::export(with_foreign)]
pub trait Listener: Send + Sync {
    fn changed(&self, change: Change);
}

/// Why a call failed: each says the cause, so the screen's message can name it and the next step.
/// No field is called `message`: in Kotlin it would clash with `Exception.message` and the bindings wouldn't compile.
#[derive(Clone, Debug, PartialEq, thiserror::Error, uniffi::Error)]
pub enum BackendError {
    /// The job, item or entry is gone (cancelled, emptied, undone).
    #[error("{what} not found")]
    NotFound { what: String },
    /// The call doesn't fit the job's state or its values are out of range.
    #[error("{reason}")]
    Invalid { reason: String },
    /// Split and Write Tags while split points are still marked: the screen asks "Split anyway?".
    #[error("{count} split points not checked")]
    SplitPointsToCheck { count: u32 },
    /// Reading or writing a file failed.
    #[error("{reason}")]
    Io { reason: String },
}

// ---------------------------------------------------------------------------------------------------------------
// The backend

/// Everything the Android screens ask of the core. Ids come from the views; a stale id gives `NotFound`.
#[uniffi::export]
pub trait Backend: Send + Sync {
    /// Starts telling `listener` about changes (one listener; a new one replaces the old, None stops).
    fn set_listener(&self, listener: Option<Arc<dyn Listener>>);

    // Import (§1, §2, §10.1)
    /// Adds files (content URIs) one of the three ways; returns the Import rows they made.
    fn add(&self, uris: Vec<String>, way: AddWay) -> Result<Vec<AddedItem>, BackendError>;
    fn added(&self) -> Vec<AddedItem>;
    fn remove_added(&self, id: u64) -> Result<(), BackendError>;
    fn clear_added(&self);
    /// Start: every added item becomes a job (or several, for a batch); returns their ids.
    fn start(&self) -> Result<Vec<u64>, BackendError>;

    // Queue (§8, §10.5)
    fn queue(&self) -> QueueView;
    fn job(&self, id: u64) -> Result<Job, BackendError>;
    fn pause_all(&self);
    fn resume_all(&self);
    fn pause_job(&self, id: u64) -> Result<(), BackendError>;
    fn resume_job(&self, id: u64) -> Result<(), BackendError>;
    /// Cancel Job…: removes the job; nothing it would have written is written.
    fn cancel_job(&self, id: u64) -> Result<(), BackendError>;
    /// Move to Album…: moves a file to another job of tracks, or to a job of its own (`to_job` None).
    fn move_to_album(&self, file_id: u64, to_job: Option<u64>) -> Result<u64, BackendError>;

    // Split (§3, §4)
    fn split(&self, job_id: u64) -> Result<SplitView, BackendError>;
    /// Peaks of `from_ms`..`to_ms` in `buckets` buckets: the overview (the whole file) and the zoomed strip.
    fn waveform(
        &self,
        job_id: u64,
        from_ms: u64,
        to_ms: u64,
        buckets: u32,
    ) -> Result<Waveform, BackendError>;
    fn add_split_point(&self, job_id: u64, at_ms: u64) -> Result<SplitView, BackendError>;
    fn remove_split_point(&self, job_id: u64, point_id: u64) -> Result<SplitView, BackendError>;
    /// Drag, −0.1 s / +0.1 s: moves a split point; moving it by hand marks it checked.
    fn move_split_point(
        &self,
        job_id: u64,
        point_id: u64,
        at_ms: u64,
    ) -> Result<SplitView, BackendError>;
    /// Snap to Silence: to the quietest point within 10 s.
    fn snap_to_silence(&self, job_id: u64, point_id: u64) -> Result<SplitView, BackendError>;
    /// Side B Starts Here (on), or back to a plain split point (off).
    fn set_side_start(
        &self,
        job_id: u64,
        point_id: u64,
        on: bool,
    ) -> Result<SplitView, BackendError>;
    /// Keeps a marked split point where it is and clears its mark.
    fn mark_checked(&self, job_id: u64, point_id: u64) -> Result<SplitView, BackendError>;
    /// Detect Silence… with its threshold and minimum duration (§3.1, point 3).
    fn detect_silence(
        &self,
        job_id: u64,
        threshold_db: i16,
        min_silence_ms: u32,
    ) -> Result<SplitView, BackendError>;
    /// The number of tracks, when the user knows it (§3.1, point 4).
    fn set_track_count(&self, job_id: u64, count: u32) -> Result<SplitView, BackendError>;
    fn undo_split(&self, job_id: u64) -> Result<SplitView, BackendError>;
    fn redo_split(&self, job_id: u64) -> Result<SplitView, BackendError>;
    /// "Tracklist only" (§9).
    fn set_tracklist_only(&self, job_id: u64, on: bool) -> Result<(), BackendError>;

    // Release (§5.3, §10.3)
    fn candidates(&self, job_id: u64) -> Result<CandidatesView, BackendError>;
    /// Corrects the tags from the file name and searches again.
    fn set_hints(
        &self,
        job_id: u64,
        artist: Option<String>,
        album: Option<String>,
    ) -> Result<CandidatesView, BackendError>;
    fn compare_lengths(
        &self,
        job_id: u64,
        release_id: String,
    ) -> Result<Vec<LengthPair>, BackendError>;
    /// Use This Release (a candidate or one of its versions).
    fn use_release(&self, job_id: u64, release_id: String) -> Result<(), BackendError>;

    // Tags (§7, §10.4)
    fn tag_preview(&self, job_id: u64) -> Result<TagPreview, BackendError>;
    /// Match to Track…: the release's track (its number) for the file at `index` in the preview, or None for Leave
    /// Unmatched.
    fn match_to_track(
        &self,
        job_id: u64,
        index: u32,
        track_number: Option<String>,
    ) -> Result<TagPreview, BackendError>;
    /// Write Tags, or Split and Write Tags. With split points still marked it gives `SplitPointsToCheck` unless
    /// `split_anyway` (the answer to "Split anyway?").
    fn write(&self, job_id: u64, split_anyway: bool) -> Result<WriteOutcome, BackendError>;
    /// Export Cue Sheet…: the .cue's text for the long file.
    fn export_cue(&self, job_id: u64) -> Result<String, BackendError>;
    /// Export Tracklist…: `MM:SS Artist – Title` lines (§9).
    fn export_tracklist(&self, job_id: u64) -> Result<String, BackendError>;

    // History and Trash (§11)
    fn history(&self) -> Vec<HistoryEntry>;
    /// Undo: copies and split tracks go to the Trash; files tagged in place get their old tags back.
    fn undo(&self, history_id: u64) -> Result<(), BackendError>;
    /// Change Release on a finished job: opens it again at the Release step; returns its job id.
    fn change_release(&self, history_id: u64) -> Result<u64, BackendError>;
    fn trash(&self) -> Vec<TrashItem>;
    fn restore(&self, ids: Vec<u64>) -> Result<(), BackendError>;
    fn delete_forever(&self, ids: Vec<u64>) -> Result<(), BackendError>;
    fn empty_trash(&self);

    // Settings and the app's data (§12)
    fn settings(&self) -> Settings;
    /// Saves them after checking every value (an out-of-range value is `Invalid`, naming the setting).
    fn set_settings(&self, settings: Settings) -> Result<(), BackendError>;
    fn cache_bytes(&self) -> u64;
    fn clear_cache(&self);
    /// Back Up…: writes the app's data to `uri` (a file the Share sheet or Files gave).
    fn back_up(&self, uri: String) -> Result<(), BackendError>;
    /// Restore from Backup…: replaces the app's data with the backup's.
    fn restore_backup(&self, uri: String) -> Result<(), BackendError>;
}

/// The backend with the mockups' sample data, for building and showing screens before the core is real.
#[uniffi::export]
pub fn fake_backend() -> Arc<dyn Backend> {
    Arc::new(crate::fake::Fake::new())
}
