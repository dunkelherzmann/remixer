//! The MusicBrainz and Cover Art Archive clients (R07; SPECIFICATION.md §5.3, §5.4, §7). Through the request queue
//! (R05), which keeps MusicBrainz's 1 request a second and names the app in the User-Agent:
//!
//! - [`MusicBrainz::release`]: one release with everything the tags need (media and tracks with lengths and ISRCs,
//!   labels, barcode, country, date, release group, artist credits, genres and tags). Cached on the phone.
//! - [`MusicBrainz::search`]: releases matching the artist and album hints (§2), MusicBrainz's own score kept.
//! - [`MusicBrainz::toc_lookup`]: MusicBrainz's fuzzy TOC lookup over the split lengths (§5.3 point 4), any media
//!   format (`media-format=all`).
//! - [`MusicBrainz::front_cover`]: the Cover Art Archive's front cover at 250, 500, 1200 px or the original. Cached.
//!
//! Search and TOC answers aren't cached: the hints and the lengths change from one run to the next.
//!
//! Tagging by hand (docs/studies/manual-tagging.md, steps 3 and 4) adds [`search`] (the query routes and a page of
//! editions or songs), [`pairing`] (the suggested pairing of the job's files with an edition's tracks and the chosen
//! fields brought into the draft) and [`cover`] (covers across editions). They share this client's queue and cache.

pub mod cover;
pub mod pairing;
pub mod search;

use std::sync::Arc;

use serde::Deserialize;

use crate::model::CoverSize;
use crate::net::{Net, NetError};

/// MusicBrainz's web service.
pub const MUSICBRAINZ_URL: &str = "https://musicbrainz.org/ws/2";
/// The Cover Art Archive.
pub const COVER_ART_URL: &str = "https://coverartarchive.org";
/// What a release lookup asks for: tracks and their recordings' ISRCs, credits, labels, the group, genres and tags.
const RELEASE_INC: &str = "recordings+artist-credits+labels+release-groups+isrcs+genres+tags";
/// What a TOC lookup asks for with each release.
const TOC_INC: &str = "artist-credits+release-groups";
/// The most releases a search gives back (MusicBrainz allows 100).
const SEARCH_LIMIT: u32 = 25;
/// A CD holds at most 99 tracks; MusicBrainz's TOC holds no more.
const MAX_TOC_TRACKS: usize = 99;
/// Where a disc's first track starts, in CD sectors (2 s of lead-in); 75 sectors make a second.
const FIRST_SECTOR: u64 = 150;
const SECTORS_PER_SECOND: u64 = 75;

/// Why a lookup brought no answer. [`MusicBrainzError::retries`] says whether the job waits in the queue.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MusicBrainzError {
    #[error(transparent)]
    Net(#[from] NetError),
    /// MusicBrainz has no release with that id (removed or merged into another).
    #[error("MusicBrainz has no release {id}")]
    NotFound { id: String },
    /// Not a MusicBrainz id (36 characters of hex digits and dashes); nothing was sent.
    #[error("Not a MusicBrainz id: {id}")]
    BadId { id: String },
    /// A TOC lookup needs 1 to 99 track lengths.
    #[error("A TOC lookup needs 1 to 99 track lengths, not {count}")]
    BadTrackCount { count: usize },
    #[error("MusicBrainz's answer couldn't be read: {reason}")]
    BadAnswer { reason: String },
    /// Not a MusicBrainz release link or id; nothing was sent.
    #[error("Not a MusicBrainz release link or ID: {text}")]
    BadLink { text: String },
    /// A barcode is digits only (spaces and dashes are dropped, leading zeroes kept); nothing was sent.
    #[error("Not a barcode: {text}")]
    BadBarcode { text: String },
    /// A newer search or a hand edit came first: this answer is late and was dropped.
    #[error("A newer search or edit replaced this one")]
    Superseded,
    /// The chosen picture is larger than the limit, or its pixels would be.
    #[error("The picture is too large: {reason}")]
    CoverTooLarge { reason: String },
    /// The chosen picture isn't a JPEG or PNG that can be read.
    #[error("The picture can't be read as a JPEG or PNG")]
    BadCover,
}

impl MusicBrainzError {
    /// True when trying again later may work (no network, MusicBrainz busy or not answering).
    pub fn retries(&self) -> bool {
        matches!(self, MusicBrainzError::Net(e) if e.retries())
    }
}

/// A MusicBrainz release. From [`MusicBrainz::release`] every medium holds its tracks; from a search or a TOC lookup
/// the tracks are empty (each medium says how many it has) and labels may lack catalogue numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub id: String,
    pub title: String,
    /// The credited artists as printed ("Simon & Garfunkel").
    pub artist: String,
    pub artists: Vec<Credit>,
    pub release_group: ReleaseGroup,
    /// "2008-09-08", "1997-06", "1997".
    pub date: Option<String>,
    pub year: Option<u16>,
    /// ISO 3166-1 code ("GB"), or MusicBrainz's "XW" (worldwide) and "XE" (Europe).
    pub country: Option<String>,
    /// "Official", "Promotion", "Bootleg"…
    pub status: Option<String>,
    pub barcode: Option<String>,
    pub labels: Vec<Label>,
    pub media: Vec<Medium>,
    /// The release's genres, most voted first; the release group's when the release has none.
    pub genres: Vec<String>,
    /// Its folksonomy tags, the same way.
    pub tags: Vec<String>,
    /// The Cover Art Archive has a front cover for it; `None` when the answer doesn't say (searches).
    pub has_front_cover: Option<bool>,
    /// MusicBrainz's search score, 0 to 100; only from [`MusicBrainz::search`].
    pub score: Option<u8>,
}

/// An artist in a credit, with the text that joins it to the next (" & ", " feat. ").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Credit {
    /// The artist's MusicBrainz id.
    pub id: String,
    /// The name as credited here.
    pub name: String,
    pub join: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseGroup {
    pub id: String,
    pub title: Option<String>,
    /// "Album", "Single", "EP"…
    pub kind: Option<String>,
    /// "Compilation", "Live"…
    pub secondary_kinds: Vec<String>,
    /// The date of its earliest release (the original date tag).
    pub first_release_date: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    pub id: Option<String>,
    pub name: Option<String>,
    pub catalog_number: Option<String>,
}

/// A disc, a record or a digital medium of a release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Medium {
    /// 1 for the first.
    pub position: u32,
    /// "CD", "12\" Vinyl", "Digital Media"…; `None` when unknown.
    pub format: Option<String>,
    /// Its own title, when it has one ("Bonus Disc").
    pub title: Option<String>,
    pub track_count: u32,
    pub tracks: Vec<Track>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Track {
    /// MusicBrainz track and recording ids.
    pub id: String,
    pub recording_id: String,
    /// 1 for the medium's first.
    pub position: u32,
    /// As the release numbers it: "A1", "7".
    pub number: String,
    pub title: String,
    pub artist: String,
    pub artists: Vec<Credit>,
    /// The track's length, or its recording's when the track has none.
    pub length_ms: Option<u64>,
    pub isrcs: Vec<String>,
}

/// The MusicBrainz and Cover Art Archive client. Every request goes through the shared queue.
pub struct MusicBrainz {
    net: Arc<Net>,
    musicbrainz_url: String,
    cover_art_url: String,
}

impl MusicBrainz {
    pub fn new(net: Arc<Net>) -> MusicBrainz {
        MusicBrainz {
            net,
            musicbrainz_url: MUSICBRAINZ_URL.to_string(),
            cover_art_url: COVER_ART_URL.to_string(),
        }
    }

    /// Sends requests to other addresses instead (tests).
    pub fn with_urls(mut self, musicbrainz: &str, cover_art: &str) -> MusicBrainz {
        self.musicbrainz_url = musicbrainz.trim_end_matches('/').to_string();
        self.cover_art_url = cover_art.trim_end_matches('/').to_string();
        self
    }

    /// The release with this id, with its tracks. Kept on the phone, so asking again costs no request.
    pub fn release(&self, id: &str) -> Result<Release, MusicBrainzError> {
        self.read_release(id, true)
    }

    /// Restore a selected edition when online lookup is disabled.
    pub fn cached_release(&self, id: &str) -> Result<Release, MusicBrainzError> {
        self.read_release(id, false)
    }

    fn read_release(&self, id: &str, online: bool) -> Result<Release, MusicBrainzError> {
        check_id(id)?;
        let url = format!(
            "{}/release/{id}?inc={RELEASE_INC}&fmt=json",
            self.musicbrainz_url
        );
        let body = if online {
            self.net.get_cached(&url)
        } else {
            self.net.cache_only(&url)
        }
        .map_err(|e| match e {
            NetError::Status { status: 404 } => MusicBrainzError::NotFound { id: id.into() },
            e => e.into(),
        })?;
        let raw: RawRelease = parse(&body)?;
        Ok(raw.into_release())
    }

    /// Releases matching the artist and album hints, best first as MusicBrainz scores them, any media format.
    /// With neither hint there's nothing to search for: no request, no releases.
    pub fn search(
        &self,
        artist: Option<&str>,
        album: Option<&str>,
    ) -> Result<Vec<Release>, MusicBrainzError> {
        let mut terms = Vec::new();
        for (field, value) in [("release", album), ("artist", artist)] {
            if let Some(v) = value.map(str::trim).filter(|v| !v.is_empty()) {
                terms.push(format!("{field}:\"{}\"", phrase(v)));
            }
        }
        if terms.is_empty() {
            return Ok(Vec::new());
        }
        let url = format!(
            "{}/release?query={}&limit={SEARCH_LIMIT}&fmt=json",
            self.musicbrainz_url,
            url_encode(&terms.join(" AND "))
        );
        let raw: RawReleaseList = parse(&self.net.get(&url)?)?;
        let mut found: Vec<Release> = raw
            .releases
            .into_iter()
            .map(RawRelease::into_release)
            .collect();
        found.sort_by_key(|r| std::cmp::Reverse(r.score));
        Ok(found)
    }

    /// MusicBrainz's fuzzy TOC lookup: releases with a medium whose track lengths are all close to `lengths_ms`, in
    /// order (§5.3 point 4: found with every length off by up to 5 s, but only with the right track count). Any
    /// media format, not only CDs.
    pub fn toc_lookup(&self, lengths_ms: &[u64]) -> Result<Vec<Release>, MusicBrainzError> {
        let url = format!(
            "{}/discid/-?toc={}&media-format=all&inc={TOC_INC}&fmt=json",
            self.musicbrainz_url,
            toc(lengths_ms)?
        );
        let raw: RawReleaseList = parse(&self.net.get(&url)?)?;
        Ok(raw
            .releases
            .into_iter()
            .map(RawRelease::into_release)
            .collect())
    }

    /// The release's front cover from the Cover Art Archive, at `size`; `None` when it has none. Kept on the phone.
    pub fn front_cover(
        &self,
        release_id: &str,
        size: CoverSize,
    ) -> Result<Option<Vec<u8>>, MusicBrainzError> {
        check_id(release_id)?;
        let name = match size.px() {
            Some(px) => format!("front-{px}"),
            None => "front".to_string(),
        };
        let url = format!("{}/release/{release_id}/{name}", self.cover_art_url);
        match self.net.get_cached(&url) {
            Ok(image) => Ok(Some(image)),
            Err(NetError::Status { status: 404 }) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}

/// A MusicBrainz id: 8-4-4-4-12 hex digits. Checked before it goes into an address.
fn check_id(id: &str) -> Result<(), MusicBrainzError> {
    let groups: Vec<&str> = id.split('-').collect();
    let ok = groups.iter().map(|g| g.len()).eq([8, 4, 4, 4, 12])
        && groups
            .iter()
            .all(|g| g.bytes().all(|b| b.is_ascii_hexdigit()));
    if ok {
        Ok(())
    } else {
        Err(MusicBrainzError::BadId { id: id.into() })
    }
}

/// The TOC MusicBrainz takes for a disc whose tracks have these lengths: first track, last track, the lead-out's
/// sector, then each track's first sector, joined by `+` (a space in the address).
fn toc(lengths_ms: &[u64]) -> Result<String, MusicBrainzError> {
    let count = lengths_ms.len();
    if count == 0 || count > MAX_TOC_TRACKS {
        return Err(MusicBrainzError::BadTrackCount { count });
    }
    let mut starts = Vec::with_capacity(count);
    let mut sector = FIRST_SECTOR;
    for ms in lengths_ms {
        starts.push(sector);
        // A broken length can't overflow: it saturates, and MusicBrainz simply finds nothing.
        sector =
            sector.saturating_add(ms.saturating_mul(SECTORS_PER_SECOND).saturating_add(500) / 1000);
    }
    let mut parts = vec![1, count as u64, sector];
    parts.extend(starts);
    Ok(parts
        .iter()
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join("+"))
}

/// Text for inside a Lucene phrase: a backslash and a quote are escaped, the rest is taken as it is.
fn phrase(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Percent-encodes everything but RFC 3986's unreserved characters.
fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn parse<'a, T: Deserialize<'a>>(body: &'a [u8]) -> Result<T, MusicBrainzError> {
    serde_json::from_slice(body).map_err(|e| MusicBrainzError::BadAnswer {
        reason: e.to_string(),
    })
}

/// The year at the start of a MusicBrainz date ("1997-06-16", "1997").
fn year(date: Option<&str>) -> Option<u16> {
    let y = date?.get(..4)?;
    y.bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| y.parse().ok())
        .flatten()
}

fn non_empty(s: Option<String>) -> Option<String> {
    s.filter(|s| !s.trim().is_empty())
}

#[derive(Deserialize)]
struct RawReleaseList {
    /// All the matches MusicBrainz has (searches), not only this page's.
    #[serde(default)]
    count: u32,
    #[serde(default)]
    releases: Vec<RawRelease>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct RawRelease {
    id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    artist_credit: Vec<RawCredit>,
    release_group: Option<RawReleaseGroup>,
    date: Option<String>,
    country: Option<String>,
    status: Option<String>,
    barcode: Option<String>,
    #[serde(default)]
    label_info: Vec<RawLabelInfo>,
    #[serde(default)]
    media: Vec<RawMedium>,
    #[serde(default)]
    genres: Vec<RawTag>,
    #[serde(default)]
    tags: Vec<RawTag>,
    cover_art_archive: Option<RawCoverArt>,
    score: Option<u8>,
}

#[derive(Deserialize)]
struct RawCredit {
    name: String,
    #[serde(default)]
    joinphrase: String,
    artist: RawArtist,
}

#[derive(Deserialize)]
struct RawArtist {
    id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct RawReleaseGroup {
    id: String,
    title: Option<String>,
    primary_type: Option<String>,
    #[serde(default)]
    secondary_types: Vec<String>,
    first_release_date: Option<String>,
    #[serde(default)]
    genres: Vec<RawTag>,
    #[serde(default)]
    tags: Vec<RawTag>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct RawLabelInfo {
    catalog_number: Option<String>,
    label: Option<RawLabel>,
}

#[derive(Deserialize)]
struct RawLabel {
    id: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct RawMedium {
    #[serde(default)]
    position: u32,
    format: Option<String>,
    title: Option<String>,
    #[serde(default)]
    track_count: u32,
    #[serde(default)]
    tracks: Vec<RawTrack>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct RawTrack {
    id: String,
    #[serde(default)]
    position: u32,
    #[serde(default)]
    number: String,
    #[serde(default)]
    title: String,
    length: Option<u64>,
    #[serde(default)]
    artist_credit: Vec<RawCredit>,
    recording: RawRecording,
}

#[derive(Deserialize)]
struct RawRecording {
    id: String,
    length: Option<u64>,
    #[serde(default)]
    isrcs: Vec<String>,
}

#[derive(Deserialize)]
struct RawTag {
    name: String,
    #[serde(default)]
    count: i64,
}

#[derive(Deserialize)]
struct RawCoverArt {
    #[serde(default)]
    front: bool,
}

impl RawRelease {
    fn into_release(self) -> Release {
        let group = self.release_group;
        let (group_genres, group_tags) = group
            .as_ref()
            .map(|g| (names(&g.genres), names(&g.tags)))
            .unwrap_or_default();
        let genres = Some(names(&self.genres))
            .filter(|g| !g.is_empty())
            .unwrap_or(group_genres);
        let tags = Some(names(&self.tags))
            .filter(|t| !t.is_empty())
            .unwrap_or(group_tags);
        let date = non_empty(self.date);
        Release {
            id: self.id,
            title: self.title,
            artist: credited(&self.artist_credit),
            artists: credits(self.artist_credit),
            release_group: group
                .map(|g| ReleaseGroup {
                    id: g.id,
                    title: g.title,
                    kind: g.primary_type,
                    secondary_kinds: g.secondary_types,
                    first_release_date: non_empty(g.first_release_date),
                })
                .unwrap_or(ReleaseGroup {
                    id: String::new(),
                    title: None,
                    kind: None,
                    secondary_kinds: Vec::new(),
                    first_release_date: None,
                }),
            year: year(date.as_deref()),
            date,
            country: non_empty(self.country),
            status: non_empty(self.status),
            barcode: non_empty(self.barcode),
            labels: self
                .label_info
                .into_iter()
                .map(|l| {
                    let (id, name) = l.label.map(|l| (l.id, l.name)).unwrap_or_default();
                    Label {
                        id,
                        name: non_empty(name),
                        catalog_number: non_empty(l.catalog_number),
                    }
                })
                .collect(),
            media: self.media.into_iter().map(RawMedium::into_medium).collect(),
            genres,
            tags,
            has_front_cover: self.cover_art_archive.map(|c| c.front),
            score: self.score,
        }
    }
}

impl RawMedium {
    fn into_medium(self) -> Medium {
        let tracks: Vec<Track> = self
            .tracks
            .into_iter()
            .map(|t| Track {
                id: t.id,
                recording_id: t.recording.id,
                position: t.position,
                number: t.number,
                title: t.title,
                artist: credited(&t.artist_credit),
                artists: credits(t.artist_credit),
                length_ms: t.length.or(t.recording.length),
                isrcs: t.recording.isrcs,
            })
            .collect();
        Medium {
            position: self.position,
            format: non_empty(self.format),
            title: non_empty(self.title),
            track_count: self.track_count.max(tracks.len() as u32),
            tracks,
        }
    }
}

/// A credit as printed: each name followed by its join phrase.
fn credited(raw: &[RawCredit]) -> String {
    raw.iter()
        .map(|c| format!("{}{}", c.name, c.joinphrase))
        .collect()
}

fn credits(raw: Vec<RawCredit>) -> Vec<Credit> {
    raw.into_iter()
        .map(|c| Credit {
            id: c.artist.id,
            name: c.name,
            join: c.joinphrase,
        })
        .collect()
}

/// Tag or genre names, most voted first, then by name; ones voted down below zero are left out.
fn names(raw: &[RawTag]) -> Vec<String> {
    let mut kept: Vec<&RawTag> = raw.iter().filter(|t| t.count >= 0).collect();
    kept.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    kept.into_iter().map(|t| t.name.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_checked_before_they_reach_an_address() {
        assert!(check_id("49f17519-45ae-4ad9-bc7a-28afd7e97141").is_ok());
        for bad in [
            "",
            "49f17519-45ae-4ad9-bc7a-28afd7e9714",
            "49f17519-45ae-4ad9-bc7a-28afd7e97141-",
            "49f17519x45ae-4ad9-bc7a-28afd7e97141",
            "49f17519-45ae-4ad9-bc7a-28afd7e9714g",
            "../../../x/45ae-4ad9-bc7a-28afd7e97141",
        ] {
            assert_eq!(
                check_id(bad),
                Err(MusicBrainzError::BadId { id: bad.into() }),
                "{bad}"
            );
        }
    }

    #[test]
    fn a_toc_counts_sectors_from_150_at_75_a_second() {
        // 2 tracks: 10 s (750 sectors) and 1.006 s (75.45, rounded to 75).
        assert_eq!(toc(&[10_000, 1_006]).unwrap(), "1+2+975+150+900");
        // Half a sector rounds up.
        assert_eq!(toc(&[1_020]).unwrap(), "1+1+227+150");
        assert_eq!(toc(&[]), Err(MusicBrainzError::BadTrackCount { count: 0 }));
        assert!(toc(&[1_000; 99]).is_ok());
        assert_eq!(
            toc(&[u64::MAX, u64::MAX]).unwrap(),
            format!(
                "1+2+{}+150+{}",
                150 + 2 * (u64::MAX / 1000),
                150 + u64::MAX / 1000
            )
        );
        assert_eq!(
            toc(&[1_000; 100]),
            Err(MusicBrainzError::BadTrackCount { count: 100 })
        );
    }

    #[test]
    fn phrases_and_addresses_are_escaped() {
        assert_eq!(phrase(r#"say "hi" \o/"#), r#"say \"hi\" \\o/"#);
        assert_eq!(url_encode("aZ09-._~ :\"é"), "aZ09-._~%20%3A%22%C3%A9");
    }

    #[test]
    fn a_year_is_read_only_from_four_leading_digits() {
        assert_eq!(year(Some("1997-06-16")), Some(1997));
        assert_eq!(year(Some("2008")), Some(2008));
        for odd in ["", "97", "199x", "+199-01", "-1997"] {
            assert_eq!(year(Some(odd)), None, "{odd}");
        }
        assert_eq!(year(None), None);
    }

    #[test]
    fn names_go_most_voted_first_and_down_voted_ones_go() {
        let tag = |name: &str, count| RawTag {
            name: name.into(),
            count,
        };
        assert_eq!(
            names(&[
                tag("b", 1),
                tag("a", 1),
                tag("c", 3),
                tag("x", -1),
                tag("z", 0)
            ]),
            ["c", "a", "b", "z"]
        );
    }

    #[test]
    fn only_network_trouble_retries() {
        assert!(MusicBrainzError::Net(NetError::Offline).retries());
        assert!(MusicBrainzError::Net(NetError::Unavailable { host: "x".into() }).retries());
        assert!(!MusicBrainzError::Net(NetError::Status { status: 400 }).retries());
        assert!(!MusicBrainzError::NotFound { id: "x".into() }.retries());
        assert!(!MusicBrainzError::BadAnswer { reason: "x".into() }.retries());
    }
}
