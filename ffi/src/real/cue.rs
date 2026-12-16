//! Pair a CUE document with a long recording. Android document grants often give
//! the two files different parent folders, so explicit picks are paired by name.
use super::{invalid, is_audio, name_of, BackendError};
use hrx_core::cue::{parse_bytes, CueImport, CueSheet};
use std::io::Read;
use std::path::{Path, PathBuf};

fn is_cue(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("cue"))
}

fn read(p: &Path) -> Result<CueSheet, BackendError> {
    // Don't read an arbitrarily large file into memory based on the extension.
    const MAX: u64 = 4 * 1024 * 1024;
    let mut bytes = Vec::new();
    hrx_core::audio::open_regular(p)
        .and_then(|f| f.take(MAX + 1).read_to_end(&mut bytes))
        .map_err(|e| invalid(format!("{}: {e}", name_of(p))))?;
    if bytes.len() as u64 > MAX {
        return Err(invalid("CUE sheet exceeds 4 MiB"));
    }
    parse_bytes(&bytes).map_err(|e| invalid(format!("{}: {e}", name_of(p))))
}

fn leaf(name: &str) -> &str {
    name.rsplit(['/', '\\']).next().unwrap_or("")
}

fn stem(name: &str) -> String {
    Path::new(leaf(name))
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}

/// Resolve only a sibling, never an arbitrary path from an untrusted sheet.
fn sibling(path: &Path, sheet: &CueSheet) -> Result<PathBuf, BackendError> {
    let [file] = sheet.files.as_slice() else {
        return Err(invalid(
            "Pick the CUE sheet and one of its audio files together",
        ));
    };
    let name = leaf(&file.name);
    let p = path.with_file_name(name);
    if name.is_empty() || !is_audio(&p) || !p.is_file() || p.is_symlink() {
        return Err(invalid(format!(
            "Pick the CUE sheet together with its audio file ({name})"
        )));
    }
    Ok(p)
}

pub(super) fn pair(paths: &mut Vec<PathBuf>) -> Result<Option<CueSheet>, BackendError> {
    let Some(index) = paths.iter().position(|p| is_cue(p)) else {
        if let [audio] = paths.as_slice() {
            for ext in ["cue", "CUE"] {
                let p = audio.with_extension(ext);
                if p.is_file() && !p.is_symlink() {
                    let sheet = read(&p)?;
                    if sheet
                        .files
                        .iter()
                        .any(|f| stem(&f.name) == stem(&name_of(audio)))
                    {
                        return Ok(Some(sheet));
                    }
                }
            }
        }
        return Ok(None);
    };
    let path = paths.remove(index);
    let sheet = read(&path)?;
    if paths.is_empty() {
        paths.push(sibling(&path, &sheet)?);
    }
    if paths.len() != 1 || is_cue(&paths[0]) {
        return Err(invalid("Pick one CUE sheet and one audio file"));
    }
    Ok(Some(sheet))
}

pub(super) fn tracks(sheet: &CueSheet, name: &str, length: u64) -> Result<CueImport, BackendError> {
    let mut found = sheet
        .files
        .iter()
        .enumerate()
        .filter(|(_, file)| stem(&file.name) == stem(name));
    let Some((index, _)) = found.next() else {
        return Err(invalid(format!(
            "The CUE sheet does not name {name}. Pick the matching audio file"
        )));
    };
    if found.next().is_some() {
        return Err(invalid(format!(
            "More than one CUE file entry matches {name}"
        )));
    }
    let cue = sheet
        .import_file(index)
        .ok_or_else(|| invalid("No audio tracks in the CUE sheet"))?;
    if cue
        .tracks
        .windows(2)
        .any(|p| p[0].start_ms >= p[1].start_ms || p[1].start_ms >= length)
    {
        return Err(invalid(
            "The CUE track times must be in order and inside the audio file",
        ));
    }
    Ok(cue)
}
