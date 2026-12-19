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
    HintSource, Hints, HistoryEntry, Id3Version, Job, JobKind, JobState, Language, LyricsChoice,
    LyricsKind, LyricsView, MediaHint, PickReason, Progress, QueueSection, Release, Segment,
    Settings, SplitPoint, Step, TagChange, TagPreview, TagSet, Track, Version,
};
use hrx_core::model::{
    CoverEdit, CoverFacts, CurrentTags, FieldEdit, IdsEdit, ManualDraft, ManualRow, ManualSong,
    ManualValues, RowSource, SharedFields,
};
use hrx_core::musicbrainz::cover::CoverImage;
use hrx_core::musicbrainz::pairing::{
    self, DraftField, ImportFields, Imported, LocalTrack, PairReason, Pairing, Replaced, TrackRef,
};
use hrx_core::musicbrainz::search::{Appearance, Edition, Page, Query, Searches, Song, Ticket};
use hrx_core::musicbrainz::{self as mb, MusicBrainzError};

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
    pub cue_titles: Option<std::collections::HashMap<u64, String>>,
    #[uniffi(default = false)]
    pub album_timings: bool,
    #[uniffi(default = false)]
    pub hand_points: bool,
    #[uniffi(default = None)]
    pub manual: Option<ManualDraft>,
    /// Set end times (§4): the last track's end. Last, so positional Kotlin calls keep working.
    #[uniffi(default = None)]
    pub end_ms: Option<u64>,
}

#[uniffi::remote(Enum)]
pub enum FieldEdit {
    Keep,
    Set(String),
    Remove,
}

#[uniffi::remote(Record)]
pub struct SharedFields {
    pub album: FieldEdit,
    pub album_artist: FieldEdit,
    pub artist: FieldEdit,
    pub date: FieldEdit,
    pub genre: FieldEdit,
    pub disc: FieldEdit,
    pub disc_total: FieldEdit,
    pub track_total: FieldEdit,
}

#[uniffi::remote(Enum)]
pub enum RowSource {
    File(u64),
    Segment(u64),
}

#[uniffi::remote(Record)]
pub struct ManualRow {
    pub source: RowSource,
    pub title: FieldEdit,
    pub track: FieldEdit,
    pub artist: FieldEdit,
    pub disc: FieldEdit,
}

#[uniffi::remote(Enum)]
pub enum CoverEdit {
    Keep,
    Picked,
    Remove,
}

#[uniffi::remote(Enum)]
pub enum IdsEdit {
    Keep,
    Remove,
}

#[uniffi::remote(Record)]
pub struct ManualDraft {
    pub selection: Vec<u64>,
    pub shared: SharedFields,
    pub rows: Vec<ManualRow>,
    pub cover: CoverEdit,
    pub ids: IdsEdit,
}

#[uniffi::remote(Record)]
pub struct CoverFacts {
    pub format: String,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
}

#[uniffi::remote(Record)]
pub struct CurrentTags {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub date: Option<String>,
    pub genre: Option<String>,
    pub track: Option<u32>,
    pub track_total: Option<u32>,
    pub disc: Option<u32>,
    pub disc_total: Option<u32>,
}

#[uniffi::remote(Record)]
pub struct ManualSong {
    pub source: RowSource,
    pub file_id: u64,
    pub file_name: String,
    pub length_ms: u64,
    pub tags: CurrentTags,
    pub suggested_title: Option<String>,
    pub cover: Option<CoverFacts>,
}

#[uniffi::remote(Record)]
pub struct ManualValues {
    pub songs: Vec<ManualSong>,
    pub picked_cover: Option<CoverFacts>,
}

#[uniffi::remote(Record)]
pub struct Query {
    pub artist: String,
    pub album: String,
    pub song: String,
    pub barcode: String,
    pub link: String,
}

#[uniffi::remote(Record)]
pub struct Page {
    pub editions: Vec<Edition>,
    pub songs: Vec<Song>,
    pub total: u32,
    pub offset: u32,
}

#[uniffi::remote(Record)]
pub struct Edition {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub year: Option<u16>,
    pub date: Option<String>,
    pub country: Option<String>,
    pub format: Option<String>,
    pub label: Option<String>,
    pub catalog_number: Option<String>,
    pub barcode: Option<String>,
    pub discs: u32,
    pub tracks: u32,
    pub status: Option<String>,
    pub kind: Option<String>,
    pub release_group_id: String,
    pub score: Option<u8>,
}

#[uniffi::remote(Record)]
pub struct Song {
    pub recording_id: String,
    pub title: String,
    pub artist: String,
    pub length_ms: Option<u64>,
    pub score: Option<u8>,
    pub appearances: Vec<Appearance>,
}

#[uniffi::remote(Record)]
pub struct Appearance {
    pub release_id: String,
    pub release_title: String,
    pub year: Option<u16>,
    pub country: Option<String>,
    pub format: Option<String>,
    pub disc: u32,
    pub discs: u32,
    pub track: u32,
    pub number: String,
    pub tracks_on_disc: u32,
    pub track_id: String,
    pub title: String,
    pub length_ms: Option<u64>,
    pub kind: Option<String>,
}

#[uniffi::remote(Record)]
pub struct TrackRef {
    pub disc: u32,
    pub position: u32,
    pub id: String,
}

#[uniffi::remote(Enum)]
pub enum PairReason {
    Existing,
    Number,
    Length,
    Title,
    Chosen,
    Unmatched,
}

#[uniffi::remote(Record)]
pub struct ImportFields {
    pub album: bool,
    pub album_artist: bool,
    pub date: bool,
    pub genre: bool,
    pub discs: bool,
    pub track_total: bool,
    pub titles: bool,
    pub numbers: bool,
    pub artists: bool,
}

#[uniffi::remote(Enum)]
pub enum DraftField {
    Album,
    AlbumArtist,
    Artist,
    Date,
    Genre,
    Disc,
    DiscTotal,
    TrackTotal,
    Title,
    Track,
}

#[uniffi::remote(Record)]
pub struct Replaced {
    pub row: Option<RowSource>,
    pub field: DraftField,
    pub typed: Option<String>,
    pub imported: String,
}

#[uniffi::remote(Record)]
pub struct Imported {
    pub draft: ManualDraft,
    pub replaced: Vec<Replaced>,
}

#[uniffi::remote(Record)]
pub struct CoverImage {
    pub id: String,
    pub front: bool,
    pub types: Vec<String>,
    pub comment: Option<String>,
    pub extension: Option<String>,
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
    #[uniffi(default = None)]
    pub gap_from_ms: Option<u64>,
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
    #[uniffi(default = false)]
    pub stale_ids: bool,
    /// LRCLIB's lyrics for the track (§5.4); None while Look up lyrics is off.
    #[uniffi(default = None)]
    pub lyrics: Option<LyricsView>,
}

#[uniffi::remote(Enum)]
pub enum LyricsKind {
    Looking,
    Kept,
    Found,
    Choose,
    Chosen,
    NoLyrics,
    Instrumental,
    NotFound,
    Unreachable,
}

#[uniffi::remote(Record)]
pub struct LyricsChoice {
    pub id: u64,
    pub artist: String,
    pub title: String,
    pub album: Option<String>,
    pub duration_s: u32,
    pub preview: String,
}

#[uniffi::remote(Record)]
pub struct LyricsView {
    pub kind: LyricsKind,
    pub songs: Vec<LyricsChoice>,
    pub chosen: Option<u64>,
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
    pub lyrics_lookup: bool,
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
    /// Set end times (§4): the last track's end, before `length_ms`.
    #[uniffi(default = None)]
    pub end_ms: Option<u64>,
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

/// Search MusicBrainz in Edit Tags: the edition the user selected, its discs and tracks, and the suggested pairing of
/// the job's files with its tracks.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct EditionView {
    pub edition: Edition,
    pub discs: Vec<EditionDisc>,
    /// Most voted first; an import takes the first.
    pub genres: Vec<String>,
    pub pairing: TrackPairing,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct EditionDisc {
    /// 1 for the first.
    pub position: u32,
    pub format: Option<String>,
    pub title: Option<String>,
    pub tracks: Vec<EditionTrack>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct EditionTrack {
    pub id: String,
    pub recording_id: String,
    /// Its place on the disc, 1 for the first.
    pub position: u32,
    /// As the edition prints it: "A1", "7".
    pub number: String,
    pub title: String,
    pub artist: String,
    pub length_ms: Option<u64>,
}

/// One pair per file or part, in the job's order, and the edition's tracks no file took.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TrackPairing {
    pub pairs: Vec<TrackPair>,
    pub unused: Vec<TrackRef>,
}

/// A file or part and the edition's track it is paired with (`track` None: left unmatched).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TrackPair {
    pub source: RowSource,
    pub track: Option<TrackRef>,
    pub reason: PairReason,
    /// The track's length minus the file's, when both are known.
    pub length_gap_ms: Option<i64>,
    /// The lengths differ by more than 3 s: worth a look before importing.
    pub questionable: bool,
}

/// What changed, so a screen reads its view again.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum Change {
    Added,
    Queue,
    Job { id: u64 },
    History,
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
    /// The call doesn't fit the job's state or its values are out of range. `code` names which, so a screen can say
    /// it in the phone's language; `reason` is the same in English (the desktop shows it, and a screen falls back to it
    /// for `InvalidCode::Other`).
    #[error("{reason}")]
    Invalid { code: InvalidCode, reason: String },
    /// Split and Write Tags while split points are still marked: the screen asks "Split anyway?".
    #[error("{count} split points not checked")]
    SplitPointsToCheck { count: u32 },
    /// Reading or writing a file failed.
    #[error("{reason}")]
    Io { reason: String },
}

/// Which refusal an `Invalid` is. Stable: screens map each to their own words. `Other` carries the core's own text.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum InvalidCode {
    /// A refusal the core words itself (its text is the reason).
    Other,
    /// A content URI the app can't open as a file.
    NotAFile {
        uri: String,
    },
    /// A path that isn't UTF-8.
    NotUtf8Path,
    /// Start with nothing in the import list.
    NothingToStart,
    /// Start with a selection that isn't in the import list.
    NotInImportList,
    /// Split points asked of a job that isn't a long file.
    NotLongFile,
    /// A cue sheet asked of a job that isn't a long file.
    NoCueSheet,
    NothingToUndo,
    NothingToRedo,
    /// A picked file can't be read as audio.
    Unreadable {
        name: String,
    },
    /// The release changed under the track choice.
    ReleaseChanged,
    /// Add with no files.
    NothingPicked,
    /// A folder whose audio files were all skipped.
    AllSkipped,
    /// A folder with no audio files.
    NoAudioInFolder,
    /// A waveform span or bucket count out of range.
    WaveformRange,
    /// The cuts changed while Manual timing was open.
    CutsChanged,
    /// No quiet point within 10 s of a split point.
    NoQuietPoint,
    /// A track count below 1.
    AtLeastOneTrack,
    /// Fewer gaps than tracks asked for.
    TracksMissing {
        found: u32,
        missing: u32,
    },
    /// Write before a release is picked.
    NoRelease,
    /// A split point outside the file.
    PointOutside,
    /// A split point within 1 s of another.
    PointTooClose,
    /// A CUE sheet that can't be read or parsed.
    CueUnreadable {
        name: String,
    },
    CueTooBig,
    /// A CUE sheet picked alone that names more than one file.
    CuePickTogether,
    /// A CUE sheet picked alone whose audio file isn't beside it.
    CuePickWithAudio {
        name: String,
    },
    /// More than one sheet or more than one audio file picked with a sheet.
    CuePickOnePair,
    /// The sheet doesn't name the picked audio file.
    CueNoMatch {
        name: String,
    },
    /// The sheet names the audio file more than once.
    CueManyMatches {
        name: String,
    },
    CueNoTracks,
    /// The sheet's track times are out of order or past the end.
    CueTimes,
    /// Manual timing on a job whose CUE sheet sets the times.
    CueSetsTimes,
    /// Manual timing after writing started.
    WritingStarted,
    /// Manual timing with 9999 or more cuts.
    TrackCountRange,
    /// Manual timing with cuts out of order or outside the file.
    CutsOrder,
}

impl InvalidCode {
    /// The English words for this refusal (`Other` has none of its own).
    pub fn text(&self) -> String {
        match self {
            InvalidCode::Other => "Not possible now".into(),
            InvalidCode::NotAFile { uri } => {
                format!("{uri} isn't a file the app can open: add it again")
            }
            InvalidCode::NotUtf8Path => "Choose a file with a UTF-8 path".into(),
            InvalidCode::NothingToStart => "Nothing to start: add files first".into(),
            InvalidCode::NotInImportList => "Select files in the current import list".into(),
            InvalidCode::NotLongFile => "Only a long file has split points".into(),
            InvalidCode::NoCueSheet => "Only a long file has a cue sheet".into(),
            InvalidCode::NothingToUndo => "Nothing to undo".into(),
            InvalidCode::NothingToRedo => "Nothing to redo".into(),
            InvalidCode::Unreadable { name } => format!("{name} can't be read as audio"),
            InvalidCode::ReleaseChanged => {
                "The chosen release changed. Choose a track again.".into()
            }
            InvalidCode::NothingPicked => "No files were picked".into(),
            InvalidCode::AllSkipped => "All audio files in this folder were skipped".into(),
            InvalidCode::NoAudioInFolder => "No audio files in that folder".into(),
            InvalidCode::WaveformRange => {
                "The waveform's span or bucket count is out of range".into()
            }
            InvalidCode::CutsChanged => "Cuts changed. Cancel and reopen Manual timing.".into(),
            InvalidCode::NoQuietPoint => "No quiet point within 10 s: move it by hand".into(),
            InvalidCode::AtLeastOneTrack => "A file has at least 1 track".into(),
            InvalidCode::TracksMissing { found, missing } => {
                format!("Only {found} tracks found: add the other {missing} split points by hand")
            }
            InvalidCode::NoRelease => "No release picked yet".into(),
            InvalidCode::PointOutside => "A split point must be inside the file".into(),
            InvalidCode::PointTooClose => "There's already a split point within 1 s".into(),
            InvalidCode::CueUnreadable { name } => format!("{name} can't be read as a CUE sheet"),
            InvalidCode::CueTooBig => "CUE sheet exceeds 4 MiB".into(),
            InvalidCode::CuePickTogether => {
                "Pick the CUE sheet and one of its audio files together".into()
            }
            InvalidCode::CuePickWithAudio { name } => {
                format!("Pick the CUE sheet together with its audio file ({name})")
            }
            InvalidCode::CuePickOnePair => "Pick one CUE sheet and one audio file".into(),
            InvalidCode::CueNoMatch { name } => {
                format!("The CUE sheet does not name {name}. Pick the matching audio file")
            }
            InvalidCode::CueManyMatches { name } => {
                format!("More than one CUE file entry matches {name}")
            }
            InvalidCode::CueNoTracks => "No audio tracks in the CUE sheet".into(),
            InvalidCode::CueTimes => {
                "The CUE track times must be in order and inside the audio file".into()
            }
            InvalidCode::CueSetsTimes => "The CUE sheet supplies the track times".into(),
            InvalidCode::WritingStarted => "Writing has already started".into(),
            InvalidCode::TrackCountRange => "Choose between 1 and 9999 tracks".into(),
            InvalidCode::CutsOrder => "Cuts must be in increasing order inside the file".into(),
        }
    }
}

impl BackendError {
    /// A coded refusal, its reason the code's English words.
    pub fn coded(code: InvalidCode) -> BackendError {
        BackendError::Invalid {
            reason: code.text(),
            code,
        }
    }

    /// A refusal the core words itself.
    pub fn other(reason: impl Into<String>) -> BackendError {
        BackendError::Invalid {
            code: InvalidCode::Other,
            reason: reason.into(),
        }
    }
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
    /// Start checked AudioFile IDs only. Unchecked files stay in Import.
    fn start_selected(&self, selected: Vec<u64>) -> Result<Vec<u64>, BackendError>;
    /// Edit Tags on Import: the checked songs become one job, kept together as one album and tagged by hand (its
    /// draft started, nothing looked up); returns its id. Unchecked files stay in Import.
    fn start_together(&self, selected: Vec<u64>) -> Result<u64, BackendError>;
    /// Consume the paths and reasons skipped in the last folder scan.
    fn take_import_warnings(&self) -> Vec<String>;

    // Queue (§8, §10.5)
    /// All queued sources in one snapshot, including jobs regrouped during identification.
    fn queued_files(&self) -> Vec<AudioFile>;
    fn queue(&self) -> QueueView;
    fn job(&self, id: u64) -> Result<Job, BackendError>;
    fn pause_all(&self);
    fn resume_all(&self);
    fn pause_job(&self, id: u64) -> Result<(), BackendError>;
    fn resume_job(&self, id: u64) -> Result<(), BackendError>;
    /// The generated audio files still match the completed write.
    fn outputs_intact(&self, id: u64) -> bool;
    /// Cancel an unfinished job.
    fn cancel_job(&self, id: u64) -> Result<(), BackendError>;
    /// Remove the job from the queue. Only the job's own generated files may be deleted.
    fn remove_job(&self, id: u64, delete_outputs: bool) -> Result<(), BackendError>;
    /// Move to Album…: moves a file to another job of tracks, or to a job of its own (`to_job` None).
    fn move_to_album(&self, file_id: u64, to_job: Option<u64>) -> Result<u64, BackendError>;

    // Split (§3, §4)
    fn split(&self, job_id: u64) -> Result<SplitView, BackendError>;
    /// Explicit editor entry may analyse a paused recording. Ordinary split reads never decode.
    fn manual_split(&self, job_id: u64) -> Result<SplitView, BackendError>;
    /// Peaks of `from_ms`..`to_ms` in `buckets` buckets: the overview (the whole file) and the zoomed strip.
    fn waveform(
        &self,
        job_id: u64,
        from_ms: u64,
        to_ms: u64,
        buckets: u32,
    ) -> Result<Waveform, BackendError>;
    /// All interior boundaries, in order, as one edit. An empty list keeps the whole recording. `ends_ms` (Set end
    /// times, §4) is empty or holds each track's end: `None` ends it at the next start (the recording's end for the
    /// last); an earlier end leaves the audio up to the next start out of every file.
    fn set_manual_cuts(
        &self,
        job_id: u64,
        original: SplitView,
        cuts_ms: Vec<u64>,
        ends_ms: Vec<Option<u64>>,
    ) -> Result<SplitView, BackendError>;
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
    /// Chooses a track's lyrics among LRCLIB's songs (`track`: the Tags row; `song_id` None: No lyrics).
    fn choose_lyrics(
        &self,
        job_id: u64,
        track: u32,
        song_id: Option<u64>,
    ) -> Result<(), BackendError>;
    /// Edit Tags: tags the job by hand from a draft saved with it (`selection`: the files to tag, empty for all).
    fn start_manual(&self, job_id: u64, selection: Vec<u64>) -> Result<ManualDraft, BackendError>;
    fn set_manual(&self, job_id: u64, draft: ManualDraft) -> Result<(), BackendError>;
    /// What Edit Tags starts from: every row's values before the draft (Keep keeps these), a title to offer where
    /// there is none, each file's cover and the picked one.
    fn manual_values(&self, job_id: u64) -> Result<ManualValues, BackendError>;
    /// The picture of a cover `manual_values` describes: the file's (`file_id`), or the picked one (None).
    fn manual_cover(
        &self,
        job_id: u64,
        file_id: Option<u64>,
    ) -> Result<Option<Vec<u8>>, BackendError>;
    /// A JPEG or PNG picked as the cover.
    fn set_manual_cover(&self, job_id: u64, picture: Vec<u8>) -> Result<(), BackendError>;
    /// Back to automatic tagging; the draft is dropped.
    fn discard_manual(&self, job_id: u64) -> Result<(), BackendError>;

    // Edit Tags ▸ Search MusicBrainz and cover search. Only what the user submits is sent, through the shared queue
    // and its network settings (desktop: only while the session's MusicBrainz switch is on). A newer search, or
    // set_manual / set_manual_cover / discard_manual, makes answers still on their way late: a late answer is None
    // (or false) and changes nothing. Nothing here saves the draft: an import comes back to be saved with set_manual.
    /// A page of matches for `query` from `offset` (the next page: offset + 25).
    fn manual_search(
        &self,
        job_id: u64,
        query: Query,
        offset: u32,
    ) -> Result<Option<Page>, BackendError>;
    /// Selects an edition: its tracks and the suggested pairing of the job's files with them.
    fn manual_edition(
        &self,
        job_id: u64,
        release_id: String,
    ) -> Result<Option<EditionView>, BackendError>;
    /// Pairs a file or part with a track of the selected edition, or clears it (`track` None); the file that had the
    /// track becomes unmatched.
    fn manual_pair(
        &self,
        job_id: u64,
        source: RowSource,
        track: Option<TrackRef>,
    ) -> Result<TrackPairing, BackendError>;
    /// The draft with the selected edition's ticked fields put in, and the typed values they replace.
    fn manual_import(&self, job_id: u64, fields: ImportFields) -> Result<Imported, BackendError>;
    /// The draft with one appearance of a song search's recording put into one row.
    fn manual_import_song(
        &self,
        job_id: u64,
        source: RowSource,
        artist: String,
        appearance: Appearance,
        fields: ImportFields,
    ) -> Result<Imported, BackendError>;
    /// An edition's pictures in the Cover Art Archive, front ones first; empty when it has none.
    fn manual_cover_images(
        &self,
        job_id: u64,
        release_id: String,
    ) -> Result<Option<Vec<CoverImage>>, BackendError>;
    /// A 250 px thumbnail of one picture (`image` None: the edition's front), loaded when it comes into view; None when
    /// there is none.
    fn manual_cover_thumbnail(
        &self,
        job_id: u64,
        release_id: String,
        image: Option<CoverImage>,
    ) -> Result<Option<Vec<u8>>, BackendError>;
    /// Takes one picture (`image` None: the edition's front) at Settings' cover size as the draft's cover, checked as
    /// set_manual_cover checks a picked file. False when nothing was taken (the archive has none, or the draft changed
    /// since the pictures were listed): the cover stays as it was.
    fn take_manual_cover(
        &self,
        job_id: u64,
        release_id: String,
        image: Option<CoverImage>,
    ) -> Result<bool, BackendError>;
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
    /// History ▸ Export Cue Sheet…: the .cue of a finished long file's job (a Split or Tracklist only entry).
    /// `Invalid` for an entry of tagged tracks.
    fn export_history_cue(&self, history_id: u64) -> Result<String, BackendError>;

    // History (§11)
    /// After original-file decisions, discard completed jobs and Undo records, keeping all music.
    fn forget_completed(&self) -> Result<(), BackendError>;
    fn history(&self) -> Vec<HistoryEntry>;
    /// Clear the selected History rows without undoing their writes or changing the queue.
    fn clear_history(&self, ids: Vec<u64>) -> Result<(), BackendError>;
    /// Undo: remove generated output files; files tagged in place get their old tags back.
    fn undo(&self, history_id: u64) -> Result<(), BackendError>;
    /// Change Release on a finished job: opens it again at the Release step; returns its job id.
    fn change_release(&self, history_id: u64) -> Result<u64, BackendError>;
    // Settings and the app's data (§12)
    fn settings(&self) -> Settings;
    /// Saves them after checking every value (an out-of-range value is `Invalid`, naming the setting).
    fn set_settings(&self, settings: Settings) -> Result<(), BackendError>;
    fn cache_bytes(&self) -> u64;
    fn clear_cache(&self);
}

/// The backend with the mockups' sample data, for building and showing screens before the core is real.
#[uniffi::export]
pub fn fake_backend() -> Arc<dyn Backend> {
    Arc::new(crate::fake::Fake::new())
}

/// Test support: the sample backend with jobs 1 (a long file) and 3 (tracks) matching no album.
#[doc(hidden)]
pub fn fake_backend_without_matches() -> Arc<dyn Backend> {
    Arc::new(crate::fake::Fake::without_matches())
}

/// Reuse identities by track position when moving boundaries, or by time when
/// inserting/removing tracks. This keeps album order and surviving side marks.
pub(crate) fn manual_points(
    job: &Job,
    length_ms: u64,
    cuts: &[u64],
    ends: &[Option<u64>],
    mut new_id: impl FnMut() -> u64,
) -> Result<(Vec<SplitPoint>, Option<u64>), BackendError> {
    let invalid = BackendError::coded;
    if job.cue_titles.is_some() {
        return Err(invalid(InvalidCode::CueSetsTimes));
    }
    if matches!(job.state, JobState::Writing { .. } | JobState::Done { .. }) {
        return Err(invalid(InvalidCode::WritingStarted));
    }
    if cuts.len() >= 9999 {
        return Err(invalid(InvalidCode::TrackCountRange));
    }
    if length_ms == 0
        || cuts.iter().any(|&at| at == 0 || at >= length_ms)
        || cuts.windows(2).any(|w| w[0] >= w[1])
    {
        return Err(invalid(InvalidCode::CutsOrder));
    }
    // Each track's end must come after its start and no later than the next start; at the next start it is none.
    let starts = std::iter::once(0).chain(cuts.iter().copied());
    let nexts = cuts.iter().copied().chain(std::iter::once(length_ms));
    let mut fitted = Vec::with_capacity(cuts.len() + 1);
    for ((start, next), i) in starts.zip(nexts).zip(0..) {
        let end = match ends.get(i).copied().flatten() {
            Some(e) if e <= start || e > next => return Err(invalid(InvalidCode::CutsOrder)),
            end => end.filter(|&e| e < next),
        };
        fitted.push(end);
    }
    if !ends.is_empty() && ends.len() != fitted.len() {
        return Err(invalid(InvalidCode::CutsOrder));
    }
    let old = &job.split_points;
    let points = cuts
        .iter()
        .enumerate()
        .map(|(i, &at_ms)| {
            let prior = if old.len() == cuts.len() {
                Some(&old[i])
            } else {
                old.binary_search_by_key(&at_ms, |p| p.at_ms)
                    .ok()
                    .map(|index| &old[index])
            };
            SplitPoint {
                id: prior.map_or_else(&mut new_id, |p| p.id),
                at_ms,
                check: prior.is_some_and(|p| p.at_ms == at_ms && p.check),
                starts_side: prior.is_some_and(|p| p.starts_side),
                gap_from_ms: fitted[i],
            }
        })
        .collect();
    Ok((points, fitted[cuts.len()]))
}

// ---------------------------------------------------------------------------------------------------------------
// Edit Tags ▸ Search MusicBrainz, the part both backends share

/// One job's manual search: the tickets that make late answers stale, and the edition selected with the pairing the
/// user is adjusting.
#[derive(Default)]
pub(crate) struct ManualSearch {
    pub searches: Arc<Searches>,
    pub picked: Option<Picked>,
    /// The last search, listing or selection's ticket: what its thumbnails and a picture taken from it go under.
    pub last: Option<Ticket>,
}

/// The selected edition (with its tracks), the job's files as the pairing knows them, and their pairing.
pub(crate) struct Picked {
    pub release: mb::Release,
    pub local: Vec<LocalTrack>,
    pub pairing: Pairing,
}

impl Picked {
    /// The edition with its suggested pairing.
    pub fn new(release: mb::Release, local: Vec<LocalTrack>) -> Picked {
        let pairing = pairing::suggest(&local, &release);
        Picked {
            release,
            local,
            pairing,
        }
    }

    pub fn view(&self) -> EditionView {
        let r = &self.release;
        EditionView {
            edition: mb::search::edition(r),
            discs: r
                .media
                .iter()
                .map(|m| EditionDisc {
                    position: m.position,
                    format: m.format.clone(),
                    title: m.title.clone(),
                    tracks: m
                        .tracks
                        .iter()
                        .map(|t| EditionTrack {
                            id: t.id.clone(),
                            recording_id: t.recording_id.clone(),
                            position: t.position,
                            number: t.number.clone(),
                            title: t.title.clone(),
                            artist: t.artist.clone(),
                            length_ms: t.length_ms,
                        })
                        .collect(),
                })
                .collect(),
            genres: r.genres.clone(),
            pairing: (&self.pairing).into(),
        }
    }

    /// Pairs `source` with `track` (None clears it). Both must belong to the job and the edition.
    pub fn assign(
        &mut self,
        source: RowSource,
        track: Option<TrackRef>,
    ) -> Result<TrackPairing, BackendError> {
        if !self.local.iter().any(|l| l.source == source) {
            return Err(BackendError::NotFound { what: "Row".into() });
        }
        if let Some(t) = &track {
            let known = self
                .release
                .media
                .iter()
                .filter(|m| m.position == t.disc)
                .flat_map(|m| &m.tracks)
                .any(|k| k.id == t.id && k.position == t.position);
            if !known {
                return Err(BackendError::NotFound {
                    what: format!("Track {}", t.position),
                });
            }
        }
        self.pairing
            .assign(source, track, &self.local, &self.release);
        Ok((&self.pairing).into())
    }

    pub fn import(&self, draft: &ManualDraft, fields: ImportFields) -> Imported {
        pairing::import_release(draft, &self.release, &self.pairing, fields)
    }
}

impl From<&Pairing> for TrackPairing {
    fn from(p: &Pairing) -> TrackPairing {
        TrackPairing {
            pairs: p
                .pairs
                .iter()
                .map(|p| TrackPair {
                    source: p.source,
                    track: p.track.clone(),
                    reason: p.reason,
                    length_gap_ms: p.length_gap_ms,
                    questionable: p.questionable,
                })
                .collect(),
            unused: p.unused.clone(),
        }
    }
}

/// The job's files or parts as the pairing knows them: each row's values before the draft (`manual_values`), with the
/// MusicBrainz track and recording `existing` says it is already matched to.
pub(crate) fn local_tracks(
    values: &ManualValues,
    mut existing: impl FnMut(&ManualSong) -> (Option<String>, Option<String>),
) -> Vec<LocalTrack> {
    values
        .songs
        .iter()
        .map(|s| {
            let (track_id, recording_id) = existing(s);
            LocalTrack {
                source: s.source,
                disc: s.tags.disc,
                number: s.tags.track,
                title: s.tags.title.clone(),
                length_ms: Some(s.length_ms).filter(|&ms| ms > 0),
                track_id,
                recording_id,
            }
        })
        .collect()
}

/// A late answer (a newer search or a hand edit came first) is None; any other refusal says its cause.
pub(crate) fn late<T>(r: Result<T, MusicBrainzError>) -> Result<Option<T>, BackendError> {
    match r {
        Ok(v) => Ok(Some(v)),
        Err(MusicBrainzError::Superseded) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

impl From<MusicBrainzError> for BackendError {
    fn from(e: MusicBrainzError) -> BackendError {
        match e {
            MusicBrainzError::NotFound { id } => BackendError::NotFound {
                what: format!("Release {id}"),
            },
            MusicBrainzError::Net(_) | MusicBrainzError::BadAnswer { .. } => BackendError::Io {
                reason: e.to_string(),
            },
            _ => BackendError::other(e.to_string()),
        }
    }
}
