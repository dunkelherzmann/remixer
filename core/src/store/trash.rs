//! The app's Trash (§11): files moved under the store's folder with where they came from, so Restore puts them back.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::file::sync_dir;
use super::StoreError;
use crate::model::TrashItem;

/// A Trash item with where each of its files came from and where it is kept.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct TrashRecord {
    pub item: TrashItem,
    pub files: Vec<TrashedFile>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct TrashedFile {
    /// The path it was written to, and is restored to.
    pub original: String,
    /// Its name inside the item's own folder under trash/.
    pub kept: String,
}

pub(super) fn io_error(path: &Path, e: io::Error) -> StoreError {
    StoreError::Io {
        path: path.display().to_string(),
        cause: e.to_string(),
    }
}

/// Moves a file, also between file systems (the app's own storage and the shared Music folder): there it copies to a
/// temporary file, syncs it, renames it into place and only then removes the original.
pub(super) fn move_file(from: &Path, to: &Path) -> Result<(), StoreError> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(|e| io_error(parent, e))?;
    }
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    let tmp = move_tmp(to);
    let copied = (|| {
        fs::copy(from, &tmp)?;
        File::options().write(true).open(&tmp)?.sync_all()?;
        fs::rename(&tmp, to)?;
        sync_dir(to.parent().unwrap_or(Path::new(".")))
    })();
    if let Err(e) = copied {
        let _ = fs::remove_file(&tmp);
        return Err(io_error(from, e));
    }
    fs::remove_file(from).map_err(|e| io_error(from, e))
}

/// Where a move between file systems copies to before its rename: `.hrx-move-NAME`, ending in the file's own
/// extension, since Android's shared Music folder lets an app create only audio files there.
pub(super) fn move_tmp(to: &Path) -> PathBuf {
    let name = to
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default();
    to.with_file_name(format!(".hrx-move-{name}"))
}

/// The folder an item's files are kept in.
pub(super) fn item_dir(trash_dir: &Path, id: u64) -> PathBuf {
    trash_dir.join(id.to_string())
}

/// Whether the items' kept files can all go back: nothing else now has one of their names, and no two of them go
/// to the same place (two Undos of a job written twice). A file no longer kept is back already.
pub(super) fn check_restorable(
    trash_dir: &Path,
    records: &[TrashRecord],
) -> Result<(), StoreError> {
    let mut places = std::collections::HashSet::new();
    for record in records {
        for file in &record.files {
            let kept = item_dir(trash_dir, record.item.id).join(&file.kept);
            if !kept.exists() {
                continue;
            }
            let original = Path::new(&file.original);
            let in_the_way = original.exists() && !same_contents(&kept, original);
            if in_the_way || !places.insert(file.original.clone()) {
                return Err(StoreError::InTheWay(file.original.clone()));
            }
        }
    }
    Ok(())
}

/// Puts an item's files back; a file already back (a Restore killed midway) is left as it is.
pub(super) fn put_back(trash_dir: &Path, record: &TrashRecord) -> Result<(), StoreError> {
    for file in &record.files {
        let kept = item_dir(trash_dir, record.item.id).join(&file.kept);
        let original = Path::new(&file.original);
        if !kept.exists() {
            // Put back by an earlier Restore killed midway.
            continue;
        }
        if original.exists() && same_contents(&kept, original) {
            // A move between file systems killed before the original went: it is back already.
            fs::remove_file(&kept).map_err(|e| io_error(&kept, e))?;
        } else if original.exists() {
            // Never over another file (move_file's rename would replace it).
            return Err(StoreError::InTheWay(file.original.clone()));
        } else {
            move_file(&kept, original)?;
        }
    }
    Ok(())
}

/// Whether two files hold the same bytes: lengths first, then 64 KiB at a time (a long mix needn't fit in memory).
fn same_contents(a: &Path, b: &Path) -> bool {
    use std::io::Read;
    let (Ok(ma), Ok(mb)) = (fs::metadata(a), fs::metadata(b)) else {
        return false;
    };
    let (Ok(mut fa), Ok(mut fb)) = (File::open(a), File::open(b)) else {
        return false;
    };
    if ma.len() != mb.len() {
        return false;
    }
    let (mut ba, mut bb) = (vec![0; 64 * 1024], vec![0; 64 * 1024]);
    loop {
        let Ok(n) = fa.read(&mut ba) else {
            return false;
        };
        if n == 0 {
            return true;
        }
        if fb.read_exact(&mut bb[..n]).is_err() || ba[..n] != bb[..n] {
            return false;
        }
    }
}

/// Removes what a move between file systems ([`move_file`]) killed while copying left: the half-copied
/// [`move_tmp`] beside a file going back (in the Music folder) or beside its kept copy (in the Trash). Only those
/// exact names go.
pub(super) fn remove_half_moves(trash_dir: &Path, records: &[TrashRecord]) {
    for record in records {
        for file in &record.files {
            let kept = item_dir(trash_dir, record.item.id).join(&file.kept);
            for half in [move_tmp(Path::new(&file.original)), move_tmp(&kept)] {
                if half.is_file() {
                    let _ = fs::remove_file(&half);
                }
            }
        }
    }
}

/// Removes kept folders no record names: what Delete Forever left when killed after saving the records.
pub(super) fn remove_orphans(trash_dir: &Path, records: &[TrashRecord]) {
    let Ok(entries) = fs::read_dir(trash_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let named = name
            .parse::<u64>()
            .is_ok_and(|id| records.iter().any(|r| r.item.id == id));
        if entry.path().is_dir() && !named {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}
