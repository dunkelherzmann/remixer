//! Searching MusicBrainz by hand (docs/studies/manual-tagging.md, "Search explicitly"; build order step 3). Only what
//! the user submits is sent, through the shared queue (one request a second to MusicBrainz, the network settings
//! followed); no fingerprint and no AcoustID key are needed.
//!
//! The route follows the first filled field of [`Query`]: a pasted release link or ID goes straight to that edition;
//! a barcode finds the editions printed with it (leading zeroes kept); a song title finds recordings and the editions
//! carrying each; otherwise artist and album list editions (artist alone lists that artist's).
//!
//! [`Searches`] makes earlier work obsolete: each search takes a [`Ticket`], and a newer search or a hand edit of the
//! draft ([`Searches::hand_edit`]) turns older tickets stale. A stale ticket sends nothing more and its answer is
//! dropped as [`MusicBrainzError::Superseded`], so a late reply never overwrites what the user typed.

use std::sync::atomic::{AtomicU64, Ordering};

use serde::Deserialize;

use super::{
    check_id, credited, non_empty, parse, phrase, url_encode, year, MusicBrainz, MusicBrainzError,
    RawCredit, RawReleaseGroup, RawReleaseList, Release,
};

/// How many matches a page holds.
pub const PAGE_SIZE: u32 = 25;

/// What the user typed in the search form. Blank fields are left out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    pub artist: String,
    pub album: String,
    /// A song title: finds recordings, then the editions carrying them.
    pub song: String,
    pub barcode: String,
    /// A MusicBrainz release link ("https://musicbrainz.org/release/<id>") or a bare release ID.
    pub link: String,
}

/// A page of matches. `total` counts every match MusicBrainz has, so the next page starts at `offset + PAGE_SIZE`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Page {
    pub editions: Vec<Edition>,
    /// Filled only by a song search; `editions` is empty then.
    pub songs: Vec<Song>,
    pub total: u32,
    pub offset: u32,
}

/// One edition (a MusicBrainz release) as a results row: the facts that tell editions apart.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Edition {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub year: Option<u16>,
    pub date: Option<String>,
    pub country: Option<String>,
    /// The media as MusicBrainz shows them: "CD", "2×12\" Vinyl", "CD + DVD-Video".
    pub format: Option<String>,
    /// Labels, joined by " / ".
    pub label: Option<String>,
    /// Catalogue numbers, joined by " / ".
    pub catalog_number: Option<String>,
    pub barcode: Option<String>,
    pub discs: u32,
    pub tracks: u32,
    /// "Official", "Bootleg"…
    pub status: Option<String>,
    /// "Album", "Single"…
    pub kind: Option<String>,
    pub release_group_id: String,
    pub score: Option<u8>,
}

/// A recording a song search found, with the editions that carry it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Song {
    pub recording_id: String,
    pub title: String,
    pub artist: String,
    pub length_ms: Option<u64>,
    pub score: Option<u8>,
    pub appearances: Vec<Appearance>,
}

/// Where a recording sits on one edition.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Appearance {
    pub release_id: String,
    pub release_title: String,
    pub year: Option<u16>,
    pub country: Option<String>,
    pub format: Option<String>,
    /// The disc, 1 for the first.
    pub disc: u32,
    pub discs: u32,
    /// The track's place on its disc, 1 for the first.
    pub track: u32,
    /// As the edition prints it: "A1", "7".
    pub number: String,
    pub tracks_on_disc: u32,
    pub track_id: String,
    /// The title as this edition prints it.
    pub title: String,
    pub length_ms: Option<u64>,
    pub kind: Option<String>,
}

/// Hands out search tickets; a newer search or a hand edit makes the older ones stale.
#[derive(Debug, Default)]
pub struct Searches {
    current: AtomicU64,
}

/// One search's claim to have its answer used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket(u64);

impl Searches {
    pub fn new() -> Searches {
        Searches::default()
    }

    /// A ticket for a new search; every earlier one goes stale.
    pub fn begin(&self) -> Ticket {
        Ticket(self.current.fetch_add(1, Ordering::SeqCst) + 1)
    }

    /// The user changed the draft by hand: answers still on their way are dropped.
    pub fn hand_edit(&self) {
        self.current.fetch_add(1, Ordering::SeqCst);
    }

    /// The ticket is still the newest.
    pub fn is_current(&self, ticket: Ticket) -> bool {
        self.current.load(Ordering::SeqCst) == ticket.0
    }

    /// `Ok` while the ticket is current, [`MusicBrainzError::Superseded`] once it isn't.
    pub fn check(&self, ticket: Ticket) -> Result<(), MusicBrainzError> {
        if self.is_current(ticket) {
            Ok(())
        } else {
            Err(MusicBrainzError::Superseded)
        }
    }
}

impl MusicBrainz {
    /// A page of matches for `query`, starting at `offset`. Nothing is sent once `ticket` is stale, and an answer
    /// arriving after it went stale is dropped. A link or ID gives the one edition, with its tracks in
    /// [`MusicBrainz::edition`]. An empty query sends nothing and finds nothing.
    pub fn search_page(
        &self,
        query: &Query,
        offset: u32,
        searches: &Searches,
        ticket: Ticket,
    ) -> Result<Page, MusicBrainzError> {
        searches.check(ticket)?;
        let filled = |s: &str| Some(s.trim()).filter(|s| !s.is_empty()).map(str::to_string);
        let page = if let Some(link) = filled(&query.link) {
            let id = release_id(&link)?;
            let release = self.release(&id)?;
            Page {
                editions: vec![edition(&release)],
                songs: Vec::new(),
                total: 1,
                offset: 0,
            }
        } else if let Some(barcode) = filled(&query.barcode) {
            let digits = barcode_digits(&barcode)?;
            self.release_page(&format!("barcode:\"{digits}\""), offset)?
        } else if let Some(song) = filled(&query.song) {
            let mut terms = vec![format!("recording:\"{}\"", phrase(&song))];
            if let Some(artist) = filled(&query.artist) {
                terms.push(format!("artist:\"{}\"", phrase(&artist)));
            }
            if let Some(album) = filled(&query.album) {
                terms.push(format!("release:\"{}\"", phrase(&album)));
            }
            self.song_page(&terms.join(" AND "), offset)?
        } else {
            let mut terms = Vec::new();
            if let Some(album) = filled(&query.album) {
                terms.push(format!("release:\"{}\"", phrase(&album)));
            }
            if let Some(artist) = filled(&query.artist) {
                terms.push(format!("artist:\"{}\"", phrase(&artist)));
            }
            if terms.is_empty() {
                return Ok(Page::default());
            }
            self.release_page(&terms.join(" AND "), offset)?
        };
        searches.check(ticket)?;
        Ok(page)
    }

    /// The edition the user selected, with its discs and tracks (kept in the cache, as [`MusicBrainz::release`]).
    pub fn edition(
        &self,
        id: &str,
        searches: &Searches,
        ticket: Ticket,
    ) -> Result<Release, MusicBrainzError> {
        searches.check(ticket)?;
        let release = self.release(id)?;
        searches.check(ticket)?;
        Ok(release)
    }

    fn release_page(&self, query: &str, offset: u32) -> Result<Page, MusicBrainzError> {
        let url = format!(
            "{}/release?query={}&limit={PAGE_SIZE}&offset={offset}&fmt=json",
            self.musicbrainz_url,
            url_encode(query)
        );
        let raw: RawReleaseList = parse(&self.net.get(&url)?)?;
        Ok(Page {
            total: raw.count,
            offset,
            editions: raw
                .releases
                .into_iter()
                .map(|r| edition(&r.into_release()))
                .collect(),
            songs: Vec::new(),
        })
    }

    fn song_page(&self, query: &str, offset: u32) -> Result<Page, MusicBrainzError> {
        let url = format!(
            "{}/recording?query={}&limit={PAGE_SIZE}&offset={offset}&fmt=json",
            self.musicbrainz_url,
            url_encode(query)
        );
        let raw: RawRecordingList = parse(&self.net.get(&url)?)?;
        Ok(Page {
            total: raw.count,
            offset,
            editions: Vec::new(),
            songs: raw
                .recordings
                .into_iter()
                .map(RawRecording::into_song)
                .collect(),
        })
    }
}

/// The release ID in a MusicBrainz release link ("https://musicbrainz.org/release/<id>/...", any MusicBrainz host,
/// with or without the scheme) or a bare ID.
pub fn release_id(text: &str) -> Result<String, MusicBrainzError> {
    let text = text.trim();
    let bad = || MusicBrainzError::BadLink { text: text.into() };
    if check_id(text).is_ok() {
        return Ok(text.to_ascii_lowercase());
    }
    let rest = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"))
        .unwrap_or(text);
    let (host, path) = rest.split_once('/').ok_or_else(bad)?;
    let host = host.to_ascii_lowercase();
    if host != "musicbrainz.org" && !host.ends_with(".musicbrainz.org") {
        return Err(bad());
    }
    let path = path.split(['?', '#']).next().unwrap_or("");
    let mut parts = path.split('/');
    match (parts.next(), parts.next()) {
        (Some("release"), Some(id)) if check_id(id).is_ok() => Ok(id.to_ascii_lowercase()),
        _ => Err(bad()),
    }
}

/// A barcode's digits, leading zeroes kept; spaces and dashes are dropped.
pub fn barcode_digits(text: &str) -> Result<String, MusicBrainzError> {
    let digits: String = text.chars().filter(|c| !matches!(c, ' ' | '-')).collect();
    if digits.is_empty() || digits.len() > 20 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(MusicBrainzError::BadBarcode { text: text.into() });
    }
    Ok(digits)
}

/// A release as a results row.
pub fn edition(r: &Release) -> Edition {
    let joined = |items: Vec<&str>| {
        let mut seen: Vec<&str> = Vec::new();
        for i in items {
            if !seen.contains(&i) {
                seen.push(i);
            }
        }
        Some(seen.join(" / ")).filter(|s| !s.is_empty())
    };
    Edition {
        id: r.id.clone(),
        title: r.title.clone(),
        artist: r.artist.clone(),
        year: r.year,
        date: r.date.clone(),
        country: r.country.clone(),
        format: formats(r.media.iter().map(|m| m.format.as_deref())),
        label: joined(r.labels.iter().filter_map(|l| l.name.as_deref()).collect()),
        catalog_number: joined(
            r.labels
                .iter()
                .filter_map(|l| l.catalog_number.as_deref())
                .collect(),
        ),
        barcode: r.barcode.clone(),
        discs: r.media.len() as u32,
        tracks: r.media.iter().map(|m| m.track_count).sum(),
        status: r.status.clone(),
        kind: r.release_group.kind.clone(),
        release_group_id: r.release_group.id.clone(),
        score: r.score,
    }
}

/// Media formats as MusicBrainz writes them: runs of the same format counted ("2×CD"), different ones joined by
/// " + "; an unknown format reads "(unknown)" when others are known, and `None` when none is.
fn formats<'a>(media: impl Iterator<Item = Option<&'a str>>) -> Option<String> {
    let mut runs: Vec<(Option<&str>, u32)> = Vec::new();
    for f in media {
        match runs.last_mut() {
            Some((last, n)) if *last == f => *n += 1,
            _ => runs.push((f, 1)),
        }
    }
    if runs.iter().all(|(f, _)| f.is_none()) {
        return None;
    }
    Some(
        runs.iter()
            .map(|(f, n)| {
                let f = f.unwrap_or("(unknown)");
                if *n > 1 {
                    format!("{n}×{f}")
                } else {
                    f.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join(" + "),
    )
}

#[derive(Deserialize)]
struct RawRecordingList {
    #[serde(default)]
    count: u32,
    #[serde(default)]
    recordings: Vec<RawRecording>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct RawRecording {
    id: String,
    #[serde(default)]
    title: String,
    length: Option<u64>,
    score: Option<u8>,
    #[serde(default)]
    artist_credit: Vec<RawCredit>,
    #[serde(default)]
    releases: Vec<RawAppearance>,
}

/// A release in a recording search: only the medium holding the recording, with that one track.
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct RawAppearance {
    id: String,
    #[serde(default)]
    title: String,
    date: Option<String>,
    country: Option<String>,
    release_group: Option<RawReleaseGroup>,
    /// Every track on the edition, all discs together.
    #[serde(default)]
    track_count: u32,
    #[serde(default)]
    media: Vec<RawAppearanceMedium>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct RawAppearanceMedium {
    #[serde(default)]
    position: u32,
    format: Option<String>,
    #[serde(default)]
    track_count: u32,
    /// The tracks before this page of the medium: the recording's track is at `track_offset + 1`.
    #[serde(default)]
    track_offset: u32,
    #[serde(default)]
    track: Vec<RawAppearanceTrack>,
}

#[derive(Deserialize)]
struct RawAppearanceTrack {
    id: String,
    #[serde(default)]
    number: String,
    #[serde(default)]
    title: String,
    length: Option<u64>,
}

impl RawRecording {
    fn into_song(self) -> Song {
        let mut appearances = Vec::new();
        for r in self.releases {
            let kind = r
                .release_group
                .as_ref()
                .and_then(|g| g.primary_type.clone());
            let date = non_empty(r.date);
            for m in &r.media {
                for (i, t) in m.track.iter().enumerate() {
                    appearances.push(Appearance {
                        release_id: r.id.clone(),
                        release_title: r.title.clone(),
                        year: year(date.as_deref()),
                        country: non_empty(r.country.clone()),
                        format: non_empty(m.format.clone()),
                        disc: m.position,
                        discs: 0,
                        track: m.track_offset + i as u32 + 1,
                        number: t.number.clone(),
                        tracks_on_disc: m.track_count,
                        track_id: t.id.clone(),
                        title: t.title.clone(),
                        length_ms: t.length.or(self.length),
                        kind: kind.clone(),
                    });
                }
            }
            // A recording search doesn't list the other discs; a one-disc edition holds all its tracks on that disc.
            let on_one_disc =
                r.track_count > 0 && r.media.len() == 1 && r.media[0].track_count == r.track_count;
            for a in appearances.iter_mut().filter(|a| a.release_id == r.id) {
                a.discs = if on_one_disc { 1 } else { 0 };
            }
        }
        Song {
            recording_id: self.id,
            title: self.title,
            artist: credited(&self.artist_credit),
            length_ms: self.length,
            score: self.score,
            appearances,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "49f17519-45ae-4ad9-bc7a-28afd7e97141";

    #[test]
    fn a_release_link_or_bare_id_gives_the_id_and_anything_else_is_refused() {
        for ok in [
            ID.to_string(),
            ID.to_uppercase(),
            format!("https://musicbrainz.org/release/{ID}"),
            format!("  http://beta.musicbrainz.org/release/{ID}/discids?x=1#top "),
            format!("musicbrainz.org/release/{ID}"),
            format!("https://MusicBrainz.org/release/{ID}?tab=cover"),
        ] {
            assert_eq!(release_id(&ok).unwrap(), ID, "{ok}");
        }
        for bad in [
            String::new(),
            format!("https://musicbrainz.org/release-group/{ID}"),
            format!("https://musicbrainz.org/recording/{ID}"),
            format!("https://evilmusicbrainz.org/release/{ID}"),
            format!("https://musicbrainz.org.evil.com/release/{ID}"),
            "https://musicbrainz.org/release/../../x".to_string(),
            format!("https://musicbrainz.org/release/{ID}x"),
        ] {
            assert!(
                matches!(release_id(&bad), Err(MusicBrainzError::BadLink { .. })),
                "{bad}"
            );
        }
    }

    #[test]
    fn a_barcode_keeps_its_leading_zeroes_and_only_digits_pass() {
        assert_eq!(barcode_digits("093624969556").unwrap(), "093624969556");
        assert_eq!(barcode_digits("0 93624-96955 6").unwrap(), "093624969556");
        assert_eq!(barcode_digits("00602547866967").unwrap(), "00602547866967");
        for bad in ["", " - ", "09362x", "0936\"", "123456789012345678901"] {
            assert!(
                matches!(
                    barcode_digits(bad),
                    Err(MusicBrainzError::BadBarcode { .. })
                ),
                "{bad}"
            );
        }
    }

    #[test]
    fn formats_count_runs_and_join_different_media() {
        let f = |v: &[Option<&str>]| formats(v.iter().copied());
        assert_eq!(f(&[Some("CD")]).as_deref(), Some("CD"));
        assert_eq!(f(&[Some("CD"), Some("CD")]).as_deref(), Some("2×CD"));
        assert_eq!(
            f(&[Some("CD"), Some("CD"), Some("DVD-Video")]).as_deref(),
            Some("2×CD + DVD-Video")
        );
        assert_eq!(f(&[None, Some("CD")]).as_deref(), Some("(unknown) + CD"));
        assert_eq!(f(&[None, None]), None);
        assert_eq!(f(&[]), None);
    }

    #[test]
    fn a_newer_search_or_a_hand_edit_makes_a_ticket_stale() {
        let s = Searches::new();
        let first = s.begin();
        assert!(s.is_current(first));
        let second = s.begin();
        assert!(!s.is_current(first));
        assert_eq!(s.check(first), Err(MusicBrainzError::Superseded));
        assert!(s.check(second).is_ok());
        s.hand_edit();
        assert_eq!(s.check(second), Err(MusicBrainzError::Superseded));
        assert!(!MusicBrainzError::Superseded.retries());
    }
}
