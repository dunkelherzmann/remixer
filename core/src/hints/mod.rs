//! Tags from the file name, folder and existing tags (spec §2). Pure functions, no lookups:
//!
//! - [`read`]: one file's hints from its existing tags, its file name and the folder names above it, each guess
//!   with a confidence (0–100); tags first, then the file name, then the folders.
//! - [`batch_artists`]: a batch's artists from the files' tags, the most frequent first.
//! - [`closeness`] and [`rank`]: how close a candidate release's artist and album are to the hints, and candidates
//!   sorted by it (§5.3, point 3). Hints rank and search; the fingerprints and the track lengths decide.

mod name;
mod similar;

use std::collections::HashMap;

use crate::model::{FileKind, Guess, HintSource, Hints};

use name::{parse, Name};
use similar::normalize;
pub use similar::similarity;

/// The tags a file already has, as its tag reader found them (any may be missing).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExistingTags {
    pub artist: Option<String>,
    pub album_artist: Option<String>,
    pub album: Option<String>,
    pub title: Option<String>,
    pub year: Option<u16>,
    pub track: Option<u32>,
    pub disc: Option<u32>,
    pub disc_total: Option<u32>,
}

/// How sure each reading is. A tag was typed on purpose; a name's two pieces are usually artist then album; a
/// folder is usually the album, inside the artist's folder.
const TAG: u8 = 90;
const NAME_PAIR: u8 = 75;
const NAME_MORE: u8 = 65;
const NAME_ALBUM_ONLY: u8 = 45;
const TRACK_ARTIST: u8 = 60;
const TRACK_ALBUM: u8 = 55;
const FOLDER_PAIR: u8 = 70;
const FOLDER_ALBUM: u8 = 55;
const FOLDER_ARTIST: u8 = 45;
/// Added for each other place that says the same.
const AGREE: u8 = 10;

/// Tag values that hold nothing ("Unknown Artist", "Track 01").
fn is_junk(value: &str) -> bool {
    let v = normalize(value);
    let numbered = |prefix: &str| {
        v.strip_prefix(prefix)
            .is_some_and(|n| n.trim().chars().all(|c| c.is_ascii_digit()))
    };
    v.is_empty()
        || matches!(
            v.as_str(),
            "unknown"
                | "unknown artist"
                | "unknown album"
                | "artista desconocido"
                | "album desconocido"
                | "desconocido"
                | "untitled"
                | "no artist"
                | "various"
                | "various artists"
                | "va"
                | "v a"
                | "varios artistas"
                | "varios"
        )
        || numbered("track")
        || numbered("pista")
}

/// Folders that say nothing about the music (Android's and the usual download places). Reading upwards stops at
/// the first one.
pub(crate) fn is_generic_folder(folder: &str) -> bool {
    matches!(
        normalize(folder).as_str(),
        "music"
            | "loose songs"
            | "loose tracks"
            | "singles"
            | "sueltas"
            | "canciones sueltas"
            | "varios"
            | "musica"
            | "my music"
            | "mi musica"
            | "downloads"
            | "download"
            | "descargas"
            | "mp3"
            | "mp3s"
            | "albums"
            | "albumes"
            | "audio"
            | "audios"
            | "documents"
            | "documentos"
            | "sdcard"
            | "sd card"
            | "storage"
            | "emulated"
            | "0"
            | "primary"
            | "android"
            | "media"
            | "telegram"
            | "telegram audio"
            | "whatsapp"
            | "whatsapp audio"
            | "bluetooth"
            | "new folder"
            | "nueva carpeta"
            | "recordings"
            | "grabaciones"
            | "vinyl rips"
            | "rips"
            | "files"
            | "my files"
            | "home"
            | "users"
            | "tmp"
            | "temp"
    )
}

/// One reading of the artist or the album, and where it came from.
struct Reading {
    text: String,
    confidence: u8,
    source: HintSource,
}

/// Every reading of one field; the best is the most confident, raised by each other place that agrees.
#[derive(Default)]
struct Field(Vec<Reading>);

impl Field {
    fn add(&mut self, text: &str, confidence: u8, source: HintSource) {
        let text = text.trim();
        if !text.is_empty() && !is_junk(text) {
            self.0.push(Reading {
                text: text.to_string(),
                confidence,
                source,
            });
        }
    }

    fn best(&self) -> Option<(Guess, HintSource)> {
        let mut best: Option<(u8, &Reading)> = None;
        for r in &self.0 {
            let key = normalize(&r.text);
            let others = self
                .0
                .iter()
                .filter(|o| o.source != r.source && normalize(&o.text) == key)
                .map(|o| o.source)
                .fold(Vec::new(), |mut seen, s| {
                    if !seen.contains(&s) {
                        seen.push(s);
                    }
                    seen
                })
                .len() as u8;
            let score = r.confidence.saturating_add(AGREE * others).min(100);
            if best.is_none_or(|(b, _)| score > b) {
                best = Some((score, r));
            }
        }
        best.map(|(confidence, r)| {
            (
                Guess {
                    text: r.text.clone(),
                    confidence,
                },
                r.source,
            )
        })
    }

    fn says(&self, text: &str) -> bool {
        let key = normalize(text);
        self.0.iter().any(|r| normalize(&r.text) == key)
    }
}

/// The first of each, in the order the places are read.
#[derive(Default)]
struct Extras {
    year: Option<(u16, HintSource)>,
    media: Option<(crate::model::MediaHint, HintSource)>,
    side: Option<(String, HintSource)>,
}

impl Extras {
    fn take(&mut self, name: &Name, source: HintSource) {
        if let Some(y) = name.year {
            self.year.get_or_insert((y, source));
        }
        if let Some(m) = name.media {
            self.media.get_or_insert((m, source));
        }
        if let Some(s) = &name.side {
            self.side.get_or_insert((s.clone(), source));
        }
    }
}

/// A guess's text and confidence.
type Pick<'a> = Option<(&'a str, u8)>;

/// The artist and album a name's pieces give, with their confidence: "Artist - Album" for a long file or a folder,
/// "Artist - Title" for a track (its title isn't the album), "Artist - Album - 01 - Title" for a numbered track.
fn guesses(name: &Name, kind: FileKind) -> (Pick<'_>, Pick<'_>) {
    let t = &name.texts;
    match (kind, t.len()) {
        (_, 0) => (None, None),
        (FileKind::LongFile, 1) => (None, Some((&t[0], NAME_ALBUM_ONLY))),
        (FileKind::LongFile, 2) if name.ambiguous => (
            Some((&t[0], NAME_ALBUM_ONLY)),
            Some((&t[1], NAME_ALBUM_ONLY)),
        ),
        (FileKind::LongFile, 2) => (Some((&t[0], NAME_PAIR)), Some((&t[1], NAME_PAIR))),
        (FileKind::LongFile, _) => (Some((&t[0], NAME_MORE)), Some((&t[1], NAME_MORE))),
        (FileKind::Track, 1) => (None, None),
        (FileKind::Track, _) if name.numbered_after == Some(2) => {
            (Some((&t[0], TRACK_ARTIST)), Some((&t[1], TRACK_ALBUM)))
        }
        (FileKind::Track, _) => (Some((&t[0], TRACK_ARTIST)), None),
    }
}

/// Splits a path or an Android content URI into the file name and its folders, nearest first.
/// "content://…/document/primary%3AMusic%2FPink%20Floyd%2FThe%20Wall.mp3" reads as "Music/Pink Floyd/The Wall.mp3".
fn split_path(path: &str) -> (String, Vec<String>) {
    let path = if let Some(rest) = path.strip_prefix("content://") {
        let last = rest.rsplit('/').next().unwrap_or(rest);
        let decoded = percent_decode(last);
        match decoded.split_once(':') {
            Some((_, p)) => p.to_string(),
            None => decoded,
        }
    } else if let Some(rest) = path.strip_prefix("file://") {
        percent_decode(rest)
    } else {
        path.to_string()
    };
    let mut parts: Vec<String> = path
        .split(['/', '\\'])
        .filter(|p| !p.trim().is_empty())
        .map(str::to_string)
        .collect();
    let file = parts.pop().unwrap_or_default();
    parts.reverse();
    (file, parts)
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .filter(|h| h.iter().all(u8::is_ascii_hexdigit));
        if let (b'%', Some(hex)) = (bytes[i], hex) {
            if let Ok(b) = u8::from_str_radix(std::str::from_utf8(hex).unwrap_or(""), 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// One file's hints (spec §2): from its existing tags, its file name and the folder names above it. `path` is a
/// path or an Android content URI; `kind` says whether the name reads as "Artist - Album" (a long file) or
/// "Artist - Title" (a track).
pub fn read(kind: FileKind, path: &str, tags: &ExistingTags) -> Hints {
    let (mut artist, mut album) = (Field::default(), Field::default());
    let mut extras = Extras::default();

    // Existing tags. The album artist names the album; "Various Artists" there leaves the track's artist.
    let tag_artist = tags
        .album_artist
        .as_deref()
        .filter(|a| !is_junk(a))
        .or(tags.artist.as_deref());
    if let Some(a) = tag_artist {
        artist.add(&parse(a, false).texts.join(" - "), TAG, HintSource::Tags);
    }
    if let Some(year) = tags.year.filter(|y| (1900..=2099).contains(y)) {
        extras.year = Some((year, HintSource::Tags));
    }
    if let Some(al) = &tags.album {
        let name = parse(al, false);
        album.add(&name.texts.join(" - "), TAG, HintSource::Tags);
        extras.take(&name, HintSource::Tags);
    } else if let (FileKind::LongFile, Some(title)) = (kind, &tags.title) {
        // A long file's title often reads like its file name: "Pink Floyd - The Wall (Full Album)".
        let name = parse(title, true);
        let (a, b) = guesses(&name, kind);
        if let Some((a, c)) = a {
            artist.add(a, c, HintSource::Tags);
        }
        if let Some((b, c)) = b {
            album.add(b, c, HintSource::Tags);
        }
        extras.take(&name, HintSource::Tags);
    }

    // The file name.
    let (file, folders) = split_path(path);
    let name = parse(&file, true);
    let (a, b) = guesses(&name, kind);
    if let Some((a, c)) = a {
        artist.add(a, c, HintSource::FileName);
    }
    if let Some((b, c)) = b {
        album.add(b, c, HintSource::FileName);
    }
    let (name_year, name_media, name_side) = (name.year, name.media, name.side.clone());

    // The folders above it, nearest first: the album's, then the artist's. Disc folders ("CD1") are skipped.
    let mut levels: Vec<Name> = Vec::new();
    for folder in &folders {
        if is_generic_folder(folder) {
            break;
        }
        let name = parse(folder, false);
        extras.take(&name, HintSource::FolderName);
        if !name.texts.is_empty() {
            levels.push(name);
        }
        if levels.len() == 2 {
            break;
        }
    }
    if let Some(near) = levels.first() {
        if near.texts.len() >= 2 {
            artist.add(&near.texts[0], FOLDER_PAIR, HintSource::FolderName);
            album.add(&near.texts[1], FOLDER_PAIR, HintSource::FolderName);
        } else if artist.says(&near.texts[0]) {
            // The artist's own folder: the files sit right in it.
        } else if artist.0.is_empty() && !album.0.is_empty() && !album.says(&near.texts[0]) {
            // The album is known already ("Music/Pink Floyd/The Wall.mp3"): the folder is its artist's.
            artist.add(&near.texts[0], FOLDER_ARTIST, HintSource::FolderName);
        } else {
            album.add(&near.texts[0], FOLDER_ALBUM, HintSource::FolderName);
            if let Some(above) = levels.get(1).filter(|l| l.texts.len() == 1) {
                artist.add(&above.texts[0], FOLDER_ARTIST, HintSource::FolderName);
            }
        }
    }

    // The file's own name says best which side it is and how it was ripped; tags and folders come before it for
    // the year (a folder's year is the album's, a name's may be anything).
    let year = extras.year.or(name_year.map(|y| (y, HintSource::FileName)));
    let media = name_media
        .map(|m| (m, HintSource::FileName))
        .or(extras.media);
    let side = name_side
        .map(|s| (s, HintSource::FileName))
        .or(extras.side)
        .or_else(|| {
            let disc = tags.disc.filter(|d| *d >= 1)?;
            let several = disc > 1 || tags.disc_total.is_some_and(|t| t > 1);
            several.then(|| (format!("Disc {disc}"), HintSource::Tags))
        });

    let artist = artist.best();
    let album = album.best();
    let source = album
        .as_ref()
        .map(|(_, s)| *s)
        .or(artist.as_ref().map(|(_, s)| *s))
        .or(year.as_ref().map(|(_, s)| *s))
        .or(media.as_ref().map(|(_, s)| *s))
        .or(side.as_ref().map(|(_, s)| *s))
        .unwrap_or(HintSource::None);
    Hints {
        artist: artist.map(|(g, _)| g),
        album: album.map(|(g, _)| g),
        year: year.map(|(y, _)| y),
        media: media.map(|(m, _)| m),
        side: side.map(|(s, _)| s),
        artists_in_batch: Vec::new(),
        source: Some(source),
    }
}

/// A batch's artists from the files' tags (the album artist, else the artist), the most frequent first, each once
/// whatever its spelling; ties keep the order the files came in.
pub fn batch_artists(files: &[ExistingTags]) -> Vec<String> {
    let mut counts: HashMap<String, (usize, usize, String)> = HashMap::new();
    for (i, tags) in files.iter().enumerate() {
        let artist = tags
            .album_artist
            .as_deref()
            .filter(|a| !is_junk(a))
            .or(tags.artist.as_deref())
            .map(str::trim)
            .filter(|a| !is_junk(a));
        if let Some(a) = artist {
            counts
                .entry(normalize(a))
                .or_insert((0, i, a.to_string()))
                .0 += 1;
        }
    }
    let mut artists: Vec<(usize, usize, String)> = counts.into_values().collect();
    artists.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    artists.into_iter().map(|(_, _, a)| a).collect()
}

/// How close a release's artist and album are to the hints, 0 to 100, each guess weighed by its confidence; a batch's
/// artists stand in when there's no artist guess. `None` when the hints name neither.
pub fn closeness(hints: &Hints, artist: &str, album: &str) -> Option<u8> {
    let mut weighed = Vec::new();
    if let Some(g) = &hints.artist {
        weighed.push((similarity(&g.text, artist), g.confidence));
    } else if !hints.artists_in_batch.is_empty() {
        let best = hints
            .artists_in_batch
            .iter()
            .map(|a| similarity(a, artist))
            .max()
            .unwrap_or(0);
        weighed.push((best, FOLDER_ALBUM));
    }
    if let Some(g) = &hints.album {
        weighed.push((similarity(&g.text, album), g.confidence));
    }
    let weight: u32 = weighed.iter().map(|(_, c)| u32::from(*c)).sum();
    if weight == 0 {
        return None;
    }
    let total: u32 = weighed
        .iter()
        .map(|(s, c)| u32::from(*s) * u32::from(*c))
        .sum();
    Some((total / weight) as u8)
}

/// Sorts candidates by [`closeness`] to the hints, the closest first; equally close ones keep their order (the
/// lookup's own). `names` gives a candidate's artist and album. Without hints nothing moves.
pub fn rank<T>(hints: &Hints, candidates: &mut [T], names: impl Fn(&T) -> (&str, &str)) {
    candidates.sort_by_cached_key(|c| {
        let (artist, album) = names(c);
        std::cmp::Reverse(closeness(hints, artist, album).unwrap_or(0))
    });
}
