//! Identifying the release and each track, and grouping batches by album (R12; SPECIFICATION.md §3.1, §5, §6, §9).
//!
//! - [`long_file`]: a long file. Its first track is found from the file's start (120 s fingerprinted, looked up with
//!   lengths of 60 to 600 s), its releases give track lengths, the lengths give split points ([`crate::split`]), each
//!   track is fingerprinted from its split point and looked up with its length, and the releases are scored. With no
//!   first track, Detect Silence's segments stand in.
//! - [`look_up_tracks`], [`group`] and [`identify`]: single tracks and batches. Each file is fingerprinted whole, the
//!   files are grouped by the release their recordings share (helped by album tags, folders and track numbers), and
//!   each group is identified as one release. [`move_to_album`] is Move to Album….
//! - [`identify`]: candidate releases scored out of 100 from fingerprint votes, track lengths (weight 2.0, as beets),
//!   the hints (§2), MusicBrainz's TOC lookup and the media; releases with the same recordings grouped as versions of
//!   one candidate; the best picked automatically above the best-match level with a lead ([`crate::model::auto_pick`]).
//! - [`match_tracks`]: each segment matched to a track of the chosen release, Unmatched below the match threshold.
//! - [`tracklist`]: a long file's timestamped tracklist, flip-flopping windows merged (§9).
//!
//! Every lookup goes through [`Lookups`]: [`Services`] for AcoustID and MusicBrainz, a recording in tests.

mod convert;
mod group;
mod score;

use std::collections::HashSet;
use std::path::Path;

use crate::acoustid::{AcoustId, AcoustIdError, Match};
use crate::audio::{Analysis, AudioError};
use crate::fingerprint::{fingerprint_spans, Span, MAX_MS};
use crate::model::{auto_pick, Candidate, Hints, Settings};
use crate::musicbrainz::{self, MusicBrainz, MusicBrainzError};
use crate::split::{self, Point};

pub use convert::to_model;
pub use group::{group, move_to_album, Group, TrackFile};
pub use score::{closeness, match_tracks, score_release, TrackMatch};

/// The first track's lookup lengths (§3.1 point 1): 60 to 600 s in steps of 10 s.
pub const FIRST_TRACK_S: std::ops::RangeInclusive<u32> = 60..=600;
pub const FIRST_TRACK_STEP_S: usize = 10;
/// How many releases are fetched from MusicBrainz to score, at most (one request a second each, cached after).
pub const MAX_FETCH: usize = 16;
/// Of those, how many release groups get one release fetched before the best group's other versions.
pub const MAX_GROUPS: usize = 6;

/// Everything identifying asks the outside: AcoustID and MusicBrainz.
pub trait Lookups {
    fn acoustid(&self, fingerprint: &str, duration_s: u32) -> Result<Vec<Match>, IdentifyError>;
    fn release(&self, id: &str) -> Result<musicbrainz::Release, IdentifyError>;
    fn search(
        &self,
        artist: Option<&str>,
        album: Option<&str>,
    ) -> Result<Vec<musicbrainz::Release>, IdentifyError>;
    fn toc_lookup(&self, lengths_ms: &[u64]) -> Result<Vec<musicbrainz::Release>, IdentifyError>;
}

/// The real services, through the request queue.
pub struct Services {
    pub acoustid: AcoustId,
    pub musicbrainz: MusicBrainz,
}

impl Lookups for Services {
    fn acoustid(&self, fingerprint: &str, duration_s: u32) -> Result<Vec<Match>, IdentifyError> {
        Ok(self.acoustid.lookup(fingerprint, duration_s)?)
    }
    fn release(&self, id: &str) -> Result<musicbrainz::Release, IdentifyError> {
        Ok(self.musicbrainz.release(id)?)
    }
    fn search(
        &self,
        artist: Option<&str>,
        album: Option<&str>,
    ) -> Result<Vec<musicbrainz::Release>, IdentifyError> {
        Ok(self.musicbrainz.search(artist, album)?)
    }
    fn toc_lookup(&self, lengths_ms: &[u64]) -> Result<Vec<musicbrainz::Release>, IdentifyError> {
        Ok(self.musicbrainz.toc_lookup(lengths_ms)?)
    }
}

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum IdentifyError {
    #[error("AcoustID: {0}")]
    AcoustId(#[from] AcoustIdError),
    #[error("MusicBrainz: {0}")]
    MusicBrainz(#[from] MusicBrainzError),
    #[error("{0}")]
    Audio(String),
}

impl From<AudioError> for IdentifyError {
    fn from(e: AudioError) -> IdentifyError {
        IdentifyError::Audio(e.to_string())
    }
}

impl IdentifyError {
    /// True when the job should wait in the queue and try again (no network, a busy server).
    pub fn retries(&self) -> bool {
        match self {
            IdentifyError::AcoustId(e) => e.retries(),
            IdentifyError::MusicBrainz(e) => e.retries(),
            IdentifyError::Audio(_) => false,
        }
    }
}

/// One part to identify: a track of a long file (from its split point), or a single track's whole file.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Segment {
    pub start_ms: u64,
    pub length_ms: u64,
    /// True once its fingerprint was looked up; false for a part known only by its length (a CUE sheet's).
    pub looked_up: bool,
    /// AcoustID's matches, best first.
    pub matches: Vec<Match>,
    /// The track number its tags give (single tracks), to break ties.
    pub number: Option<u32>,
}

impl Segment {
    /// AcoustID's score (0–1) for `recording_id` in this segment's matches, 0 when absent.
    pub fn vote(&self, recording_id: &str) -> f64 {
        self.matches
            .iter()
            .filter(|m| m.recordings.iter().any(|r| r.id == recording_id))
            .map(|m| m.score)
            .fold(0.0, f64::max)
    }

    /// Every release the segment's recordings are on, as (release group id, release id, AcoustID's score).
    pub fn releases(&self) -> impl Iterator<Item = (&str, &str, f64)> {
        self.matches.iter().flat_map(|m| {
            m.recordings.iter().flat_map(move |r| {
                r.release_groups.iter().flat_map(move |g| {
                    g.releases
                        .iter()
                        .map(move |rel| (g.id.as_str(), rel.id.as_str(), m.score))
                })
            })
        })
    }
}

/// How the segments relate to a release's tracks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// A long file's tracks: segment i is track i, and the track count counts.
    InOrder,
    /// Single tracks: any of the release's tracks, part of an album is fine.
    AnyOrder,
}

/// The best-match level, its lead and the match threshold, from Settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Levels {
    pub auto: bool,
    pub level: u8,
    pub lead: u8,
    pub match_threshold: u8,
}

impl From<&Settings> for Levels {
    fn from(s: &Settings) -> Levels {
        Levels {
            auto: s.auto_best_match,
            level: s.best_match_level,
            lead: s.best_match_lead,
            match_threshold: s.match_threshold,
        }
    }
}

impl Default for Levels {
    fn default() -> Levels {
        Levels::from(&Settings::default())
    }
}

/// What identifying found: the candidates best first, the one picked automatically (if any), and each segment's
/// match on the picked candidate, or on the best when none was picked (shown, not written, until the user picks).
#[derive(Clone, Debug, PartialEq)]
pub struct Identified {
    pub candidates: Vec<Candidate>,
    pub picked: Option<String>,
    pub tracks: Vec<TrackMatch>,
    /// The MusicBrainz releases behind the candidates, by id (the tags need more than the model holds).
    pub releases: Vec<musicbrainz::Release>,
}

impl Identified {
    /// The release the tracks were matched on.
    pub fn release(&self) -> Option<&musicbrainz::Release> {
        let id = self
            .picked
            .as_deref()
            .or(self.candidates.first().map(|c| c.release.id.as_str()))?;
        self.releases.iter().find(|r| r.id == id)
    }

    /// Tracks below the match threshold.
    pub fn unmatched(&self) -> usize {
        self.tracks.iter().filter(|t| t.unmatched).count()
    }
}

/// Steps reported while working: "Fingerprinting 4 of 6", "Looking up 2 of 6".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Fingerprinting,
    LookingUp,
}

/// Looks every segment's fingerprint up with its length (seconds, rounded). A fingerprint shorter than a second
/// isn't sent (AcoustID has nothing that short).
pub fn look_up(
    look: &dyn Lookups,
    segments: &mut [Segment],
    fingerprints: &[String],
    progress: &mut dyn FnMut(Phase, usize, usize),
) -> Result<(), IdentifyError> {
    let total = segments.len();
    for (i, (s, fp)) in segments.iter_mut().zip(fingerprints).enumerate() {
        progress(Phase::LookingUp, i, total);
        let secs = ((s.length_ms + 500) / 1000) as u32;
        if secs > 0 && !fp.is_empty() {
            s.matches = look.acoustid(fp, secs)?;
            s.looked_up = true;
        }
    }
    progress(Phase::LookingUp, total, total);
    Ok(())
}

/// Single tracks (§5.2): each file fingerprinted whole and looked up with its length. A file that can't be
/// fingerprinted (an unsupported codec) is kept unlooked, known by its length alone; a lookup that fails stops all.
pub fn look_up_tracks(
    look: &dyn Lookups,
    files: &[(&Path, u64, Option<u32>)],
    progress: &mut dyn FnMut(Phase, usize, usize),
) -> Result<Vec<Segment>, IdentifyError> {
    let total = files.len();
    let mut segments = Vec::new();
    let mut fingerprints = Vec::new();
    for (i, (path, length_ms, number)) in files.iter().enumerate() {
        progress(Phase::Fingerprinting, i, total);
        fingerprints.push(crate::fingerprint::fingerprint_path(path).unwrap_or_default());
        segments.push(Segment {
            length_ms: *length_ms,
            number: *number,
            ..Segment::default()
        });
    }
    progress(Phase::Fingerprinting, total, total);
    look_up(look, &mut segments, &fingerprints, progress)?;
    Ok(segments)
}

/// Scores the candidate releases for `segments` (§5.3) and matches each segment to a track of the picked one (or the
/// best). Candidates come from the segments' recordings, `seeds` (release ids already known), a MusicBrainz search
/// by the hints and, with `toc`, the TOC lookup over the segments' lengths.
pub fn identify(
    look: &dyn Lookups,
    segments: &[Segment],
    hints: &Hints,
    order: Order,
    toc: bool,
    seeds: &[musicbrainz::Release],
    levels: Levels,
) -> Result<Identified, IdentifyError> {
    let mut known: Vec<musicbrainz::Release> = seeds.to_vec();
    let mut toc_ids = None;
    if toc
        && !segments.is_empty()
        && segments.len() < 100
        && segments.iter().all(|s| s.length_ms > 0)
    {
        let lengths: Vec<u64> = segments.iter().map(|s| s.length_ms).collect();
        // The TOC lookup and the search only add candidates and a hint: one that fails costs that, not the job.
        let found = soft(look.toc_lookup(&lengths))?;
        toc_ids = Some(found.iter().map(|r| r.id.clone()).collect::<HashSet<_>>());
        known.extend(found);
    }
    let artist = hints.artist.as_ref().map(|g| g.text.as_str());
    let album = hints.album.as_ref().map(|g| g.text.as_str());
    let searched = if album.is_some() {
        soft(look.search(artist, album))?
    } else {
        Vec::new()
    };
    let releases = score::fetch(look, segments, hints, order, &known, &searched, true)?;
    let candidates = score::candidates(&releases, segments, hints, order, toc_ids.as_ref());
    let picked = auto_pick(&candidates, levels.auto, levels.level, levels.lead)
        .map(|c| c.release.id.clone());
    let on = picked
        .as_deref()
        .or(candidates.first().map(|c| c.release.id.as_str()));
    let tracks = on
        .and_then(|id| releases.iter().find(|r| r.id == id))
        .map(|r| match_tracks(r, segments, order, levels.match_threshold))
        .unwrap_or_else(|| vec![TrackMatch::NONE; segments.len()]);
    Ok(Identified {
        candidates,
        picked,
        tracks,
        releases,
    })
}

/// Nothing found when the error isn't one to wait for (a refusal, a bad answer); a retryable one stops.
fn soft(
    r: Result<Vec<musicbrainz::Release>, IdentifyError>,
) -> Result<Vec<musicbrainz::Release>, IdentifyError> {
    match r {
        Err(e) if !e.retries() => Ok(Vec::new()),
        r => r,
    }
}

/// A long file identified: its split points (from the release's lengths, or Detect Silence's when no first track was
/// found), its segments with their lookups, and the release.
#[derive(Clone, Debug, PartialEq)]
pub struct LongFile {
    pub split_points: Vec<Point>,
    pub segments: Vec<Segment>,
    pub identified: Identified,
    /// The first track's lookup length when one was found (§3.1 point 1); `None`: Detect Silence stood in.
    pub first_track_s: Option<u32>,
}

/// The silence settings a long file is split with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Silence {
    pub threshold_db: i16,
    pub min_ms: u64,
}

impl From<&Settings> for Silence {
    fn from(s: &Settings) -> Silence {
        Silence {
            threshold_db: s.silence_threshold_db,
            min_ms: u64::from(s.min_silence_ms),
        }
    }
}

/// Identifies a long file (§3.1, §5): `analysis` is the file's own ([`crate::audio::analyse`]).
pub fn long_file(
    look: &dyn Lookups,
    path: &Path,
    analysis: &Analysis,
    hints: &Hints,
    silence: Silence,
    levels: Levels,
    progress: &mut dyn FnMut(Phase, usize, usize),
) -> Result<LongFile, IdentifyError> {
    progress(Phase::Fingerprinting, 0, 1);
    let start = fingerprint_spans(
        path,
        &[Span {
            start_ms: 0,
            end_ms: Some(MAX_MS),
        }],
    )?
    .remove(0);
    let mut first = None;
    for secs in FIRST_TRACK_S.step_by(FIRST_TRACK_STEP_S) {
        progress(Phase::LookingUp, 0, 1);
        let matches = look.acoustid(&start, secs)?;
        if !matches.is_empty() {
            first = Some((secs, matches));
            break;
        }
    }
    let Some((first_s, matches)) = first else {
        let points = split::detect_silence(analysis, silence.threshold_db, silence.min_ms);
        let (segments, identified) =
            run(look, path, analysis, &points, hints, &[], levels, progress)?;
        return Ok(LongFile {
            split_points: points,
            segments,
            identified,
            first_track_s: None,
        });
    };
    let seed = Segment {
        start_ms: 0,
        length_ms: u64::from(first_s) * 1000,
        looked_up: true,
        matches,
        number: Some(1),
    };
    let first_releases = score::fetch_first(look, &seed, hints, analysis.length_ms())?;
    let Some(guess) = score::best_first(&first_releases, &seed, analysis.length_ms()) else {
        let points = split::detect_silence(analysis, silence.threshold_db, silence.min_ms);
        let (segments, identified) = run(
            look,
            path,
            analysis,
            &points,
            hints,
            &first_releases,
            levels,
            progress,
        )?;
        return Ok(LongFile {
            split_points: points,
            segments,
            identified,
            first_track_s: Some(first_s),
        });
    };
    let lengths = convert::lengths(guess);
    let mut points = split::release_points(analysis, &to_model(guess).tracks, silence.threshold_db);
    let (mut segments, mut identified) = run(
        look,
        path,
        analysis,
        &points,
        hints,
        &first_releases,
        levels,
        progress,
    )?;
    // The best release may have other lengths than the first guess: split once more by its own.
    if let Some(best) = identified.release() {
        if !convert::same_lengths(&convert::lengths(best), &lengths) {
            let seeds = identified.releases.clone();
            points = split::release_points(analysis, &to_model(best).tracks, silence.threshold_db);
            (segments, identified) = run(
                look, path, analysis, &points, hints, &seeds, levels, progress,
            )?;
        }
    }
    Ok(LongFile {
        split_points: points,
        segments,
        identified,
        first_track_s: Some(first_s),
    })
}

/// The segments between `points` (and the file's ends), fingerprinted from their starts in one decode, looked up and
/// identified in order with the TOC lookup.
#[allow(clippy::too_many_arguments)]
fn run(
    look: &dyn Lookups,
    path: &Path,
    analysis: &Analysis,
    points: &[Point],
    hints: &Hints,
    seeds: &[musicbrainz::Release],
    levels: Levels,
    progress: &mut dyn FnMut(Phase, usize, usize),
) -> Result<(Vec<Segment>, Identified), IdentifyError> {
    let mut segments = segments_between(points, analysis.length_ms());
    progress(Phase::Fingerprinting, 0, segments.len());
    let spans: Vec<Span> = segments
        .iter()
        .map(|s| Span {
            start_ms: s.start_ms,
            end_ms: Some(s.start_ms + s.length_ms),
        })
        .collect();
    let fingerprints = fingerprint_spans(path, &spans)?;
    progress(Phase::Fingerprinting, segments.len(), segments.len());
    look_up(look, &mut segments, &fingerprints, progress)?;
    let identified = identify(look, &segments, hints, Order::InOrder, true, seeds, levels)?;
    Ok((segments, identified))
}

/// The segments a file of `length_ms` is cut into at `points`.
pub fn segments_between(points: &[Point], length_ms: u64) -> Vec<Segment> {
    segments_until(points, length_ms, None)
}

/// The segments a file of `length_ms` is cut into at `points`, each track ending at its point's `gap_from_ms` and the
/// last at `end_ms` when they are set (§4, Set end times): the audio in between goes into no segment. An end that
/// doesn't fall inside its track is ignored.
pub fn segments_until(points: &[Point], length_ms: u64, end_ms: Option<u64>) -> Vec<Segment> {
    // Each track's start, and where it ends.
    let mut starts: Vec<(u64, Option<u64>)> = vec![(0, None)];
    for p in points.iter().filter(|p| p.at_ms > 0 && p.at_ms < length_ms) {
        starts.push((p.at_ms, p.gap_from_ms));
    }
    let n = starts.len();
    (0..n)
        .map(|i| {
            let start = starts[i].0;
            let (next, end) = match starts.get(i + 1) {
                Some(&(at, gap)) => (at, gap),
                None => (length_ms, end_ms),
            };
            let end = end.filter(|&e| e > start && e < next).unwrap_or(next);
            Segment {
                start_ms: start,
                length_ms: end - start,
                number: Some(i as u32 + 1),
                ..Segment::default()
            }
        })
        .collect()
}

/// A long file's tracklist (§9): each segment's matched track, or its own best recording at or above the match
/// threshold when it matched no track (a DJ mix has no release), else "Unknown"; flip-flopping windows merged.
pub fn tracklist(
    segments: &[Segment],
    release: Option<&musicbrainz::Release>,
    tracks: &[TrackMatch],
    match_threshold: u8,
) -> Vec<crate::tracklist::Entry> {
    tracklist_for_job(segments, release, tracks, match_threshold, None)
}

pub(crate) fn tracklist_for_job(
    segments: &[Segment],
    release: Option<&musicbrainz::Release>,
    tracks: &[TrackMatch],
    match_threshold: u8,
    job: Option<&crate::model::Job>,
) -> Vec<crate::tracklist::Entry> {
    let flat: Vec<&musicbrainz::Track> = release
        .map(|r| r.media.iter().flat_map(|m| &m.tracks).collect())
        .unwrap_or_default();
    let entries: Vec<crate::tracklist::Entry> = segments
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let matched = tracks
                .get(i)
                .filter(|t| !t.unmatched)
                .and_then(|t| t.track)
                .and_then(|t| flat.get(t));
            let (artist, title) = match matched {
                Some(t) => (Some(t.artist.clone()), Some(t.title.clone())),
                None => s
                    .matches
                    .iter()
                    .filter(|m| m.score * 100.0 >= f64::from(match_threshold))
                    .flat_map(|m| m.recordings.iter())
                    .find(|r| r.title.is_some())
                    .map(|r| {
                        let artist = r
                            .artists
                            .iter()
                            .map(|a| a.name.as_str())
                            .collect::<Vec<_>>();
                        (
                            (!artist.is_empty()).then(|| artist.join(", ")),
                            r.title.clone(),
                        )
                    })
                    .unwrap_or((None, None)),
            };
            crate::tracklist::Entry {
                start_ms: s.start_ms,
                artist,
                title: job
                    .and_then(|j| j.cue_title(i))
                    .map(str::to_owned)
                    .or(title),
            }
        })
        .collect();
    // Repeated fingerprint windows can be noise. Explicit cuts are separate tracks,
    // even if two neighboring tracks have the same title or no title at all.
    if job.is_some_and(|j| j.hand_points) {
        entries
    } else {
        crate::tracklist::merge(&entries)
    }
}
