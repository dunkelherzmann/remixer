//! Tagging by hand (docs/studies/manual-tagging.md, build step 1): Edit Tags on any job, with or without a release.
//!
//! The draft (`model::ManualDraft`) is saved with the job. Writing it starts from each file's own tags (or the
//! release's, when the job has one), so a field the draft keeps stays as it is; the draft's shared fields come next
//! and each row's own values last. IDs are never made up: the files' own are kept or removed, and a file whose title,
//! artist or album changes while it keeps them is flagged in the preview. The plan these values make names the files,
//! fills the preview and is what gets written.

use std::fs;
use std::path::{Path, PathBuf};

use crate::model::{
    CoverEdit, CoverFacts, CurrentTags, FieldEdit, Id, IdsEdit, Job, JobKind, JobState,
    ManualDraft, ManualSong, ManualValues, RowSource,
};
use crate::tags::{self, TagValues};

use super::pipeline::path_of;
use super::write::{self, How, Plan, Planned};
use super::{invalid, Event, JobError, Need, Runner};

/// The largest picture Edit Tags takes as a cover.
pub const MAX_COVER_BYTES: usize = 20 * 1024 * 1024;

fn text(edit: &FieldEdit, field: &str, slot: &mut Option<String>) -> Result<(), JobError> {
    match edit {
        FieldEdit::Keep => {}
        FieldEdit::Remove => *slot = None,
        FieldEdit::Set(v) if v.trim().is_empty() => {
            return Err(invalid(&format!("{field}: type a value or choose Remove")))
        }
        FieldEdit::Set(v) => *slot = Some(v.trim().to_owned()),
    }
    Ok(())
}

fn number(edit: &FieldEdit, field: &str, slot: &mut Option<u32>) -> Result<(), JobError> {
    let mut s = None;
    text(edit, field, &mut s)?;
    match (edit, s) {
        (FieldEdit::Keep, _) => {}
        (_, None) => *slot = None,
        (_, Some(v)) => match v.parse::<u32>() {
            Ok(n) if n > 0 => *slot = Some(n),
            _ => return Err(invalid(&format!("{field}: \"{v}\" isn't a number above 0"))),
        },
    }
    Ok(())
}

fn has_ids(v: &TagValues) -> bool {
    v.mb_release_id.is_some()
        || v.mb_recording_id.is_some()
        || v.mb_track_id.is_some()
        || v.mb_release_group_id.is_some()
}

/// The draft applied to one file's starting values. True when the file keeps IDs of what it was before its title,
/// artist or album changed.
pub(crate) fn apply(
    draft: &ManualDraft,
    source: RowSource,
    values: &mut TagValues,
) -> Result<bool, JobError> {
    let before = (
        values.title.clone(),
        values.artist.clone(),
        values.album.clone(),
        values.album_artist.clone(),
    );
    let s = &draft.shared;
    text(&s.album, "Album", &mut values.album)?;
    text(&s.album_artist, "Album artist", &mut values.album_artist)?;
    text(&s.artist, "Artist", &mut values.artist)?;
    text(&s.date, "Date", &mut values.date)?;
    let mut genre = values.genres.first().cloned();
    text(&s.genre, "Genre", &mut genre)?;
    if !s.genre.is_keep() {
        values.genres = genre.into_iter().collect();
    }
    number(&s.disc, "Disc", &mut values.disc)?;
    number(&s.disc_total, "Discs", &mut values.disc_total)?;
    number(
        &s.track_total,
        "Tracks on the disc",
        &mut values.track_total,
    )?;
    if let Some(row) = draft.row(source) {
        text(&row.title, "Title", &mut values.title)?;
        number(&row.track, "Track", &mut values.track)?;
        text(&row.artist, "Artist", &mut values.artist)?;
        number(&row.disc, "Disc", &mut values.disc)?;
    }
    if draft.ids == IdsEdit::Remove {
        values.mb_recording_id = None;
        values.mb_track_id = None;
        values.mb_release_id = None;
        values.mb_release_group_id = None;
        values.mb_artist_ids.clear();
        values.mb_album_artist_ids.clear();
        values.acoustid_id = None;
    }
    values.remove_front_cover = draft.cover == CoverEdit::Remove;
    values.validate()?;
    let after = (
        values.title.clone(),
        values.artist.clone(),
        values.album.clone(),
        values.album_artist.clone(),
    );
    Ok(has_ids(values) && before != after)
}

/// The row a file or part of the job answers to.
fn row_source(job: &Job, how: How, n: usize) -> RowSource {
    if how == How::Split {
        RowSource::Segment(match n {
            0 => 0,
            _ => job.split_points.get(n - 1).map_or(0, |p| p.id),
        })
    } else {
        RowSource::File(job.files[n].id)
    }
}

/// The selected files of the job (all when the draft names none), by their place in `job.files`.
fn selected(job: &Job, draft: &ManualDraft) -> Vec<usize> {
    (0..job.files.len())
        .filter(|&n| draft.selection.is_empty() || draft.selection.contains(&job.files[n].id))
        .collect()
}

/// The write of a job tagged by hand. `from_release` is the plan a release gives, when the job has one and every
/// file was looked up; without it each file starts from its own tags. Without `names` the files keep the
/// destinations they start with.
pub(crate) fn plan(
    job: &Job,
    draft: &ManualDraft,
    how: How,
    from_release: Option<Plan>,
    settings: &crate::model::Settings,
    output_dir: &Path,
    names: bool,
) -> Result<Plan, JobError> {
    let sources: Vec<PathBuf> = job.files.iter().map(|f| path_of(&f.uri)).collect();
    let mut files = Vec::new();
    if how == How::Split {
        let base =
            from_release.ok_or_else(|| invalid("Wait for the current cuts to be analysed"))?;
        for (n, mut f) in base.files.into_iter().enumerate() {
            f.stale_ids = apply(draft, row_source(job, how, n), &mut f.values)?;
            f.unmatched = false;
            files.push(f);
        }
    } else {
        let base = from_release.filter(|p| p.files.len() == sources.len());
        for n in selected(job, draft) {
            let source = sources[n].clone();
            let mut values = match &base {
                Some(p) => p.files[n].values.clone(),
                None => write::existing_tags(&source)?,
            };
            let stale_ids = apply(draft, row_source(job, how, n), &mut values)?;
            files.push(Planned {
                span: None,
                number: values
                    .track
                    .map_or_else(|| (n + 1).to_string(), |t| t.to_string()),
                length_ms: job.files[n].length_ms,
                unmatched: false,
                stale_ids,
                dest: source.clone(),
                values,
                source,
            });
        }
        if files.is_empty() {
            return Err(invalid("Select at least one file to tag"));
        }
    }
    for f in files.iter_mut().filter(|_| names) {
        f.dest = write::dest(how, &f.source, &f.values, settings, output_dir)?;
    }
    let first = files.first().map(|f| &f.values);
    let album = first
        .and_then(|v| v.album.clone())
        .or_else(|| sources.first().map(|p| write::stem(p)))
        .unwrap_or_default();
    let artist = first
        .and_then(|v| v.album_artist.clone().or_else(|| v.artist.clone()))
        .unwrap_or_default();
    let folder = files
        .first()
        .and_then(|f| f.dest.parent())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| output_dir.to_path_buf());
    Ok(Plan {
        proofs: None,
        how,
        files,
        album,
        artist,
        folder,
        tracklist: None,
    })
}

/// Where a job's picked cover waits until the write.
pub(crate) fn cover_path(root: &Path, job: Id) -> PathBuf {
    root.join("manual").join(format!("{job}-cover"))
}

/// The cover the write embeds: the picked one, or none (each file keeps its own, or loses it with Remove).
pub(crate) fn cover(
    root: &Path,
    job: Id,
    draft: &ManualDraft,
) -> Result<Option<Vec<u8>>, JobError> {
    if draft.cover != CoverEdit::Picked {
        return Ok(None);
    }
    let path = cover_path(root, job);
    fs::read(&path).map(Some).map_err(|e| {
        JobError::Invalid(format!(
            "The picked cover can't be read ({e}). Pick it again."
        ))
    })
}

fn current(v: &TagValues) -> CurrentTags {
    CurrentTags {
        title: v.title.clone(),
        artist: v.artist.clone(),
        album: v.album.clone(),
        album_artist: v.album_artist.clone(),
        date: v.date.clone(),
        genre: v.genres.first().cloned(),
        track: v.track,
        track_total: v.track_total,
        disc: v.disc,
        disc_total: v.disc_total,
    }
}

/// A manual job is never written while the queue still works on it, nor once it is done.
fn editable(state: &JobState) -> bool {
    !matches!(state, JobState::Writing { .. } | JobState::Done { .. })
}

impl Runner {
    /// Edit Tags: starts tagging the job by hand (keeping a draft it already has) and stops its lookups, whose late
    /// answers are dropped. `selection` names the files to tag (empty: all). The job is ready to write at once.
    pub fn start_manual(&self, id: Id, selection: Vec<Id>) -> Result<ManualDraft, JobError> {
        let mut st = self.lock();
        let mut job = st.job(id)?;
        if !editable(&job.state) {
            return Err(JobError::Invalid(format!(
                "a job that is {} can't be tagged by hand",
                job.state.name()
            )));
        }
        let mut draft = job.manual.clone().unwrap_or_default();
        if !selection.is_empty() {
            draft.selection = selection;
        }
        check(&job, &draft)?;
        job.manual = Some(draft.clone());
        if job.kind == JobKind::SplitLongFile {
            // A long file's parts come from its analysis: the queue finishes that stage, whose end settles the job
            // as one tagged by hand (`settled`).
            if !st.busy(id) && !st.work(id).segments.is_empty() {
                job.state = ready(&job);
            }
        } else {
            let w = st.work(id);
            w.gen += 1;
            w.need = None;
            w.retry_at = None;
            job.state = ready(&job);
        }
        st.put(job)?;
        drop(st);
        self.changed(&[Event::Job(id), Event::Queue]);
        Ok(draft)
    }

    /// Saves the job's draft as the editor holds it.
    pub fn set_manual(&self, id: Id, draft: ManualDraft) -> Result<(), JobError> {
        self.edit(id, editable, |_, job| {
            if job.manual.is_none() {
                return Err(invalid("Start Edit Tags first"));
            }
            check(job, &draft)?;
            job.manual = Some(draft);
            job.state = ready(job);
            Ok(())
        })
    }

    /// A picture picked as the cover: checked (a JPEG or PNG lofty can read, at most [`MAX_COVER_BYTES`]) and kept
    /// privately with the draft.
    pub fn set_manual_cover(&self, id: Id, picture: &[u8]) -> Result<(), JobError> {
        if picture.len() > MAX_COVER_BYTES {
            return Err(invalid("The picture is larger than 20 MB"));
        }
        tags::cover_kind(picture)?;
        lofty::picture::Picture::from_reader(&mut &picture[..])
            .map_err(|_| JobError::from(tags::TagError::BadCover))?;
        let root = self.shared.cfg.root.clone();
        self.edit(id, editable, |_, job| {
            let draft = job
                .manual
                .as_mut()
                .ok_or_else(|| invalid("Start Edit Tags first"))?;
            let path = cover_path(&root, id);
            let part = path.with_extension("part");
            let io = |e: std::io::Error| JobError::Invalid(format!("The cover can't be kept: {e}"));
            fs::create_dir_all(path.parent().unwrap_or(&root)).map_err(io)?;
            fs::write(&part, picture).map_err(io)?;
            fs::rename(&part, &path).map_err(io)?;
            draft.cover = CoverEdit::Picked;
            Ok(())
        })
    }

    /// What Edit Tags starts from: each row's values before the draft, resolved as the write resolves them (the
    /// file's own tags, or the release's when the job has one), a title to offer where there is none, and the
    /// covers. A long file waits for its cuts to be analysed.
    pub fn manual_values(&self, id: Id) -> Result<ManualValues, JobError> {
        let mut st = self.lock();
        let job = st.job(id)?;
        let mut bare = job.clone();
        bare.manual = Some(ManualDraft::default());
        let plan = self.plan_named(&mut st, &bare, false)?;
        let picked = job
            .manual
            .as_ref()
            .filter(|d| d.cover == CoverEdit::Picked)
            .map(|_| cover_path(&self.shared.cfg.root, id));
        drop(st);
        let mut covers: Vec<Option<Option<CoverFacts>>> = vec![None; job.files.len()];
        let mut cover_of = |n: usize| -> Option<CoverFacts> {
            covers[n]
                .get_or_insert_with(|| {
                    tags::front_cover(&path_of(&job.files[n].uri))
                        .ok()
                        .flatten()
                        .and_then(|c| CoverFacts::of(&c))
                })
                .clone()
        };
        let songs = plan
            .files
            .iter()
            .enumerate()
            .map(|(n, f)| {
                let source = row_source(&job, plan.how, n);
                let file = if plan.how == How::Split { 0 } else { n };
                let audio = &job.files[file];
                let suggested_title = match source {
                    _ if f.values.title.is_some() => None,
                    RowSource::Segment(key) => {
                        job.cue_titles.as_ref().and_then(|t| t.get(&key).cloned())
                    }
                    RowSource::File(_) => Some(write::stem(Path::new(&audio.name))),
                };
                ManualSong {
                    source,
                    file_id: audio.id,
                    file_name: audio.name.clone(),
                    length_ms: f.length_ms,
                    tags: current(&f.values),
                    suggested_title: suggested_title.filter(|t| !t.trim().is_empty()),
                    cover: cover_of(file),
                }
            })
            .collect();
        let picked_cover = picked
            .and_then(|p| fs::read(p).ok())
            .and_then(|c| CoverFacts::of(&c));
        Ok(ManualValues {
            songs,
            picked_cover,
        })
    }

    /// The picture behind a cover Edit Tags shows: the file's front cover, or with `file` None the picked one.
    pub fn manual_cover(&self, id: Id, file: Option<Id>) -> Result<Option<Vec<u8>>, JobError> {
        let job = self.lock().job(id)?;
        match file {
            None => Ok(job
                .manual
                .filter(|d| d.cover == CoverEdit::Picked)
                .and_then(|_| fs::read(cover_path(&self.shared.cfg.root, id)).ok())),
            Some(f) => {
                let audio = job
                    .files
                    .iter()
                    .find(|a| a.id == f)
                    .ok_or_else(|| JobError::NotFound(format!("file {f}")))?;
                Ok(tags::front_cover(&path_of(&audio.uri)).ok().flatten())
            }
        }
    }

    /// Back to automatic tagging: the draft and its picked cover are dropped and the job is looked up again.
    pub fn discard_manual(&self, id: Id) -> Result<(), JobError> {
        let root = self.shared.cfg.root.clone();
        self.edit(id, editable, |st, job| {
            job.manual = None;
            let _ = fs::remove_file(cover_path(&root, id));
            Runner::redo(st, job, Need::Lookup);
            Ok(())
        })
    }
}

/// A draft names only the job's own files and parts.
fn check(job: &Job, draft: &ManualDraft) -> Result<(), JobError> {
    let file = |f: &Id| job.files.iter().any(|x| x.id == *f);
    if let Some(f) = draft.selection.iter().find(|f| !file(f)) {
        return Err(JobError::NotFound(format!("file {f}")));
    }
    if job.kind == JobKind::SplitLongFile && !draft.selection.is_empty() {
        return Err(invalid("A long file's tracks are tagged together"));
    }
    for row in &draft.rows {
        let ok = match row.source {
            RowSource::File(f) => job.kind == JobKind::TagTracks && file(&f),
            RowSource::Segment(0) => job.kind == JobKind::SplitLongFile,
            RowSource::Segment(p) => job.split_points.iter().any(|x| x.id == p),
        };
        if !ok {
            return Err(invalid("A row names a file or cut the job doesn't have"));
        }
    }
    Ok(())
}

/// Where a manual job waits: for split points to check, else ready to write.
pub(crate) fn ready(job: &Job) -> JobState {
    let to_check = job.split_points.iter().filter(|p| p.check).count() as u32;
    if to_check > 0 && job.kind == JobKind::SplitLongFile {
        JobState::NeedsYourPick {
            reason: crate::model::PickReason::SplitPoints { to_check },
        }
    } else {
        JobState::ReadyToWrite
    }
}
