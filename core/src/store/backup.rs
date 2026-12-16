//! Back Up… and Restore from Backup… (§12): the whole data folder in one checksummed file.
//!
//! The file: `HRXBACKUP\n`, the container's version (u32), then for each file a 1, its path (u32 length, UTF-8,
//! `/` between folders) and its bytes (u64 length), then a 0 and the FNV-1a checksum (u64) of everything before it.
//! Numbers are little-endian.

use std::fs;
use std::path::{Component, Path};

use super::StoreError;

const MAGIC: &[u8] = b"HRXBACKUP\n";
const VERSION: u32 = 1;

pub(super) fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The backup of every file under `dir` but those `skip` names.
pub(super) fn pack(dir: &Path, skip: impl Fn(&str) -> bool) -> Result<Vec<u8>, StoreError> {
    let mut files = vec![];
    collect(dir, "", &mut files)?;
    files.sort();
    let mut out = MAGIC.to_vec();
    out.extend(VERSION.to_le_bytes());
    for rel in files.iter().filter(|rel| !skip(rel)) {
        let path = dir.join(rel);
        let bytes = fs::read(&path).map_err(|e| super::trash::io_error(&path, e))?;
        out.push(1);
        out.extend((rel.len() as u32).to_le_bytes());
        out.extend(rel.as_bytes());
        out.extend((bytes.len() as u64).to_le_bytes());
        out.extend(bytes);
    }
    out.push(0);
    let sum = fnv1a(&out);
    out.extend(sum.to_le_bytes());
    Ok(out)
}

fn collect(dir: &Path, prefix: &str, files: &mut Vec<String>) -> Result<(), StoreError> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(super::trash::io_error(dir, e)),
    };
    for entry in entries {
        let entry = entry.map_err(|e| super::trash::io_error(dir, e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel = format!("{prefix}{name}");
        if entry.path().is_dir() {
            collect(&entry.path(), &format!("{rel}/"), files)?;
        } else if !name.ends_with(".tmp") {
            files.push(rel);
        }
    }
    Ok(())
}

/// The files of a backup, after checking all of it: a backup cut short, changed or not a backup at all is refused.
pub(super) fn unpack(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, StoreError> {
    let bad = |why: &str| StoreError::BadBackup(why.into());
    let rest = bytes
        .strip_prefix(MAGIC)
        .ok_or_else(|| bad("it isn't a Herb's Remixer backup"))?;
    if rest.len() < 4 + 1 + 8 {
        return Err(bad("it is cut short"));
    }
    let (body, sum) = bytes.split_at(bytes.len() - 8);
    if fnv1a(body) != u64::from_le_bytes(sum.try_into().unwrap()) {
        return Err(bad("it is cut short or damaged"));
    }
    let mut at = MAGIC.len();
    let mut take = |n: usize| -> Result<&[u8], StoreError> {
        let end = at.checked_add(n).ok_or_else(|| bad("it is damaged"))?;
        let part = body.get(at..end).ok_or_else(|| bad("it is damaged"))?;
        at += n;
        Ok(part)
    };
    let version = u32::from_le_bytes(take(4)?.try_into().unwrap());
    if version > VERSION {
        return Err(bad("it was made by a newer version of the app"));
    }
    let mut files = vec![];
    loop {
        match take(1)?[0] {
            0 => break,
            1 => {}
            _ => return Err(bad("it is damaged")),
        }
        let len = usize::try_from(u32::from_le_bytes(take(4)?.try_into().unwrap()))
            .map_err(|_| bad("it is damaged"))?;
        let rel = String::from_utf8(take(len)?.to_vec()).map_err(|_| bad("it is damaged"))?;
        let safe = !rel.is_empty()
            && Path::new(&rel)
                .components()
                .all(|c| matches!(c, Component::Normal(_)))
            && !rel.contains('\\');
        if !safe {
            return Err(bad("it names a file outside the app's data"));
        }
        let len = usize::try_from(u64::from_le_bytes(take(8)?.try_into().unwrap()))
            .map_err(|_| bad("it is too big"))?;
        files.push((rel, take(len)?.to_vec()));
    }
    if at != body.len() {
        return Err(bad("it is damaged"));
    }
    Ok(files)
}
