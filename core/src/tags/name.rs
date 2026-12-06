//! File names and folders from the naming pattern (§7, §12): "Artist/Album (Year)/NN Title" by default, "D-NN" with
//! discs; characters a file system refuses are replaced.

use super::{TagError, TagValues};

/// The longest name (in bytes) a folder or file may have: Android's file systems stop at 255.
const MAX_NAME: usize = 255;

/// The pattern's words, the longest first so "NN" is found before "D" can't be.
const WORDS: [&str; 6] = ["Artist", "Album", "Title", "Year", "NN", "D"];

/// The file's path in the output folder, "/" between folders, for `values` and the file's extension (`ext`,
/// without the dot; empty for none). The pattern's words are Artist (the album artist, else the artist), Album,
/// Year, NN (the track, two digits or more), D (the disc) and Title; anything else is kept as written. Without a D
/// in the pattern, NN becomes D-NN when the release has more than one disc. A word without a value leaves nothing,
/// empty brackets go, and a folder left empty is dropped.
pub fn file_path(pattern: &str, values: &TagValues, ext: &str) -> Result<String, TagError> {
    let title = values.title.as_deref().map(safe_value).unwrap_or_default();
    if title.trim().is_empty() {
        return Err(TagError::NoTitle);
    }
    let has_disc_word = words(pattern).iter().any(|w| matches!(w, Piece::Word("D")));
    let many_discs = values
        .disc_total
        .map_or(values.disc.unwrap_or(1) > 1, |t| t > 1);
    let width = values.track_total.map_or(2, |t| t.to_string().len().max(2));
    let value = |word: &str| -> String {
        match word {
            "Artist" => values
                .album_artist
                .as_deref()
                .filter(|a| !a.trim().is_empty())
                .or(values.artist.as_deref())
                .map(safe_value)
                .unwrap_or_default(),
            "Album" => values.album.as_deref().map(safe_value).unwrap_or_default(),
            "Title" => title.clone(),
            "Year" => values.year().map(|y| y.to_string()).unwrap_or_default(),
            "D" => values.disc.map(|d| d.to_string()).unwrap_or_default(),
            "NN" => match (values.track, values.disc) {
                (Some(n), Some(d)) if many_discs && !has_disc_word => format!("{d}-{n:0width$}"),
                (Some(n), _) => format!("{n:0width$}"),
                _ => String::new(),
            },
            _ => String::new(),
        }
    };
    let mut filled = String::new();
    for piece in words(pattern) {
        match piece {
            Piece::Word(w) => filled.push_str(&value(w)),
            Piece::Text(t) => filled.push_str(t),
        }
    }
    // The pattern's own text is cleaned too (the values already are).
    let mut parts: Vec<String> = filled.split('/').map(|p| tidy(&safe_name(p))).collect();
    let name = parts.pop().unwrap_or_default();
    let mut folders: Vec<String> = parts
        .into_iter()
        .filter(|p| !p.is_empty())
        .map(|p| fit(&p, MAX_NAME))
        .collect();
    let ext = safe_name(ext);
    let room = if ext.is_empty() {
        MAX_NAME
    } else {
        MAX_NAME - ext.len() - 1
    };
    let mut name = fit(&name, room);
    if name.is_empty() {
        name = "_".into();
    }
    if !ext.is_empty() {
        name = format!("{name}.{ext}");
    }
    folders.push(name);
    Ok(folders.join("/"))
}

enum Piece<'a> {
    Word(&'static str),
    Text(&'a str),
}

/// The pattern cut into its words and the text between them. A word counts only standing alone ("NN" in "D-NN",
/// not the "D" of "Disc").
fn words(pattern: &str) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    let mut text_start = 0;
    let mut i = 0;
    let bytes = pattern.as_bytes();
    while i < pattern.len() {
        let starts_word = i == 0 || !is_word_char(pattern[..i].chars().next_back());
        let found = starts_word
            .then(|| {
                WORDS.into_iter().find(|w| {
                    pattern[i..].starts_with(w)
                        && !is_word_char(pattern[i + w.len()..].chars().next())
                })
            })
            .flatten();
        match found {
            Some(w) => {
                if text_start < i {
                    pieces.push(Piece::Text(&pattern[text_start..i]));
                }
                pieces.push(Piece::Word(w));
                i += w.len();
                text_start = i;
            }
            None => {
                i += 1;
                while i < bytes.len() && !pattern.is_char_boundary(i) {
                    i += 1;
                }
            }
        }
    }
    if text_start < pattern.len() {
        pieces.push(Piece::Text(&pattern[text_start..]));
    }
    pieces
}

fn is_word_char(c: Option<char>) -> bool {
    c.is_some_and(char::is_alphanumeric)
}

/// A tag value made safe for a name: the refused characters of [`safe_name`], and "/", which would start a folder.
fn safe_value(value: &str) -> String {
    safe_name(&value.replace('/', "_"))
}

/// Replaces the characters Android's file systems (FAT on SD cards) refuse with "_", as Picard does:
/// `\ : * ? " < > |` and control characters. "/" is kept: it separates folders.
pub fn safe_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_control() || matches!(c, '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect()
}

/// One folder or file name, tidied: empty brackets left by a missing value go, spaces are collapsed, and leading
/// dots (a hidden name) and trailing dots and spaces (refused on SD cards) are dropped.
fn tidy(part: &str) -> String {
    let mut s = part.to_string();
    loop {
        let before = s.clone();
        for (open, close) in [('(', ')'), ('[', ']'), ('{', '}')] {
            s = drop_empty(&s, open, close);
        }
        if s == before {
            break;
        }
    }
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    s.trim_start_matches(['.', ' '])
        .trim_end_matches(['.', ' '])
        .to_string()
}

/// Removes every `open` … `close` pair holding only spaces.
fn drop_empty(s: &str, open: char, close: char) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(start) = rest.find(open) {
        let after = &rest[start + open.len_utf8()..];
        let inner_end = after.find(|c: char| c != ' ');
        if let Some(end) = inner_end.filter(|e| after[*e..].starts_with(close)) {
            out.push_str(&rest[..start]);
            rest = &after[end + close.len_utf8()..];
        } else {
            out.push_str(&rest[..start + open.len_utf8()]);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// Cuts a name to `max` bytes on a character boundary, then drops what [`tidy`] would.
fn fit(name: &str, max: usize) -> String {
    if name.len() <= max {
        return name.to_string();
    }
    let mut end = max;
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    name[..end].trim_end_matches(['.', ' ']).to_string()
}
