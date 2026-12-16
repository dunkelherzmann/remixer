//! Atomic writes and the data files' format numbers.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::StoreError;

/// The data files' format; a file with a higher number was saved by a newer app and is refused, not misread.
pub(super) const FORMAT: u32 = 1;

/// One of the app's data files, named the way its error message names it.
#[derive(Clone, Copy)]
pub(super) struct DataFile {
    /// "The queue", "Settings".
    pub what: &'static str,
    pub name: &'static str,
}

pub(super) const SETTINGS: DataFile = DataFile {
    what: "Settings",
    name: "settings.json",
};
pub(super) const QUEUE: DataFile = DataFile {
    what: "The queue",
    name: "queue.json",
};
pub(super) const HISTORY: DataFile = DataFile {
    what: "History",
    name: "history.json",
};
pub(super) const IDS: DataFile = DataFile {
    what: "The id counter",
    name: "ids.json",
};
pub(super) const TRASH: DataFile = DataFile {
    what: "The Trash",
    name: "trash.json",
};
pub(super) const OLD_TAGS: &str = "The kept old tags";

#[derive(Serialize)]
struct Out<'a, T> {
    format: u32,
    data: &'a T,
}

#[derive(Deserialize)]
struct Head {
    format: u32,
}

#[derive(Deserialize)]
struct In<T> {
    data: T,
}

/// The temporary file a write goes to before it is renamed over `path`.
pub(super) fn tmp_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".tmp");
    name.into()
}

/// Writes `bytes` so `path` holds either the old or the new contents whenever the app is killed: a temporary file
/// beside it, synced, renamed over it, and the folder synced so the rename itself lasts.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = tmp_path(path);
    let result = (|| {
        let mut file = File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)?;
        sync_dir(path.parent().unwrap_or(Path::new(".")))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Makes a folder's entries (a rename, a new or removed file) last through a power cut.
pub(super) fn sync_dir(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    File::open(dir)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

/// Reads a data file: None when it doesn't exist yet, an error naming it when it can't be read or is newer.
pub(super) fn load<T: DeserializeOwned>(
    dir: &Path,
    file: DataFile,
) -> Result<Option<T>, StoreError> {
    load_named(&dir.join(file.name), file.what)
}

pub(super) fn load_named<T: DeserializeOwned>(
    path: &Path,
    what: &'static str,
) -> Result<Option<T>, StoreError> {
    let unreadable = |cause: String| StoreError::Unreadable {
        what,
        file: path.display().to_string(),
        cause,
    };
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(unreadable(e.to_string())),
    };
    let head: Head = serde_json::from_slice(&bytes).map_err(|e| unreadable(e.to_string()))?;
    if head.format > FORMAT {
        return Err(StoreError::Newer {
            what,
            file: path.display().to_string(),
        });
    }
    let body: In<T> = serde_json::from_slice(&bytes).map_err(|e| unreadable(e.to_string()))?;
    Ok(Some(body.data))
}

/// Saves a data file atomically, with the format number.
pub(super) fn save<T: Serialize>(dir: &Path, file: DataFile, value: &T) -> Result<(), StoreError> {
    save_named(&dir.join(file.name), file.what, value)
}

pub(super) fn save_named<T: Serialize>(
    path: &Path,
    what: &'static str,
    value: &T,
) -> Result<(), StoreError> {
    let unwritable = |cause: String| StoreError::Unwritable {
        what,
        file: path.display().to_string(),
        cause,
    };
    let bytes = serde_json::to_vec(&Out {
        format: FORMAT,
        data: value,
    })
    .map_err(|e| unwritable(e.to_string()))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| unwritable(e.to_string()))?;
    }
    write_atomic(path, &bytes).map_err(|e| unwritable(e.to_string()))
}

/// Removes what writes killed before their rename left behind in `dir`.
pub(super) fn remove_tmp_files(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().ends_with(".tmp") {
            let _ = fs::remove_file(entry.path());
        }
    }
}
