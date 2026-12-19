//! The real backend (R20): R02's [`Backend`] on hrx-core. R16's [`Runner`] keeps the queue, History and
//! Settings (R15's store) and works the jobs on its own thread; this file adds what only the screens need: the
//! Import list, the Split step's Undo/Redo and its waveform analysis (R03), and the lookups' keys swapped live when
//! Settings changes.
//!
//! Files arrive as paths (or `file://` URIs): the app turns Android's content URIs into paths before calling
//! (`ui/job/shell/LocalFiles.kt`), so the core reads and writes plain files.

mod cue;

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use hrx_core::acoustid::{AcoustId, Keys, Match};
use hrx_core::audio::{probe_path, Analysis};
use hrx_core::hints::{self, ExistingTags};
use hrx_core::identify::{IdentifyError, Lookups, Services};
use hrx_core::jobs::{Config, Event, JobError, Outside, Runner};
use hrx_core::model::{
    AddWay, AddedItem, AddedWhat, AudioFile, CoverSize, Done, FileKind, Guess, HistoryEntry, Job,
    JobKind, ManualDraft, ManualValues, Settings, SplitPoint, TagPreview,
};
use hrx_core::musicbrainz::{self, MusicBrainz};
use hrx_core::net::{Connectivity, Net, NetConfig, Network};
use hrx_core::split;
use hrx_core::store::StoreError;
use hrx_core::tags;

use crate::api::{
    late, local_tracks, Backend, BackendError, CandidatesView, Change, EditionView, InvalidCode,
    JobCard, LengthPair, Listener, ManualSearch, Picked, QueueGroup, QueueView, SplitView,
    TrackPairing, Waveform, WriteOutcome,
};
use hrx_core::model::{ManualSong, RowSource};
use hrx_core::musicbrainz::cover::CoverImage;
use hrx_core::musicbrainz::pairing::{self, ImportFields, Imported, TrackRef};
use hrx_core::musicbrainz::search::{Appearance, Page, Query, Searches, Ticket};

/// A file in a batch this long or longer is a long file to split; shorter ones are tracks. An LP side runs 15–25
/// minutes; a single track rarely passes 15.
pub const LONG_FILE_MS: u64 = 15 * 60_000;

/// The audio files a batch's folders are searched for (§1's formats).
const AUDIO: [&str; 9] = [
    "mp3", "flac", "m4a", "mp4", "aac", "ogg", "oga", "opus", "wav",
];

/// What the phone is connected to, as the app tells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum NetworkKind {
    None,
    Wifi,
    /// Mobile data, Ethernet or anything else that isn't Wi-Fi.
    Other,
}

/// The app's view of the network (Android's ConnectivityManager); asked before each lookup.
#[uniffi::export(with_foreign)]
pub trait NetworkWatch: Send + Sync {
    fn network(&self) -> NetworkKind;
}

struct Watch(Arc<dyn NetworkWatch>);

impl Connectivity for Watch {
    fn network(&self) -> Network {
        match self.0.network() {
            NetworkKind::None => Network::None,
            NetworkKind::Wifi => Network::Wifi,
            NetworkKind::Other => Network::Other,
        }
    }
}

/// The backend on the real core. `data_dir`: the app's own storage (its data and the answer cache);
/// `output_base`: what Settings ▸ Output folder is relative to (the phone's shared storage); `acoustid_key`: the
/// app's AcoustID application key (BuildConfig; empty turns automatic lookups off).
#[uniffi::export]
pub fn real_backend(
    data_dir: String,
    output_base: String,
    acoustid_key: String,
    network: Arc<dyn NetworkWatch>,
) -> Result<Arc<dyn Backend>, BackendError> {
    Ok(Arc::new(Real::open(
        PathBuf::from(data_dir),
        PathBuf::from(output_base),
        &acoustid_key,
        Arc::new(Watch(network)),
    )?))
}

// ---------------------------------------------------------------------------------------------------------------
// The lookups, with the keys Settings gives

/// R12's services, made again when the user's AcoustID key changes.
struct Live {
    net: Arc<Net>,
    app_key: String,
    musicbrainz: AtomicBool,
    now: RwLock<(Option<String>, Arc<Services>)>,
}

impl Live {
    fn new(net: Arc<Net>, app_key: &str, user_key: Option<&str>) -> Live {
        let services = Live::services(&net, app_key, user_key);
        Live {
            net,
            app_key: app_key.to_string(),
            musicbrainz: AtomicBool::new(!app_key.trim().is_empty()),
            now: RwLock::new((user_key.map(String::from), services)),
        }
    }

    fn services(net: &Arc<Net>, app_key: &str, user_key: Option<&str>) -> Arc<Services> {
        Arc::new(Services {
            acoustid: AcoustId::new(net.clone(), Keys::new(app_key, user_key)),
            musicbrainz: MusicBrainz::new(net.clone()),
        })
    }

    fn current(&self) -> Arc<Services> {
        self.now.read().unwrap_or_else(|e| e.into_inner()).1.clone()
    }
}

/// The lookups, told when Settings changes (the user's AcoustID key, Wi-Fi only).
trait Keyed: Outside {
    #[cfg(not(target_os = "android"))]
    fn musicbrainz(&self) -> &AtomicBool;
    fn apply(&self, settings: &Settings);
    /// The clients Edit Tags' own searches use (the same queue, cache and network settings); None: no searching.
    fn services(&self) -> Option<Arc<Services>> {
        None
    }
}

impl Keyed for Live {
    #[cfg(not(target_os = "android"))]
    fn musicbrainz(&self) -> &AtomicBool {
        &self.musicbrainz
    }
    fn services(&self) -> Option<Arc<Services>> {
        Some(self.current())
    }
    fn apply(&self, settings: &Settings) {
        self.net.set_wifi_only(settings.wifi_only);
        let mut now = self.now.write().unwrap_or_else(|e| e.into_inner());
        if now.0 != settings.acoustid_api_key {
            let user = settings.acoustid_api_key.clone();
            *now = (
                user.clone(),
                Live::services(&self.net, &self.app_key, user.as_deref()),
            );
        }
    }
}

impl Lookups for Live {
    fn acoustid(&self, fingerprint: &str, duration_s: u32) -> Result<Vec<Match>, IdentifyError> {
        if self.app_key.trim().is_empty() {
            return Ok(Vec::new());
        }
        self.current().acoustid(fingerprint, duration_s)
    }
    fn release(&self, id: &str) -> Result<musicbrainz::Release, IdentifyError> {
        if !cfg!(target_os = "android") && !self.musicbrainz.load(Ordering::Relaxed) {
            return Ok(self.current().musicbrainz.cached_release(id)?);
        }
        self.current().release(id)
    }
    fn search(
        &self,
        artist: Option<&str>,
        album: Option<&str>,
    ) -> Result<Vec<musicbrainz::Release>, IdentifyError> {
        if !self.musicbrainz.load(Ordering::Relaxed) {
            return Ok(Vec::new());
        }
        self.current().search(artist, album)
    }
    fn toc_lookup(&self, lengths_ms: &[u64]) -> Result<Vec<musicbrainz::Release>, IdentifyError> {
        if !self.musicbrainz.load(Ordering::Relaxed) {
            return Ok(Vec::new());
        }
        self.current().toc_lookup(lengths_ms)
    }
}

impl Outside for Live {
    fn lyrics(
        &self,
        query: &hrx_core::lyrics::Query,
    ) -> Result<hrx_core::lyrics::Outcome, hrx_core::lyrics::LyricsError> {
        hrx_core::lyrics::Lrclib::new(self.net.clone()).look_up(query)
    }
    fn front_cover(
        &self,
        release_id: &str,
        size: CoverSize,
    ) -> Result<Option<Vec<u8>>, IdentifyError> {
        if !cfg!(target_os = "android") && !self.musicbrainz.load(Ordering::Relaxed) {
            return Ok(None);
        }
        Outside::front_cover(&*self.current(), release_id, size)
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The backend

type Watchers = Arc<Mutex<Option<Arc<dyn Listener>>>>;

struct CutSnapshot {
    manual: bool,
    points: Vec<SplitPoint>,
    end_ms: Option<u64>,
    album: Option<String>,
}

impl CutSnapshot {
    fn new(job: Job) -> Self {
        Self {
            manual: job.hand_points,
            points: job.split_points,
            end_ms: job.end_ms,
            album: job.release_id.filter(|_| job.album_timings),
        }
    }
}

/// A split edit can change the album order even if the track count stays the same.
#[derive(Default)]
struct Edits {
    undo: Vec<CutSnapshot>,
    redo: Vec<CutSnapshot>,
    /// The last Detect Silence…'s threshold and minimum: the number of tracks picks among its gaps.
    detect: Option<(i16, u32)>,
}

#[derive(Default)]
struct Side {
    added: Vec<AddedItem>,
    import_warnings: Vec<String>,
    // Pending imports are session-only. Persist their proofs when the queue takes ownership.
    proofs: HashMap<u64, hrx_core::jobs::InputProof>,
    // Selected root number per song, so partial starts can recount nested collections.
    roots: HashMap<u64, u32>,
    cues: HashMap<u64, hrx_core::cue::CueImport>,
    last_id: u64,
    edits: HashMap<u64, Edits>,
    /// Edit Tags' searches, by job.
    searches: HashMap<u64, ManualSearch>,
}

pub struct Real {
    live: Arc<dyn Keyed>,
    runner: Runner,
    side: Mutex<Side>,
    listener: Watchers,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn invalid(code: InvalidCode) -> BackendError {
    BackendError::coded(code)
}

fn not_found(what: &str) -> BackendError {
    BackendError::NotFound { what: what.into() }
}

impl From<JobError> for BackendError {
    fn from(e: JobError) -> BackendError {
        match e {
            JobError::NotFound(what) => BackendError::NotFound { what },
            JobError::Invalid(reason) => BackendError::other(reason),
            JobError::SplitPointsToCheck(count) => BackendError::SplitPointsToCheck { count },
            JobError::Store(StoreError::NotFound(id)) => BackendError::NotFound {
                what: format!("Entry {id}"),
            },
            JobError::Store(StoreError::Invalid(bad)) => BackendError::other(bad.to_string()),
            other => BackendError::Io {
                reason: other.to_string(),
            },
        }
    }
}

/// A path from what the app passes: a path, or a `file://` URI (its `%XX` escapes decoded).
fn path_of(uri: &str) -> Result<PathBuf, BackendError> {
    if let Some(rest) = uri.strip_prefix("file://") {
        return Ok(PathBuf::from(decode(rest)?));
    }
    if uri.contains("://") {
        return Err(invalid(InvalidCode::NotAFile {
            uri: uri.to_string(),
        }));
    }
    Ok(PathBuf::from(uri))
}

fn decode(s: &str) -> Result<String, BackendError> {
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
    String::from_utf8(out).map_err(|_| invalid(InvalidCode::NotUtf8Path))
}

fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| AUDIO.contains(&e.to_ascii_lowercase().as_str()))
}

fn batch_kind(path: &Path) -> Result<Option<fs::FileType>, BackendError> {
    let meta = path.symlink_metadata().map_err(|e| BackendError::Io {
        reason: format!("{}: {e}", path.display()),
    })?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Directory junctions can escape the chosen tree without being symbolic links.
        if meta.file_attributes() & 0x400 != 0 {
            return Ok(None);
        }
    }
    Ok(Some(meta.file_type()))
}

/// A folder's audio files, its subfolders' too, in name order.
fn audio_in(
    dir: &Path,
    out: &mut Vec<PathBuf>,
    warnings: &mut Vec<String>,
) -> Result<(), BackendError> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| BackendError::Io {
        reason: format!("{}: {e}", dir.display()),
    })? {
        match entry {
            Ok(entry) => entries.push(entry.path()),
            Err(e) => warnings.push(format!("{}: {e}", dir.display())),
        }
    }
    entries.sort();
    for p in entries {
        let hidden = p
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with('.'));
        if hidden {
            continue;
        }
        let kind = match batch_kind(&p) {
            Ok(Some(kind)) => kind,
            Ok(None) => continue,
            Err(e) => {
                warnings.push(e.to_string());
                continue;
            }
        };
        if kind.is_dir() {
            if let Err(e) = audio_in(&p, out, warnings) {
                warnings.push(e.to_string());
            }
        } else if kind.is_file() && is_audio(&p) {
            out.push(p);
        }
    }
    Ok(())
}

fn dir_bytes(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => dir_bytes(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

/// Keep the original row ID for a partial selection so it is still removable.
pub(crate) fn subset(
    item: &AddedItem,
    selected: &BTreeSet<u64>,
    include: bool,
    roots: &HashMap<u64, u32>,
) -> Option<AddedItem> {
    let mut row = item.clone();
    row.files.retain(|f| selected.contains(&f.id) == include);
    let first = row.files.first()?;
    if row.files.len() == item.files.len() {
        return Some(row);
    }
    let count = row.files.len() as u32;
    row.length_ms = row.files.iter().map(|f| f.length_ms).sum();
    row.hints = if row
        .files
        .iter()
        .all(|f| f.hints.album == first.hints.album && f.hints.artist == first.hints.artist)
    {
        first.hints.clone()
    } else {
        Default::default()
    };
    row.label = if count == 1 {
        first.name.clone()
    } else {
        row.hints
            .album
            .as_ref()
            .map_or_else(|| format!("{count} files"), |a| a.text.clone())
    };
    row.what = match row.what {
        AddedWhat::Batch { .. } => {
            let long_files = row
                .files
                .iter()
                .filter(|f| f.kind == FileKind::LongFile)
                .count() as u32;
            let dirs = row
                .files
                .iter()
                .filter_map(|f| roots.get(&f.id))
                .collect::<BTreeSet<_>>();
            AddedWhat::Batch {
                tracks: count - long_files,
                long_files,
                folders: dirs.len() as u32,
            }
        }
        AddedWhat::Tracks { .. } => AddedWhat::Tracks { count },
        _ if count == 1 => AddedWhat::LongFile,
        _ => AddedWhat::Sides { count },
    };
    Some(row)
}

/// The checked songs of several Import rows as one row of tracks, in Import's order, keeping the hints they share.
pub(crate) fn together_item(items: Vec<AddedItem>) -> Vec<AddedItem> {
    let Some(mut row) = items.first().cloned() else {
        return items;
    };
    row.way = AddWay::TagTracks;
    row.files = items.into_iter().flat_map(|i| i.files).collect();
    let first = row.files[0].clone();
    let count = row.files.len() as u32;
    row.length_ms = row.files.iter().map(|f| f.length_ms).sum();
    let shared = row
        .files
        .iter()
        .all(|f| f.hints.album == first.hints.album && f.hints.artist == first.hints.artist);
    row.hints = if shared {
        first.hints.clone()
    } else {
        Default::default()
    };
    row.label = if count == 1 {
        first.name.clone()
    } else {
        row.hints
            .album
            .as_ref()
            .map_or_else(|| format!("{count} files"), |a| a.text.clone())
    };
    row.what = AddedWhat::Tracks { count };
    vec![row]
}

/// A picture's format, size and length (Edit Tags' cover facts).
pub(crate) fn cover_facts(picture: &[u8]) -> Option<hrx_core::model::CoverFacts> {
    hrx_core::model::CoverFacts::of(picture)
}

impl Real {
    /// Start exactly the checked audio file IDs. Leave other files staged for later.
    pub fn start_selected(&self, selected: &BTreeSet<u64>) -> Result<Vec<u64>, BackendError> {
        self.start_import(Some(selected), false)
    }

    /// Edit Tags on Import: the checked songs as one job tagged by hand, whatever items they were added in.
    pub fn start_together(&self, selected: &BTreeSet<u64>) -> Result<u64, BackendError> {
        let ids = self.start_import(Some(selected), true)?;
        let id = *ids
            .first()
            .ok_or_else(|| invalid(InvalidCode::NotInImportList))?;
        self.runner.start_manual(id, Vec::new())?;
        Ok(id)
    }

    /// `together`: the selection becomes one item of tracks, so one job.
    fn start_import(
        &self,
        selected: Option<&BTreeSet<u64>>,
        together: bool,
    ) -> Result<Vec<u64>, BackendError> {
        let (original, mut cues, mut proofs, mut roots) = {
            let mut side = self.side();
            if side.added.is_empty() {
                return Err(invalid(InvalidCode::NothingToStart));
            }
            if let Some(ids) = selected {
                let found = side
                    .added
                    .iter()
                    .flat_map(|i| &i.files)
                    .filter(|f| ids.contains(&f.id))
                    .count();
                if ids.is_empty() || found != ids.len() {
                    return Err(invalid(InvalidCode::NotInImportList));
                }
                let long = side
                    .added
                    .iter()
                    .flat_map(|i| &i.files)
                    .any(|f| ids.contains(&f.id) && f.kind != FileKind::Track);
                if together && long {
                    return Err(BackendError::other(
                        "Edit Tags keeps songs together: start a long file on its own",
                    ));
                }
            }
            (
                std::mem::take(&mut side.added),
                std::mem::take(&mut side.cues),
                std::mem::take(&mut side.proofs),
                std::mem::take(&mut side.roots),
            )
        };
        let chosen = selected.map(|ids| {
            original
                .iter()
                .filter_map(|item| subset(item, ids, true, &roots))
                .collect::<Vec<_>>()
        });
        let chosen = chosen.map(|items| {
            if together {
                together_item(items)
            } else {
                items
            }
        });
        let starting = chosen.as_deref().unwrap_or(&original);
        let include = |id: &u64| selected.is_none_or(|ids| ids.contains(id));
        let result = proofs
            .iter()
            .filter(|(id, _)| include(id))
            .try_for_each(|(&id, proof)| self.runner.save_input(id, proof))
            .and_then(|()| self.runner.add_with_cues(starting, &cues));
        let mut pending = match (&result, selected) {
            (Ok(_), None) => {
                self.tell(&[Change::Added]);
                return Ok(result?);
            }
            (Ok(_), Some(ids)) => {
                roots.retain(|id, _| !ids.contains(id));
                proofs.retain(|id, _| !ids.contains(id));
                cues.retain(|id, _| !ids.contains(id));
                original
                    .iter()
                    .filter_map(|item| subset(item, ids, false, &roots))
                    .collect()
            }
            (Err(_), _) => {
                for &id in proofs.keys().filter(|id| include(id)) {
                    self.runner.forget_input(id);
                }
                original
            }
        };
        {
            let mut side = self.side();
            side.roots.extend(roots);
            side.proofs.extend(proofs);
            side.cues.extend(cues);
            pending.append(&mut side.added);
            side.added = pending;
        }
        self.tell(&[Change::Added]);
        Ok(result?)
    }

    /// Files skipped by the last folder scan, including verified generated audio.
    pub fn take_import_warnings(&self) -> Vec<String> {
        std::mem::take(&mut self.side().import_warnings)
    }

    /// Applies to subsequent lookups in this session only. Does not enable AcoustID.
    #[cfg(not(target_os = "android"))]
    pub fn set_musicbrainz_enabled(&self, enabled: bool) {
        self.live.musicbrainz().store(enabled, Ordering::Relaxed);
    }

    #[cfg(not(target_os = "android"))]
    pub fn musicbrainz_enabled(&self) -> bool {
        self.live.musicbrainz().load(Ordering::Relaxed)
    }

    /// Desktop artwork uses the same lookup service, cache and network policy as writing.
    pub fn artwork(
        &self,
        release_id: &str,
        size: CoverSize,
    ) -> Result<Option<Vec<u8>>, IdentifyError> {
        self.live.front_cover(release_id, size)
    }

    pub fn open(
        root: PathBuf,
        output_base: PathBuf,
        acoustid_key: &str,
        connectivity: Arc<dyn Connectivity>,
    ) -> Result<Real, BackendError> {
        Self::open_config(Config::new(root, output_base), acoustid_key, connectivity)
    }

    pub fn open_config(
        config: Config,
        acoustid_key: &str,
        connectivity: Arc<dyn Connectivity>,
    ) -> Result<Real, BackendError> {
        Self::configured(config, |cache| {
            let net = Arc::new(Net::new(
                NetConfig::new(env!("HRX_VERSION"), cache),
                connectivity,
            ));
            Arc::new(Live::new(net, acoustid_key, None)) as Arc<dyn Keyed>
        })
    }

    #[cfg(test)]
    fn open_with(
        root: PathBuf,
        output_base: PathBuf,
        make: impl FnOnce(PathBuf) -> Arc<dyn Keyed>,
    ) -> Result<Real, BackendError> {
        Self::configured(Config::new(root, output_base), make)
    }

    fn configured(
        config: Config,
        make: impl FnOnce(PathBuf) -> Arc<dyn Keyed>,
    ) -> Result<Real, BackendError> {
        let root = &config.root;
        fs::create_dir_all(root).map_err(|e| BackendError::Io {
            reason: format!("{}: {e}", root.display()),
        })?;
        // The store's answer cache (Store::cache_dir), so Clear Cache… empties it.
        let live = make(root.join("data").join("cache"));
        let runner = Runner::open(config, live.clone() as Arc<dyn Outside>)?;
        live.apply(&runner.settings());
        let real = Real {
            live,
            runner,
            side: Mutex::new(Side::default()),
            listener: Arc::new(Mutex::new(None)),
        };
        // A cleanup error must not prevent access to unfinished jobs. Retry
        // after the next write or restart. Recovery has already run above.
        if let Err(e) = real.forget_completed() {
            eprintln!("Could not forget completed jobs: {e}");
        }
        real.hook();
        real.runner.start();
        Ok(real)
    }

    pub fn forget_completed(&self) -> Result<(), BackendError> {
        self.runner.forget_completed()?;
        let jobs = self.runner.jobs();
        self.side()
            .edits
            .retain(|id, _| jobs.iter().any(|job| job.id == *id));
        Ok(())
    }

    fn side(&self) -> MutexGuard<'_, Side> {
        self.side.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Passes the runner's events on to the app's listener.
    fn hook(&self) {
        let l = self.listener.clone();
        self.runner.set_listener(Some(Arc::new(move |e: Event| {
            let change = match e {
                Event::Queue => Change::Queue,
                Event::Job(id) => Change::Job { id },
                Event::History => Change::History,
                Event::Settings => Change::Settings,
            };
            tell(&l, &[change]);
        })));
    }

    fn tell(&self, changes: &[Change]) {
        tell(&self.listener, changes);
    }

    /// A new id for an Import row, a file or a split point: never one handed out before, even across restarts
    /// (the time in ms × 1000, then counting up), and far above the store's own counter.
    fn new_id(&self) -> u64 {
        let mut side = self.side();
        side.last_id = (side.last_id + 1).max(now_ms() * 1000);
        side.last_id
    }

    /// The MusicBrainz client for a search the user submitted: refused on desktop while the session's switch is off.
    fn search_client(&self) -> Result<Arc<Services>, BackendError> {
        #[cfg(not(target_os = "android"))]
        if !self.live.musicbrainz().load(Ordering::Relaxed) {
            return Err(BackendError::other(
                "MusicBrainz lookups are off: turn them on to search",
            ));
        }
        self.live
            .services()
            .ok_or_else(|| BackendError::other("MusicBrainz can't be searched here"))
    }

    /// The job's search tickets (made on first use); the job must exist.
    fn searches(&self, job_id: u64) -> Result<Arc<Searches>, BackendError> {
        self.runner.job(job_id)?;
        Ok(self
            .side()
            .searches
            .entry(job_id)
            .or_default()
            .searches
            .clone())
    }

    /// A ticket for a new search, listing or selection; every earlier one goes stale.
    fn begin(&self, job_id: u64, searches: &Searches) -> Ticket {
        let ticket = searches.begin();
        self.side().searches.entry(job_id).or_default().last = Some(ticket);
        ticket
    }

    /// The ticket of the last search, listing or selection, which thumbnails and taking a picture from it go under: a
    /// newer search or a hand edit drops them.
    fn last(&self, job_id: u64, searches: &Searches) -> Ticket {
        let last = self.side().searches.get(&job_id).and_then(|s| s.last);
        last.unwrap_or_else(|| self.begin(job_id, searches))
    }

    /// The user changed the draft by hand: Edit Tags' answers still on their way are dropped.
    fn hand_edit(&self, job_id: u64) {
        if let Some(s) = self.side().searches.get(&job_id) {
            s.searches.hand_edit();
        }
    }

    /// The job's files as the pairing knows them, with the MusicBrainz track and recording each is already matched to:
    /// a file's own IDs, or the job's release's track where the job has one.
    fn local_tracks(&self, job_id: u64) -> Result<Vec<pairing::LocalTrack>, BackendError> {
        let job = self.runner.job(job_id)?;
        let values = self.runner.manual_values(job_id)?;
        let release = job
            .release_id
            .as_deref()
            .and_then(|id| self.runner.release_details(job_id, id).ok());
        let from_release = |s: &ManualSong| -> Option<(Option<String>, Option<String>)> {
            let r = release.as_ref()?;
            let n = s.tags.track? as usize;
            let t = r
                .tracks
                .iter()
                .filter(|t| t.disc == s.tags.disc.unwrap_or(1))
                .nth(n.checked_sub(1)?)?;
            (s.tags.title.as_deref() == Some(t.title.as_str()))
                .then(|| (Some(t.id.clone()), Some(t.recording_id.clone())))
        };
        let from_file = |s: &ManualSong| -> (Option<String>, Option<String>) {
            match s.source {
                RowSource::File(id) => job
                    .files
                    .iter()
                    .find(|f| f.id == id)
                    .and_then(|f| path_of(&f.uri).ok())
                    .and_then(|p| tags::read(&p).ok())
                    .map_or((None, None), |v| (v.mb_track_id, v.mb_recording_id)),
                RowSource::Segment(_) => (None, None),
            }
        };
        Ok(local_tracks(&values, |s| {
            from_release(s).unwrap_or_else(|| from_file(s))
        }))
    }

    /// The job's Edit Tags draft; refused before Edit Tags starts.
    fn draft(&self, job_id: u64) -> Result<ManualDraft, BackendError> {
        self.runner
            .job(job_id)?
            .manual
            .ok_or_else(|| BackendError::other("Start Edit Tags first"))
    }

    fn long_job(&self, job_id: u64) -> Result<Job, BackendError> {
        let job = self.runner.job(job_id)?;
        if job.kind != JobKind::SplitLongFile || job.files.is_empty() {
            return Err(invalid(InvalidCode::NotLongFile));
        }
        Ok(job)
    }

    fn split_view(&self, job_id: u64) -> Result<SplitView, BackendError> {
        let (job, segments, length_ms) = self.runner.split_snapshot(job_id)?;
        if job.kind != JobKind::SplitLongFile || job.files.is_empty() {
            return Err(invalid(InvalidCode::NotLongFile));
        }
        let side = self.side();
        let e = side.edits.get(&job.id);
        Ok(SplitView {
            length_ms,
            points: job.split_points,
            end_ms: job.end_ms,
            segments,
            can_undo: e.is_some_and(|e| !e.undo.is_empty()),
            can_redo: e.is_some_and(|e| !e.redo.is_empty()),
        })
    }

    fn analysis(&self, job: &Job) -> Result<Arc<Analysis>, BackendError> {
        // A cached waveform can outlive its source. Check the opened handle
        // without blocking if the file was replaced by a pipe.
        hrx_core::audio::open_regular(&path_of(&job.files[0].uri)?).map_err(|e| {
            BackendError::Io {
                reason: e.to_string(),
            }
        })?;
        Ok(self.runner.split_analysis(job.id)?)
    }

    /// Changes the job's split points with `f`; a change that leaves them as they were isn't an Undo step.
    fn edit_points(
        &self,
        job_id: u64,
        f: impl FnOnce(&Job, &mut Vec<SplitPoint>) -> Result<(), BackendError>,
    ) -> Result<SplitView, BackendError> {
        self.change_points(job_id, true, f)
    }

    /// Detect Silence and Set Track Count replace every cut: the last track's typed End (§4) belonged to the old
    /// cuts and goes with them, so the last track runs to the recording's end again.
    fn replace_points(
        &self,
        job_id: u64,
        f: impl FnOnce(&Job, &mut Vec<SplitPoint>) -> Result<(), BackendError>,
    ) -> Result<SplitView, BackendError> {
        self.change_points(job_id, false, f)
    }

    fn change_points(
        &self,
        job_id: u64,
        keep_end: bool,
        f: impl FnOnce(&Job, &mut Vec<SplitPoint>) -> Result<(), BackendError>,
    ) -> Result<SplitView, BackendError> {
        let job = self.long_job(job_id)?;
        let mut points = job.split_points.clone();
        f(&job, &mut points)?;
        points.sort_by_key(|p| p.at_ms);
        let end_ms = job.end_ms.filter(|_| keep_end);
        self.save_points(job, points, end_ms, None)
    }

    fn save_points(
        &self,
        job: Job,
        points: Vec<SplitPoint>,
        end_ms: Option<u64>,
        original: Option<SplitView>,
    ) -> Result<SplitView, BackendError> {
        let job_id = job.id;
        let changed = points != job.split_points
            || end_ms != job.end_ms
            || (original.is_some() && !job.hand_points);
        // Confirming even an unchanged single track must suppress auto-splitting on restart.
        if let Some(original) = original {
            self.runner.apply_manual_cuts(
                job_id,
                points,
                end_ms,
                &original.points,
                original.length_ms,
            )?;
        } else if changed {
            self.runner
                .set_split_points_and_end(job_id, points, end_ms)?;
        }
        if changed {
            let mut side = self.side();
            let e = side.edits.entry(job_id).or_default();
            e.undo.push(CutSnapshot::new(job));
            e.redo.clear();
        }
        self.split_view(job_id)
    }

    fn undo_or_redo(&self, job_id: u64, undo: bool) -> Result<SplitView, BackendError> {
        let job = self.long_job(job_id)?;
        let to = {
            let mut side = self.side();
            let e = side.edits.entry(job_id).or_default();
            let from = if undo { &mut e.undo } else { &mut e.redo };
            from.pop().ok_or_else(|| {
                invalid(if undo {
                    InvalidCode::NothingToUndo
                } else {
                    InvalidCode::NothingToRedo
                })
            })?
        };
        if let Err(err) = self.runner.restore_splits(
            job_id,
            to.points.clone(),
            to.album.as_deref(),
            to.manual,
            to.end_ms,
        ) {
            let mut side = self.side();
            let e = side.edits.entry(job_id).or_default();
            if undo { &mut e.undo } else { &mut e.redo }.push(to);
            return Err(err.into());
        }
        {
            let mut side = self.side();
            let e = side.edits.entry(job_id).or_default();
            if undo { &mut e.redo } else { &mut e.undo }.push(CutSnapshot::new(job));
        }
        self.split_view(job_id)
    }

    /// One added file: its length, kind and hints.
    fn file(
        &self,
        path: &Path,
        kind: Option<FileKind>,
    ) -> Result<(AudioFile, ExistingTags), BackendError> {
        let name = name_of(path);
        let id = self.new_id();
        let info = probe_path(path).map_err(|e| BackendError::Invalid {
            code: InvalidCode::Unreadable { name: name.clone() },
            reason: format!("{name}: {e}"),
        })?;
        let kind = kind.unwrap_or(if info.length_ms >= LONG_FILE_MS {
            FileKind::LongFile
        } else {
            FileKind::Track
        });
        let existing = tags::existing(path).unwrap_or_default();
        let uri = path
            .to_str()
            .ok_or_else(|| invalid(InvalidCode::NotUtf8Path))?
            .to_owned();
        let hints = hints::read(kind, &uri, &existing);
        Ok((
            AudioFile {
                id,
                uri,
                name,
                kind,
                length_ms: info.length_ms,
                hints,
            },
            existing,
        ))
    }

    /// Desktop choice between preserving the waveform and replacing its cuts.
    pub fn choose_long_release(
        &self,
        id: u64,
        release: &str,
        split: bool,
    ) -> Result<(), BackendError> {
        if split {
            let before = CutSnapshot::new(self.long_job(id)?);
            self.runner.use_album_timings(id, release)?;
            let mut side = self.side();
            let edits = side.edits.entry(id).or_default();
            edits.undo.push(before);
            edits.redo.clear();
        } else {
            self.runner.use_release_keep_splits(id, release)?;
        }
        Ok(())
    }

    pub fn complete_tracklist(&self, job_id: u64, release_id: &str) -> bool {
        self.runner.complete_tracklist(job_id, release_id)
    }

    pub fn release_details(
        &self,
        job_id: u64,
        release_id: &str,
    ) -> Result<hrx_core::model::Release, BackendError> {
        Ok(self.runner.release_details(job_id, release_id)?)
    }

    /// A track number can occur once per disc. Desktop uses the position in the full version.
    pub fn match_by_index(
        &self,
        job_id: u64,
        index: usize,
        release_id: &str,
        track: Option<usize>,
    ) -> Result<(), BackendError> {
        if self.runner.job(job_id)?.release_id.as_deref() != Some(release_id) {
            return Err(invalid(InvalidCode::ReleaseChanged));
        }
        if let Some(t) = track {
            if t >= self.release_details(job_id, release_id)?.tracks.len() {
                return Err(not_found("Track"));
            }
        }
        Ok(self.runner.match_to_track(job_id, index, track)?)
    }

    fn cover_of(&self, job: &Job) -> Option<String> {
        self.release_details(job.id, job.release_id.as_deref()?)
            .ok()?
            .cover_url
    }
}

fn tell(l: &Watchers, changes: &[Change]) {
    let l = l.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(l) = l {
        for c in changes {
            l.changed(c.clone());
        }
    }
}

impl Backend for Real {
    fn set_listener(&self, listener: Option<Arc<dyn Listener>>) {
        *self.listener.lock().unwrap_or_else(|e| e.into_inner()) = listener;
    }

    // ---------- Import ----------

    fn add(&self, uris: Vec<String>, way: AddWay) -> Result<Vec<AddedItem>, BackendError> {
        self.side().import_warnings.clear();
        if uris.is_empty() {
            return Err(invalid(InvalidCode::NothingPicked));
        }
        let mut paths = uris
            .iter()
            .map(|u| path_of(u))
            .collect::<Result<Vec<_>, _>>()?;
        let sheet = if way == AddWay::SplitLongFile {
            cue::pair(&mut paths)?
        } else {
            None
        };
        let mut files = Vec::new();
        let mut existing = Vec::new();
        let mut folders = 0;
        let mut proofs = HashMap::new();
        let mut roots = HashMap::new();
        let collection = way != AddWay::SplitLongFile;
        let mut seen = std::collections::HashSet::new();
        let explicit: std::collections::HashSet<_> = paths.iter().collect();
        let mut generated = None;
        let mut warnings = Vec::new();
        for p in &paths {
            let folder = if collection {
                match batch_kind(p)? {
                    Some(kind) if kind.is_dir() => true,
                    Some(kind) if kind.is_file() => false,
                    _ => continue,
                }
            } else {
                false
            };
            let found = if folder {
                folders += 1;
                let mut found = Vec::new();
                audio_in(p, &mut found, &mut warnings)?;
                found
            } else {
                vec![p.clone()]
            };
            for f in found {
                // A selection may contain both a folder and one of its descendants.
                if collection && !seen.insert(f.clone()) {
                    continue;
                }
                let kind = match way {
                    AddWay::SplitLongFile => Some(FileKind::LongFile),
                    AddWay::TagTracks => Some(FileKind::Track),
                    AddWay::Batch => None,
                };
                let scanned = folder && !explicit.contains(&f);
                let proof = if cfg!(target_os = "android") {
                    None
                } else {
                    match hrx_core::jobs::InputProof::capture(&f) {
                        Ok(proof) => Some(proof),
                        Err(_) if scanned => {
                            warnings.push(format!(
                                "{}: could not read or verify the file",
                                f.display()
                            ));
                            continue;
                        }
                        Err(e) => return Err(e.into()),
                    }
                };
                if scanned {
                    let is_generated =
                        generated.get_or_insert_with(|| self.runner.generated_audio_filter());
                    if is_generated(&f, proof.as_ref()) {
                        warnings.push(format!("{}: already written by Remixer", f.display()));
                        continue;
                    }
                }
                let (file, tags) = match self.file(&f, kind) {
                    Err(e) if scanned && f.to_str().is_some() => {
                        warnings.push(format!("{}: {e}", f.display()));
                        continue;
                    }
                    result => result?,
                };
                if folder && collection {
                    roots.insert(file.id, folders);
                }
                if let Some(proof) = proof {
                    proofs.insert(file.id, proof);
                }
                files.push(file);
                existing.push(tags);
            }
        }
        if !warnings.is_empty() {
            self.side().import_warnings = warnings;
            if files.is_empty() {
                return Err(invalid(InvalidCode::AllSkipped));
            }
        }
        if files.is_empty() {
            return Err(invalid(InvalidCode::NoAudioInFolder));
        }
        let count = files.len() as u32;
        let names = || {
            files
                .iter()
                .map(|f| f.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };
        let mut hints = files[0].hints.clone();
        if collection
            && files
                .iter()
                .any(|f| f.hints.album != hints.album || f.hints.artist != hints.artist)
        {
            // Keep each song's clues without biasing other albums toward the first file.
            hints = Default::default();
        }
        let album = hints.album.as_ref().map(|g| g.text.clone());
        let (what, label) = match way {
            AddWay::SplitLongFile if count == 1 => (AddedWhat::LongFile, files[0].name.clone()),
            AddWay::SplitLongFile => (AddedWhat::Sides { count }, album.unwrap_or_else(names)),
            AddWay::TagTracks if folders > 0 => {
                let label = match paths.iter().find(|p| p.is_dir()) {
                    Some(dir) if folders == 1 => name_of(dir),
                    _ => format!("{folders} folders"),
                };
                (AddedWhat::Tracks { count }, label)
            }
            AddWay::TagTracks => (AddedWhat::Tracks { count }, album.unwrap_or_else(names)),
            AddWay::Batch => {
                hints.artists_in_batch = hints::batch_artists(&existing);
                let long_files = files
                    .iter()
                    .filter(|f| f.kind == FileKind::LongFile)
                    .count() as u32;
                let label = match paths.iter().find(|p| p.is_dir()) {
                    Some(dir) => name_of(dir),
                    None => album.unwrap_or_else(names),
                };
                (
                    AddedWhat::Batch {
                        tracks: count - long_files,
                        long_files,
                        folders,
                    },
                    label,
                )
            }
        };
        let item = AddedItem {
            id: self.new_id(),
            way,
            label,
            what,
            length_ms: files.iter().map(|f| f.length_ms).sum(),
            hints,
            files,
        };
        {
            let file = &item.files[0];
            let imported = sheet
                .as_ref()
                .map(|s| cue::tracks(s, &file.name, file.length_ms))
                .transpose()?;
            let mut side = self.side();
            if let Some(cue) = imported {
                side.cues.insert(file.id, cue);
            }
            side.roots.extend(roots);
            side.proofs.extend(proofs);
            side.added.push(item.clone());
        }
        self.tell(&[Change::Added]);
        Ok(vec![item])
    }

    fn added(&self) -> Vec<AddedItem> {
        self.side().added.clone()
    }

    fn remove_added(&self, id: u64) -> Result<(), BackendError> {
        {
            let mut side = self.side();
            let index = side
                .added
                .iter()
                .position(|i| i.id == id)
                .ok_or_else(|| not_found("Item"))?;
            for file in side.added.remove(index).files {
                side.cues.remove(&file.id);
                side.roots.remove(&file.id);
                side.proofs.remove(&file.id);
            }
        }
        self.tell(&[Change::Added]);
        Ok(())
    }

    fn clear_added(&self) {
        {
            let mut side = self.side();
            side.roots.clear();
            side.proofs.clear();
            side.added.clear();
            side.cues.clear();
        }
        self.tell(&[Change::Added]);
    }

    fn start_selected(&self, selected: Vec<u64>) -> Result<Vec<u64>, BackendError> {
        self.start_selected(&selected.into_iter().collect())
    }

    fn take_import_warnings(&self) -> Vec<String> {
        self.take_import_warnings()
    }

    fn start(&self) -> Result<Vec<u64>, BackendError> {
        self.start_import(None, false)
    }

    fn start_together(&self, selected: Vec<u64>) -> Result<u64, BackendError> {
        self.start_together(&selected.into_iter().collect())
    }

    // ---------- Queue ----------

    fn queued_files(&self) -> Vec<AudioFile> {
        self.runner
            .jobs()
            .into_iter()
            .flat_map(|job| job.files)
            .collect()
    }

    fn queue(&self) -> QueueView {
        let (sections, notice) = {
            let r = &self.runner;
            (r.sections(), r.notice())
        };
        let mut waiting = 0;
        let groups = sections
            .into_iter()
            .filter(|(_, jobs)| !jobs.is_empty())
            .map(|(section, jobs)| QueueGroup {
                section,
                jobs: jobs
                    .iter()
                    .map(|j| {
                        if j.state.waits_for_user() {
                            waiting += 1;
                        }
                        JobCard {
                            id: j.id,
                            kind: j.kind,
                            title: j.title.clone(),
                            subtitle: j.subtitle.clone(),
                            state: j.state.clone(),
                            paused: j.paused,
                            cover_url: self.cover_of(j),
                        }
                    })
                    .collect(),
            })
            .collect();
        QueueView {
            groups,
            waiting_for_you: waiting,
            paused: notice.paused,
        }
    }

    fn job(&self, id: u64) -> Result<Job, BackendError> {
        Ok(self.runner.job(id)?)
    }

    fn pause_all(&self) {
        self.runner.pause_all();
    }

    fn resume_all(&self) {
        self.runner.resume_all();
    }

    fn pause_job(&self, id: u64) -> Result<(), BackendError> {
        Ok(self.runner.pause_job(id)?)
    }

    fn resume_job(&self, id: u64) -> Result<(), BackendError> {
        Ok(self.runner.resume_job(id)?)
    }

    fn outputs_intact(&self, id: u64) -> bool {
        self.runner.outputs_intact(id)
    }

    fn cancel_job(&self, id: u64) -> Result<(), BackendError> {
        self.remove_job(id, false)
    }

    fn remove_job(&self, id: u64, delete_outputs: bool) -> Result<(), BackendError> {
        self.runner.remove_job(id, delete_outputs)?;
        let mut side = self.side();
        side.edits.remove(&id);
        Ok(())
    }

    fn move_to_album(&self, file_id: u64, to_job: Option<u64>) -> Result<u64, BackendError> {
        Ok(self.runner.move_to_album(file_id, to_job)?)
    }

    // ---------- Split ----------

    fn manual_split(&self, job_id: u64) -> Result<SplitView, BackendError> {
        self.analysis(&self.long_job(job_id)?)?;
        self.split_view(job_id)
    }

    fn split(&self, job_id: u64) -> Result<SplitView, BackendError> {
        self.split_view(job_id)
    }

    fn waveform(
        &self,
        job_id: u64,
        from_ms: u64,
        to_ms: u64,
        buckets: u32,
    ) -> Result<Waveform, BackendError> {
        let a = self.analysis(&self.long_job(job_id)?)?;
        let to_ms = to_ms.min(a.length_ms());
        if from_ms >= to_ms || buckets == 0 || buckets > 20_000 {
            return Err(invalid(InvalidCode::WaveformRange));
        }
        Ok(Waveform {
            from_ms,
            to_ms,
            peaks: a.waveform(from_ms, to_ms, buckets as usize),
        })
    }

    fn set_manual_cuts(
        &self,
        job_id: u64,
        original: SplitView,
        cuts_ms: Vec<u64>,
        ends_ms: Vec<Option<u64>>,
    ) -> Result<SplitView, BackendError> {
        let job = self.long_job(job_id)?;
        let length = self.analysis(&job)?.length_ms();
        if job.split_points != original.points
            || job.end_ms != original.end_ms
            || length != original.length_ms
        {
            return Err(invalid(InvalidCode::CutsChanged));
        }
        let (points, end_ms) =
            crate::api::manual_points(&job, length, &cuts_ms, &ends_ms, || self.new_id())?;
        if !cfg!(target_os = "android") {
            self.runner.verify_timing_source(&job.files[0])?;
        }
        self.save_points(job, points, end_ms, Some(original))
    }

    fn add_split_point(&self, job_id: u64, at_ms: u64) -> Result<SplitView, BackendError> {
        let id = self.new_id();
        self.edit_points(job_id, |job, points| {
            inside(self.split_view(job.id)?.length_ms, at_ms)?;
            clear_of(points, None, at_ms)?;
            points.push(SplitPoint {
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
        self.edit_points(job_id, |_, points| {
            let before = points.len();
            points.retain(|p| p.id != point_id);
            if points.len() == before {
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
        self.edit_points(job_id, |job, points| {
            inside(self.split_view(job.id)?.length_ms, at_ms)?;
            clear_of(points, Some(point_id), at_ms)?;
            let p = point(points, point_id)?;
            p.at_ms = at_ms;
            p.check = false;
            Ok(())
        })
    }

    fn snap_to_silence(&self, job_id: u64, point_id: u64) -> Result<SplitView, BackendError> {
        let job = self.long_job(job_id)?;
        let a = self.analysis(&job)?;
        let threshold = self.runner.settings().silence_threshold_db;
        self.edit_points(job_id, |_, points| {
            points.sort_by_key(|p| p.at_ms);
            let i = points
                .iter()
                .position(|p| p.id == point_id)
                .ok_or_else(|| not_found("Split point"))?;
            let from = if i == 0 { 0 } else { points[i - 1].at_ms };
            let to = points.get(i + 1).map_or(a.length_ms(), |p| p.at_ms);
            let at = split::snap_point(&a, points[i].at_ms, threshold, from..to)
                .ok_or_else(|| invalid(InvalidCode::NoQuietPoint))?;
            points[i].at_ms = at;
            points[i].check = false;
            Ok(())
        })
    }

    fn set_side_start(
        &self,
        job_id: u64,
        point_id: u64,
        on: bool,
    ) -> Result<SplitView, BackendError> {
        self.edit_points(job_id, |_, points| {
            point(points, point_id)?.starts_side = on;
            Ok(())
        })
    }

    fn mark_checked(&self, job_id: u64, point_id: u64) -> Result<SplitView, BackendError> {
        self.edit_points(job_id, |_, points| {
            point(points, point_id)?.check = false;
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
        probe
            .validate()
            .map_err(|e| BackendError::other(e.to_string()))?;
        let job = self.long_job(job_id)?;
        let a = self.analysis(&job)?;
        let found = split::detect_silence(&a, threshold_db, min_silence_ms as u64);
        let ids: Vec<u64> = found.iter().map(|_| self.new_id()).collect();
        self.side().edits.entry(job_id).or_default().detect = Some((threshold_db, min_silence_ms));
        self.replace_points(job_id, |_, points| {
            *points = found
                .iter()
                .zip(ids)
                .map(|(p, id)| SplitPoint {
                    id,
                    at_ms: p.at_ms,
                    check: p.check,
                    starts_side: p.starts_side,
                    gap_from_ms: None,
                })
                .collect();
            Ok(())
        })
    }

    fn set_track_count(&self, job_id: u64, count: u32) -> Result<SplitView, BackendError> {
        if count == 0 {
            return Err(invalid(InvalidCode::AtLeastOneTrack));
        }
        let job = self.long_job(job_id)?;
        let a = self.analysis(&job)?;
        let settings = self.runner.settings();
        let (threshold, min) = self
            .side()
            .edits
            .get(&job_id)
            .and_then(|e| e.detect)
            .unwrap_or((settings.silence_threshold_db, settings.min_silence_ms));
        let gaps = split::gaps(&a, threshold, min as u64);
        let (kept, missing) = split::strongest(&gaps, count);
        if missing > 0 {
            return Err(invalid(InvalidCode::TracksMissing {
                found: count - missing,
                missing,
            }));
        }
        let ids: Vec<u64> = kept.iter().map(|_| self.new_id()).collect();
        self.replace_points(job_id, |_, points| {
            *points = kept
                .iter()
                .zip(ids)
                .map(|(g, id)| {
                    let at_ms = g.middle_ms();
                    let old = points.iter().find(|p| p.at_ms == at_ms);
                    SplitPoint {
                        id: old.map_or(id, |p| p.id),
                        at_ms,
                        check: false,
                        starts_side: old
                            .map_or(g.len_ms() >= split::SIDE_SILENCE_MS, |p| p.starts_side),
                        gap_from_ms: None,
                    }
                })
                .collect();
            Ok(())
        })
    }

    fn undo_split(&self, job_id: u64) -> Result<SplitView, BackendError> {
        self.undo_or_redo(job_id, true)
    }

    fn redo_split(&self, job_id: u64) -> Result<SplitView, BackendError> {
        self.undo_or_redo(job_id, false)
    }

    fn set_tracklist_only(&self, job_id: u64, on: bool) -> Result<(), BackendError> {
        self.long_job(job_id)?;
        Ok(self.runner.set_tracklist_only(job_id, on)?)
    }

    // ---------- Release ----------

    fn candidates(&self, job_id: u64) -> Result<CandidatesView, BackendError> {
        let v = self.runner.candidates(job_id)?;
        Ok(CandidatesView {
            hints: v.hints,
            candidates: v.candidates,
            picked_release_id: v.picked_release_id,
            auto_picked: v.auto_picked,
        })
    }

    fn set_hints(
        &self,
        job_id: u64,
        artist: Option<String>,
        album: Option<String>,
    ) -> Result<CandidatesView, BackendError> {
        let mut hints = self.runner.job(job_id)?.hints;
        let typed = |s: Option<String>| {
            s.map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .map(|text| Guess {
                    text,
                    confidence: 100,
                })
        };
        hints.artist = typed(artist);
        hints.album = typed(album);
        self.runner.set_hints(job_id, hints)?;
        self.candidates(job_id)
    }

    fn compare_lengths(
        &self,
        job_id: u64,
        release_id: String,
    ) -> Result<Vec<LengthPair>, BackendError> {
        let job = self.runner.job(job_id)?;
        let release = self.release_details(job_id, &release_id)?;
        let file_lengths: Vec<u64> = if job.kind == JobKind::SplitLongFile {
            self.runner
                .segments(job_id)?
                .iter()
                .map(|s| s.length_ms)
                .collect()
        } else {
            job.files.iter().map(|f| f.length_ms).collect()
        };
        let n = release.tracks.len().max(file_lengths.len());
        Ok((0..n)
            .map(|i| {
                let t = release.tracks.get(i);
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
        Ok(self.runner.use_release(job_id, &release_id)?)
    }

    // ---------- Tags ----------

    fn tag_preview(&self, job_id: u64) -> Result<TagPreview, BackendError> {
        Ok(self.runner.tag_preview(job_id)?)
    }

    fn choose_lyrics(
        &self,
        job_id: u64,
        track: u32,
        song_id: Option<u64>,
    ) -> Result<(), BackendError> {
        Ok(self.runner.choose_lyrics(job_id, track, song_id)?)
    }

    fn start_manual(&self, job_id: u64, selection: Vec<u64>) -> Result<ManualDraft, BackendError> {
        Ok(self.runner.start_manual(job_id, selection)?)
    }

    fn set_manual(&self, job_id: u64, draft: ManualDraft) -> Result<(), BackendError> {
        self.hand_edit(job_id);
        Ok(self.runner.set_manual(job_id, draft)?)
    }

    fn set_manual_cover(&self, job_id: u64, picture: Vec<u8>) -> Result<(), BackendError> {
        self.hand_edit(job_id);
        Ok(self.runner.set_manual_cover(job_id, &picture)?)
    }

    fn manual_values(&self, job_id: u64) -> Result<ManualValues, BackendError> {
        Ok(self.runner.manual_values(job_id)?)
    }

    fn manual_cover(
        &self,
        job_id: u64,
        file_id: Option<u64>,
    ) -> Result<Option<Vec<u8>>, BackendError> {
        Ok(self.runner.manual_cover(job_id, file_id)?)
    }

    fn discard_manual(&self, job_id: u64) -> Result<(), BackendError> {
        if let Some(s) = self.side().searches.remove(&job_id) {
            s.searches.hand_edit();
        }
        Ok(self.runner.discard_manual(job_id)?)
    }

    fn manual_search(
        &self,
        job_id: u64,
        query: Query,
        offset: u32,
    ) -> Result<Option<Page>, BackendError> {
        let searches = self.searches(job_id)?;
        let mb = self.search_client()?;
        let ticket = self.begin(job_id, &searches);
        late(
            mb.musicbrainz
                .search_page(&query, offset, &searches, ticket),
        )
    }

    fn manual_edition(
        &self,
        job_id: u64,
        release_id: String,
    ) -> Result<Option<EditionView>, BackendError> {
        let searches = self.searches(job_id)?;
        let mb = self.search_client()?;
        let ticket = self.begin(job_id, &searches);
        let Some(release) = late(mb.musicbrainz.edition(&release_id, &searches, ticket))? else {
            return Ok(None);
        };
        let picked = Picked::new(release, self.local_tracks(job_id)?);
        let view = picked.view();
        let mut side = self.side();
        if !searches.is_current(ticket) {
            return Ok(None);
        }
        side.searches.entry(job_id).or_default().picked = Some(picked);
        Ok(Some(view))
    }

    fn manual_pair(
        &self,
        job_id: u64,
        source: RowSource,
        track: Option<TrackRef>,
    ) -> Result<TrackPairing, BackendError> {
        self.side()
            .searches
            .get_mut(&job_id)
            .and_then(|s| s.picked.as_mut())
            .ok_or_else(|| not_found("Edition"))?
            .assign(source, track)
    }

    fn manual_import(&self, job_id: u64, fields: ImportFields) -> Result<Imported, BackendError> {
        let draft = self.draft(job_id)?;
        let side = self.side();
        let picked = side
            .searches
            .get(&job_id)
            .and_then(|s| s.picked.as_ref())
            .ok_or_else(|| not_found("Edition"))?;
        Ok(picked.import(&draft, fields))
    }

    fn manual_import_song(
        &self,
        job_id: u64,
        source: RowSource,
        artist: String,
        appearance: Appearance,
        fields: ImportFields,
    ) -> Result<Imported, BackendError> {
        let draft = self.draft(job_id)?;
        if !self
            .runner
            .manual_values(job_id)?
            .songs
            .iter()
            .any(|s| s.source == source)
        {
            return Err(not_found("Row"));
        }
        Ok(pairing::import_song(
            &draft,
            source,
            &artist,
            &appearance,
            fields,
        ))
    }

    fn manual_cover_images(
        &self,
        job_id: u64,
        release_id: String,
    ) -> Result<Option<Vec<CoverImage>>, BackendError> {
        let searches = self.searches(job_id)?;
        let mb = self.search_client()?;
        let ticket = self.begin(job_id, &searches);
        late(mb.musicbrainz.cover_images(&release_id, &searches, ticket))
    }

    fn manual_cover_thumbnail(
        &self,
        job_id: u64,
        release_id: String,
        image: Option<CoverImage>,
    ) -> Result<Option<Vec<u8>>, BackendError> {
        let searches = self.searches(job_id)?;
        let mb = self.search_client()?;
        let ticket = self.last(job_id, &searches);
        Ok(late(
            mb.musicbrainz
                .cover_thumbnail(&release_id, image.as_ref(), &searches, ticket),
        )?
        .flatten())
    }

    fn take_manual_cover(
        &self,
        job_id: u64,
        release_id: String,
        image: Option<CoverImage>,
    ) -> Result<bool, BackendError> {
        self.draft(job_id)?;
        let searches = self.searches(job_id)?;
        let mb = self.search_client()?;
        let ticket = self.last(job_id, &searches);
        let size = self.runner.settings().cover_size;
        let fetched =
            late(
                mb.musicbrainz
                    .fetch_cover(&release_id, image.as_ref(), size, &searches, ticket),
            )?;
        let Some(cover) = fetched.flatten() else {
            return Ok(false);
        };
        if !searches.is_current(ticket) {
            return Ok(false);
        }
        self.runner.set_manual_cover(job_id, &cover.bytes)?;
        Ok(true)
    }

    fn match_to_track(
        &self,
        job_id: u64,
        index: u32,
        track_number: Option<String>,
    ) -> Result<TagPreview, BackendError> {
        let track = match track_number {
            None => None,
            Some(number) => {
                let v = self.runner.candidates(job_id)?;
                let picked = v
                    .picked_release_id
                    .ok_or_else(|| invalid(InvalidCode::NoRelease))?;
                let release = v
                    .candidates
                    .into_iter()
                    .find(|c| {
                        c.release.id == picked || c.versions.iter().any(|v| v.release_id == picked)
                    })
                    .map(|c| c.release)
                    .ok_or_else(|| not_found("Release"))?;
                Some(
                    release
                        .tracks
                        .iter()
                        .position(|t| t.number == number)
                        .ok_or_else(|| not_found(&format!("Track {number}")))?,
                )
            }
        };
        self.runner.match_to_track(job_id, index as usize, track)?;
        self.tag_preview(job_id)
    }

    fn write(&self, job_id: u64, split_anyway: bool) -> Result<WriteOutcome, BackendError> {
        let w = if cfg!(target_os = "android") {
            self.runner.write(job_id, split_anyway)?
        } else {
            self.runner.write_verified(job_id, split_anyway)?
        };
        Ok(WriteOutcome {
            history_id: w.history_id,
            files: w.files,
            folder: w.folder,
        })
    }

    fn export_cue(&self, job_id: u64) -> Result<String, BackendError> {
        Ok(self.runner.export_cue(job_id)?)
    }

    fn export_tracklist(&self, job_id: u64) -> Result<String, BackendError> {
        Ok(self.runner.export_tracklist(job_id)?)
    }

    // ---------- History ----------

    fn export_history_cue(&self, history_id: u64) -> Result<String, BackendError> {
        let entry = self
            .runner
            .history()
            .into_iter()
            .find(|h| h.id == history_id)
            .ok_or_else(|| not_found("History entry"))?;
        if !matches!(entry.what, Done::Split { .. } | Done::TracklistOnly { .. }) {
            return Err(invalid(InvalidCode::NoCueSheet));
        }
        // The history entry keeps the job's ID even after the job leaves the queue.
        Ok(self.runner.export_cue(history_id)?)
    }

    fn forget_completed(&self) -> Result<(), BackendError> {
        Real::forget_completed(self)
    }

    fn history(&self) -> Vec<HistoryEntry> {
        self.runner.history()
    }

    fn clear_history(&self, ids: Vec<u64>) -> Result<(), BackendError> {
        Ok(self.runner.clear_history(&ids)?)
    }

    fn undo(&self, history_id: u64) -> Result<(), BackendError> {
        Ok(self.runner.undo(history_id)?)
    }

    fn change_release(&self, history_id: u64) -> Result<u64, BackendError> {
        Ok(self.runner.change_release(history_id)?)
    }

    // ---------- Settings and the app's data ----------

    fn settings(&self) -> Settings {
        self.runner.settings()
    }

    fn set_settings(&self, settings: Settings) -> Result<(), BackendError> {
        settings
            .validate()
            .map_err(|e| BackendError::other(e.to_string()))?;
        self.runner.set_settings(settings.clone())?;
        self.live.apply(&settings);
        Ok(())
    }

    fn cache_bytes(&self) -> u64 {
        dir_bytes(&self.runner.cache_dir())
    }

    fn clear_cache(&self) {
        let dir = self.runner.cache_dir();
        if let Ok(entries) = fs::read_dir(&dir) {
            for e in entries.flatten() {
                let p = e.path();
                let _ = if p.is_dir() {
                    fs::remove_dir_all(&p)
                } else {
                    fs::remove_file(&p)
                };
            }
        }
        self.tell(&[Change::Settings]);
    }
}

fn inside(length_ms: u64, at_ms: u64) -> Result<(), BackendError> {
    if at_ms == 0 || at_ms >= length_ms {
        return Err(invalid(InvalidCode::PointOutside));
    }
    Ok(())
}

/// No two split points within 1 s of each other.
fn clear_of(points: &[SplitPoint], moving: Option<u64>, at_ms: u64) -> Result<(), BackendError> {
    if points
        .iter()
        .any(|p| Some(p.id) != moving && p.at_ms.abs_diff(at_ms) < 1_000)
    {
        return Err(invalid(InvalidCode::PointTooClose));
    }
    Ok(())
}

fn point(points: &mut [SplitPoint], id: u64) -> Result<&mut SplitPoint, BackendError> {
    points
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or_else(|| not_found("Split point"))
}

#[cfg(test)]
mod tests;
