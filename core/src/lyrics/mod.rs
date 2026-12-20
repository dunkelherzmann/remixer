//! Plain lyrics from LRCLIB for a finished track that has none (E145; SPECIFICATION.md §5.4, §7; the study in
//! docs/studies/lyrics.md). Off unless Settings turns it on. Only the artist, the title, the album when known and the
//! track's length in seconds leave the device, through the shared [`Net`] queue, which names Remixer, its version and
//! its link and keeps LRCLIB to one request at a time. LRCLIB's answers are text from strangers: they are cleaned to
//! plain lines, capped, and written only as a tag value.
//!
//! [`Lrclib::look_up`] asks `/api/get` for the exact song first (LRCLIB itself allows two seconds either way). When
//! that finds nothing it searches by title and artist. One plausible song within two seconds, or several that hold the
//! same words, is found. Anything less sure is left for the user to choose, and nothing is written until they do.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::net::{self, Net, NetError};

const LRCLIB_URL: &str = "https://lrclib.net";
/// LRCLIB's own tolerance between a song's length and the file's.
pub const DURATION_SLACK_S: f64 = 2.0;
/// LRCLIB takes lengths from 1 to 3600 seconds.
const LONGEST_S: u32 = 3600;
/// The longest lyrics kept; longer text is not a song's words.
pub const MAX_LYRICS_BYTES: usize = 64 * 1024;
/// The most songs offered to choose from.
const MOST_CHOICES: usize = 8;

/// What a track is looked up by: its settled tags and its finished length.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Query {
    pub artist: String,
    pub title: String,
    pub album: Option<String>,
    pub duration_s: u32,
}

/// One song LRCLIB knows, with its words as plain text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Song {
    pub id: u64,
    pub artist: String,
    pub title: String,
    pub album: Option<String>,
    pub duration_s: f64,
    /// Plain lines (timestamps taken out of timed lyrics); empty for an instrumental.
    pub plain: String,
    pub instrumental: bool,
}

impl Song {
    /// The first lines, for choosing between songs.
    pub fn preview(&self, lines: usize) -> String {
        self.plain
            .lines()
            .filter(|l| !l.trim().is_empty())
            .take(lines)
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn fits(&self, duration_s: u32) -> bool {
        (self.duration_s - f64::from(duration_s)).abs() <= DURATION_SLACK_S
    }
}

/// What a lookup came to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Outcome {
    /// One song, sure enough to write.
    Found(Song),
    /// Several songs could be this one, or the only one is a different length: the user chooses (best first).
    Choose(Vec<Song>),
    /// LRCLIB says the song has no words.
    Instrumental,
    /// Nothing matches (or the track has no title, artist or usable length to ask with).
    NotFound,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LyricsError {
    #[error(transparent)]
    Net(#[from] NetError),
    #[error("LRCLIB's answer couldn't be read: {reason}")]
    Unreadable { reason: String },
}

impl LyricsError {
    /// True when the lookup should wait and try again: no network, LRCLIB not answering, a server error (5xx), a
    /// failed connection or an answer that isn't LRCLIB's (a proxy's page). Only a 4xx is LRCLIB's own refusal.
    pub fn retries(&self) -> bool {
        match self {
            LyricsError::Net(NetError::Status { status }) => *status >= 500,
            LyricsError::Net(NetError::Failed { .. }) | LyricsError::Unreadable { .. } => true,
            LyricsError::Net(e) => e.retries(),
        }
    }
}

/// The LRCLIB client.
pub struct Lrclib {
    net: Arc<Net>,
    url: String,
}

impl Lrclib {
    pub fn new(net: Arc<Net>) -> Lrclib {
        Lrclib {
            net,
            url: LRCLIB_URL.to_string(),
        }
    }

    /// Sends lookups to `url` (a test server) instead of LRCLIB.
    pub fn with_url(mut self, url: &str) -> Lrclib {
        self.url = url.trim_end_matches('/').to_string();
        self
    }

    /// Looks the track up: the exact song first, then a search.
    pub fn look_up(&self, q: &Query) -> Result<Outcome, LyricsError> {
        let (artist, title) = (q.artist.trim(), q.title.trim());
        if artist.is_empty() || title.is_empty() || !(1..=LONGEST_S).contains(&q.duration_s) {
            return Ok(Outcome::NotFound);
        }
        let duration = q.duration_s.to_string();
        let album = q.album.as_deref().map(str::trim).filter(|a| !a.is_empty());
        let mut fields = vec![("artist_name", artist), ("track_name", title)];
        if let Some(album) = album {
            fields.push(("album_name", album));
        }
        fields.push(("duration", &duration));
        match self
            .net
            .get(&format!("{}/api/get?{}", self.url, net::query(&fields)))
        {
            Ok(body) => {
                let song = song(read::<Raw>(&body)?);
                if song.instrumental {
                    return Ok(Outcome::Instrumental);
                }
                if song.fits(q.duration_s) && !song.plain.is_empty() {
                    return Ok(Outcome::Found(song));
                }
            }
            Err(NetError::Status { status: 404 }) => {}
            Err(e) => return Err(e.into()),
        }
        let search = [("track_name", title), ("artist_name", artist)];
        let body = self
            .net
            .get(&format!("{}/api/search?{}", self.url, net::query(&search)))?;
        let songs: Vec<Song> = read::<Vec<Raw>>(&body)?.into_iter().map(song).collect();
        Ok(decide(q, songs))
    }
}

impl Query {
    /// What a saved lookup belongs to: a change to the title, artist, album or length asks again.
    pub fn key(&self) -> String {
        format!(
            "{}\u{1f}{}\u{1f}{}\u{1f}{}",
            self.artist.trim(),
            self.title.trim(),
            self.album.as_deref().unwrap_or("").trim(),
            self.duration_s
        )
    }
}

/// One output track's lyrics, saved with its job until it is written (§5.4).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrackLyrics {
    /// The [`Query::key`] it was looked up with; for lyrics the file has, the key it had then.
    pub key: String,
    pub state: LyricsState,
}

/// Where a track's lyrics stand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LyricsState {
    /// The file has lyrics of its own: nothing is asked, and they stay.
    Kept,
    /// LRCLIB knows the song for certain: written with the other tags.
    Found {
        song: Song,
    },
    /// Unsure: the songs it could be, best first. Nothing is written until the user picks one; the list stays, so
    /// the pick can change.
    Choose {
        songs: Vec<Song>,
        /// The song the user chose.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chosen: Option<u64>,
        /// The user chose No lyrics.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        no_lyrics: bool,
    },
    Instrumental,
    NotFound,
}

impl LyricsState {
    /// The words to write, if any.
    pub fn words(&self) -> Option<&str> {
        let song = match self {
            LyricsState::Found { song } => Some(song),
            LyricsState::Choose {
                songs,
                chosen: Some(id),
                no_lyrics: false,
            } => songs.iter().find(|s| s.id == *id),
            _ => None,
        };
        song.map(|s| s.plain.as_str())
            .filter(|t| !t.trim().is_empty())
    }
}

impl From<Outcome> for LyricsState {
    fn from(o: Outcome) -> LyricsState {
        match o {
            Outcome::Found(song) => LyricsState::Found { song },
            Outcome::Choose(songs) => LyricsState::Choose {
                songs,
                chosen: None,
                no_lyrics: false,
            },
            Outcome::Instrumental => LyricsState::Instrumental,
            Outcome::NotFound => LyricsState::NotFound,
        }
    }
}

/// Chooses among the songs a search gave.
fn decide(q: &Query, songs: Vec<Song>) -> Outcome {
    let (artist, title) = (fold(&q.artist), fold(&q.title));
    let plausible: Vec<Song> = songs
        .into_iter()
        .filter(|s| fold(&s.title) == title && fold(&s.artist) == artist)
        .collect();
    let (instrumental, mut worded): (Vec<Song>, Vec<Song>) = plausible
        .into_iter()
        .partition(|s| s.instrumental || s.plain.is_empty());
    if worded.is_empty() {
        let says_instrumental = instrumental
            .iter()
            .any(|s| s.instrumental && s.fits(q.duration_s));
        return if says_instrumental {
            Outcome::Instrumental
        } else {
            Outcome::NotFound
        };
    }
    let wanted = f64::from(q.duration_s);
    worded.sort_by(|a, b| {
        let gap = |s: &Song| (s.duration_s - wanted).abs();
        gap(a).total_cmp(&gap(b)).then(a.id.cmp(&b.id))
    });
    let fitting: Vec<&Song> = worded.iter().filter(|s| s.fits(q.duration_s)).collect();
    // A live take or an instrumental of the same length is a reason to ask, not to guess.
    if instrumental.iter().all(|s| !s.fits(q.duration_s)) {
        if let Some(first) = fitting.first() {
            let one_text = fitting.iter().all(|s| fold(&s.plain) == fold(&first.plain));
            if one_text {
                return Outcome::Found((*first).clone());
            }
        }
    }
    worded.truncate(MOST_CHOICES);
    Outcome::Choose(worded)
}

/// Lower case, letters and digits only: "Here Comes the Sun (Remastered)" ≠ "Here Comes The Sun", "AC/DC" = "ac dc".
fn fold(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Raw {
    id: u64,
    #[serde(default)]
    track_name: Option<String>,
    #[serde(default)]
    artist_name: Option<String>,
    #[serde(default)]
    album_name: Option<String>,
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    instrumental: bool,
    #[serde(default)]
    plain_lyrics: Option<String>,
    #[serde(default)]
    synced_lyrics: Option<String>,
}

fn read<T: serde::de::DeserializeOwned>(body: &[u8]) -> Result<T, LyricsError> {
    serde_json::from_slice(body).map_err(|e| LyricsError::Unreadable {
        reason: e.to_string(),
    })
}

fn song(raw: Raw) -> Song {
    let plain = raw
        .plain_lyrics
        .as_deref()
        .map(clean)
        .filter(|t| !t.is_empty())
        .or_else(|| raw.synced_lyrics.as_deref().map(untimed))
        .unwrap_or_default();
    let line = |s: Option<String>| clean(&s.unwrap_or_default()).replace('\n', " ");
    Song {
        id: raw.id,
        artist: line(raw.artist_name),
        title: line(raw.track_name),
        album: Some(line(raw.album_name)).filter(|a| !a.is_empty()),
        duration_s: raw.duration.unwrap_or(0.0),
        plain: if raw.instrumental {
            String::new()
        } else {
            plain
        },
        instrumental: raw.instrumental,
    }
}

/// Timed (LRC) lyrics as plain lines: each line's `[mm:ss.xx]` marks and the `[ar:…]` header lines go.
pub fn untimed(lrc: &str) -> String {
    let lines: Vec<String> = clean(lrc)
        .lines()
        .filter_map(|line| {
            let mut rest = line.trim_start();
            let mut timed = false;
            while let Some(after) = rest.strip_prefix('[') {
                let (mark, tail) = after.split_once(']')?;
                if !mark.starts_with(|c: char| c.is_ascii_digit()) {
                    return None; // a header such as [ar:The Beatles]
                }
                timed = true;
                rest = tail.trim_start();
            }
            timed.then(|| rest.to_string()).or(Some(line.to_string()))
        })
        .collect();
    lines.join("\n").trim().to_string()
}

/// Plain text: "\r\n" as "\n", no control characters but tabs and line breaks, no direction embeddings,
/// overrides or isolates (U+202A–U+202E, U+2066–U+2069: other players would show a line reversed) and no BOM,
/// trimmed, and nothing past [`MAX_LYRICS_BYTES`] (cut at a line break when one is near). Joiners and
/// left-to-right or right-to-left marks stay: real Persian, Hindi, emoji, Hebrew and Arabic text needs them.
pub fn clean(text: &str) -> String {
    let text: String = text
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .filter(|c| !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}'))
        .collect();
    let mut text = text.trim().to_string();
    if text.len() > MAX_LYRICS_BYTES {
        let mut end = MAX_LYRICS_BYTES;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        let cut = text[..end].rfind('\n').unwrap_or(end);
        text.truncate(cut);
        text = text.trim_end().to_string();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(id: u64, title: &str, duration_s: f64, plain: &str) -> Song {
        Song {
            id,
            artist: "The Beatles".into(),
            title: title.into(),
            album: None,
            duration_s,
            plain: plain.into(),
            instrumental: false,
        }
    }

    fn q(duration_s: u32) -> Query {
        Query {
            artist: "The Beatles".into(),
            title: "Here Comes the Sun".into(),
            album: None,
            duration_s,
        }
    }

    #[test]
    fn timed_lyrics_lose_their_marks_and_headers() {
        let lrc = "[ar:The Beatles]\n[ti:Here Comes the Sun]\n[00:01.00]Here comes the sun\n[00:05.20][01:10.00]Doo-n-doo-doo\n\n[00:09.00]Little darling";
        assert_eq!(
            untimed(lrc),
            "Here comes the sun\nDoo-n-doo-doo\n\nLittle darling"
        );
    }

    #[test]
    fn control_characters_go_and_long_text_stops_at_a_line() {
        assert_eq!(clean("a\u{0}b\r\nc\u{1b}[31m\t"), "ab\nc[31m");
        let long = "la la la\n".repeat(MAX_LYRICS_BYTES / 9 + 10);
        let kept = clean(&long);
        assert!(kept.len() <= MAX_LYRICS_BYTES);
        assert!(kept.ends_with("la la la"));
    }

    #[test]
    fn direction_overrides_go_and_joiners_stay() {
        // An override (U+202E) would show the rest of a line reversed in other players; a BOM is noise mid-text.
        assert_eq!(
            clean("\u{feff}la \u{202e}la\u{202c} \u{2067}x\u{2069}"),
            "la la x"
        );
        for c in '\u{202a}'..='\u{202e}' {
            assert_eq!(clean(&format!("a{c}b")), "ab");
        }
        // Joiners and marks are part of real text: Persian and Hindi words, emoji, Hebrew and Arabic lines.
        let kept = "\u{645}\u{6cc}\u{200c}\u{62e}\u{648}\u{627}\u{647}\u{645} \u{1f469}\u{200d}\u{1f467} \u{5e9}\u{200f}!";
        assert_eq!(clean(kept), kept);
    }

    #[test]
    fn titles_match_by_letters_and_digits_only() {
        assert_eq!(fold("AC/DC"), fold("ac dc"));
        assert_ne!(
            fold("Here Comes the Sun (Live)"),
            fold("Here Comes the Sun")
        );
    }

    #[test]
    fn one_fitting_song_is_found_and_a_shifted_one_is_offered() {
        let words = "Here comes the sun";
        assert_eq!(
            decide(&q(185), vec![s(1, "Here Comes the Sun", 186.0, words)]),
            Outcome::Found(s(1, "Here Comes the Sun", 186.0, words))
        );
        // Three seconds out (a cut that starts early): offered, never written by itself.
        assert_eq!(
            decide(&q(185), vec![s(1, "Here Comes the Sun", 188.5, words)]),
            Outcome::Choose(vec![s(1, "Here Comes the Sun", 188.5, words)])
        );
    }

    #[test]
    fn editions_that_disagree_are_offered_closest_first() {
        let studio = s(1, "Here Comes the Sun", 185.0, "Here comes the sun");
        let other = s(
            2,
            "Here comes the sun",
            186.0,
            "Here comes the sun, live in 1971",
        );
        let far = s(3, "Here Comes the Sun", 240.0, "Here comes the sun");
        let Outcome::Choose(songs) =
            decide(&q(186), vec![far.clone(), studio.clone(), other.clone()])
        else {
            panic!("should ask");
        };
        assert_eq!(songs, vec![other, studio, far]);
    }

    #[test]
    fn editions_with_the_same_words_are_one_song() {
        let a = s(
            1,
            "Here Comes the Sun",
            185.0,
            "Here comes the sun\nLittle darling",
        );
        let b = s(
            2,
            "Here Comes the Sun",
            186.0,
            "Here Comes The Sun\nlittle darling!",
        );
        assert_eq!(decide(&q(185), vec![b, a.clone()]), Outcome::Found(a));
    }

    #[test]
    fn other_songs_and_instrumentals() {
        assert_eq!(
            decide(
                &q(185),
                vec![s(1, "Something", 185.0, "Something in the way")]
            ),
            Outcome::NotFound
        );
        let mut inst = s(2, "Here Comes the Sun", 185.0, "");
        inst.instrumental = true;
        assert_eq!(decide(&q(185), vec![inst.clone()]), Outcome::Instrumental);
        // An instrumental of the same length beside a sung one: ask.
        let sung = s(3, "Here Comes the Sun", 185.0, "Here comes the sun");
        assert_eq!(
            decide(&q(185), vec![inst, sung.clone()]),
            Outcome::Choose(vec![sung])
        );
    }
}
