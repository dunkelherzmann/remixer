//! Split and Write Tags, Write Tags and Tracklist only (§1, §3.3, §7, §9), and the ways back (§11).
//!
//! A job's write is planned first ([`plan`]: each file's tags and where it goes), which is also what the Tags step
//! previews. Writing keeps a journal (`writing/<job>.json` beside the app's data) of every file made and every old
//! tag kept, before the History entry exists: a write cut off by a kill is put back at the next start from it.
//! Undo restores old tags or removes verified outputs. Only interrupted or failed writes use private recovery.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::audio::Analysis;
use crate::cut::Source;
use crate::identify::{Segment, TrackMatch};
use crate::model::{Id, Settings, TagChange, TagSet};
use crate::musicbrainz::{Medium, Release, Track};
use crate::split;
use crate::tags::{self, OldTags, TagValues};

use super::{outputs, publication, JobError};

/// How the job's files are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum How {
    /// A long file cut into tracks.
    Split,
    /// Tagged copies in the output folder (the source untouched).
    Copies,
    /// The files themselves tagged, their old tags kept.
    InPlace,
    /// A long file's tracklist only, no tracks.
    Tracklist,
}

/// One file to write.
#[derive(Clone, Debug)]
pub(crate) struct Planned {
    pub source: PathBuf,
    /// A long file's part (start, end), trimmed when Trim Silence is on.
    pub span: Option<(u64, u64)>,
    pub values: TagValues,
    /// Where it goes: the new file, or the source itself in place.
    pub dest: PathBuf,
    pub number: String,
    pub length_ms: u64,
    pub unmatched: bool,
    /// Tagged by hand with a new identity while keeping the file's MusicBrainz IDs.
    pub stale_ids: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Plan {
    pub proofs: Option<std::collections::HashMap<PathBuf, outputs::Output>>,
    pub how: How,
    pub files: Vec<Planned>,
    pub album: String,
    pub artist: String,
    /// The album's folder (the first file's).
    pub folder: PathBuf,
    /// Tracklist only: the text and where it goes.
    pub tracklist: Option<(PathBuf, String)>,
}

/// What a plan needs of a job.
pub(crate) struct PlanInput<'a> {
    pub job: &'a crate::model::Job,
    pub how: How,
    pub sources: &'a [PathBuf],
    pub segments: &'a [Segment],
    pub matches: &'a [TrackMatch],
    pub release: Option<&'a Release>,
    pub analysis: Option<&'a Analysis>,
    pub numbers: &'a [String],
    pub settings: &'a Settings,
    pub output_dir: &'a Path,
}

fn some(s: &Option<String>) -> Option<String> {
    s.as_ref().filter(|v| !v.trim().is_empty()).cloned()
}

/// Every track of the release in order, with its medium.
pub(crate) fn flat(r: &Release) -> Vec<(&Medium, &Track)> {
    r.media
        .iter()
        .flat_map(|m| m.tracks.iter().map(move |t| (m, t)))
        .collect()
}

/// The release's own tags, the same on every track (§7).
pub(crate) fn album_values(r: &Release) -> TagValues {
    let label = r.labels.first();
    TagValues {
        album: Some(r.title.clone()),
        album_artist: Some(r.artist.clone()),
        disc_total: Some(r.media.len().max(1) as u32),
        date: some(&r.date),
        original_date: some(&r.release_group.first_release_date),
        genres: r.genres.clone(),
        label: label.and_then(|l| some(&l.name)),
        catalog_number: label.and_then(|l| some(&l.catalog_number)),
        barcode: some(&r.barcode),
        release_country: some(&r.country),
        mb_release_id: Some(r.id.clone()),
        mb_release_group_id: Some(r.release_group.id.clone()),
        mb_album_artist_ids: r.artists.iter().map(|a| a.id.clone()).collect(),
        ..TagValues::default()
    }
}

/// A matched track's tags: the release's and the track's own, and the AcoustID that found it.
pub(crate) fn track_values(
    r: &Release,
    medium: &Medium,
    t: &Track,
    seg: Option<&Segment>,
) -> TagValues {
    let acoustid = seg.and_then(|s| {
        s.matches
            .iter()
            .find(|m| m.recordings.iter().any(|rec| rec.id == t.recording_id))
            .map(|m| m.id.clone())
    });
    TagValues {
        title: Some(t.title.clone()),
        artist: Some(t.artist.clone()),
        track: Some(t.position.max(1)),
        track_total: Some(medium.track_count.max(medium.tracks.len() as u32).max(1)),
        disc: Some(medium.position.max(1)),
        media: some(&medium.format),
        isrc: t.isrcs.first().cloned(),
        mb_recording_id: Some(t.recording_id.clone()),
        mb_track_id: Some(t.id.clone()),
        mb_artist_ids: t.artists.iter().map(|a| a.id.clone()).collect(),
        acoustid_id: acoustid,
        ..album_values(r)
    }
}

pub(crate) fn stem(p: &Path) -> String {
    p.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn ext(p: &Path) -> String {
    p.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase()
}

/// Reserve names within this preview. Exclusive creation still protects against races.
pub(crate) fn fresh_paths(plan: &mut Plan) -> Result<(), JobError> {
    let mut reserved = std::collections::HashSet::new();
    for file in &mut plan.files {
        let base = stem(&file.dest);
        let extension = ext(&file.dest);
        let mut candidate = file.dest.clone();
        let mut n = 1;
        loop {
            let key = if cfg!(any(windows, target_os = "macos", target_os = "android")) {
                PathBuf::from(candidate.to_string_lossy().to_lowercase())
            } else {
                candidate.clone()
            };
            match fs::symlink_metadata(&candidate) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    if reserved.insert(key) {
                        file.dest = candidate;
                        break;
                    }
                }
                Ok(_) => {}
                Err(_) => return Err(exists_error(&candidate)),
            }
            n += 1;
            let suffix = format!(" ({n}).{extension}");
            if n > 10000 || suffix.len() >= 255 {
                return Err(exists_error(&candidate));
            }
            let mut end = base.len().min(255 - suffix.len());
            while !base.is_char_boundary(end) {
                end -= 1;
            }
            candidate.set_file_name(format!("{}{suffix}", &base[..end]));
        }
    }
    Ok(())
}

/// Plans the job's write.
pub(crate) fn plan(i: &PlanInput) -> Result<Plan, JobError> {
    let flat = i.release.map(flat).unwrap_or_default();
    let album = i.release.map_or_else(
        || i.sources.first().map(|p| stem(p)).unwrap_or_default(),
        |r| r.title.clone(),
    );
    let artist = i.release.map(|r| r.artist.clone()).unwrap_or_default();
    if i.how == How::Tracklist {
        let entries = crate::identify::tracklist_for_job(
            i.segments,
            i.release,
            i.matches,
            i.settings.match_threshold,
            Some(i.job),
        );
        let text = crate::tracklist::render_tracks(&entries);
        let name = tags::safe_name(&format!("{} tracklist.txt", stem(&i.sources[0])));
        return Ok(Plan {
            proofs: None,
            how: How::Tracklist,
            files: Vec::new(),
            album,
            artist,
            folder: i.output_dir.to_path_buf(),
            tracklist: Some((i.output_dir.join(name), text)),
        });
    }
    let total = i.segments.len() as u32;
    let mut files = Vec::new();
    for (n, seg) in i.segments.iter().enumerate() {
        let m = i.matches.get(n).copied().unwrap_or(TrackMatch::NONE);
        let matched = (!m.unmatched)
            .then_some(m.track)
            .flatten()
            .and_then(|t| flat.get(t));
        let source = match i.how {
            How::Split => i.sources[0].clone(),
            _ => i.sources[n].clone(),
        };
        let mut values = match (matched, i.release) {
            (Some((medium, t)), Some(r)) => track_values(r, medium, t, Some(seg)),
            _ => {
                let mut v = i.release.map(album_values).unwrap_or_default();
                if i.how == How::Split {
                    v.title = Some(format!("Track {}", n + 1));
                    v.track = Some(n as u32 + 1);
                    v.track_total = Some(total.max(1));
                } else {
                    // An unmatched single track keeps its own title and number.
                    let own = existing_tags(&source)?;
                    v.title = some(&own.title).or_else(|| Some(stem(&source)));
                    v.artist = own.artist;
                    v.track = own.track;
                }
                v
            }
        };
        if let Some(title) = i.job.cue_title(n) {
            values.title = Some(title.to_owned());
        }
        let span = if i.how == How::Split {
            let end = seg.start_ms + seg.length_ms;
            let (s, e) = match (i.settings.trim_silence, i.analysis) {
                (true, Some(a)) => split::trim(
                    a,
                    seg.start_ms,
                    end,
                    i.settings.silence_threshold_db,
                    u64::from(i.settings.padding_ms),
                ),
                _ => (seg.start_ms, end),
            };
            Some((s, e))
        } else {
            None
        };
        let dest = dest(i.how, &source, &values, i.settings, i.output_dir)?;
        files.push(Planned {
            source,
            span,
            values,
            dest,
            number: i
                .numbers
                .get(n)
                .cloned()
                .unwrap_or_else(|| (n + 1).to_string()),
            // Tags shows the same source interval as Split. Only the writer uses the trimmed span.
            length_ms: seg.length_ms,
            unmatched: matched.is_none(),
            stale_ids: false,
        });
    }
    let folder = files
        .first()
        .and_then(|f| f.dest.parent())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| i.output_dir.to_path_buf());
    Ok(Plan {
        proofs: None,
        how: i.how,
        files,
        album,
        artist,
        folder,
        tracklist: None,
    })
}

/// Where a file goes: the source itself in place, else its name from the naming pattern in the output folder.
pub(crate) fn dest(
    how: How,
    source: &Path,
    values: &TagValues,
    settings: &Settings,
    output_dir: &Path,
) -> Result<PathBuf, JobError> {
    if how == How::InPlace {
        return Ok(source.to_path_buf());
    }
    Ok(output_dir.join(
        tags::file_path(&settings.file_naming, values, &ext(source))?
            .replace('/', std::path::MAIN_SEPARATOR_STR),
    ))
}

// Missing or unreadable tags can be replaced. A pipe or device cannot.
pub(crate) fn existing_tags(path: &Path) -> Result<TagValues, JobError> {
    match tags::read(path) {
        Ok(values) => Ok(values),
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Err(e @ tags::TagError::Io { .. }) if fs::metadata(path).is_ok_and(|m| !m.is_file()) => {
            Err(e.into())
        }
        Err(_) => Ok(TagValues::default()),
    }
}

/// The rows of the Tags step: each file's number, title, name and the tags that change.
pub(crate) fn tag_sets(plan: &Plan) -> Result<Vec<TagSet>, JobError> {
    plan.files
        .iter()
        .map(|f| {
            let old = match plan.how {
                How::Split => TagValues::default(),
                _ => existing_tags(&f.source)?,
            };
            Ok(TagSet {
                number: f.number.clone(),
                title: f.values.title.clone().unwrap_or_default(),
                length_ms: f.length_ms,
                file_name: f
                    .dest
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                unmatched: f.unmatched,
                changes: changes(&old, &f.values),
                stale_ids: f.stale_ids,
                lyrics: None,
            })
        })
        .collect()
}

fn changes(old: &TagValues, new: &TagValues) -> Vec<TagChange> {
    let n = |v: Option<u32>| v.map(|x| x.to_string());
    let pairs = [
        ("Title", old.title.clone(), new.title.clone()),
        ("Artist", old.artist.clone(), new.artist.clone()),
        ("Album", old.album.clone(), new.album.clone()),
        (
            "Album artist",
            old.album_artist.clone(),
            new.album_artist.clone(),
        ),
        ("Track", n(old.track), n(new.track)),
        ("Disc", n(old.disc), n(new.disc)),
        ("Date", old.date.clone(), new.date.clone()),
    ];
    pairs
        .into_iter()
        .filter(|(_, o, n)| o != n)
        .map(|(field, old, new)| TagChange {
            field: field.into(),
            old,
            new,
        })
        .collect()
}

// ---------- the journal ----------

/// What a write has done so far: the files it made and the old tags it kept.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Journal {
    pub written: Vec<String>,
    pub in_place: Vec<(String, OldTags)>,
}

pub(crate) fn journal_dir(root: &Path) -> PathBuf {
    root.join("writing")
}

fn journal_path(root: &Path, job: Id) -> PathBuf {
    journal_dir(root).join(format!("{job}.json"))
}

fn io(path: &Path, e: std::io::Error) -> JobError {
    JobError::Io(format!("{}: {e}", path.display()))
}

/// Saves the journal atomically (a new file renamed over the old).
pub(crate) fn save_journal(root: &Path, job: Id, j: &Journal) -> Result<(), JobError> {
    let path = journal_path(root, job);
    let dir = journal_dir(root);
    fs::create_dir_all(&dir).map_err(|e| io(&dir, e))?;
    let tmp = path.with_extension("json.new");
    let text = serde_json::to_vec(j).map_err(|e| JobError::Io(e.to_string()))?;
    fs::write(&tmp, text)
        .and_then(|()| fs::File::options().write(true).open(&tmp)?.sync_all())
        .and_then(|()| fs::rename(&tmp, &path))
        .map_err(|e| io(&path, e))
}

pub(super) fn journal_gone(root: &Path, job: Id) -> bool {
    matches!(journal_path(root, job).try_exists(), Ok(false))
}

pub(crate) fn drop_journal(root: &Path, job: Id) {
    let _ = fs::remove_file(journal_path(root, job));
}

/// Every journal left by a write that didn't finish, by job.
pub(crate) fn left_journals(root: &Path) -> Vec<(Id, Journal)> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(journal_dir(root)) else {
        return out;
    };
    for e in entries.flatten() {
        let p = e.path();
        let id = p
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix(".json"))
            .and_then(|n| n.parse::<Id>().ok());
        match id {
            Some(id) => {
                // An unreadable journal still blocks the job through journal_gone.
                // Keep it and its proofs for the next recovery attempt.
                if let Some(j) = fs::read(&p)
                    .ok()
                    .and_then(|b| serde_json::from_slice::<Journal>(&b).ok())
                {
                    out.push((id, j));
                }
            }
            // A half-saved journal or a private cut or encode left by click removal.
            None => {
                let _ = fs::remove_file(&p);
            }
        }
    }
    out.sort_by_key(|(id, _)| *id);
    out
}

// ---------- writing ----------

/// Writes the plan, noting each file in the journal as it goes. On an error, the journal says what to put back.
pub(crate) fn execute(
    plan: &Plan,
    settings: &Settings,
    cover: Option<&[u8]>,
    root: &Path,
    base: &Path,
    job: Id,
    progress: &mut dyn FnMut(u32, u32),
) -> Result<Journal, (Journal, JobError)> {
    let mut j = Journal::default();
    if let Err(e) = save_journal(root, job, &j) {
        return Err((j, e));
    }
    let mut owned = Vec::new();
    let result = write_all(
        plan, settings, cover, root, base, job, &mut j, &mut owned, progress,
    );
    match result {
        Ok(()) => Ok(j),
        Err(e) => Err((j, e)),
    }
}

fn exists_error(p: &Path) -> JobError {
    JobError::Tags(tags::TagError::Exists {
        path: p.display().to_string(),
    })
}

fn record(
    pending: &publication::Pending,
    path: &Path,
    root: &Path,
    job: Id,
    j: &mut Journal,
    owned: &mut Vec<outputs::Output>,
) -> Result<(), JobError> {
    owned.push(pending.verified_output()?);
    outputs::save(root, job, owned)?;
    j.written.push(path.display().to_string());
    save_journal(root, job, j)
}

impl Plan {
    fn open_input(&self, path: &Path, write: bool) -> Result<fs::File, JobError> {
        if let Some(proofs) = &self.proofs {
            return proofs
                .get(path)
                .ok_or_else(|| super::invalid("Missing recording. Import it again."))?
                .checked_handle(write);
        }
        if write {
            crate::audio::open_regular_mut(path)
        } else {
            crate::audio::open_regular(path)
        }
        .map_err(|e| io(path, e))
    }
}

fn copy_to(mut input: fs::File, out: &mut fs::File, dest: &Path) -> Result<(), JobError> {
    std::io::copy(&mut input, out).map_err(|e| io(dest, e))?;
    out.sync_all().map_err(|e| io(dest, e))
}

#[allow(clippy::too_many_arguments)]
fn write_all(
    plan: &Plan,
    settings: &Settings,
    cover: Option<&[u8]>,
    root: &Path,
    base: &Path,
    job: Id,
    j: &mut Journal,
    owned: &mut Vec<outputs::Output>,
    progress: &mut dyn FnMut(u32, u32),
) -> Result<(), JobError> {
    if let Some(proofs) = &plan.proofs {
        for proof in proofs.values() {
            proof.checked_handle(plan.how == How::InPlace)?;
        }
    }
    let id3 = settings.id3_version;
    if let Some((path, text)) = &plan.tracklist {
        if path.exists() {
            return Err(exists_error(path));
        }
        let first = write_bytes(path, text.as_bytes(), root, job, j, owned);
        let Err(e) = first else { return Ok(()) };
        // Android refuses a .txt in its Music folder: the tracklist goes to the same place under Documents.
        if plan.proofs.is_some()
            || !j.written.is_empty()
            || !matches!(e, JobError::Io(_))
            || !publication::marker_gone(root, job)
        {
            return Err(e);
        }
        match in_documents(path, base) {
            Some(other) if !other.exists() => {
                return write_bytes(&other, text.as_bytes(), root, job, j, owned).map_err(|_| e);
            }
            _ => return Err(e),
        }
    }
    let total = plan.files.len() as u32;
    let mut source = match plan.how {
        How::Split => Some(Source::open(
            plan.open_input(&plan.files[0].source, false)?,
        )?),
        _ => None,
    };
    let mut covers_done: Vec<PathBuf> = Vec::new();
    for (n, f) in plan.files.iter().enumerate() {
        progress(n as u32, total);
        match plan.how {
            How::Split | How::Copies => {
                if f.dest.exists() {
                    return Err(exists_error(&f.dest));
                }
                if let Some(dir) = f.dest.parent() {
                    fs::create_dir_all(dir).map_err(|e| io(dir, e))?;
                }
                publication::write(
                    root,
                    job,
                    &f.dest,
                    |stage, mut out| {
                        if let Some(src) = source.as_mut() {
                            let (s, e) = f.span.expect("a split part has its span");
                            if settings.click_removal && src.codec() == crate::audio::Codec::Mp3 {
                                let cut = journal_dir(root).join(format!("{job}.mp3"));
                                let cleaned = journal_dir(root).join(format!("{job}-clean.mp3"));
                                src.cut_to_path(s, Some(e), &cut)?;
                                let result = crate::declick::declick_file(&cut, &cleaned);
                                let _ = fs::remove_file(&cut);
                                result.map_err(|e| JobError::Io(e.to_string()))?;
                                let copied = crate::audio::open_regular(&cleaned)
                                    .map_err(|e| io(&cleaned, e))
                                    .and_then(|input| copy_to(input, &mut out, stage));
                                let _ = fs::remove_file(&cleaned);
                                copied?;
                            } else {
                                src.cut(s, Some(e), &mut out)?;
                            }
                        } else {
                            copy_to(plan.open_input(&f.source, false)?, &mut out, stage)?;
                        }
                        tags::write_handle(stage, out, &f.values, cover, id3)?;
                        Ok(())
                    },
                    |pending| record(pending, &f.dest, root, job, j, owned),
                )?;
            }
            How::InPlace => {
                let old = OldTags::take(&f.source)?;
                let file = plan.open_input(&f.source, true)?;
                j.in_place
                    .push((f.source.display().to_string(), old.clone()));
                save_journal(root, job, j)?;
                if cfg!(target_os = "android") {
                    tags::write_handle(&f.source, file, &f.values, cover, id3)?;
                } else {
                    // The original remains intact until the edit and the proof
                    // of its identity are both durable.
                    let part = tags::part_path(&f.source);
                    let mut out = tags::private_part(&part, true).map_err(|e| io(&part, e))?;
                    let result = (|| -> Result<(), JobError> {
                        publication::mark_edit(root, job, &f.source, &part, &out)?;
                        let mut input = file;
                        std::io::copy(&mut input, &mut out).map_err(|e| io(&part, e))?;
                        tags::write_handle(
                            &part,
                            out.try_clone().map_err(|e| io(&part, e))?,
                            &f.values,
                            cover,
                            id3,
                        )?;
                        tags::publish_restore(
                            &f.source,
                            &part,
                            &input,
                            &mut out,
                            || plan.open_input(&f.source, true).is_ok(),
                            |stage, handle| {
                                outputs::remember_edit(
                                    root,
                                    job,
                                    owned,
                                    &f.source,
                                    stage,
                                    handle.try_clone()?,
                                )
                                .map_err(std::io::Error::other)
                            },
                        )
                        .map_err(|e| io(&f.source, e))?;
                        Ok(())
                    })();
                    if result.is_err() && tags::owns_part(&part, &out) {
                        let _ = fs::remove_file(&part);
                    }
                    result?;
                    publication::recover(root, job)?;
                }
            }
            How::Tracklist => {}
        }
        if let (Some(c), true, Some(dir)) = (cover, settings.save_cover_jpg, f.dest.parent()) {
            if plan.how != How::InPlace && !covers_done.iter().any(|d| d == dir) {
                covers_done.push(dir.to_path_buf());
                let path = dir.join(format!("cover.{}", tags::cover_kind(c)?));
                let count = j.written.len();
                match refused_cover(&path).and_then(|()| write_bytes(&path, c, root, job, j, owned))
                {
                    Ok(()) | Err(JobError::Tags(tags::TagError::Exists { .. })) => {}
                    // Android may refuse a picture in Music. Only retry a
                    // cleanly rolled back I/O failure, never an identity mismatch.
                    Err(e @ JobError::Io(_))
                        if plan.proofs.is_none()
                            && j.written.len() == count
                            && publication::marker_gone(root, job) =>
                    {
                        let other = in_documents(&path, base).ok_or(e)?;
                        match write_bytes(&other, c, root, job, j, owned) {
                            Ok(()) | Err(JobError::Tags(tags::TagError::Exists { .. })) => {}
                            Err(e) => return Err(e),
                        }
                    }
                    Err(e) => return Err(e),
                }
            }
        }
    }
    progress(total, total);
    Ok(())
}

/// Tests stand in for a folder that takes songs but refuses a picture beside them, as Android's Music folder does.
#[cfg(test)]
pub(super) static REFUSE_COVERS_IN: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

fn refused_cover(path: &Path) -> Result<(), JobError> {
    #[cfg(test)]
    if REFUSE_COVERS_IN
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_deref()
        .is_some_and(|dir| path.starts_with(dir))
    {
        return Err(io(path, std::io::ErrorKind::PermissionDenied.into()));
    }
    let _ = path;
    Ok(())
}

/// Publish text and covers with the same ownership checks as audio.
fn write_bytes(
    path: &Path,
    bytes: &[u8],
    root: &Path,
    job: Id,
    j: &mut Journal,
    owned: &mut Vec<outputs::Output>,
) -> Result<(), JobError> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| io(dir, e))?;
    }
    use std::io::Write;
    publication::write(
        root,
        job,
        path,
        |_, mut file| file.write_all(bytes).map_err(|e| io(path, e)),
        |pending| record(pending, path, root, job, j, owned),
    )
}

/// Where a file the shared storage refused in a media folder goes instead: Android lets an app create only audio
/// files in Music by path, but any file in Documents. `base/Music/Artist/Album/cover.jpg` becomes
/// `base/Documents/Artist/Album/cover.jpg`; a path outside `base`, or already in Documents, has no other place.
pub(crate) fn in_documents(path: &Path, base: &Path) -> Option<PathBuf> {
    let rel = path.strip_prefix(base).ok()?;
    let mut parts = rel.components();
    let top = parts.next()?;
    if top.as_os_str() == "Documents" {
        return None;
    }
    Some(base.join("Documents").join(parts.as_path()))
}

// ---------- the ways back ----------

/// A journal records a name at reservation, before the bytes are complete.
/// On rollback only recover files whose completed contents we also recorded.
pub(crate) fn undo_files(root: &Path, job: Id, journal: &Journal) -> Result<(), JobError> {
    publication::recover(root, job)?;
    if !cfg!(target_os = "android") && !journal.in_place.is_empty() {
        // A crash can leave the last journal entry without a post-write proof.
        // Restore the verified files independently. Keep the journal until every
        // entry is either restored or already has its original tags and audio.
        let mut proofs = outputs::load_edits(root, job).unwrap_or_default();
        let mut failure = None;
        for (i, (path, old)) in journal.in_place.iter().enumerate() {
            let path = Path::new(path);
            // Even an identical published edit has a new file ID. Run it
            // through verified restoration to reconnect inputs and History.
            if OldTags::take(path).is_ok_and(|tags| tags == *old)
                && !proofs
                    .get_mut(i)
                    .is_some_and(|proof| proof.preflight_edit(path).is_ok())
            {
                continue;
            }
            let result = (|| -> Result<(), JobError> {
                let proof = proofs.get_mut(i).ok_or_else(|| {
                    super::invalid("No saved proof for this recording. Check its tags.")
                })?;
                proof.preflight_edit(path)?;
                restore_one(root, job, path, old, proof)?;
                Ok(())
            })();
            if let Err(e) = result {
                failure = Some(e);
            }
        }
        if let Some(e) = failure {
            return Err(e);
        }
    } else {
        restore_tags(root, job, &journal.in_place)?;
    }
    let verified = outputs::recoverable(root, job, &journal.written);
    // We have proof for files only. Even an empty parent can belong to the user.
    outputs::delete(root, job, &verified)?;
    Ok(())
}

pub(super) fn restore_tags(
    root: &Path,
    job: Id,
    in_place: &[(String, OldTags)],
) -> Result<(), JobError> {
    if !cfg!(target_os = "android") && !in_place.is_empty() {
        return restore_verified(root, job, in_place, |_| Ok(()));
    }
    let mut done: Vec<(&Path, OldTags)> = Vec::new();
    for (path, old) in in_place {
        let p = Path::new(path);
        if !p.exists() {
            continue;
        }
        let now = OldTags::take(p);
        let result = now.and_then(|now| tags::undo(p, old).map(|()| now));
        match result {
            Ok(now) => done.push((p, now)),
            Err(e) => {
                for (q, now) in done.iter().rev() {
                    let _ = tags::undo(q, now);
                }
                return Err(e.into());
            }
        }
    }
    Ok(())
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
#[test]
fn matched_tag_preview_rejects_replaced_source_without_waiting_for_a_writer() {
    let dir = std::env::temp_dir().join(format!("hrx-preview-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let source = dir.join("song.mp3");
    fs::write(&source, b"old").unwrap();
    let plan = Plan {
        proofs: None,
        how: How::Copies,
        files: vec![Planned {
            source: source.clone(),
            span: None,
            values: TagValues::default(),
            dest: dir.join("copy.mp3"),
            number: "1".into(),
            length_ms: 1000,
            unmatched: false,
            stale_ids: false,
        }],
        album: String::new(),
        artist: String::new(),
        folder: dir.clone(),
        tracklist: None,
    };
    fs::remove_file(&source).unwrap();
    assert!(std::process::Command::new("mkfifo")
        .arg(&source)
        .status()
        .unwrap()
        .success());
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(tag_sets(&plan));
    });
    let result = receive.recv_timeout(std::time::Duration::from_secs(3));
    fs::remove_file(&source).unwrap();
    fs::remove_dir(dir).unwrap();
    assert!(matches!(
        result.unwrap(),
        Err(JobError::Tags(tags::TagError::Io { .. }))
    ));
}

// Undo is all-or-nothing. If a later restore fails, put the edited tags
// back and retain the new file identities so a subsequent Undo can succeed.
pub(super) fn restore_verified(
    root: &Path,
    job: Id,
    in_place: &[(String, OldTags)],
    before: impl Fn(usize) -> Result<(), JobError>,
) -> Result<(), JobError> {
    let mut proofs = outputs::load_edits(root, job)?;
    if proofs.len() != in_place.len() {
        return Err(super::invalid(
            "Incomplete recording information. No tags were changed.",
        ));
    }
    let mut complete = vec![false; proofs.len()];
    for (i, ((name, old), proof)) in in_place.iter().zip(&mut proofs).enumerate() {
        let path = Path::new(name);
        if let Some(recovered) = outputs::restored(root, job, path)? {
            *proof = recovered;
            complete[i] = OldTags::take(path)? == *old;
        } else {
            proof.preflight_edit(path)?;
        }
    }
    let mut restored: Vec<(usize, &Path, OldTags, outputs::Output)> = Vec::new();
    for (i, (name, old)) in in_place.iter().enumerate() {
        if complete[i] {
            continue;
        }
        let path = Path::new(name);
        let result = (|| -> Result<_, JobError> {
            before(i)?;
            let proof = &proofs[i];
            let now = OldTags::take(path)?;
            let replacement = restore_one(root, job, path, old, proof)?;
            Ok((i, path, now, replacement))
        })();
        match result {
            Ok(row) => restored.push(row),
            Err(e) => {
                let mut failure = None;
                for (index, path, now, proof) in restored.into_iter().rev() {
                    let rolled = (|| -> Result<(), JobError> {
                        proofs[index] = restore_one(root, job, path, &now, &proof)?;
                        outputs::save_edits(root, job, &proofs)
                    })();
                    if let Err(err) = rolled {
                        failure = Some(err);
                    }
                }
                if let Some(err) = failure {
                    return Err(super::invalid(&format!("Undo failed ({e}). Check the files. Some edits could not be put back ({err}).")));
                }
                return Err(e);
            }
        }
    }
    Ok(())
}

pub(super) fn restore_one(
    root: &Path,
    job: Id,
    path: &Path,
    old: &OldTags,
    proof: &outputs::Output,
) -> Result<outputs::Output, JobError> {
    tags::undo_verified(
        path,
        old,
        proof.checked_handle(true)?,
        |part, out| {
            publication::mark_edit(root, job, path, part, out).map_err(std::io::Error::other)
        },
        || proof.checked_handle(true).is_ok(),
        |part, out| outputs::prepare_restore(root, job, path, part, out),
    )?;
    publication::recover(root, job)?;
    outputs::restored(root, job, path)?.ok_or_else(|| {
        super::invalid("Cannot verify the restored recording. Reopen Remixer to retry.")
    })
}
