//! Only this installation's own writes can authorise deletion. A restored History
//! list, an old job or a reused file name on its own is never enough.
use std::fs::{self, Metadata};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use super::{invalid, JobError};
use crate::model::Id;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Identity {
    len: u64,
    modified: SystemTime,
    #[cfg(windows)]
    windows: (u64, u64),
    #[cfg(unix)]
    unix: (u64, u64, i64, i64),
}

impl Identity {
    fn matches_input(&self, opened: &Self, write: bool) -> bool {
        // The status time moves without the audio changing: macOS adds
        // com.apple.macl after the file picker returns, and a rename away and
        // back changes it on every unix. Only read-only use can tolerate that.
        // The caller still checks the full checksum and a stable identity
        // across that read. tests.rs a_source_put_back_… covers it everywhere.
        #[cfg(unix)]
        if !write {
            return self.unix.0 == opened.unix.0
                && self.unix.1 == opened.unix.1
                && self.len == opened.len
                && self.modified == opened.modified;
        }
        #[cfg(not(unix))]
        let _ = write;
        self == opened
    }

    fn new(info: &Metadata, _file: &fs::File) -> std::io::Result<Self> {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Ok(Self {
            #[cfg(windows)]
            windows: {
                let info = winapi_util::file::information(_file)?;
                (info.volume_serial_number(), info.file_index())
            },
            len: info.len(),
            modified: info.modified()?,
            #[cfg(unix)]
            unix: (info.dev(), info.ino(), info.ctime(), info.ctime_nsec()),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Output {
    pub(super) path: PathBuf,
    id: Identity,
    sum: u64,
}

fn changed(path: &Path) -> JobError {
    invalid(&format!(
        "{} changed or was replaced. Keep the files to remove this job.",
        path.display()
    ))
}

fn current(path: &Path) -> Result<Option<Identity>, JobError> {
    match path.symlink_metadata() {
        Ok(meta) if meta.is_file() => {
            let file = crate::audio::open_regular(path).map_err(|_| changed(path))?;
            let info = file.metadata().map_err(|_| changed(path))?;
            Ok(Some(
                Identity::new(&info, &file).map_err(|_| changed(path))?,
            ))
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        _ => Err(changed(path)),
    }
}

pub(super) fn capture(path: &Path) -> Result<Output, JobError> {
    capture_if(path, |_, _, _| true)
}

/// Validate the same open handle that supplies the ownership proof. Reopening
/// the name between verification and capture could claim a replacement.
pub(super) fn capture_if(
    path: &Path,
    expected: impl FnOnce(&Metadata, u64, &fs::File) -> bool,
) -> Result<Output, JobError> {
    let file = crate::audio::open_regular(path).map_err(|_| changed(path))?;
    capture_handle(path, file, expected)
}

fn capture_handle(
    path: &Path,
    mut file: fs::File,
    expected: impl FnOnce(&Metadata, u64, &fs::File) -> bool,
) -> Result<Output, JobError> {
    let info = file.metadata().map_err(|_| changed(path))?;
    let id = Identity::new(&info, &file).map_err(|_| changed(path))?;
    let sum = crate::tags::checksum(&mut file, 0, id.len).map_err(|_| changed(path))?;
    if !expected(&info, sum, &file) || current(path)?.as_ref() != Some(&id) {
        return Err(changed(path));
    }
    Ok(Output {
        path: path.into(),
        id,
        sum,
    })
}

// Beside data/, deliberately outside the backup. A backup cannot grant the
// right to delete arbitrary paths by supplying forged History entries.
fn manifest(root: &Path, job: Id) -> PathBuf {
    root.join("outputs").join(format!("{job}.json"))
}

// A missing manifest is normal after a backup restore or interrupted cleanup.
// A failed read must never authorize discarding the only remaining evidence.
pub(super) fn generated(root: &Path, job: Id) -> Result<Vec<Output>, JobError> {
    match crate::audio::open_regular(&manifest(root, job)) {
        Ok(file) => serde_json::from_reader(file).map_err(|e| JobError::Io(e.to_string())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(JobError::Io(e.to_string())),
    }
}

// A file ID follows a recording through batch grouping, moves and restarts.
// This evidence never authorizes removing a generated file.
fn input(root: &Path, id: Id) -> PathBuf {
    root.join("outputs").join(format!("{id}.input.json"))
}

pub(super) fn bind_input(root: &Path, id: Id, path: &Path) -> Result<(), JobError> {
    save_files(root, input(root, id), &[capture(path)?])
}

pub(super) fn save_input(root: &Path, id: Id, proof: &Output) -> Result<(), JobError> {
    save_files(root, input(root, id), std::slice::from_ref(proof))
}

impl Output {
    pub(super) fn checked_handle(&self, write: bool) -> Result<fs::File, JobError> {
        use std::io::Seek;
        let path = &self.path;
        let bad = || {
            invalid(&format!(
                "{} changed or cannot be verified. Import it again before writing.",
                path.display()
            ))
        };
        let mut file = if write {
            crate::audio::open_regular_mut(path)
        } else {
            crate::audio::open_regular(path)
        }
        .map_err(|_| bad())?;
        let info = file.metadata().map_err(|_| bad())?;
        let opened = Identity::new(&info, &file).map_err(|_| bad())?;
        if !self.id.matches_input(&opened, write)
            || crate::tags::checksum(&mut file, 0, self.id.len).map_err(|_| bad())? != self.sum
            || current(path)?.as_ref() != Some(&opened)
        {
            return Err(bad());
        }
        if write {
            #[cfg(unix)]
            let links = std::os::unix::fs::MetadataExt::nlink(&info);
            #[cfg(windows)]
            let links = winapi_util::file::information(&file)
                .map_err(|_| bad())?
                .number_of_links();
            #[cfg(any(unix, windows))]
            if links != 1 {
                return Err(invalid(
                    "This recording has hard links. Write tagged copies instead.",
                ));
            }
        }
        file.rewind().map_err(|_| bad())?;
        Ok(file)
    }
}

pub(super) fn load_input(root: &Path, id: Id, path: &Path) -> Result<Output, JobError> {
    let saved = crate::audio::open_regular(&input(root, id))
        .ok()
        .and_then(|file| serde_json::from_reader::<_, Vec<Output>>(file).ok());
    if let Some([expected]) = saved.as_deref() {
        if expected.path == path {
            return Ok(expected.clone());
        }
    }
    Err(invalid(&format!(
        "{} changed or cannot be verified. Import it again before writing.",
        path.display()
    )))
}

pub(super) fn forget_input(root: &Path, id: Id) {
    let _ = fs::remove_file(input(root, id));
}

// A crash can land the shorter queue before its completed jobs' input proofs
// are removed. Only sweep during startup, before imports can stage new proofs.
pub(super) fn prune_inputs(root: &Path, active: impl Iterator<Item = Id>) -> std::io::Result<()> {
    if fs::symlink_metadata(root.join("outputs")).is_ok_and(|m| !m.is_dir()) {
        return Ok(());
    }
    let entries = |dir| match fs::read_dir(dir) {
        Ok(files) => Ok(Some(files)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    };
    for file in entries(super::write::journal_dir(root))?
        .into_iter()
        .flatten()
    {
        if file?.path().extension().is_some_and(|ext| ext == "json") {
            return Ok(());
        }
    }
    let active: std::collections::HashSet<_> = active.collect();
    let mut stale = Vec::new();
    for file in entries(root.join("outputs"))?.into_iter().flatten() {
        let path = file?.path();
        if path.extension().is_some_and(|ext| ext == "pending") {
            return Ok(());
        }
        if let Some(id) = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix(".input.json"))
            .and_then(|n| n.parse::<Id>().ok())
        {
            if !active.contains(&id) && path == input(root, id) {
                stale.push(path);
            }
        }
    }
    for path in stale {
        fs::remove_file(path)?;
    }
    Ok(())
}

// Keep source evidence separate. Only the output manifest can authorize deletion.
fn sources(root: &Path, job: Id) -> PathBuf {
    root.join("outputs").join(format!("{job}.sources.json"))
}

pub(super) fn remember_sources(root: &Path, job: Id, paths: &[PathBuf]) -> Result<(), JobError> {
    let files = paths
        .iter()
        .map(|p| capture(p))
        .collect::<Result<Vec<_>, _>>()?;
    save_files(root, sources(root, job), &files)
}

pub(super) fn same_sources(root: &Path, job: Id, paths: &[PathBuf]) -> Option<Vec<Output>> {
    let saved = serde_json::from_slice::<Vec<Output>>(&fs::read(sources(root, job)).ok()?).ok()?;
    (!saved.is_empty()
        && saved.len() == paths.len()
        && saved.iter().zip(paths).all(|(expected, path)| {
            expected.path == *path && capture(path).is_ok_and(|actual| actual == *expected)
        }))
    .then_some(saved)
}

pub(super) fn save(root: &Path, job: Id, files: &[Output]) -> Result<(), JobError> {
    save_files(root, manifest(root, job), files)
}

fn save_files(root: &Path, path: PathBuf, files: &[Output]) -> Result<(), JobError> {
    if files.is_empty() {
        return Ok(());
    }
    let bytes = serde_json::to_vec(files).map_err(|e| JobError::Io(e.to_string()))?;
    fs::create_dir_all(root.join("outputs"))
        .and_then(|()| crate::store::write_atomic(&path, &bytes))
        .map_err(|e| JobError::Io(e.to_string()))
}

// These proofs allow restoration only, never deletion of the originals.
fn edits(root: &Path, job: Id) -> PathBuf {
    root.join("outputs").join(format!("{job}.edits.json"))
}

pub(super) fn remember_edit(
    root: &Path,
    job: Id,
    files: &mut Vec<Output>,
    path: &Path,
    part: &Path,
    file: fs::File,
) -> Result<(), JobError> {
    let mut next = capture_handle(part, file, |_, _, _| true)?;
    next.path = path.into();
    files.push(next);
    save_files(root, edits(root, job), files)
}

pub(super) fn load_edits(root: &Path, job: Id) -> Result<Vec<Output>, JobError> {
    crate::audio::open_regular(&edits(root, job))
        .ok()
        .and_then(|f| serde_json::from_reader(f).ok())
        .ok_or_else(|| {
            invalid("Cannot verify the edited recordings. Their tags have been left alone.")
        })
}

pub(super) fn save_edits(root: &Path, job: Id, files: &[Output]) -> Result<(), JobError> {
    save_files(root, edits(root, job), files)
}

impl Output {
    pub(super) fn preflight_edit(&mut self, path: &Path) -> Result<(), JobError> {
        if self.path != path {
            return Err(changed(path));
        }
        let now = current(path)?.ok_or_else(|| changed(path))?;
        // The user can restore the exact bytes on the same file after an edit.
        self.id.modified = now.modified;
        #[cfg(unix)]
        {
            self.id.unix.2 = now.unix.2;
            self.id.unix.3 = now.unix.3;
        }
        if now != self.id {
            return Err(changed(path));
        }
        self.checked_handle(true)?;
        Ok(())
    }
}

// Keep the identity of the staged file across the rename. Neither a name
// nor matching tags alone can authorize a replacement as a future input.
fn restores(root: &Path, job: Id) -> PathBuf {
    root.join("outputs").join(format!("{job}.restores.json"))
}
fn read_restores(root: &Path, job: Id) -> Result<Vec<Output>, JobError> {
    match fs::read(restores(root, job)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| JobError::Io(e.to_string())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(JobError::Io(e.to_string())),
    }
}
pub(super) fn prepare_restore(
    root: &Path,
    job: Id,
    path: &Path,
    part: &Path,
    out: &fs::File,
) -> std::io::Result<()> {
    let mut files = read_restores(root, job).map_err(std::io::Error::other)?;
    let mut next =
        capture_handle(part, out.try_clone()?, |_, _, _| true).map_err(std::io::Error::other)?;
    next.path = path.to_owned();
    files.retain_mut(|o| o.path != path || o.preflight_edit(path).is_ok());
    files.push(next);
    save_files(root, restores(root, job), &files).map_err(std::io::Error::other)
}

pub(super) fn restored(root: &Path, job: Id, path: &Path) -> Result<Option<Output>, JobError> {
    for mut proof in read_restores(root, job)? {
        if proof.path == path && proof.preflight_edit(path).is_ok() {
            return Ok(Some(proof));
        }
    }
    Ok(None)
}

// A staged edit changes the file ID. Record the exact earlier edit it
// supersedes while the original is still available for verification.
#[derive(Serialize, Deserialize)]
struct Earlier {
    job: Id,
    index: usize,
    proof: Output,
}
fn earlier(root: &Path, job: Id) -> PathBuf {
    root.join("outputs").join(format!("{job}.earlier.json"))
}
pub(super) fn remember_earlier(
    root: &Path,
    job: Id,
    history: impl Iterator<Item = Id>,
    inputs: &std::collections::HashMap<PathBuf, Output>,
) -> Result<(), JobError> {
    let mut links = Vec::new();
    for previous in history.filter(|id| *id != job) {
        let Ok(files) = load_edits(root, previous) else {
            continue;
        };
        for (index, proof) in files.into_iter().enumerate() {
            let Some(input) = inputs.get(&proof.path) else {
                continue;
            };
            let mut verified = proof.clone();
            if verified.preflight_edit(&proof.path).is_ok() && verified == *input {
                links.push(Earlier {
                    job: previous,
                    index,
                    proof,
                });
            }
        }
    }
    let bytes = serde_json::to_vec(&links).map_err(|e| JobError::Io(e.to_string()))?;
    fs::create_dir_all(root.join("outputs"))
        .and_then(|_| crate::store::write_atomic(&earlier(root, job), &bytes))
        .map_err(|e| JobError::Io(e.to_string()))
}
pub(super) fn reconnect_earlier(
    root: &Path,
    job: Id,
    committed: impl Fn(Id) -> bool,
) -> Result<(), JobError> {
    let bytes = match fs::read(earlier(root, job)) {
        Ok(b) => b,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(JobError::Io(e.to_string())),
    };
    let links: Vec<Earlier> =
        serde_json::from_slice(&bytes).map_err(|e| JobError::Io(e.to_string()))?;
    // A previous edit may have been forgotten while this input was offline.
    // Only a retained commit still needs its restored identity for Undo.
    for link in links.into_iter().filter(|link| committed(link.job)) {
        let Some(now) = restored(root, job, &link.proof.path)? else {
            continue;
        };
        if now.sum != link.proof.sum || now.id.len != link.proof.id.len {
            continue;
        }
        let mut files = load_edits(root, link.job)?;
        if files.get(link.index) == Some(&link.proof) {
            files[link.index] = now;
            save_edits(root, link.job, &files)?;
        }
    }
    Ok(())
}

pub(super) fn forget(root: &Path, job: Id) {
    let _ = discard_proofs(root, job);
}

pub(super) fn discard_proofs(root: &Path, job: Id) -> Result<(), JobError> {
    for path in [
        earlier(root, job),
        restores(root, job),
        edits(root, job),
        sources(root, job),
        manifest(root, job),
    ] {
        if let Err(e) = fs::remove_file(path) {
            if e.kind() != ErrorKind::NotFound {
                return Err(JobError::Io(e.to_string()));
            }
        }
    }
    Ok(())
}

/// A stale prompt must never remove the last surviving audio.
pub(super) fn intact(root: &Path, job: Id, paths: &[String]) -> bool {
    let Some(saved) = fs::read(manifest(root, job))
        .ok()
        .and_then(|b| serde_json::from_slice::<Vec<Output>>(&b).ok())
    else {
        return false;
    };
    !paths.is_empty()
        && saved.len() == paths.len()
        && paths.iter().all(|p| {
            let path = Path::new(p);
            saved
                .iter()
                .any(|o| o.path == path && capture(path).is_ok_and(|actual| actual == *o))
        })
        // A later track may take minutes to hash. Check every identity once more.
        && saved.iter().all(|o| current(&o.path).is_ok_and(|id| id.as_ref() == Some(&o.id)))
}

/// Preflight the entire set before changing anything. Missing files are fine
/// (including a retry after an interruption). Recheck identity just before unlink.
pub(super) fn delete(root: &Path, job: Id, paths: &[String]) -> Result<Vec<String>, JobError> {
    delete_checked(root, job, paths, &[])
}

pub(super) fn delete_checked(
    root: &Path,
    job: Id,
    paths: &[String],
    inputs: &[Output],
) -> Result<Vec<String>, JobError> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let saved: Vec<Output> = fs::read(manifest(root, job))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let mut verified = Vec::new();
    for path in paths {
        let path = Path::new(path);
        let Some(id) = current(path)? else { continue };
        let Some(expected) = saved.iter().find(|f| f.path == path) else {
            return Err(invalid(&format!(
                "Cannot verify who created {}. Keep the files to remove this job.",
                path.display()
            )));
        };
        if id != expected.id || capture(path)? != *expected {
            return Err(changed(path));
        }
        verified.push(expected);
    }
    for input in inputs {
        if current(&input.path)?.as_ref() != Some(&input.id) {
            return Err(changed(&input.path));
        }
    }
    let mut deleted = Vec::new();
    for file in verified {
        let Some(id) = current(&file.path)? else {
            continue;
        };
        if id != file.id {
            return Err(changed(&file.path));
        }
        fs::remove_file(&file.path)
            .map_err(|e| JobError::Io(format!("{}: {e}", file.path.display())))?;
        deleted.push(file.path.display().to_string());
    }
    Ok(deleted)
}

/// Keep a replacement, a file edited since the write, or a partial file
/// without a completed fingerprint in place. Old journals have no proof.
pub(super) fn recoverable(root: &Path, job: Id, written: &[String]) -> Vec<String> {
    let saved: Vec<Output> = fs::read(manifest(root, job))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    saved
        .iter()
        .filter(|o| {
            written.iter().any(|p| Path::new(p) == o.path)
                && current(&o.path).is_ok_and(|id| id.as_ref() == Some(&o.id))
                && capture(&o.path).is_ok_and(|now| now == **o)
        })
        .map(|o| o.path.display().to_string())
        .collect()
}

// Retain no names, titles, job ids or deletion authority after a write.
// A digest includes path, file identity, timestamps and checksum, so a copy
// elsewhere or a replacement at the same path remains eligible for import.
pub(super) type Digests = std::collections::BTreeSet<[u8; 32]>;

pub(super) fn digest(file: &Output, path: &Path) -> Option<[u8; 32]> {
    if path != file.path {
        return None;
    }
    use sha2::{Digest, Sha256};
    Some(Sha256::digest(serde_json::to_vec(file).ok()?).into())
}

pub(super) fn digests(root: &Path) -> Result<Digests, JobError> {
    match crate::audio::open_regular(&root.join("outputs/generated.json")) {
        Ok(file) => serde_json::from_reader(file).map_err(|e| JobError::Io(e.to_string())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Digests::new()),
        Err(e) => Err(JobError::Io(e.to_string())),
    }
}

pub(super) fn keep_digests(root: &Path, ids: impl Iterator<Item = Id>) -> Result<(), JobError> {
    let mut extra = Digests::new();
    for id in ids {
        for file in generated(root, id)? {
            extra.insert(digest(&file, &file.path).ok_or_else(|| {
                JobError::Io("Could not encode the generated recording's identity".into())
            })?);
        }
    }
    if extra.is_empty() {
        return Ok(());
    }
    let mut all = digests(root)?;
    all.extend(extra);
    let bytes = serde_json::to_vec(&all).map_err(|e| JobError::Io(e.to_string()))?;
    crate::store::write_atomic(&root.join("outputs/generated.json"), &bytes)
        .map_err(|e| JobError::Io(e.to_string()))
}

/// SV1: on unix a status-time change alone passes a read-only check but not an in-place write, and a size or
/// modification-time change fails both.
#[cfg(all(test, unix))]
#[test]
fn only_read_only_use_tolerates_a_new_status_time() {
    let at = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
    let opened = Identity {
        len: 10,
        modified: at,
        unix: (1, 2, 100, 0),
    };
    let status_moved = Identity {
        unix: (1, 2, 200, 5),
        ..opened
    };
    assert!(status_moved.matches_input(&opened, false));
    assert!(!status_moved.matches_input(&opened, true));
    for other in [
        Identity {
            len: 11,
            ..status_moved
        },
        Identity {
            modified: at + std::time::Duration::from_secs(1),
            ..status_moved
        },
        Identity {
            unix: (1, 3, 100, 0),
            ..opened
        },
    ] {
        assert!(!other.matches_input(&opened, false));
        assert!(!other.matches_input(&opened, true));
    }
    assert!(opened.matches_input(&opened, true));
}
