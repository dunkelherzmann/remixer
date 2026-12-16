//! The app's own data on the phone (spec §8, §11, §12): settings with their defaults, the queue's jobs (so they
//! survive closing the app and restarting the phone), History with where each job's files went and what Undo needs,
//! the app's Trash, backup to one file and restore from it, and crash reports offered at the next start.
//!
//! Everything lives under one folder:
//! - `data/`: `settings.json`, `queue.json`, `history.json`, `history/<id>.json` (a History entry's kept old tags),
//!   `ids.json` (the next id) and `cache/` (the answer cache, R05's folder). This is what a backup holds.
//! - `trash/`: `trash.json` and `<id>/`, each Trash item's files.
//! - `crashes/`: one text file per crash report.
//!
//! Every file is written atomically (`file::write_atomic`), so a killed write leaves the last good file. Each JSON
//! file carries a format number: an unreadable or newer file is an error that names it, never an empty app.

mod backup;
mod crash;
mod file;
mod trash;

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::{BadSetting, HistoryEntry, Id, Job, Settings, TrashItem, TrashedBy};
use crate::tags::OldTags;
pub use crash::CrashReport;
pub(crate) use file::write_atomic;
use file::{HISTORY, IDS, OLD_TAGS, QUEUE, SETTINGS, TRASH};
use trash::{TrashRecord, TrashedFile};

/// What went wrong with the app's data, worded for the message the app shows.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{what} can't be read ({file}): {cause}")]
    Unreadable {
        what: &'static str,
        file: String,
        cause: String,
    },
    #[error("{what} ({file}) was saved by a newer version of the app")]
    Newer { what: &'static str, file: String },
    #[error("{what} can't be saved ({file}): {cause}")]
    Unwritable {
        what: &'static str,
        file: String,
        cause: String,
    },
    #[error(transparent)]
    Invalid(#[from] BadSetting),
    #[error("nothing has the id {0} (already gone)")]
    NotFound(Id),
    /// Restore refused: another file now has this name.
    #[error("{0} is in the way: another file has that name now")]
    InTheWay(String),
    #[error("{path}: {cause}")]
    Io { path: String, cause: String },
    #[error("the backup can't be used: {0}")]
    BadBackup(String),
}

/// A finished job as History keeps it: the entry the screen shows and what Undo needs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HistoryRecord {
    pub entry: HistoryEntry,
    /// The files it wrote (split tracks, tagged copies, the tracklist): Undo removes only verified outputs.
    pub written: Vec<String>,
    /// The files it tagged in place, each with its old tags: Undo puts them back.
    pub in_place: Vec<(String, OldTags)>,
    /// A long file's cue sheet as written, with its matched titles: the job's lookups live in memory only, so after
    /// a restart History's Export Cue Sheet… reads it from here.
    pub cue: Option<String>,
}

/// One line of history.json; the old tags are in a file of their own, since covers make them big.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct HistoryLine {
    #[serde(default)]
    cleared: bool,
    entry: HistoryEntry,
    written: Vec<String>,
    #[serde(default)]
    has_old_tags: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cue: Option<String>,
}

/// The id after `used` (1 when none is used); the last possible id can't be followed, so data holding it is refused.
fn after(used: Option<Id>, dir: &Path) -> Result<Id, StoreError> {
    match used {
        None => Ok(1),
        Some(id) => id.checked_add(1).ok_or_else(|| no_ids_left(dir)),
    }
}

fn no_ids_left(dir: &Path) -> StoreError {
    StoreError::Unreadable {
        what: IDS.what,
        file: dir.join(IDS.name).display().to_string(),
        cause: "no ids are left after the ones in use".into(),
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Ids {
    next: Id,
}

/// The data under `data/`, loaded.
#[derive(Debug)]
struct Data {
    settings: Settings,
    queue: Vec<Job>,
    /// Oldest first.
    history: Vec<HistoryLine>,
    next_id: Id,
}

impl Data {
    fn load(dir: &Path) -> Result<Data, StoreError> {
        let settings: Settings = file::load(dir, SETTINGS)?.unwrap_or_default();
        let queue: Vec<Job> = file::load(dir, QUEUE)?.unwrap_or_default();
        let history: Vec<HistoryLine> = file::load(dir, HISTORY)?.unwrap_or_default();
        let ids: Ids = file::load(dir, IDS)?.unwrap_or_default();
        // Never below an id already in use, whatever ids.json says.
        let used = queue
            .iter()
            .map(|j| j.id)
            .chain(history.iter().map(|h| h.entry.id))
            .max();
        let next_id = ids.next.max(after(used, dir)?).max(1);
        if next_id == Id::MAX {
            return Err(no_ids_left(dir));
        }
        Ok(Data {
            settings,
            queue,
            history,
            next_id,
        })
    }
}

/// The app's data, open. Every change is on disk before the call returns.
#[derive(Debug)]
pub struct Store {
    root: PathBuf,
    data: Data,
    trash: Vec<TrashRecord>,
}

impl Store {
    /// Opens the data under `root` (made when missing), first finishing or undoing a restore that was killed and
    /// clearing what killed writes left behind.
    pub fn open(root: impl AsRef<Path>) -> Result<Store, StoreError> {
        let root = root.as_ref().to_path_buf();
        recover_restore(&root)?;
        fs::create_dir_all(root.join("data")).map_err(|e| trash::io_error(&root, e))?;
        for dir in [
            root.join("data"),
            root.join("data/history"),
            root.join("trash"),
        ] {
            file::remove_tmp_files(&dir);
        }
        let data = Data::load(&root.join("data"))?;
        let trash: Option<Vec<TrashRecord>> = file::load(&root.join("trash"), TRASH)?;
        // Without trash.json no kept folder can be told from an orphan, so none is removed.
        if let Some(records) = &trash {
            trash::remove_orphans(&root.join("trash"), records);
            trash::remove_half_moves(&root.join("trash"), records);
        }
        let trash = trash.unwrap_or_default();
        let mut store = Store { root, data, trash };
        let used = store.trash.iter().map(|r| r.item.id).max();
        store.data.next_id = store.data.next_id.max(after(used, &store.trash_dir())?);
        Ok(store)
    }

    fn data_dir(&self) -> PathBuf {
        self.root.join("data")
    }

    fn trash_dir(&self) -> PathBuf {
        self.root.join("trash")
    }

    /// A new id, unique for the app's whole life (saved before it is handed out).
    pub fn new_id(&mut self) -> Result<Id, StoreError> {
        let id = self.data.next_id;
        let next = after(Some(id), &self.data_dir())?;
        file::save(&self.data_dir(), IDS, &Ids { next })?;
        self.data.next_id = next;
        Ok(id)
    }

    // Settings

    pub fn settings(&self) -> &Settings {
        &self.data.settings
    }

    /// Saves the settings after checking every value; a value out of range is `Invalid`, naming the setting.
    pub fn set_settings(&mut self, settings: Settings) -> Result<(), StoreError> {
        settings.validate()?;
        file::save(&self.data_dir(), SETTINGS, &settings)?;
        self.data.settings = settings;
        Ok(())
    }

    // The queue

    pub fn queue(&self) -> &[Job] {
        &self.data.queue
    }

    /// Saves the whole queue, in its order (the job runner calls it on every change of a job).
    pub fn save_queue(&mut self, jobs: Vec<Job>) -> Result<(), StoreError> {
        file::save(&self.data_dir(), QUEUE, &jobs)?;
        // As at the next start: never below an id the queue holds.
        if let Some(used) = jobs.iter().map(|j| j.id).max() {
            self.data.next_id = self.data.next_id.max(used.saturating_add(1));
        }
        self.data.queue = jobs;
        Ok(())
    }

    // History

    /// Job ids whose output was undone. Reading the queue needs no tag backups or path lists.
    pub(crate) fn undone_ids(&self) -> impl Iterator<Item = Id> + '_ {
        self.data
            .history
            .iter()
            .filter(|line| line.entry.undone_ms.is_some())
            .map(|line| line.entry.id)
    }

    /// History's entries, newest first.
    pub fn history(&self) -> Vec<HistoryEntry> {
        self.commits()
            .filter(|line| !line.cleared)
            .map(|line| line.entry.clone())
            .collect()
    }

    /// Recovery and output protection must see writes even after History is cleared.
    pub(crate) fn committed_history(&self) -> Vec<HistoryEntry> {
        self.commits().map(|line| line.entry.clone()).collect()
    }

    fn commits(&self) -> impl Iterator<Item = &HistoryLine> {
        self.data.history.iter().rev()
    }

    /// Only affect rows the user selected. A new write during confirmation stays visible.
    pub fn clear_history(&mut self, ids: &[Id]) -> Result<(), StoreError> {
        let ids: std::collections::HashSet<_> = ids.iter().copied().collect();
        let mut history = self.data.history.clone();
        let mut changed = false;
        for line in &mut history {
            if !line.cleared && ids.contains(&line.entry.id) {
                line.cleared = true;
                changed = true;
            }
        }
        if changed {
            self.save_history(history)?;
        }
        Ok(())
    }

    /// Revoke Undo and discard tag backups only once the queue and recovery
    /// journals no longer depend on these commits. Persist the ID floor first.
    pub(crate) fn forget_commits(
        &mut self,
        ids: &std::collections::HashSet<Id>,
    ) -> Result<(), StoreError> {
        if ids.is_empty() {
            return Ok(());
        }
        file::save(
            &self.data_dir(),
            IDS,
            &Ids {
                next: self.data.next_id,
            },
        )?;
        for id in ids {
            let path = self.old_tags_path(*id);
            if let Err(e) = fs::remove_file(&path) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    return Err(trash::io_error(&path, e));
                }
            }
        }
        let mut history = self.data.history.clone();
        history.retain(|line| !ids.contains(&line.entry.id));
        self.save_history(history)
    }

    pub(crate) fn require_visible(&self, id: Id) -> Result<(), StoreError> {
        if self
            .commits()
            .any(|line| !line.cleared && line.entry.id == id)
        {
            Ok(())
        } else {
            Err(StoreError::NotFound(id))
        }
    }

    fn old_tags_path(&self, id: Id) -> PathBuf {
        self.data_dir().join("history").join(format!("{id}.json"))
    }

    /// Adds a finished job to History; its old tags are saved first, so the entry never lacks them.
    pub fn add_history(&mut self, record: HistoryRecord) -> Result<(), StoreError> {
        let id = record.entry.id;
        let has_old_tags = !record.in_place.is_empty();
        if has_old_tags {
            file::save_named(&self.old_tags_path(id), OLD_TAGS, &record.in_place)?;
        }
        let mut history = self.data.history.clone();
        history.retain(|line| line.entry.id != id);
        history.push(HistoryLine {
            cleared: false,
            entry: record.entry,
            written: record.written,
            has_old_tags,
            cue: record.cue.clone(),
        });
        self.save_history(history)?;
        self.data.next_id = self.data.next_id.max(id.saturating_add(1));
        Ok(())
    }

    fn save_history(&mut self, history: Vec<HistoryLine>) -> Result<(), StoreError> {
        file::save(&self.data_dir(), HISTORY, &history)?;
        self.data.history = history;
        Ok(())
    }

    /// A History entry with what Undo needs.
    pub fn history_record(&self, id: Id) -> Result<HistoryRecord, StoreError> {
        self.require_visible(id)?;
        self.write_record(id)
    }

    pub(crate) fn write_record(&self, id: Id) -> Result<HistoryRecord, StoreError> {
        let line = self
            .data
            .history
            .iter()
            .find(|line| line.entry.id == id)
            .ok_or(StoreError::NotFound(id))?;
        let in_place = if line.has_old_tags {
            let path = self.old_tags_path(id);
            file::load_named(&path, OLD_TAGS)?.ok_or_else(|| StoreError::Unreadable {
                what: OLD_TAGS,
                file: path.display().to_string(),
                cause: "the file is missing".into(),
            })?
        } else {
            vec![]
        };
        Ok(HistoryRecord {
            entry: line.entry.clone(),
            written: line.written.clone(),
            in_place,
            cue: line.cue.clone(),
        })
    }

    /// Notes that Undo was used on an entry (then it can't be undone again).
    pub fn mark_undone(&mut self, id: Id, when_ms: u64) -> Result<(), StoreError> {
        let mut history = self.data.history.clone();
        let line = history
            .iter_mut()
            .find(|line| line.entry.id == id)
            .ok_or(StoreError::NotFound(id))?;
        line.entry.undone_ms = Some(when_ms);
        self.save_history(history)
    }

    // The Trash

    /// The Trash's items, newest first.
    pub fn trash(&self) -> Vec<TrashItem> {
        self.trash.iter().rev().map(|r| r.item.clone()).collect()
    }

    fn save_trash(&mut self, records: Vec<TrashRecord>) -> Result<(), StoreError> {
        file::save(&self.trash_dir(), TRASH, &records)?;
        self.trash = records;
        Ok(())
    }

    /// Moves files (a job's output, or one file) to the Trash as one item, and gives its id. The item is saved
    /// before any file moves, so a kill midway leaves every file either in place or in the Trash.
    pub fn move_to_trash(
        &mut self,
        title: &str,
        why: TrashedBy,
        files: &[PathBuf],
        when_ms: u64,
    ) -> Result<Id, StoreError> {
        let mut bytes = 0;
        for path in files {
            bytes += fs::metadata(path)
                .map_err(|e| trash::io_error(path, e))?
                .len();
        }
        let folder = files
            .first()
            .and_then(|p| p.parent())
            .map(|p| p.to_string_lossy().into_owned());
        let id = self.new_id()?;
        let record = TrashRecord {
            item: TrashItem {
                id,
                title: title.into(),
                files: files.len() as u32,
                bytes,
                folder: folder.unwrap_or_default(),
                why,
                when_ms,
            },
            files: files
                .iter()
                .enumerate()
                .map(|(n, p)| TrashedFile {
                    original: p.to_string_lossy().into_owned(),
                    kept: n.to_string(),
                })
                .collect(),
        };
        let mut records = self.trash.clone();
        records.push(record.clone());
        self.save_trash(records)?;
        let dir = trash::item_dir(&self.trash_dir(), id);
        for (n, (path, file)) in files.iter().zip(&record.files).enumerate() {
            if let Err(e) = trash::move_file(path, &dir.join(&file.kept)) {
                // Put back what already moved and drop the item; if that fails too, the item stays to restore.
                let moved = TrashRecord {
                    files: record.files[..n].to_vec(),
                    ..record.clone()
                };
                if trash::put_back(&self.trash_dir(), &moved).is_ok() {
                    self.forget(&[id])?;
                }
                return Err(e);
            }
        }
        Ok(id)
    }

    fn records(&self, ids: &[Id]) -> Result<Vec<TrashRecord>, StoreError> {
        ids.iter()
            .map(|id| {
                self.trash
                    .iter()
                    .find(|r| r.item.id == *id)
                    .cloned()
                    .ok_or(StoreError::NotFound(*id))
            })
            .collect()
    }

    /// Restore: puts the items' files back where they were. Refuses, changing nothing, when another file now has
    /// one of their names.
    pub fn restore(&mut self, ids: &[Id]) -> Result<(), StoreError> {
        let records = self.records(ids)?;
        trash::check_restorable(&self.trash_dir(), &records)?;
        for record in &records {
            trash::put_back(&self.trash_dir(), record)?;
        }
        self.forget(ids)
    }

    /// Delete Forever: the items' files are removed for good.
    pub fn delete_forever(&mut self, ids: &[Id]) -> Result<(), StoreError> {
        self.records(ids)?;
        self.forget(ids)
    }

    /// Empty Trash (the screen asks first).
    pub fn empty_trash(&mut self) -> Result<(), StoreError> {
        let ids: Vec<Id> = self.trash.iter().map(|r| r.item.id).collect();
        self.forget(&ids)
    }

    /// Drops the items from the Trash's records, then their folders (an orphan folder is removed at the next start).
    fn forget(&mut self, ids: &[Id]) -> Result<(), StoreError> {
        let records = self
            .trash
            .iter()
            .filter(|r| !ids.contains(&r.item.id))
            .cloned()
            .collect();
        self.save_trash(records)?;
        for id in ids {
            let dir = trash::item_dir(&self.trash_dir(), *id);
            if dir.exists() {
                fs::remove_dir_all(&dir).map_err(|e| trash::io_error(&dir, e))?;
            }
        }
        Ok(())
    }

    // The cache

    /// The answer cache's folder (R05's `NetConfig::cache_dir`), inside the data so a backup holds it.
    pub fn cache_dir(&self) -> PathBuf {
        self.data_dir().join("cache")
    }

    // Backup and restore

    /// Back Up…: the app's data (settings, the queue, History with the kept old tags, the cache) as one file's bytes.
    pub fn back_up(&self) -> Result<Vec<u8>, StoreError> {
        backup::pack(&self.data_dir(), |rel| rel == COMPLETE)
    }

    /// Back Up… into a file, written atomically.
    pub fn back_up_to(&self, path: &Path) -> Result<(), StoreError> {
        let bytes = self.back_up()?;
        file::write_atomic(path, &bytes).map_err(|e| trash::io_error(path, e))
    }

    /// Restore from Backup…: replaces the app's data with the backup's (the Trash and crash reports stay). The whole
    /// backup is checked first; a damaged one is `BadBackup` and changes nothing. Ids never go back: one handed out
    /// after the backup is never handed out again.
    pub fn restore_backup(&mut self, bytes: &[u8]) -> Result<(), StoreError> {
        let files = backup::unpack(bytes)?;
        if files.iter().any(|(rel, _)| rel == COMPLETE) {
            return Err(StoreError::BadBackup(
                "it names a file the app keeps for itself".into(),
            ));
        }
        let new = self.root.join("data.new");
        let built = (|| {
            if new.exists() {
                fs::remove_dir_all(&new).map_err(|e| trash::io_error(&new, e))?;
            }
            for (rel, contents) in &files {
                let path = new.join(rel);
                fs::create_dir_all(path.parent().unwrap())
                    .map_err(|e| trash::io_error(&path, e))?;
                file::write_atomic(&path, contents).map_err(|e| trash::io_error(&path, e))?;
            }
            fs::create_dir_all(&new).map_err(|e| trash::io_error(&new, e))?;
            let data = Data::load(&new).map_err(|e| StoreError::BadBackup(e.to_string()))?;
            let next = data.next_id.max(self.data.next_id);
            file::save(&new, IDS, &Ids { next })?;
            file::write_atomic(&new.join(COMPLETE), b"").map_err(|e| trash::io_error(&new, e))?;
            Ok(())
        })();
        if let Err(e) = built {
            let _ = fs::remove_dir_all(&new);
            return Err(e);
        }
        let data = self.data_dir();
        let old = self.root.join("data.old");
        // With the data in place, a data.old is what an earlier Restore failed to clear: the rename can't go over it.
        if old.exists() && data.exists() {
            fs::remove_dir_all(&old).map_err(|e| trash::io_error(&old, e))?;
        }
        fs::rename(&data, &old).map_err(|e| trash::io_error(&data, e))?;
        let swap = file::sync_dir(&self.root).and_then(|_| fs::rename(&new, &data));
        if let Err(e) = swap {
            // An error, not a kill: the old data goes back at once rather than at the next start.
            if !data.exists() {
                let _ = fs::rename(&old, &data);
            }
            let _ = fs::remove_dir_all(&new);
            return Err(trash::io_error(&data, e));
        }
        file::sync_dir(&self.root).map_err(|e| trash::io_error(&self.root, e))?;
        let _ = fs::remove_file(data.join(COMPLETE));
        let _ = fs::remove_dir_all(&old);
        self.data = Data::load(&data)?;
        Ok(())
    }

    /// Restore from Backup… out of a file.
    pub fn restore_backup_from(&mut self, path: &Path) -> Result<(), StoreError> {
        let bytes = fs::read(path)
            .map_err(|e| StoreError::BadBackup(format!("{}: {e}", path.display())))?;
        self.restore_backup(&bytes)
    }

    // Crash reports

    /// Keeps a crash report under `root` (the folder `open` is given), without needing the store open: for the app's
    /// own crash handler.
    pub fn record_crash(root: impl AsRef<Path>, text: &str) -> Result<(), StoreError> {
        let root = root.as_ref();
        crash::record(root, text)
            .map(|_| ())
            .map_err(|e| trash::io_error(root, e))
    }

    /// Makes any panic in the core leave a crash report under `root`.
    pub fn install_crash_hook(root: impl AsRef<Path>) {
        crash::install_hook(root.as_ref().to_path_buf());
    }

    /// The crash reports kept from earlier runs, oldest first, to offer at the start.
    pub fn crash_reports(&self) -> Vec<CrashReport> {
        crash::list(&self.root)
    }

    /// Forgets the crash reports shown (sent or declined); one kept since stays for the next start.
    pub fn dismiss_crash_reports(&mut self, shown: &[CrashReport]) -> Result<(), StoreError> {
        let dir = crash::dir(&self.root);
        for report in shown {
            // Only a plain file name inside crashes/, whatever a caller hands in.
            let plain = Path::new(&report.name)
                .file_name()
                .is_some_and(|n| n == report.name.as_str());
            if !plain {
                continue;
            }
            let path = dir.join(&report.name);
            match fs::remove_file(&path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(trash::io_error(&path, e))
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// The mark written last into `data.new`, once it holds the whole backup.
const COMPLETE: &str = "COMPLETE";

/// After a restore killed midway: `data.new` complete takes the place of a missing `data`; otherwise the old data
/// comes back. Leftovers go.
fn recover_restore(root: &Path) -> Result<(), StoreError> {
    let (data, new, old) = (
        root.join("data"),
        root.join("data.new"),
        root.join("data.old"),
    );
    let io = |e| trash::io_error(&data, e);
    if !data.exists() {
        if new.join(COMPLETE).exists() {
            fs::rename(&new, &data).map_err(io)?;
        } else if old.exists() {
            fs::rename(&old, &data).map_err(io)?;
        }
    }
    let _ = fs::remove_file(data.join(COMPLETE));
    for leftover in [new, old] {
        if leftover.exists() {
            fs::remove_dir_all(&leftover).map_err(|e| trash::io_error(&leftover, e))?;
        }
    }
    Ok(())
}
