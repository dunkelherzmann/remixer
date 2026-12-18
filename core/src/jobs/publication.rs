//! Prepare a track under a private sibling name. Publish it with an exclusive
//! rename, or (on an Android volume without that operation) copy into a new
//! file while retaining evidence for recovery of an interrupted copy.
use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use super::{invalid, JobError};
use crate::model::Id;
use crate::tags::{checksum, TagError};

#[derive(Serialize, Deserialize, PartialEq)]
struct Key {
    #[cfg(unix)]
    device_inode: (u64, u64),
    // NTFS can reuse the creation time when another file takes the same name.
    #[cfg(windows)]
    volume_index: (u64, u64),
    birth: Option<SystemTime>,
}

impl Key {
    fn new(file: &File) -> io::Result<Self> {
        #[cfg(windows)]
        {
            let id = winapi_util::file::information(file)?;
            Ok(Self {
                volume_index: (id.volume_serial_number(), id.file_index()),
                birth: file.metadata()?.created().ok(),
            })
        }
        #[cfg(not(windows))]
        Ok(Self::from_metadata(&file.metadata()?))
    }

    #[cfg(not(windows))]
    fn from_metadata(info: &fs::Metadata) -> Self {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Self {
            #[cfg(unix)]
            device_inode: (info.dev(), info.ino()),
            birth: info.created().ok(),
        }
    }

    fn matches(&self, path: &Path) -> bool {
        path.symlink_metadata().is_ok_and(|info| {
            if !info.is_file() {
                return false;
            }
            #[cfg(windows)]
            {
                crate::audio::open_regular(path)
                    .and_then(|file| Self::new(&file))
                    .is_ok_and(|key| key == *self)
            }
            #[cfg(not(windows))]
            {
                Self::from_metadata(&info) == *self
            }
        })
    }
}

#[derive(Serialize, Deserialize)]
pub(super) struct Pending {
    stage: PathBuf,
    key: Key,
    dest: PathBuf,
    ready: Option<(u64, u64)>,
    copy: Option<Key>,
}

fn error(e: io::Error) -> JobError {
    JobError::Io(e.to_string())
}

fn marker(root: &Path, job: Id) -> PathBuf {
    root.join("outputs").join(format!("{job}.pending"))
}

fn remove(path: &Path) -> Result<(), JobError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(error(e)),
    }
}

impl Pending {
    pub(super) fn verified_output(&self) -> Result<super::outputs::Output, JobError> {
        let expected = self.copy.as_ref().unwrap_or(&self.key);
        super::outputs::capture_if(&self.dest, |info, sum, file| {
            Key::new(file).is_ok_and(|key| key == *expected)
                && self.ready == Some((info.len(), sum))
        })
    }

    fn save(&self, marker: &Path) -> Result<(), JobError> {
        let bytes = serde_json::to_vec(self).map_err(|e| JobError::Io(e.to_string()))?;
        crate::store::write_atomic(marker, &bytes).map_err(error)
    }

    fn rollback(&self) -> Result<(), JobError> {
        // An interrupted rename left either the stage or its identical,
        // complete destination. A fallback copy can only own a matching prefix.
        if let Some((length, sum)) = self.ready {
            let key = self.copy.as_ref().unwrap_or(&self.key);
            if key.matches(&self.dest) {
                let mut file = crate::audio::open_regular(&self.dest).map_err(error)?;
                let n = file.metadata().map_err(error)?.len();
                let expected = if n == length {
                    Some(sum)
                } else if n < length && self.copy.is_some() && self.key.matches(&self.stage) {
                    let mut stage = crate::audio::open_regular(&self.stage).map_err(error)?;
                    Some(checksum(&mut stage, 0, n).map_err(error)?)
                } else {
                    None
                };
                if expected == Some(checksum(&mut file, 0, n).map_err(error)?)
                    && key.matches(&self.dest)
                {
                    remove(&self.dest)?;
                }
            }
        }
        if self.key.matches(&self.stage) {
            remove(&self.stage)?;
        }
        Ok(())
    }

    fn copy_new(&mut self, marker: &Path) -> io::Result<()> {
        #[cfg(test)]
        COPIED.with(|c| c.set(c.get() + 1));
        let mut src = crate::audio::open_regular(&self.stage)?;
        let mut out = crate::tags::private_part(&self.dest, false)?;
        self.copy = Some(Key::new(&out)?);
        self.save(marker).map_err(io::Error::other)?;
        io::copy(&mut src, &mut out)?;
        out.sync_all()
    }

    fn publish(&mut self, marker: &Path) -> io::Result<()> {
        #[cfg(any(target_os = "android", target_os = "linux", target_os = "macos"))]
        {
            use rustix::fs::{renameat_with, RenameFlags, CWD};
            use rustix::io::Errno;
            #[cfg(test)]
            let renamed = if NO_EXCLUSIVE_RENAME.with(|c| c.get()) {
                Err(Errno::NOSYS)
            } else {
                renameat_with(CWD, &self.stage, CWD, &self.dest, RenameFlags::NOREPLACE)
            };
            #[cfg(not(test))]
            let renamed = renameat_with(CWD, &self.stage, CWD, &self.dest, RenameFlags::NOREPLACE);
            match renamed {
                Ok(()) => return Ok(()),
                Err(Errno::INVAL | Errno::NOSYS | Errno::OPNOTSUPP) => {}
                Err(e) => return Err(e.into()),
            }
        }
        self.copy_new(marker)
    }
}

// An edit marker owns only the temporary sibling. Even after rename the
// recording belongs to the user. The tag journal handles its restoration.
pub(super) fn mark_edit(
    root: &Path,
    job: Id,
    dest: &Path,
    stage: &Path,
    file: &File,
) -> Result<(), JobError> {
    fs::create_dir_all(root.join("outputs")).map_err(error)?;
    Pending {
        key: Key::new(file).map_err(error)?,
        stage: stage.into(),
        dest: dest.into(),
        ready: None,
        copy: None,
    }
    .save(&marker(root, job))
}

pub(super) fn marker_gone(root: &Path, job: Id) -> bool {
    matches!(marker(root, job).try_exists(), Ok(false))
}

/// History is the commit point. Discard only the marker and a matching
/// staging sibling, never the committed destination or its ownership proof.
/// Scan pending markers directly because a journal may already be gone.
pub(super) fn finish_committed(root: &Path, committed: impl Fn(Id) -> bool) {
    let Ok(entries) = fs::read_dir(root.join("outputs")) else {
        return;
    };
    for entry in entries.flatten() {
        let Some(id) = entry
            .file_name()
            .to_str()
            .and_then(|n| n.strip_suffix(".pending"))
            .and_then(|n| n.parse::<Id>().ok())
        else {
            continue;
        };
        if !committed(id) {
            continue;
        }
        let path = entry.path();
        let Some(p) = fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Pending>(&b).ok())
        else {
            continue;
        };
        if p.stage != p.dest
            && p.stage.parent() == p.dest.parent()
            && p.stage.file_name().is_some_and(|n| {
                n.to_string_lossy().starts_with(".hrx-stage-")
                    || n.to_string_lossy().starts_with(".hrx-part-")
            })
            && p.key.matches(&p.stage)
            && remove(&p.stage).is_err()
        {
            continue;
        }
        let _ = remove(&path);
    }
}

pub(super) fn recover(root: &Path, job: Id) -> Result<(), JobError> {
    let path = marker(root, job);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(error(e)),
    };
    let pending: Pending =
        serde_json::from_slice(&bytes).map_err(|e| JobError::Io(e.to_string()))?;
    pending.rollback()?;
    remove(&path)
}

/// Nothing can appear under the requested name until build has finished and
/// synced. Keep the recovery marker until ownership and journal are durable.
pub(super) fn write(
    root: &Path,
    job: Id,
    dest: &Path,
    build: impl FnOnce(&Path, File) -> Result<(), JobError>,
    record: impl FnOnce(&Pending) -> Result<(), JobError>,
) -> Result<(), JobError> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    fs::create_dir_all(root.join("outputs")).map_err(error)?;
    let marker = marker(root, job);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let mut stage = dest.with_file_name(format!(".hrx-stage-{job}-{}-{n}", std::process::id()));
    if let Some(ext) = dest.extension() {
        stage.set_extension(ext);
    }
    // Originals may be private even in shared directories. Keep every
    // generated file owner-only from creation, including the copy fallback.
    let file = crate::tags::private_part(&stage, true).map_err(error)?;
    let mut pending = Pending {
        key: Key::new(&file).map_err(error)?,
        stage,
        dest: dest.to_path_buf(),
        ready: None,
        copy: None,
    };
    let result = (|| {
        pending.save(&marker)?;
        let mut staged = file.try_clone().map_err(error)?;
        build(&pending.stage, file)?;
        staged.sync_all().map_err(error)?;
        let n = staged.metadata().map_err(error)?.len();
        pending.ready = Some((n, checksum(&mut staged, 0, n).map_err(error)?));
        pending.save(&marker)?;
        if !pending.key.matches(&pending.stage) {
            return Err(invalid("The staged track changed"));
        }
        pending.publish(&marker).map_err(|e| {
            if e.kind() == ErrorKind::AlreadyExists {
                JobError::Tags(TagError::Exists {
                    path: dest.display().to_string(),
                })
            } else {
                error(e)
            }
        })?;
        record(&pending)?;
        if pending.key.matches(&pending.stage) {
            remove(&pending.stage)?;
        }
        remove(&marker)
    })();
    if result.is_err() {
        pending.rollback()?;
        remove(&marker)?;
    }
    result
}

// Tests reach the copy fallback, which otherwise needs a volume without an exclusive rename, on this thread only.
#[cfg(test)]
thread_local! {
    pub(super) static NO_EXCLUSIVE_RENAME: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub(super) static COPIED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(super) fn stopped_copy(root: &Path, job: Id, dest: &Path) {
    use std::io::Write;
    let stage = dest.with_file_name(".hrx-stage-interrupted.wav");
    fs::create_dir_all(root.join("outputs")).unwrap();
    let mut full = File::create_new(&stage).unwrap();
    full.write_all(b"first half, second half").unwrap();
    let mut out = File::create_new(dest).unwrap();
    let pending = Pending {
        stage,
        key: Key::new(&full).unwrap(),
        dest: dest.to_path_buf(),
        ready: Some((23, checksum(&mut full, 0, 23).unwrap())),
        copy: Some(Key::new(&out).unwrap()),
    };
    pending.save(&marker(root, job)).unwrap();
    out.write_all(b"first half").unwrap();
}

#[cfg(test)]
pub(super) fn stale_copy_marker(root: &Path, job: Id, dest: &Path) -> PathBuf {
    let stage = dest.with_file_name(".hrx-stage-stale.wav");
    fs::copy(dest, &stage).unwrap();
    let mut full = File::open(&stage).unwrap();
    let len = full.metadata().unwrap().len();
    let pending = Pending {
        stage: stage.clone(),
        key: Key::new(&full).unwrap(),
        dest: dest.to_path_buf(),
        ready: Some((len, checksum(&mut full, 0, len).unwrap())),
        copy: Some(Key::new(&File::open(dest).unwrap()).unwrap()),
    };
    pending.save(&marker(root, job)).unwrap();
    stage
}

#[cfg(test)]
mod tests {
    use super::*;

    /// B134: NTFS gives a file made under a name that was just moved away the old file's creation time
    /// ("tunnelling"), so a key of creation time alone takes the replacement for the staged track.
    #[test]
    fn a_replacement_under_the_staged_name_is_not_the_staged_file() {
        let dir = std::env::temp_dir().join(format!("hrx-key-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let stage = dir.join(".hrx-stage-key.wav");
        let key = Key::new(&File::create_new(&stage).unwrap()).unwrap();
        assert!(key.matches(&stage));
        // Moved, not removed: a removed file's number could be given to the replacement.
        fs::rename(&stage, dir.join("moved.wav")).unwrap();
        File::create_new(&stage).unwrap();
        assert!(!key.matches(&stage));
        fs::remove_dir_all(&dir).unwrap();
    }
}
