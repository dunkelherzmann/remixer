//! CUE sheet import and export (R14, §3.4).
//!
//! Import: [`parse`] (or [`parse_bytes`] for a file as read: UTF-8 with or without a BOM, UTF-16 with a BOM, or
//! Windows-1252) reads a sheet as the common rippers, players and mixing tools write it; [`CueSheet::import_for`]
//! picks the tracks of the long file and gives their titles and split points. A track starts at its INDEX 01; the gap
//! before it (INDEX 00) stays with the track before, as EAC's default does, and the first track of a file starts at 0.
//!
//! Export: [`CueSheet::for_long_file`] builds a sheet from a job's split points and matched tags, and
//! [`CueSheet::to_text`] writes it, or writes back any sheet read, with every index the same to the frame.
//!
//! Times are in CD frames, 75 to the second, as the format has them; minutes may pass 99 (long DJ mixes).

use std::fmt::Write as _;

/// CD frames to the second: a CUE time is `MM:SS:FF`.
pub const FRAMES_PER_SECOND: u64 = 75;

/// A time in a sheet, in frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CueTime {
    pub frames: u64,
}

impl CueTime {
    pub fn from_ms(ms: u64) -> Self {
        CueTime {
            frames: ms_to_frames(ms),
        }
    }

    pub fn ms(self) -> u64 {
        frames_to_ms(self.frames)
    }
}

impl std::fmt::Display for CueTime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = self.frames / FRAMES_PER_SECOND;
        write!(
            f,
            "{:02}:{:02}:{:02}",
            s / 60,
            s % 60,
            self.frames % FRAMES_PER_SECOND
        )
    }
}

/// Milliseconds to the nearest frame.
pub fn ms_to_frames(ms: u64) -> u64 {
    (ms * FRAMES_PER_SECOND * 2 + 1000) / 2000
}

/// Frames to the nearest millisecond; [`ms_to_frames`] gives the same frame back.
pub fn frames_to_ms(frames: u64) -> u64 {
    (frames * 2000 + FRAMES_PER_SECOND) / (FRAMES_PER_SECOND * 2)
}

/// A sheet that can't be read, and the line (from 1) that stopped it.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("line {line}: {message}")]
pub struct CueError {
    pub line: usize,
    pub message: String,
}

/// A `FILE` line: the audio file's name as the sheet gives it, and its type (`WAVE`, `MP3`, `AIFF`, `BINARY`…).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CueFile {
    pub name: String,
    pub kind: String,
}

/// An `INDEX` line: its number (0 the gap, 1 the track's start), its time within its file, and which of the sheet's
/// files it is in (an index can be in a later file than its track's line, as in EAC's noncompliant layout).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CueIndex {
    pub number: u32,
    pub at: CueTime,
    pub file: usize,
}

/// A `REM` line: its first word, upper-cased, and the rest as written (quotes kept, so it is written back the same).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rem {
    pub key: String,
    pub raw: String,
}

impl Rem {
    /// The value without its quotes.
    pub fn value(&self) -> &str {
        unquote(&self.raw)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CueTrack {
    pub number: u32,
    /// `AUDIO`, or a data mode such as `MODE1/2352`.
    pub kind: String,
    pub title: Option<String>,
    pub performer: Option<String>,
    pub songwriter: Option<String>,
    pub isrc: Option<String>,
    pub flags: Vec<String>,
    pub rems: Vec<Rem>,
    pub pregap: Option<CueTime>,
    pub postgap: Option<CueTime>,
    pub indexes: Vec<CueIndex>,
}

impl CueTrack {
    /// Where the track starts: its INDEX 01 (or its first index, for a sheet without one).
    pub fn start(&self) -> Option<CueTime> {
        self.start_index().map(|i| i.at)
    }

    /// The file the track's audio is in: the file of its start.
    pub fn file(&self) -> Option<usize> {
        self.start_index().map(|i| i.file)
    }

    pub fn rem(&self, key: &str) -> Option<&str> {
        find_rem(&self.rems, key)
    }

    fn start_index(&self) -> Option<&CueIndex> {
        self.indexes
            .iter()
            .find(|i| i.number == 1)
            .or(self.indexes.first())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CueSheet {
    pub rems: Vec<Rem>,
    pub catalog: Option<String>,
    pub cdtextfile: Option<String>,
    pub performer: Option<String>,
    pub songwriter: Option<String>,
    pub title: Option<String>,
    pub files: Vec<CueFile>,
    pub tracks: Vec<CueTrack>,
}

/// One track of the long file, as an import gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportedTrack {
    pub number: u32,
    pub title: Option<String>,
    /// The track's performer, or the sheet's.
    pub performer: Option<String>,
    pub start: CueTime,
    pub start_ms: u64,
}

/// The tracks of one file of a sheet (§3.4): titles and split points for the long file's job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CueImport {
    /// The file's name as the sheet gives it.
    pub file: String,
    pub tracks: Vec<ImportedTrack>,
}

impl CueImport {
    /// Where each track after the first starts, in ms: the job's split points.
    pub fn split_points_ms(&self) -> Vec<u64> {
        self.tracks.iter().skip(1).map(|t| t.start_ms).collect()
    }
}

/// One track of a job, for a sheet: where it starts in the long file, its matched title (or "Track 3" unmatched)
/// and its artist when it differs from the album's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CueTrackIn {
    pub start_ms: u64,
    pub title: String,
    pub performer: Option<String>,
}

impl CueSheet {
    pub fn rem(&self, key: &str) -> Option<&str> {
        find_rem(&self.rems, key)
    }

    /// The audio tracks in the sheet's file at `index`, the first starting at 0; a track starting where the one
    /// before does is left out.
    pub fn import_file(&self, index: usize) -> Option<CueImport> {
        let file = self.files.get(index)?;
        let mut tracks: Vec<ImportedTrack> = self
            .tracks
            .iter()
            // A data track (CD-ROM sheets) is no part of the music.
            .filter(|t| t.file() == Some(index) && t.kind == "AUDIO")
            .filter_map(|t| {
                let start = t.start()?;
                Some(ImportedTrack {
                    number: t.number,
                    title: t.title.clone(),
                    performer: t.performer.clone().or_else(|| self.performer.clone()),
                    start,
                    start_ms: start.ms(),
                })
            })
            .collect();
        if tracks.is_empty() {
            return None;
        }
        tracks[0].start = CueTime { frames: 0 };
        tracks[0].start_ms = 0;
        // Two tracks at one time would make a part of no length: the first keeps it.
        tracks.dedup_by_key(|t| t.start);
        Some(CueImport {
            file: file.name.clone(),
            tracks,
        })
    }

    /// The tracks for the long file `audio_name` (a path or a name): a one-file sheet is the long file's whatever
    /// either is called (rippers name the .wav they wrote; the user may pick a sheet by hand); in a multi-file sheet,
    /// the file with the same name, its type and case aside.
    pub fn import_for(&self, audio_name: &str) -> Option<CueImport> {
        if self.files.len() == 1 {
            return self.import_file(0);
        }
        let want = stem(audio_name).to_lowercase();
        let index = self
            .files
            .iter()
            .position(|f| stem(&f.name).to_lowercase() == want)?;
        self.import_file(index)
    }

    /// A sheet for a job's long file: one `FILE` (its name without the folder, its type from the extension), the
    /// album's artist, title and year, and one track per part of the job. A job with no parts gets one track from 0.
    pub fn for_long_file(
        audio_path: &str,
        artist: Option<&str>,
        album: Option<&str>,
        year: Option<&str>,
        tracks: &[CueTrackIn],
    ) -> CueSheet {
        let name = base_name(audio_path).to_string();
        let ext = name
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default();
        let kind = match ext.as_str() {
            "mp3" => "MP3",
            "aif" | "aiff" => "AIFF",
            // Players read every other format (FLAC, M4A, Ogg) from a WAVE line.
            _ => "WAVE",
        };
        let clean = |s: &str| -> Option<String> {
            let s = one_line(s);
            (!s.is_empty()).then_some(s)
        };
        let mut sorted: Vec<CueTrackIn> = tracks.to_vec();
        sorted.sort_by_key(|t| t.start_ms);
        // Two starts on one frame (under 13.3 ms apart) would be two tracks at one index: the later part, which
        // holds the audio, takes the earlier's place. The first track starts at 0 whatever its part says.
        let mut parts: Vec<CueTrackIn> = Vec::with_capacity(sorted.len());
        for t in sorted {
            let at = |n: usize, ms: u64| CueTime::from_ms(if n == 0 { 0 } else { ms });
            let n = parts.len();
            match parts.last_mut() {
                Some(last) if at(n - 1, last.start_ms) == at(1, t.start_ms) => {
                    *last = CueTrackIn {
                        start_ms: last.start_ms,
                        ..t
                    };
                }
                _ => parts.push(t),
            }
        }
        if parts.is_empty() {
            parts.push(CueTrackIn {
                start_ms: 0,
                title: "Track 1".into(),
                performer: None,
            });
        }
        CueSheet {
            rems: year
                .and_then(clean)
                .map(|y| {
                    vec![Rem {
                        key: "DATE".into(),
                        raw: y,
                    }]
                })
                .unwrap_or_default(),
            performer: artist.and_then(clean),
            title: album.and_then(clean),
            files: vec![CueFile {
                name,
                kind: kind.into(),
            }],
            tracks: parts
                .iter()
                .enumerate()
                .map(|(n, t)| CueTrack {
                    number: n as u32 + 1,
                    kind: "AUDIO".into(),
                    title: clean(&t.title),
                    performer: t.performer.as_deref().and_then(clean),
                    songwriter: None,
                    isrc: None,
                    flags: vec![],
                    rems: vec![],
                    pregap: None,
                    postgap: None,
                    indexes: vec![CueIndex {
                        number: 1,
                        at: CueTime::from_ms(if n == 0 { 0 } else { t.start_ms }),
                        file: 0,
                    }],
                })
                .collect(),
            ..CueSheet::default()
        }
    }

    /// The sheet as text, UTF-8, `\n` line ends. A `FILE` line comes before the first track or index in that file.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        let line = |out: &mut String, indent: &str, key: &str, value: &str| {
            let _ = writeln!(out, "{indent}{key} {value}");
        };
        let quoted = |s: &str| format!("\"{}\"", one_line(s));
        for r in &self.rems {
            line(&mut out, "", "REM", &rem_text(r));
        }
        if let Some(v) = &self.catalog {
            line(&mut out, "", "CATALOG", v);
        }
        if let Some(v) = &self.cdtextfile {
            line(&mut out, "", "CDTEXTFILE", &quoted(v));
        }
        if let Some(v) = &self.performer {
            line(&mut out, "", "PERFORMER", &quoted(v));
        }
        if let Some(v) = &self.songwriter {
            line(&mut out, "", "SONGWRITER", &quoted(v));
        }
        if let Some(v) = &self.title {
            line(&mut out, "", "TITLE", &quoted(v));
        }
        let mut current: Option<usize> = None;
        let file_line = |out: &mut String, index: usize, current: &mut Option<usize>| {
            if *current == Some(index) {
                return;
            }
            // Files with no tracks or indexes of their own still keep their place.
            let from = current.map_or(0, |c| c + 1);
            for k in from..=index {
                if let Some(f) = self.files.get(k) {
                    let _ = writeln!(out, "FILE {} {}", quoted(&f.name), f.kind);
                }
            }
            *current = Some(index);
        };
        for t in &self.tracks {
            if let Some(first) = t.indexes.first() {
                file_line(&mut out, first.file, &mut current);
            }
            let _ = writeln!(out, "  TRACK {:02} {}", t.number, t.kind);
            let i4 = "    ";
            if let Some(v) = &t.title {
                line(&mut out, i4, "TITLE", &quoted(v));
            }
            if let Some(v) = &t.performer {
                line(&mut out, i4, "PERFORMER", &quoted(v));
            }
            if let Some(v) = &t.songwriter {
                line(&mut out, i4, "SONGWRITER", &quoted(v));
            }
            for r in &t.rems {
                line(&mut out, i4, "REM", &rem_text(r));
            }
            if !t.flags.is_empty() {
                line(&mut out, i4, "FLAGS", &t.flags.join(" "));
            }
            if let Some(v) = &t.isrc {
                line(&mut out, i4, "ISRC", v);
            }
            if let Some(v) = t.pregap {
                line(&mut out, i4, "PREGAP", &v.to_string());
            }
            for i in &t.indexes {
                file_line(&mut out, i.file, &mut current);
                let _ = writeln!(out, "{i4}INDEX {:02} {}", i.number, i.at);
            }
            if let Some(v) = t.postgap {
                line(&mut out, i4, "POSTGAP", &v.to_string());
            }
        }
        if let Some(last) = self.files.len().checked_sub(1) {
            file_line(&mut out, last, &mut current);
        }
        out
    }
}

/// Reads a sheet from a file's bytes: UTF-8 (a BOM or not), UTF-16 with a BOM, or else Windows-1252, as older
/// Windows rippers wrote.
pub fn parse_bytes(bytes: &[u8]) -> Result<CueSheet, CueError> {
    parse(&decode(bytes))
}

/// Reads a sheet. Keywords in any case, any indenting, quotes optional; unknown commands are skipped.
pub fn parse(text: &str) -> Result<CueSheet, CueError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut sheet = CueSheet::default();
    // The line each track began on, to name it if it has no index.
    let mut track_lines: Vec<usize> = vec![];
    // The last index time in each file, which a later index must not go before.
    let mut last_at: Vec<Option<(CueTime, usize)>> = vec![];
    for (n, raw) in text.lines().enumerate() {
        let n = n + 1;
        let err = |message: String| CueError { line: n, message };
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }
        let (key, rest) = match raw.split_once(char::is_whitespace) {
            Some((k, r)) => (k.to_ascii_uppercase(), r.trim()),
            None => (raw.to_ascii_uppercase(), ""),
        };
        let track = sheet.tracks.last_mut();
        match key.as_str() {
            "REM" => {
                let (k, r) = match rest.split_once(char::is_whitespace) {
                    Some((k, r)) => (k, r.trim()),
                    None => (rest, ""),
                };
                let rem = Rem {
                    key: k.to_ascii_uppercase(),
                    raw: r.to_string(),
                };
                match track {
                    Some(t) => t.rems.push(rem),
                    None => sheet.rems.push(rem),
                }
            }
            "TITLE" | "PERFORMER" | "SONGWRITER" => {
                let slot = match (track, key.as_str()) {
                    (Some(t), "TITLE") => &mut t.title,
                    (Some(t), "PERFORMER") => &mut t.performer,
                    (Some(t), _) => &mut t.songwriter,
                    (None, "TITLE") => &mut sheet.title,
                    (None, "PERFORMER") => &mut sheet.performer,
                    (None, _) => &mut sheet.songwriter,
                };
                *slot = Some(unquote(rest).to_string());
            }
            "CATALOG" => sheet.catalog = Some(unquote(rest).to_string()),
            "CDTEXTFILE" => sheet.cdtextfile = Some(unquote(rest).to_string()),
            "FILE" => {
                let (name, kind) = file_args(rest);
                if name.is_empty() {
                    return Err(err("FILE without a name".into()));
                }
                sheet.files.push(CueFile { name, kind });
                last_at.push(None);
            }
            "TRACK" => {
                if sheet.files.is_empty() {
                    return Err(err("TRACK before any FILE".into()));
                }
                let mut words = rest.split_whitespace();
                let number = words
                    .next()
                    .and_then(|w| w.parse::<u32>().ok())
                    .ok_or_else(|| err(format!("TRACK needs a number: {rest:?}")))?;
                let kind = words.next().unwrap_or("AUDIO").to_ascii_uppercase();
                if let Some(prev) = sheet.tracks.last() {
                    if prev.indexes.is_empty() {
                        let line = *track_lines.last().unwrap_or(&n);
                        return Err(CueError {
                            line,
                            message: format!("track {} has no INDEX", prev.number),
                        });
                    }
                }
                sheet.tracks.push(CueTrack {
                    number,
                    kind,
                    title: None,
                    performer: None,
                    songwriter: None,
                    isrc: None,
                    flags: vec![],
                    rems: vec![],
                    pregap: None,
                    postgap: None,
                    indexes: vec![],
                });
                track_lines.push(n);
            }
            "INDEX" => {
                let t = track.ok_or_else(|| err("INDEX before any TRACK".into()))?;
                let mut words = rest.split_whitespace();
                let number = words
                    .next()
                    .and_then(|w| w.parse::<u32>().ok())
                    .ok_or_else(|| err(format!("INDEX needs a number: {rest:?}")))?;
                let at = time(words.next().unwrap_or("")).map_err(err)?;
                let file = sheet.files.len() - 1;
                if let Some((prev, _)) = last_at[file] {
                    if at < prev {
                        return Err(err(format!(
                            "INDEX {at} goes back before {prev} in the same file"
                        )));
                    }
                }
                last_at[file] = Some((at, n));
                t.indexes.push(CueIndex { number, at, file });
            }
            "PREGAP" | "POSTGAP" => {
                let t = track.ok_or_else(|| err(format!("{key} before any TRACK")))?;
                let at = Some(time(rest).map_err(err)?);
                if key == "PREGAP" {
                    t.pregap = at;
                } else {
                    t.postgap = at;
                }
            }
            "FLAGS" => {
                if let Some(t) = track {
                    t.flags = rest
                        .split_whitespace()
                        .map(|w| w.to_ascii_uppercase())
                        .collect();
                }
            }
            "ISRC" => {
                if let Some(t) = track {
                    t.isrc = Some(unquote(rest).to_string());
                }
            }
            // ARRANGER, COMPOSER, MESSAGE, DISC_ID… : CD-TEXT the app has no use for.
            _ => {}
        }
    }
    match sheet.tracks.last() {
        None => Err(CueError {
            line: text.lines().count().max(1),
            message: "no tracks".into(),
        }),
        Some(t) if t.indexes.is_empty() => Err(CueError {
            line: *track_lines.last().unwrap_or(&1),
            message: format!("track {} has no INDEX", t.number),
        }),
        Some(_) => Ok(sheet),
    }
}

/// `MM:SS:FF`, minutes of any length; `MM:SS` is taken as frame 0.
fn time(s: &str) -> Result<CueTime, String> {
    let bad = || format!("not a time (MM:SS:FF): {s:?}");
    let parts: Vec<&str> = s.split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return Err(bad());
    }
    let num = |p: &str| -> Result<u64, String> {
        if p.is_empty() || p.len() > 9 || !p.bytes().all(|b| b.is_ascii_digit()) {
            return Err(bad());
        }
        p.parse::<u64>().map_err(|_| bad())
    };
    let (m, sec) = (num(parts[0])?, num(parts[1])?);
    let f = if parts.len() == 3 { num(parts[2])? } else { 0 };
    if sec >= 60 {
        return Err(format!("seconds past 59: {s:?}"));
    }
    if f >= FRAMES_PER_SECOND {
        return Err(format!("frames past 74: {s:?}"));
    }
    Ok(CueTime {
        frames: (m * 60 + sec) * FRAMES_PER_SECOND + f,
    })
}

/// `"name with spaces.wav" WAVE`, or unquoted, the last word the type when it is one; no type is `WAVE`.
fn file_args(rest: &str) -> (String, String) {
    const KINDS: [&str; 6] = ["WAVE", "MP3", "AIFF", "BINARY", "MOTOROLA", "FLAC"];
    if let Some(body) = rest.strip_prefix('"') {
        if let Some(end) = body.rfind('"') {
            let kind = body[end + 1..].trim();
            let kind = if kind.is_empty() {
                "WAVE".into()
            } else {
                kind.to_ascii_uppercase()
            };
            return (body[..end].to_string(), kind);
        }
    }
    match rest.rsplit_once(char::is_whitespace) {
        Some((name, kind)) if KINDS.contains(&kind.to_ascii_uppercase().as_str()) => {
            (name.trim().to_string(), kind.to_ascii_uppercase())
        }
        _ => (rest.to_string(), "WAVE".into()),
    }
}

/// Between the first and the last quote, so quotes inside a title survive; unquoted text as it is.
fn unquote(s: &str) -> &str {
    let s = s.trim();
    match s.strip_prefix('"') {
        Some(body) => body.rfind('"').map_or(body, |end| &body[..end]),
        None => s,
    }
}

fn rem_text(r: &Rem) -> String {
    if r.raw.is_empty() {
        r.key.clone()
    } else {
        format!("{} {}", r.key, one_line(&r.raw))
    }
}

fn find_rem<'a>(rems: &'a [Rem], key: &str) -> Option<&'a str> {
    rems.iter()
        .find(|r| r.key.eq_ignore_ascii_case(key))
        .map(Rem::value)
}

/// A title can't hold a line break in a sheet: breaks and tabs become spaces.
fn one_line(s: &str) -> String {
    s.split(['\r', '\n', '\t'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn base_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn stem(path: &str) -> &str {
    let name = base_name(path);
    name.rsplit_once('.').map_or(name, |(s, _)| s)
}

fn decode(bytes: &[u8]) -> String {
    let utf16 = |be: bool| {
        let (pairs, _) = bytes[2..].as_chunks::<2>();
        let units: Vec<u16> = pairs
            .iter()
            .map(|&c| {
                if be {
                    u16::from_be_bytes(c)
                } else {
                    u16::from_le_bytes(c)
                }
            })
            .collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, ..] => utf16(false),
        [0xFE, 0xFF, ..] => utf16(true),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => match std::str::from_utf8(bytes) {
            Ok(s) => s.to_string(),
            Err(_) => bytes.iter().map(|&b| cp1252(b)).collect(),
        },
    }
}

/// Windows-1252: Latin-1 but for 0x80–0x9F.
fn cp1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    match b {
        0x80..=0x9F => HIGH[(b - 0x80) as usize],
        _ => b as char,
    }
}
