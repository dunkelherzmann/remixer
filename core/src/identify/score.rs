//! Scoring releases out of 100 and matching tracks (§5.3).
//!
//! A release's score is a weighted mean of what is known about it, each part 0 to 1: the fingerprint votes (3.0),
//! the track lengths (2.0, as beets weighs them), the hints' closeness (1.0, when there are hints), the TOC lookup
//! (0.5, when it found anything) and the media (0.5, when the name gave a media hint).

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use super::convert::{flat_tracks, media_matches, to_model};
use super::{IdentifyError, Lookups, Order, Segment, MAX_FETCH, MAX_GROUPS};
use crate::model::{Candidate, Hints, Version};
use crate::musicbrainz::Release;

const VOTES: f64 = 3.0;
const LENGTHS: f64 = 2.0;
const HINTS: f64 = 1.0;
const TOC: f64 = 0.5;
const MEDIA: f64 = 0.5;
/// Lengths this close count in full; from here to [`LENGTH_ZERO_MS`] less and less (the proof's split points land
/// within 2.5 s, the TOC lookup finds albums with every length 5 s off).
pub const LENGTH_FULL_MS: u64 = 3_000;
pub const LENGTH_ZERO_MS: u64 = 15_000;

/// How close a segment's length is to a track's, 0 to 1. An unknown length is 0.
pub fn closeness(segment_ms: u64, track_ms: Option<u64>) -> f64 {
    let Some(t) = track_ms else { return 0.0 };
    let d = segment_ms.abs_diff(t);
    if d <= LENGTH_FULL_MS {
        1.0
    } else if d >= LENGTH_ZERO_MS {
        0.0
    } else {
        1.0 - (d - LENGTH_FULL_MS) as f64 / (LENGTH_ZERO_MS - LENGTH_FULL_MS) as f64
    }
}

/// One segment's match on the chosen release: the track (an index into its tracks, every medium's in order), the
/// match's score out of 100, and Unmatched when it is below the match threshold or no track fits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackMatch {
    pub track: Option<usize>,
    pub score: u8,
    pub unmatched: bool,
}

impl TrackMatch {
    pub const NONE: TrackMatch = TrackMatch {
        track: None,
        score: 0,
        unmatched: true,
    };
}

/// The score (0–1) of segment `i` against track `j`: fingerprint and length when it was looked up, length alone
/// when only its length is known.
fn pair(seg: &Segment, track: &crate::musicbrainz::Track) -> f64 {
    let len = closeness(seg.length_ms, track.length_ms);
    if seg.looked_up {
        (VOTES * seg.vote(&track.recording_id) + LENGTHS * len) / (VOTES + LENGTHS)
    } else {
        len
    }
}

/// Each segment matched to one track of `release` (§5.3, "Then each track"), each track used once, the strongest
/// pairs first; equal pairs go by position (in order) or by the file's track number.
pub fn match_tracks(
    release: &Release,
    segments: &[Segment],
    order: Order,
    threshold: u8,
) -> Vec<TrackMatch> {
    let tracks = flat_tracks(release);
    let mut pairs = Vec::new();
    for (i, s) in segments.iter().enumerate() {
        for (j, t) in tracks.iter().enumerate() {
            let score = pair(s, t);
            if score > 0.0 {
                let in_place = match order {
                    Order::InOrder => i == j,
                    Order::AnyOrder => s.number == Some(j as u32 + 1),
                };
                pairs.push((score, in_place, i, j));
            }
        }
    }
    pairs.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then(b.1.cmp(&a.1))
            .then(a.2.cmp(&b.2))
            .then(a.3.cmp(&b.3))
    });
    let mut out = vec![TrackMatch::NONE; segments.len()];
    let mut used = HashSet::new();
    for (score, _, i, j) in pairs {
        if out[i].track.is_some() || used.contains(&j) {
            continue;
        }
        used.insert(j);
        let score = (score * 100.0).round() as u8;
        out[i] = TrackMatch {
            track: Some(j),
            score,
            unmatched: score < threshold,
        };
    }
    out
}

/// A release's score out of 100 for `segments` (§5.3). `toc` holds what the TOC lookup found, when it ran.
pub fn score_release(
    release: &Release,
    segments: &[Segment],
    hints: &Hints,
    order: Order,
    toc: Option<&HashSet<String>>,
) -> u8 {
    let tracks = flat_tracks(release);
    let n = segments.len();
    let mut parts: Vec<(f64, f64)> = Vec::new();
    if n > 0 && segments.iter().any(|s| s.looked_up) {
        let votes: f64 = segments
            .iter()
            .map(|s| {
                tracks
                    .iter()
                    .map(|t| s.vote(&t.recording_id))
                    .fold(0.0, f64::max)
            })
            .sum();
        parts.push((VOTES, votes / n as f64));
    }
    if n > 0 && !tracks.is_empty() {
        let lengths = match order {
            Order::InOrder => {
                let sum: f64 = segments
                    .iter()
                    .zip(&tracks)
                    .map(|(s, t)| closeness(s.length_ms, t.length_ms))
                    .sum();
                sum / n.max(tracks.len()) as f64
            }
            Order::AnyOrder => {
                let sum: f64 = segments
                    .iter()
                    .map(|s| {
                        // The track its fingerprint matched, else the one nearest in length.
                        let voted = tracks
                            .iter()
                            .filter(|t| s.vote(&t.recording_id) > 0.0)
                            .max_by(|a, b| {
                                s.vote(&a.recording_id).total_cmp(&s.vote(&b.recording_id))
                            });
                        match voted {
                            Some(t) => closeness(s.length_ms, t.length_ms),
                            None => tracks
                                .iter()
                                .map(|t| closeness(s.length_ms, t.length_ms))
                                .fold(0.0, f64::max),
                        }
                    })
                    .sum();
                sum / n as f64
            }
        };
        parts.push((LENGTHS, lengths));
    }
    if let Some(c) = crate::hints::closeness(hints, &release.artist, &release.title) {
        parts.push((HINTS, f64::from(c) / 100.0));
    }
    if let Some(found) = toc.filter(|t| !t.is_empty()) {
        parts.push((
            TOC,
            if found.contains(&release.id) {
                1.0
            } else {
                0.0
            },
        ));
    }
    if let Some(m) = hints.media {
        parts.push((MEDIA, if media_matches(release, m) { 1.0 } else { 0.0 }));
    }
    let weight: f64 = parts.iter().map(|p| p.0).sum();
    if weight == 0.0 {
        return 0;
    }
    let total: f64 = parts.iter().map(|p| p.0 * p.1).sum();
    (100.0 * total / weight).round() as u8
}

/// True when a release has every track with its recording (from [`Lookups::release`], not a search or TOC answer).
fn full(r: &Release) -> bool {
    !r.media.is_empty() && r.media.iter().all(|m| !m.tracks.is_empty())
}

fn compilation(kind: Option<&str>, secondary: &[String]) -> bool {
    kind != Some("Album") || !secondary.is_empty()
}

/// A release that might be the one, before it's fetched: its group and how likely it looks.
struct Lead {
    id: String,
    group: String,
    likely: f64,
}

/// Fetches the releases worth scoring, at most [`MAX_FETCH`]: first the likeliest release of each of the
/// [`MAX_GROUPS`] likeliest release groups (fingerprint votes, track count, TOC, search, hints), then the best
/// group's other releases, its versions.
pub(super) fn fetch(
    look: &dyn Lookups,
    segments: &[Segment],
    hints: &Hints,
    order: Order,
    known: &[Release],
    searched: &[Release],
    versions: bool,
) -> Result<Vec<Release>, IdentifyError> {
    let n = segments.len() as u32;
    let mut leads: Vec<Lead> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut add = |id: &str, group: &str, likely: f64| match at.get(id) {
        Some(&i) => leads[i].likely += likely,
        None => {
            at.insert(id.to_string(), leads.len());
            leads.push(Lead {
                id: id.to_string(),
                group: group.to_string(),
                likely,
            });
        }
    };
    for s in segments {
        let mut best: HashMap<&str, (&str, f64)> = HashMap::new();
        for m in &s.matches {
            for r in &m.recordings {
                for g in &r.release_groups {
                    let name = g
                        .artists
                        .iter()
                        .map(|a| a.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ");
                    let hint =
                        crate::hints::closeness(hints, &name, g.title.as_deref().unwrap_or(""))
                            .map_or(0.0, |c| f64::from(c) / 200.0);
                    let album = if compilation(g.kind.as_deref(), &g.secondary_kinds) {
                        0.0
                    } else {
                        0.1
                    };
                    for rel in &g.releases {
                        let count = match (order, rel.track_count) {
                            (Order::InOrder, Some(c)) if c == n => 0.3,
                            _ => 0.0,
                        };
                        let v = m.score + hint + album + count;
                        let e = best.entry(rel.id.as_str()).or_insert((g.id.as_str(), 0.0));
                        e.1 = e.1.max(v);
                    }
                }
            }
        }
        for (id, (group, v)) in best {
            add(id, group, v);
        }
    }
    for r in known {
        add(&r.id, &r.release_group.id, 1.0);
    }
    for r in searched {
        let hint = crate::hints::closeness(hints, &r.artist, &r.title)
            .map_or(0.0, |c| f64::from(c) / 100.0);
        add(
            &r.id,
            &r.release_group.id,
            hint * f64::from(r.score.unwrap_or(0)) / 100.0,
        );
    }
    leads.sort_by(|a, b| b.likely.total_cmp(&a.likely).then(a.id.cmp(&b.id)));
    let mut groups: Vec<&str> = Vec::new();
    for l in &leads {
        if !groups.contains(&l.group.as_str()) {
            groups.push(&l.group);
        }
    }
    // A release MusicBrainz no longer has (merged, deleted: AcoustID still names some) is skipped: `None`. Only an
    // error worth waiting for (no network, a busy server) stops identifying.
    let get = |id: &str| -> Result<Option<Release>, IdentifyError> {
        match known.iter().find(|r| r.id == id && full(r)) {
            Some(r) => Ok(Some(r.clone())),
            None => match look.release(id) {
                Ok(r) => Ok(Some(r)),
                Err(e) if e.retries() => Err(e),
                Err(_) => Ok(None),
            },
        }
    };
    let mut tried = 0;
    let mut out: Vec<Release> = Vec::new();
    for g in groups.iter().take(MAX_GROUPS) {
        // The group's likeliest release that MusicBrainz has; tried at most [`MAX_FETCH`] times in all.
        for l in leads.iter().filter(|l| l.group == *g) {
            if tried >= MAX_FETCH {
                break;
            }
            tried += 1;
            if let Some(r) = get(&l.id)? {
                out.push(r);
                break;
            }
        }
    }
    let best_group = out
        .iter()
        .max_by_key(|r| {
            (
                score_release(r, segments, hints, order, None),
                Reverse(r.id.clone()),
            )
        })
        .map(|r| r.release_group.id.clone());
    if let Some(bg) = best_group.filter(|_| versions) {
        for l in leads.iter().filter(|l| l.group == bg) {
            if out.len() >= MAX_FETCH {
                break;
            }
            if tried < MAX_FETCH * 2 && !out.iter().any(|r| r.id == l.id) {
                tried += 1;
                out.extend(get(&l.id)?);
            }
        }
    }
    Ok(out)
}

/// The releases a long file's first track is on, one fetched from each of the likeliest release groups (an album
/// first, then by the hints), for [`best_first`] to guess the split points from.
pub(super) fn fetch_first(
    look: &dyn Lookups,
    seed: &Segment,
    hints: &Hints,
    _file_ms: u64,
) -> Result<Vec<Release>, IdentifyError> {
    fetch(
        look,
        std::slice::from_ref(seed),
        hints,
        Order::AnyOrder,
        &[],
        &[],
        false,
    )
}

/// The release whose first track is the seed's recording and whose length is nearest the file's.
pub(super) fn best_first<'a>(
    releases: &'a [Release],
    seed: &Segment,
    file_ms: u64,
) -> Option<&'a Release> {
    releases
        .iter()
        .filter(|r| {
            flat_tracks(r)
                .first()
                .is_some_and(|t| seed.vote(&t.recording_id) > 0.0)
        })
        .min_by_key(|r| {
            let total: u64 = flat_tracks(r)
                .iter()
                .map(|t| t.length_ms.unwrap_or(0))
                .sum();
            (total.abs_diff(file_ms), r.id.clone())
        })
}

/// The candidates (§5.3), best first: releases of one release group that hold the same recordings the segments
/// matched are one candidate, its versions ordered by score, track count nearest the segments', the media and year
/// hints, official before others, then the earliest date; the candidate is its first version.
pub(super) fn candidates(
    releases: &[Release],
    segments: &[Segment],
    hints: &Hints,
    order: Order,
    toc: Option<&HashSet<String>>,
) -> Vec<Candidate> {
    // Releases keyed by their recordings, each with its score.
    type Scored<'a> = Vec<(&'a Release, u8)>;
    let mut by_sound: Vec<(Vec<String>, Scored)> = Vec::new();
    for r in releases {
        // What the files can hear: the release group and the recordings on it that a segment matched (all of them
        // when nothing was fingerprinted). A version with a bonus track no file holds sounds the same.
        let heard = segments.iter().any(|s| s.looked_up);
        let mut key: Vec<String> = flat_tracks(r)
            .iter()
            .filter(|t| !heard || segments.iter().any(|s| s.vote(&t.recording_id) > 0.0))
            .map(|t| t.recording_id.clone())
            .collect();
        key.sort();
        key.dedup();
        key.insert(0, r.release_group.id.clone());
        let score = score_release(r, segments, hints, order, toc);
        match by_sound.iter_mut().find(|(k, _)| *k == key) {
            Some((_, v)) => v.push((r, score)),
            None => by_sound.push((key, vec![(r, score)])),
        }
    }
    let mut out: Vec<(Candidate, bool, String)> = by_sound
        .into_iter()
        .map(|(_, mut versions)| {
            versions.sort_by_key(|(r, score)| {
                (
                    Reverse(*score),
                    flat_tracks(r).len().abs_diff(segments.len()),
                    Reverse(hints.media.is_some_and(|m| media_matches(r, m))),
                    Reverse(hints.year.is_some() && hints.year == r.year),
                    Reverse(r.status.as_deref() == Some("Official")),
                    r.date.clone().unwrap_or_else(|| "9999".into()),
                    r.id.clone(),
                )
            });
            let best = versions[0].0;
            let comp = compilation(
                best.release_group.kind.as_deref(),
                &best.release_group.secondary_kinds,
            );
            let first = best
                .release_group
                .first_release_date
                .clone()
                .unwrap_or_else(|| "9999".into());
            let candidate = Candidate {
                release: to_model(best),
                score: versions[0].1,
                versions: versions.iter().map(|(r, _)| version(r)).collect(),
            };
            (candidate, comp, first)
        })
        .collect();
    out.sort_by(|a, b| {
        b.0.score
            .cmp(&a.0.score)
            .then(a.1.cmp(&b.1))
            .then(a.2.cmp(&b.2))
            .then(a.0.release.id.cmp(&b.0.release.id))
    });
    out.into_iter().map(|(c, _, _)| c).collect()
}

fn version(r: &Release) -> Version {
    let m = to_model(r);
    Version {
        release_id: m.id,
        country: m.country,
        year: m.year,
        label: m.label,
        catalog_number: m.catalog_number,
        barcode: m.barcode,
        media: m.media,
    }
}
