//! Reading one name, a file's, a folder's or a tag's (spec §2): split on the common separators and brackets, cleaned
//! of noise words, with the year, media and side taken out.

use crate::model::MediaHint;

/// What one name holds once read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Name {
    /// The pieces left, in order ("Pink Floyd", "The Wall").
    pub texts: Vec<String>,
    /// How many pieces came before a piece that was only a track number ("Artist - Album - 01 - Title"): 2 there.
    pub numbered_after: Option<usize>,
    pub year: Option<u16>,
    pub media: Option<MediaHint>,
    /// "A" for a vinyl side, "Disc 2" for a disc.
    pub side: Option<String>,
    /// A file name's second of two pieces read as the album though it also reads as a year or a disc
    /// ("Taylor Swift - 1989", but "The Wall - 1979" reads the same way): guesses from it are less sure.
    pub ambiguous: bool,
}

/// The pieces a name is split into, before they're told apart.
const SEPARATOR: char = '\u{1F}';

/// Reads a name. `is_file` drops a file extension (".mp3") first; folder names keep their dots ("Vol. 2").
pub(crate) fn parse(raw: &str, is_file: bool) -> Name {
    let mut name = Name::default();
    let mut s = raw.trim().to_string();
    if is_file {
        s = strip_extension(&s).to_string();
    }
    if !s.contains(' ') && s.contains('_') {
        // "Pink_Floyd-The_Wall": underscores stand for spaces, so a bare hyphen separates.
        s = s.replace('_', " ");
        if !s.contains(" - ") {
            s = s.replace('-', " - ");
        }
    } else {
        s = s.replace('_', " - ");
    }
    for sep in [" - ", " | ", " ~ ", " · ", "–", "—", "|"] {
        s = s.replace(sep, &SEPARATOR.to_string());
    }

    let mut segments: Vec<String> = vec![String::new()];
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if closing(c).is_some() {
            let end = matching(&chars, i);
            let content: String = chars[i + 1..end.min(chars.len())].iter().collect();
            let content = content.replace(SEPARATOR, " ");
            let left = consume(&content, &mut name, false);
            let current = segments.last_mut().expect("never empty");
            if let Some(year) = as_year(&left) {
                name.year.get_or_insert(year);
            } else if current.trim().is_empty() && !left.is_empty() {
                // A bracket that opens a piece is part of it: "(What's the Story) Morning Glory?".
                current.push_str(&left);
                current.push(' ');
            }
            i = end + 1;
            continue;
        }
        if c == SEPARATOR {
            segments.push(String::new());
        } else {
            segments.last_mut().expect("never empty").push(c);
        }
        i += 1;
    }

    let mut left: Vec<String> = Vec::new();
    let mut first = true;
    let pieces: Vec<&String> = segments.iter().filter(|s| !s.trim().is_empty()).collect();
    for segment in &segments {
        // In a file name the second of two pieces is the album even when it reads like a disc ("Pet Shop Boys -
        // Disco 2"); a folder's "The Wall - Disc 2" is a disc.
        let album_named_like_a_disc = is_file
            && pieces.len() == 2
            && std::ptr::eq(pieces[1], segment)
            && is_disc_word(segment);
        if album_named_like_a_disc {
            name.ambiguous = true;
            left.push(segment.trim().to_string());
            continue;
        }
        let text = consume(segment, &mut name, first);
        if text.is_empty() {
            continue;
        }
        first = false;
        left.push(text);
    }
    let count = left.len();
    for (i, text) in left.into_iter().enumerate() {
        // In a file name ("Artist - Album") the second of two pieces is the album even when it reads like a year
        // ("Taylor Swift - 1989"); a folder's "The Dark Side of the Moon - 1973" gives the year.
        let album_named_like_a_year = is_file && count == 2 && i == 1;
        let year = as_year(&text);
        if year.is_some() && album_named_like_a_year {
            name.ambiguous = true;
            name.texts.push(text);
        } else if let Some(year) = year {
            name.year.get_or_insert(year);
        } else if is_track_number(&text, i + 1 == count && count > 1) {
            if i > 0 && name.numbered_after.is_none() {
                name.numbered_after = Some(name.texts.len());
            }
        } else {
            name.texts.push(text);
        }
    }
    name
}

/// "song.mp3" → "song"; a name without an extension stays as it is.
fn strip_extension(s: &str) -> &str {
    match s.rfind('.') {
        Some(dot) if dot > 0 => {
            let ext = &s[dot + 1..];
            if (1..=5).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric()) {
                &s[..dot]
            } else {
                s
            }
        }
        _ => s,
    }
}

fn closing(c: char) -> Option<char> {
    match c {
        '(' => Some(')'),
        '[' => Some(']'),
        '{' => Some('}'),
        _ => None,
    }
}

/// Where the bracket opened at `open` closes (nested brackets included); the end of the name when it never does.
fn matching(chars: &[char], open: usize) -> usize {
    let mut depth = 0;
    for (i, &c) in chars.iter().enumerate().skip(open) {
        if closing(c).is_some() {
            depth += 1;
        } else if matches!(c, ')' | ']' | '}') {
            depth -= 1;
            if depth == 0 {
                return i;
            }
        }
    }
    chars.len()
}

/// A year on its own: "1979".
fn as_year(text: &str) -> Option<u16> {
    let t = text.trim();
    if t.len() == 4 && t.chars().all(|c| c.is_ascii_digit()) {
        let y: u16 = t.parse().ok()?;
        return (1900..=2099).contains(&y).then_some(y);
    }
    None
}

/// A piece that is only a track number ("01"). The last of several pieces is a title unless it has a leading zero:
/// "Adele - 21" is an album.
fn is_track_number(text: &str, last: bool) -> bool {
    let t = text.trim_end_matches(['.', ')']);
    !t.is_empty()
        && t.len() <= 3
        && t.chars().all(|c| c.is_ascii_digit())
        && (!last || t.starts_with('0'))
}

/// Phrases dropped wherever they are.
const NOISE: &[&[&str]] = &[
    &["full", "album"],
    &["full", "length", "album"],
    &["full-length", "album"],
    &["complete", "album"],
    &["entire", "album"],
    &["whole", "album"],
    &["full", "ep"],
    &["album", "completo"],
    &["álbum", "completo"],
    &["disco", "completo"],
    &["deluxe", "edition"],
    &["deluxe", "version"],
    &["deluxe"],
    &["expanded", "edition"],
    &["special", "edition"],
    &["anniversary", "edition"],
    &["bonus", "track", "version"],
    &["with", "bonus", "tracks"],
    &["official", "audio"],
    &["official", "music", "video"],
    &["official", "video"],
    &["audio", "oficial"],
    &["video", "oficial"],
    &["lyric", "video"],
    &["with", "lyrics"],
    &["lyrics"],
    &["high", "quality"],
    &["best", "quality"],
    &["hq"],
    &["hd"],
    &["hi-res"],
    &["hi", "res"],
    &["lossless"],
    &["free", "download"],
    &["mp3"],
    &["flac"],
    &["wav"],
    &["m4a"],
    &["aac"],
];

/// Words that mean "a later remaster": dropped with the remaster's year next to them ("2011 Remaster").
const REMASTER: &[&str] = &[
    "remaster",
    "remastered",
    "remasterizado",
    "remasterizada",
    "remasterised",
    "remasterized",
    "reissue",
    "reedición",
    "reedicion",
];

/// Phrases that tell the media, wherever they are.
const MEDIA: &[(&[&str], MediaHint)] = &[
    (&["vinyl", "rip"], MediaHint::Vinyl),
    (&["vinyl-rip"], MediaHint::Vinyl),
    (&["vinylrip"], MediaHint::Vinyl),
    (&["vinyl", "lp"], MediaHint::Vinyl),
    (&["lp", "rip"], MediaHint::Vinyl),
    (&["full", "lp"], MediaHint::Vinyl),
    (&["lp"], MediaHint::Vinyl),
    (&["12\""], MediaHint::Vinyl),
    (&["12", "inch"], MediaHint::Vinyl),
    (&["12inch"], MediaHint::Vinyl),
    (&["7\""], MediaHint::Vinyl),
    (&["33", "rpm"], MediaHint::Vinyl),
    (&["33rpm"], MediaHint::Vinyl),
    (&["45", "rpm"], MediaHint::Vinyl),
    (&["45rpm"], MediaHint::Vinyl),
    (&["needle", "drop"], MediaHint::Vinyl),
    (&["needledrop"], MediaHint::Vinyl),
    (&["cd", "rip"], MediaHint::Cd),
    (&["cdrip"], MediaHint::Cd),
    (&["cd-rip"], MediaHint::Cd),
    (&["tape", "rip"], MediaHint::Cassette),
    (&["cassette", "rip"], MediaHint::Cassette),
    (&["web", "rip"], MediaHint::Digital),
    (&["webrip"], MediaHint::Digital),
    (&["web-dl"], MediaHint::Digital),
    (&["digital", "release"], MediaHint::Digital),
    (&["digital", "album"], MediaHint::Digital),
];

/// Words that tell the media only when they are the whole piece ("[Vinyl]"), since titles use them too
/// ("Digital Love").
const MEDIA_ALONE: &[(&str, MediaHint)] = &[
    ("vinyl", MediaHint::Vinyl),
    ("vinilo", MediaHint::Vinyl),
    ("vinil", MediaHint::Vinyl),
    ("cd", MediaHint::Cd),
    ("cassette", MediaHint::Cassette),
    ("casete", MediaHint::Cassette),
    ("tape", MediaHint::Cassette),
    ("digital", MediaHint::Digital),
    ("web", MediaHint::Digital),
];

/// A word as it's compared: lower case, without the punctuation around it.
fn norm(word: &str) -> String {
    word.trim_matches(|c: char| matches!(c, ',' | ';' | ':' | '!' | '?' | '*' | '.' | '#'))
        .to_lowercase()
}

/// Takes out of `text` what `name` keeps apart (year, media, side, noise) and returns what's left. `first` is the
/// name's first piece, where a leading track number is dropped ("01 Side A", "A1 Speak to Me").
fn consume(text: &str, name: &mut Name, first: bool) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let low: Vec<String> = words.iter().map(|w| norm(w)).collect();
    if words.len() == 1 {
        if let Some((_, media)) = MEDIA_ALONE.iter().find(|(w, _)| *w == low[0]) {
            name.media.get_or_insert(*media);
            return String::new();
        }
    }
    let mut kept: Vec<&str> = Vec::new();
    let mut i = 0;
    'words: while i < words.len() {
        let next = low.get(i + 1).map(String::as_str);
        // Side A, Lado B, Side 2.
        if matches!(low[i].as_str(), "side" | "lado" | "cara") {
            if let Some(side) = next.and_then(side_letter) {
                name.side.get_or_insert(side);
                name.media.get_or_insert(MediaHint::Vinyl);
                i += 2;
                continue;
            }
        }
        // CD 2, Disc 1, CD2, Disco 3.
        if let Some((n, words_used, is_cd)) = disc(&low[i], next) {
            name.side.get_or_insert(format!("Disc {n}"));
            if is_cd {
                name.media.get_or_insert(MediaHint::Cd);
            }
            i += words_used;
            continue;
        }
        // Track 01, Pista 3.
        if matches!(low[i].as_str(), "track" | "pista" | "tema")
            && next.is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        {
            i += 2;
            continue;
        }
        // 2011 Remaster, Remastered 2009.
        if as_year(&low[i]).is_some() && next.is_some_and(|n| REMASTER.contains(&n)) {
            i += 2;
            continue;
        }
        if REMASTER.contains(&low[i].as_str()) {
            i += if next.and_then(as_year).is_some() {
                2
            } else {
                1
            };
            continue;
        }
        for (phrase, media) in MEDIA {
            if starts_with(&low[i..], phrase) {
                name.media.get_or_insert(*media);
                i += phrase.len();
                continue 'words;
            }
        }
        if let Some(lp) = low[i].strip_suffix("lp") {
            // 2LP, 3LP.
            if !lp.is_empty() && lp.chars().all(|c| c.is_ascii_digit()) {
                name.media.get_or_insert(MediaHint::Vinyl);
                i += 1;
                continue;
            }
        }
        for phrase in NOISE {
            if starts_with(&low[i..], phrase) {
                i += phrase.len();
                continue 'words;
            }
        }
        if is_bitrate(&low[i]) || is_resolution(&low[i]) {
            i += 1;
            continue;
        }
        if next == Some("kbps") && low[i].chars().all(|c| c.is_ascii_digit()) {
            i += 2;
            continue;
        }
        kept.push(words[i]);
        i += 1;
    }
    if first && kept.len() > 1 {
        let lead = kept[0].trim_end_matches(['.', ')']);
        let numbered = lead.len() < kept[0].len() || lead.starts_with('0');
        if numbered
            && !lead.is_empty()
            && lead.len() <= 3
            && lead.chars().all(|c| c.is_ascii_digit())
        {
            kept.remove(0);
        } else if let Some(side) = vinyl_track(lead) {
            name.side.get_or_insert(side);
            name.media.get_or_insert(MediaHint::Vinyl);
            kept.remove(0);
        }
    }
    kept.join(" ")
        .trim_matches(|c: char| c.is_whitespace() || matches!(c, '-' | ',' | '.' | ':' | ';' | '+'))
        .to_string()
}

fn starts_with(words: &[String], phrase: &[&str]) -> bool {
    words.len() >= phrase.len() && words.iter().zip(phrase).all(|(w, p)| w == p)
}

/// "a" → "A", "2" → "B".
fn side_letter(word: &str) -> Option<String> {
    let mut chars = word.chars();
    let c = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    match c {
        'a'..='h' => Some(c.to_ascii_uppercase().to_string()),
        '1'..='8' => Some(((b'A' + (c as u8 - b'1')) as char).to_string()),
        _ => None,
    }
}

/// "A1", "B3." at the start of a vinyl rip's track name: side A, B.
fn vinyl_track(word: &str) -> Option<String> {
    let mut chars = word.chars();
    let letter = chars.next()?;
    let digits: String = chars.collect();
    let ok = matches!(letter, 'A'..='H' | 'a'..='h')
        && (1..=2).contains(&digits.len())
        && digits.chars().all(|c| c.is_ascii_digit());
    ok.then(|| letter.to_ascii_uppercase().to_string())
}

/// A disc number: ("cd", "2") or "cd2". Returns the number, how many words it used and whether it says CD.
fn disc(word: &str, next: Option<&str>) -> Option<(u32, usize, bool)> {
    for prefix in ["cd", "disc", "disk", "disco"] {
        if let Some(rest) = word.strip_prefix(prefix) {
            let is_cd = prefix == "cd";
            if rest.is_empty() {
                if let Some(n) = next
                    .and_then(|n| n.parse::<u32>().ok())
                    .filter(|n| (1..100).contains(n))
                {
                    return Some((n, 2, is_cd));
                }
            } else if rest.len() <= 2 && rest.chars().all(|c| c.is_ascii_digit()) {
                let n: u32 = rest.parse().ok()?;
                return (n >= 1).then_some((n, 1, is_cd));
            }
        }
    }
    None
}

/// A piece that is only "Disc 2", "Disco 2" or "Disk 2" (not "CD 2", which no album is called).
fn is_disc_word(piece: &str) -> bool {
    let low: Vec<String> = piece.split_whitespace().map(norm).collect();
    match low.as_slice() {
        [w] => disc(w, None).is_some_and(|(_, _, is_cd)| !is_cd),
        [w, n] => disc(w, Some(n)).is_some_and(|(_, used, is_cd)| used == 2 && !is_cd),
        _ => false,
    }
}

/// "320kbps", "320k", "192kbps".
fn is_bitrate(word: &str) -> bool {
    let digits = word
        .strip_suffix("kbps")
        .or_else(|| word.strip_suffix("kb/s"))
        .or_else(|| word.strip_suffix('k'));
    digits.is_some_and(|d| (2..=4).contains(&d.len()) && d.chars().all(|c| c.is_ascii_digit()))
}

/// "720p", "1080p".
fn is_resolution(word: &str) -> bool {
    word.strip_suffix('p')
        .is_some_and(|d| (3..=4).contains(&d.len()) && d.chars().all(|c| c.is_ascii_digit()))
}
