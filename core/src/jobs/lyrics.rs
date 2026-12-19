//! A job's lyrics from LRCLIB (E145, §5.4): looked up track by track while the job waits at Ready to Write, saved
//! beside the app's data (`lyrics/<job>.json`) until it is written, and shown on the Tags step.
//!
//! Each saved lookup holds the [`Query::key`] it was asked with: a change to a track's title, artist, album or length
//! makes it stale, and it is asked again. A split part is asked with its own length, never the recording's.

use std::fs;
use std::path::{Path, PathBuf};

use crate::lyrics::{LyricsState, Query, Song, TrackLyrics};
use crate::model::{Id, LyricsChoice, LyricsKind, LyricsView};

use super::write::{existing_tags, How, Plan};

/// One entry per planned file, in the plan's order; None: not asked yet.
pub(crate) type Saved = Vec<Option<TrackLyrics>>;

fn path(root: &Path, job: Id) -> PathBuf {
    root.join("lyrics").join(format!("{job}.json"))
}

pub(crate) fn load(root: &Path, job: Id) -> Saved {
    fs::read(path(root, job))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub(crate) fn save(root: &Path, job: Id, saved: &Saved) -> std::io::Result<()> {
    let p = path(root, job);
    if let Some(dir) = p.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = p.with_extension("json.tmp");
    fs::write(
        &tmp,
        serde_json::to_vec(saved).map_err(std::io::Error::other)?,
    )?;
    fs::rename(&tmp, &p)
}

/// Forgets a job's lookups (written or removed).
pub(crate) fn forget(root: &Path, job: Id) {
    let _ = fs::remove_file(path(root, job));
}

/// Forgets the lookups of jobs no longer in the queue.
pub(crate) fn keep_only(root: &Path, jobs: &[Id]) {
    let Ok(entries) = fs::read_dir(root.join("lyrics")) else {
        return;
    };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let id = name.split('.').next().and_then(|n| n.parse::<Id>().ok());
        if id.is_none_or(|id| !jobs.contains(&id)) {
            let _ = fs::remove_file(e.path());
        }
    }
}

/// What planned file `n` is asked with: its tags and its finished length.
pub(crate) fn query(plan: &Plan, n: usize) -> Query {
    let f = &plan.files[n];
    let ms = f.span.map_or(f.length_ms, |(s, e)| e.saturating_sub(s));
    let blank = |v: &Option<String>| v.clone().filter(|t| !t.trim().is_empty());
    Query {
        artist: blank(&f.values.artist).unwrap_or_else(|| plan.artist.clone()),
        title: blank(&f.values.title).unwrap_or_default(),
        album: blank(&f.values.album),
        duration_s: ((ms + 500) / 1000).min(u64::from(u32::MAX)) as u32,
    }
}

/// True when the file already has lyrics, which stay (tracks only: a long file's words belong to no single part).
pub(crate) fn has_own(plan: &Plan, n: usize) -> bool {
    plan.how != How::Split
        && existing_tags(&plan.files[n].source)
            .ok()
            .and_then(|v| v.lyrics)
            .is_some_and(|t| !t.trim().is_empty())
}

/// File `n`'s saved state, if it was asked with `key`.
pub(crate) fn current<'a>(saved: &'a Saved, n: usize, key: &str) -> Option<&'a LyricsState> {
    saved
        .get(n)?
        .as_ref()
        .filter(|t| t.key == key)
        .map(|t| &t.state)
}

pub(crate) fn set(saved: &mut Saved, n: usize, key: String, state: LyricsState) {
    if saved.len() <= n {
        saved.resize(n + 1, None);
    }
    saved[n] = Some(TrackLyrics { key, state });
}

/// The next file to settle: one whose own lyrics are to be recorded as kept, or one to ask LRCLIB about.
pub(crate) enum Next {
    Kept(usize, String),
    Ask(usize, Query),
}

pub(crate) fn next(plan: &Plan, saved: &Saved) -> Option<Next> {
    (0..plan.files.len()).find_map(|n| {
        let q = query(plan, n);
        let key = q.key();
        if current(saved, n, &key).is_some() {
            return None;
        }
        Some(if has_own(plan, n) {
            Next::Kept(n, key)
        } else {
            Next::Ask(n, q)
        })
    })
}

fn choice(s: &Song) -> LyricsChoice {
    LyricsChoice {
        id: s.id,
        artist: s.artist.clone(),
        title: s.title.clone(),
        album: s.album.clone(),
        duration_s: s.duration_s.round().max(0.0) as u32,
        preview: s.preview(2),
    }
}

/// How the Tags step shows a file's lyrics.
pub(crate) fn view(state: Option<&LyricsState>) -> LyricsView {
    let (kind, songs, chosen) = match state {
        None => (LyricsKind::Looking, Vec::new(), None),
        Some(LyricsState::Kept) => (LyricsKind::Kept, Vec::new(), None),
        Some(LyricsState::Found { song }) => (LyricsKind::Found, vec![choice(song)], None),
        Some(LyricsState::Choose {
            songs,
            chosen,
            no_lyrics,
        }) => {
            let kind = match (no_lyrics, chosen) {
                (true, _) => LyricsKind::NoLyrics,
                (false, Some(_)) => LyricsKind::Chosen,
                (false, None) => LyricsKind::Choose,
            };
            let chosen = chosen.filter(|_| !no_lyrics);
            (kind, songs.iter().map(choice).collect(), chosen)
        }
        Some(LyricsState::Instrumental) => (LyricsKind::Instrumental, Vec::new(), None),
        Some(LyricsState::NotFound) => (LyricsKind::NotFound, Vec::new(), None),
    };
    LyricsView {
        kind,
        songs,
        chosen,
    }
}
