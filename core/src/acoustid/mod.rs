//! The AcoustID client (R06; SPECIFICATION.md §5.2, §5.4): looks a fingerprint and a length up through the request
//! queue (R05) and gives back the recordings it matches, best first, with the release groups and releases each one
//! is on. Also the first track's length search (§3.1 point 1).
//!
//! Keys: the app's own key (built in from the key file outside the repo) always goes in `client`; the user's own key
//! from Settings goes beside it in `user`, as AcoustID asks from 2027-01-01 (acoustid.org/webservice). Neither is
//! ever put in a URL, a log or an error.

use std::fmt;
use std::sync::Arc;

use serde::Deserialize;

use crate::net::{Net, NetError};

/// AcoustID's lookup address.
pub const LOOKUP_URL: &str = "https://api.acoustid.org/v2/lookup";
/// What each answer holds: recordings with their release groups and releases, in compact form.
const META: &str = "recordings releases releasegroups compress";
/// The lengths tried for the first track of a long file, in seconds (§3.1 point 1): 60, 70, … 600.
const FIRST_TRACK_LENGTHS: std::ops::RangeInclusive<u32> = 60..=600;
const FIRST_TRACK_STEP: usize = 10;

/// The keys a lookup sends. Debug output hides them.
#[derive(Clone, PartialEq, Eq)]
pub struct Keys {
    /// The app's AcoustID application key; empty when the app was built without it (lookups are off).
    pub app: String,
    /// The user's own AcoustID API key (Settings ▸ AcoustID API key).
    pub user: Option<String>,
}

impl Keys {
    pub fn new(app: &str, user: Option<&str>) -> Keys {
        Keys {
            app: app.trim().to_string(),
            user: user
                .map(str::trim)
                .filter(|k| !k.is_empty())
                .map(String::from),
        }
    }
}

impl fmt::Debug for Keys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shown = |set: bool| if set { "set" } else { "none" };
        f.debug_struct("Keys")
            .field("app", &shown(!self.app.is_empty()))
            .field("user", &shown(self.user.is_some()))
            .finish()
    }
}

/// Why a lookup brought no answer. [`AcoustIdError::retries`] says whether the job waits in the queue.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AcoustIdError {
    #[error("AcoustID lookups are off: this build of the app has no AcoustID key")]
    NoAppKey,
    #[error(transparent)]
    Net(#[from] NetError),
    /// AcoustID said no; `message` is its own words ("invalid API key", "user_key_required").
    #[error("AcoustID refused the lookup: {message}")]
    Refused { code: u32, message: String },
    #[error("AcoustID's answer couldn't be read: {reason}")]
    BadAnswer { reason: String },
}

impl AcoustIdError {
    /// True when trying again later may work (no network, AcoustID not answering).
    pub fn retries(&self) -> bool {
        matches!(self, AcoustIdError::Net(e) if e.retries())
    }
}

/// One AcoustID track matching the fingerprint, with how sure AcoustID is.
#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    /// The AcoustID track id.
    pub id: String,
    /// AcoustID's score, 0 to 1.
    pub score: f64,
    pub recordings: Vec<Recording>,
}

/// A MusicBrainz recording.
#[derive(Clone, Debug, PartialEq)]
pub struct Recording {
    pub id: String,
    pub title: Option<String>,
    pub duration_ms: Option<u64>,
    pub artists: Vec<Artist>,
    pub release_groups: Vec<ReleaseGroup>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Artist {
    pub id: String,
    pub name: String,
}

/// A MusicBrainz release group (the album, a single, a compilation) and its releases holding the recording.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseGroup {
    pub id: String,
    pub title: Option<String>,
    /// "Album", "Single", "EP"…
    pub kind: Option<String>,
    /// "Compilation", "Live"…
    pub secondary_kinds: Vec<String>,
    pub artists: Vec<Artist>,
    pub releases: Vec<Release>,
}

/// A MusicBrainz release, as far as AcoustID tells (its title is the group's).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub id: String,
    pub country: Option<String>,
    pub year: Option<u16>,
    pub track_count: Option<u32>,
    pub medium_count: Option<u32>,
}

/// What the first track's length search found.
#[derive(Clone, Debug, PartialEq)]
pub struct FirstTrack {
    /// The length, in seconds, that brought a match.
    pub duration_s: u32,
    pub matches: Vec<Match>,
}

/// The AcoustID client. Every request goes through the shared queue, which keeps AcoustID's limit.
pub struct AcoustId {
    net: Arc<Net>,
    keys: Keys,
    url: String,
}

impl AcoustId {
    pub fn new(net: Arc<Net>, keys: Keys) -> AcoustId {
        AcoustId {
            net,
            keys,
            url: LOOKUP_URL.to_string(),
        }
    }

    /// Sends lookups to `url` instead of AcoustID (tests).
    pub fn with_url(mut self, url: &str) -> AcoustId {
        self.url = url.to_string();
        self
    }

    /// Looks up `fingerprint` (Chromaprint's compressed base64) for audio `duration_s` seconds long. Gives the
    /// matches that hold at least one recording, best first; none is an answer too.
    pub fn lookup(&self, fingerprint: &str, duration_s: u32) -> Result<Vec<Match>, AcoustIdError> {
        if self.keys.app.is_empty() {
            return Err(AcoustIdError::NoAppKey);
        }
        let duration = duration_s.to_string();
        let mut fields = vec![
            ("client", self.keys.app.as_str()),
            ("duration", duration.as_str()),
            ("fingerprint", fingerprint),
            ("meta", META),
            ("format", "json"),
        ];
        if let Some(user) = &self.keys.user {
            fields.push(("user", user.as_str()));
        }
        let answer = self.net.post_form_answer(&self.url, &fields)?;
        read_answer(&answer.body, answer.status)
    }

    /// Finds the first track of a long file from a fingerprint of its start (§3.1 point 1): tries lengths of 60 to
    /// 600 s in 10 s steps until one brings a match. `None` when none does.
    pub fn find_first_track(&self, fingerprint: &str) -> Result<Option<FirstTrack>, AcoustIdError> {
        for duration_s in FIRST_TRACK_LENGTHS.step_by(FIRST_TRACK_STEP) {
            let matches = self.lookup(fingerprint, duration_s)?;
            if !matches.is_empty() {
                return Ok(Some(FirstTrack {
                    duration_s,
                    matches,
                }));
            }
        }
        Ok(None)
    }
}

/// Reads an answer: matches when AcoustID says ok, its refusal when it says error, whatever the HTTP status.
fn read_answer(body: &[u8], status: u16) -> Result<Vec<Match>, AcoustIdError> {
    let bad = |reason: String| AcoustIdError::BadAnswer { reason };
    let raw: RawAnswer =
        serde_json::from_slice(body).map_err(|e| bad(format!("HTTP {status}, {e}")))?;
    match raw.status.as_str() {
        "ok" => {
            let results = raw
                .results
                .ok_or_else(|| bad(format!("HTTP {status}, no results")))?;
            let mut matches: Vec<Match> = results
                .into_iter()
                .filter(|r| !r.recordings.is_empty())
                .map(RawResult::into_match)
                .collect();
            matches.sort_by(|a, b| b.score.total_cmp(&a.score));
            Ok(matches)
        }
        "error" => {
            let e = raw
                .error
                .ok_or_else(|| bad(format!("HTTP {status}, an error without a reason")))?;
            Err(AcoustIdError::Refused {
                code: e.code,
                message: e.message,
            })
        }
        other => Err(bad(format!("HTTP {status}, status {other:?}"))),
    }
}

#[derive(Deserialize)]
struct RawAnswer {
    status: String,
    results: Option<Vec<RawResult>>,
    error: Option<RawError>,
}

#[derive(Deserialize)]
struct RawError {
    code: u32,
    message: String,
}

#[derive(Deserialize)]
struct RawResult {
    id: String,
    score: f64,
    #[serde(default)]
    recordings: Vec<RawRecording>,
}

#[derive(Deserialize)]
struct RawRecording {
    id: String,
    title: Option<String>,
    /// Seconds, with fractions.
    duration: Option<f64>,
    #[serde(default)]
    artists: Vec<RawArtist>,
    #[serde(default)]
    releasegroups: Vec<RawReleaseGroup>,
}

#[derive(Deserialize)]
struct RawArtist {
    id: String,
    name: String,
}

#[derive(Deserialize)]
struct RawReleaseGroup {
    id: String,
    title: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    #[serde(default)]
    secondarytypes: Vec<String>,
    #[serde(default)]
    artists: Vec<RawArtist>,
    #[serde(default)]
    releases: Vec<RawRelease>,
}

#[derive(Deserialize)]
struct RawRelease {
    id: String,
    country: Option<String>,
    date: Option<RawDate>,
    track_count: Option<u32>,
    medium_count: Option<u32>,
}

#[derive(Deserialize)]
struct RawDate {
    /// Any JSON value: a year that isn't a small number is dropped, not the whole answer.
    year: Option<serde_json::Value>,
}

impl RawResult {
    fn into_match(self) -> Match {
        Match {
            id: self.id,
            score: self.score,
            recordings: self
                .recordings
                .into_iter()
                .map(|r| Recording {
                    id: r.id,
                    title: r.title,
                    duration_ms: r
                        .duration
                        .filter(|d| d.is_finite() && *d >= 0.0)
                        .map(|d| (d * 1000.0).round() as u64),
                    artists: artists(r.artists),
                    release_groups: r
                        .releasegroups
                        .into_iter()
                        .map(|g| ReleaseGroup {
                            id: g.id,
                            title: g.title,
                            kind: g.kind,
                            secondary_kinds: g.secondarytypes,
                            artists: artists(g.artists),
                            releases: g
                                .releases
                                .into_iter()
                                .map(|rel| Release {
                                    id: rel.id,
                                    country: rel.country,
                                    year: rel
                                        .date
                                        .and_then(|d| d.year)
                                        .and_then(|y| y.as_u64())
                                        .and_then(|y| u16::try_from(y).ok()),
                                    track_count: rel.track_count,
                                    medium_count: rel.medium_count,
                                })
                                .collect(),
                        })
                        .collect(),
                })
                .collect(),
        }
    }
}

fn artists(raw: Vec<RawArtist>) -> Vec<Artist> {
    raw.into_iter()
        .map(|a| Artist {
            id: a.id,
            name: a.name,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_trimmed_and_an_empty_user_key_is_none() {
        let k = Keys::new(" app ", Some("  "));
        assert_eq!((k.app.as_str(), k.user), ("app", None));
        assert_eq!(Keys::new("a", Some(" u ")).user.as_deref(), Some("u"));
    }

    #[test]
    fn an_error_without_a_reason_is_unreadable() {
        assert!(matches!(
            read_answer(br#"{"status": "error"}"#, 400),
            Err(AcoustIdError::BadAnswer { .. })
        ));
        assert!(matches!(
            read_answer(br#"{"status": "busy"}"#, 200),
            Err(AcoustIdError::BadAnswer { .. })
        ));
    }

    #[test]
    fn results_without_recordings_are_left_out() {
        let found = read_answer(
            br#"{"status": "ok", "results": [{"id": "a", "score": 0.9}, {"id": "b", "score": 0.5, "recordings": [{"id": "r"}]}]}"#,
            200,
        )
        .unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "b");
        assert_eq!(found[0].recordings[0].duration_ms, None);
        let negative = read_answer(
            br#"{"status": "ok", "results": [{"id": "b", "score": 0.5, "recordings": [{"id": "r", "duration": -1.0}]}]}"#,
            200,
        )
        .unwrap();
        assert_eq!(negative[0].recordings[0].duration_ms, None);
    }

    #[test]
    fn an_odd_year_loses_only_the_year() {
        for year in ["70000", "-1", "\"1999\"", "1.5", "null"] {
            let body = format!(
                r#"{{"status": "ok", "results": [{{"id": "b", "score": 0.5, "recordings": [{{"id": "r", "releasegroups": [{{"id": "g", "releases": [{{"id": "x", "date": {{"year": {year}}}}}]}}]}}]}}]}}"#
            );
            let found = read_answer(body.as_bytes(), 200).unwrap();
            assert_eq!(
                found[0].recordings[0].release_groups[0].releases[0].year, None,
                "{year}"
            );
        }
    }

    #[test]
    fn only_network_trouble_retries() {
        assert!(AcoustIdError::Net(NetError::Offline).retries());
        assert!(!AcoustIdError::Net(NetError::Status { status: 404 }).retries());
        assert!(!AcoustIdError::NoAppKey.retries());
    }
}
