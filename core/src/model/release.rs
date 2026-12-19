//! Releases, candidates and the tags to write (spec §5.3, §7, §10.3, §10.4).

use serde::{Deserialize, Serialize};

/// A release on MusicBrainz: one version of an album (country, year, label, media).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    /// MusicBrainz release id.
    pub id: String,
    pub release_group_id: String,
    pub title: String,
    pub artist: String,
    pub year: Option<u16>,
    /// The full date when known ("1969-09-26").
    pub date: Option<String>,
    pub country: Option<String>,
    pub label: Option<String>,
    pub catalog_number: Option<String>,
    pub barcode: Option<String>,
    /// "12″ Vinyl", "CD", "3 CD + DVD + 12″".
    pub media: String,
    pub tracks: Vec<Track>,
    /// The Cover Art Archive's front cover, when there is one.
    pub cover_url: Option<String>,
}

/// A track of a release.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    /// MusicBrainz track and recording ids.
    pub id: String,
    pub recording_id: String,
    /// As the release numbers it: "A1", "1-3", "7".
    pub number: String,
    pub title: String,
    pub artist: String,
    pub length_ms: u64,
    pub disc: u32,
}

/// A candidate release with its score out of 100 (§5.3), and the versions it stands for: releases with the same
/// recordings can't be told apart by sound, so they're grouped under the best and the user picks one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Candidate {
    pub release: Release,
    pub score: u8,
    pub versions: Vec<Version>,
}

/// One version of a candidate (Tapping a release opens its versions to pick from).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub release_id: String,
    pub country: Option<String>,
    pub year: Option<u16>,
    pub label: Option<String>,
    pub catalog_number: Option<String>,
    pub barcode: Option<String>,
    pub media: String,
}

/// Scores are out of 100.
pub const MAX_SCORE: u8 = 100;

/// The candidate to use without asking (§5.3): the best, only when "Use the best match automatically" is on, it
/// scores above the best-match level and leads the next by at least the lead. `candidates` may be in any order.
pub fn auto_pick(candidates: &[Candidate], on: bool, level: u8, lead: u8) -> Option<&Candidate> {
    if !on {
        return None;
    }
    let mut sorted: Vec<&Candidate> = candidates.iter().collect();
    sorted.sort_by_key(|c| std::cmp::Reverse(c.score));
    let best = sorted.first()?;
    let next = sorted.get(1).map_or(0, |c| c.score);
    (best.score > level && best.score.saturating_sub(next) >= lead).then_some(*best)
}

/// One field's change on the Tags step: old value → new value (None: empty).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagChange {
    /// "Title", "Artist", "Album", "Track", "Date", "Cover"…
    pub field: String,
    pub old: Option<String>,
    pub new: Option<String>,
}

/// The tags one file will get (§10.4): what changes, the file name it will be written as, and whether it matched.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagSet {
    /// The track's number on the release, or the segment's before a match.
    pub number: String,
    pub title: String,
    pub length_ms: u64,
    /// "07 Here Comes the Sun.mp3".
    pub file_name: String,
    /// Below the match threshold: not tagged from the release unless matched by hand (Match to Track…).
    pub unmatched: bool,
    pub changes: Vec<TagChange>,
    /// Tagged by hand with a new title, artist or album while keeping MusicBrainz IDs of what it was: check them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stale_ids: bool,
    /// Its lyrics from LRCLIB (§5.4); None while Look up lyrics is off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lyrics: Option<LyricsView>,
}

/// Where a track's lyrics stand on the Tags step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LyricsKind {
    /// Not looked up yet (or its title, artist or length changed).
    Looking,
    /// The file has lyrics: they stay.
    Kept,
    /// Found for certain: written.
    Found,
    /// Unsure: the user chooses; nothing is written until then.
    Choose,
    /// Chosen by the user: written.
    Chosen,
    /// The user chose No lyrics.
    NoLyrics,
    Instrumental,
    NotFound,
    /// LRCLIB couldn't be reached: the lookup tries again by itself.
    Unreachable,
}

/// One LRCLIB song as the chooser lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricsChoice {
    pub id: u64,
    pub artist: String,
    pub title: String,
    pub album: Option<String>,
    /// Rounded to the second.
    pub duration_s: u32,
    /// The first two lines.
    pub preview: String,
}

/// A track's lyrics: the state, and the song found (Found) or the songs to choose from (Choose, Chosen, No lyrics).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricsView {
    pub kind: LyricsKind,
    pub songs: Vec<LyricsChoice>,
    /// The song chosen among `songs` (Chosen).
    pub chosen: Option<u64>,
}

/// The Tags step of a job (§10.4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagPreview {
    pub album: String,
    /// "The Beatles · 1969 · GB · 12″ Vinyl".
    pub subtitle: String,
    /// "Music/The Beatles/Abbey Road (1969)/".
    pub folder: String,
    pub cover_url: Option<String>,
    /// The embedded cover's size, in pixels (None: the original).
    pub cover_px: Option<u32>,
    pub tracks: Vec<TagSet>,
    /// Split points still marked "Check split point": Split and Write Tags asks first while any are left.
    pub split_points_to_check: u32,
    /// True for a long file (Split and Write Tags), false for tracks (Write Tags).
    pub splits: bool,
    /// "tagged as copies" or "tagged in place" (Settings), for tracks.
    pub in_place: bool,
}
