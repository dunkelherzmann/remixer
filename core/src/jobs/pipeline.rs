//! The work a job does away from the queue's lock: analysing a long file, finding its split points, fingerprinting,
//! looking up and scoring (R12's [`crate::identify`]), grouping a batch's tracks, and fetching the cover of the
//! release in use. Every lookup goes through [`Outside`].

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::audio::{analyse, Analysis, MonoReader};
use crate::fingerprint::{fingerprint_spans, Span};
use crate::identify::{
    self, group, look_up, look_up_tracks, match_tracks, segments_until, to_model, Group,
    Identified, IdentifyError, Levels, LongFile, Order, Phase, Segment, Silence, TrackFile,
    TrackMatch,
};
use crate::model::{Hints, JobKind, Settings, SplitPoint};
use crate::split::{self, Point};
use crate::tags;

use super::Outside;

/// What a job needs done next by the worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Need {
    /// From the start: a long file analysed and identified (from its split points when it has some); tracks looked
    /// up and grouped by album (the first group stays this job, each other becomes a job of its own).
    Start,
    /// As Start, without grouping: tracks already grouped (or moved by hand) are looked up again as they are.
    Lookup,
    /// A long file's split points changed: its segments fingerprinted and looked up again, then scored.
    Segments,
    /// The hints changed: the candidates scored again from the lookups already made.
    Score,
    /// The user picked a release: fetched when not yet, the tracks matched to it (a long file split again by its
    /// lengths unless its split points were set by hand).
    Pick,
}

/// A snapshot of what a stage needs, taken under the lock.
pub(crate) struct Input {
    pub kind: JobKind,
    pub need: Need,
    pub paths: Vec<PathBuf>,
    pub hints: Hints,
    pub points: Vec<SplitPoint>,
    /// The last track's end, when set (§4).
    pub end_ms: Option<u64>,
    pub hand_points: bool,
    pub analysis: Option<Arc<Analysis>>,
    pub segments: Vec<Segment>,
    pub release_id: Option<String>,
    pub album_timings: bool,
    pub known: Option<Identified>,
    pub settings: Settings,
    /// The job is tagged by hand (a draft is saved).
    pub manual: bool,
    /// The first stage since the queue was reopened.
    pub reopened: bool,
}

impl Input {
    /// A long file tagged by hand, reopened: its parts are found again from the audio alone, with no fingerprint or
    /// lookup, since the draft supplies the tags. A later retry looks up as usual.
    fn analysis_only(&self) -> bool {
        self.manual
            && self.reopened
            && self.kind == JobKind::SplitLongFile
            && matches!(self.need, Need::Start | Need::Lookup)
    }
}

/// What a stage found.
pub(crate) struct Output {
    pub analysis: Option<Arc<Analysis>>,
    /// A long file's split points, when the stage set them.
    pub points: Option<Vec<Point>>,
    pub segments: Vec<Segment>,
    pub identified: Identified,
    pub matches: Vec<TrackMatch>,
    pub auto_picked: bool,
    pub cover: Option<(String, crate::model::CoverSize, Vec<u8>)>,
    /// Tracks grouped by album: the groups after the first (indices into the stage's files and segments), each to
    /// become a job of its own. The first group is `first`.
    pub groups: Vec<Group>,
    pub first: Option<Vec<usize>>,
}

pub(crate) fn path_of(uri: &str) -> PathBuf {
    PathBuf::from(uri.strip_prefix("file://").unwrap_or(uri))
}

fn order(kind: JobKind) -> Order {
    match kind {
        JobKind::SplitLongFile => Order::InOrder,
        JobKind::TagTracks => Order::AnyOrder,
    }
}

pub(crate) fn analysed(path: &Path) -> Result<Arc<Analysis>, IdentifyError> {
    let mut reader = MonoReader::open_path(path)?;
    Ok(Arc::new(analyse(&mut reader, |_| {})?))
}

fn to_points(points: &[SplitPoint]) -> Vec<Point> {
    points
        .iter()
        .map(|p| Point {
            at_ms: p.at_ms,
            check: p.check,
            starts_side: p.starts_side,
            gap_from_ms: p.gap_from_ms,
        })
        .collect()
}

/// Runs one stage.
pub(crate) fn run(
    outside: &dyn Outside,
    mut input: Input,
    progress: &mut dyn FnMut(Phase, usize, usize),
) -> Result<Output, IdentifyError> {
    let levels = Levels::from(&input.settings);
    let mut out = match input.kind {
        JobKind::SplitLongFile => long_file(outside, &mut input, levels, progress)?,
        JobKind::TagTracks => tracks(outside, &input, levels, progress)?,
    };
    match choose(outside, &input, levels, &mut out) {
        // Offline, a saved release can't be fetched again; the draft's values stand without it.
        Err(e) if e.retries() && input.analysis_only() => {}
        r => r?,
    }
    // On reopening, an explicit choice may come only from the release
    // cache, absent from both search results and their grouped versions.
    if let Some(id) = input.release_id.as_deref() {
        let found = &mut out.identified;
        if !found
            .candidates
            .iter()
            .any(|c| c.release.id == id || c.versions.iter().any(|v| v.release_id == id))
        {
            if let Some(release) = found.release() {
                found.candidates.push(crate::model::Candidate {
                    release: to_model(release),
                    score: 0,
                    versions: vec![],
                });
            }
        }
    }
    out.cover = match out.identified.picked.as_deref() {
        // A cover that can't be fetched costs only the cover.
        Some(id) => outside
            .front_cover(id, input.settings.cover_size)
            .ok()
            .flatten()
            .map(|bytes| (id.to_owned(), input.settings.cover_size, bytes)),
        None => None,
    };
    Ok(out)
}

pub(super) fn complete_tracklist(release: &crate::musicbrainz::Release) -> bool {
    // Missing positions default to zero. Accept unnumbered lists only when
    // every entry is unnumbered. Numbered lists must be in playback order.
    fn ordered<T>(items: &[T], position: impl Fn(&T) -> u32) -> bool {
        !items.is_empty()
            && (items.iter().all(|item| position(item) == 0)
                || items
                    .iter()
                    .enumerate()
                    .all(|(i, item)| position(item) as usize == i + 1))
    }

    ordered(&release.media, |disc| disc.position)
        && release.media.iter().all(|disc| {
            disc.track_count as usize == disc.tracks.len()
                && ordered(&disc.tracks, |track| track.position)
        })
}

pub(super) fn album_tracks(
    release: &crate::musicbrainz::Release,
) -> Result<Vec<crate::model::Track>, IdentifyError> {
    if !complete_tracklist(release) {
        return Err(IdentifyError::Audio("Incomplete album track list".into()));
    }
    Ok(to_model(release).tracks)
}

fn long_file(
    outside: &dyn Outside,
    input: &mut Input,
    levels: Levels,
    progress: &mut dyn FnMut(Phase, usize, usize),
) -> Result<Output, IdentifyError> {
    let path = &input.paths[0];
    let analysis = match &input.analysis {
        Some(a) => a.clone(),
        None => {
            progress(Phase::Fingerprinting, 0, 1);
            analysed(path)?
        }
    };
    let found = |points: Vec<Point>, segments: Vec<Segment>, identified: Identified| Output {
        analysis: Some(analysis.clone()),
        points: Some(points),
        matches: identified.tracks.clone(),
        auto_picked: identified.picked.is_some(),
        segments,
        identified,
        cover: None,
        groups: Vec::new(),
        first: None,
    };
    let points = to_points(&input.points);
    // Ordered by the user. Re-scoring cuts derived from the release itself
    // would manufacture evidence, and a missing fingerprint key costs nothing here.
    if input.album_timings {
        let id = input
            .release_id
            .as_deref()
            .ok_or_else(|| IdentifyError::Audio("Missing album".into()))?;
        let mut identified = match input.known.take() {
            Some(found) => found,
            None => {
                let release = outside.release(id)?;
                Identified {
                    candidates: vec![],
                    picked: None,
                    tracks: vec![],
                    releases: vec![release],
                }
            }
        };
        let segments = segments_until(&points, analysis.length_ms(), input.end_ms);
        identified.picked = Some(id.to_owned());
        let release = identified
            .release()
            .ok_or_else(|| IdentifyError::Audio("Missing album".into()))?;
        let tracks = album_tracks(release)?;
        if tracks.len() != segments.len() || !split::album_fits(analysis.length_ms(), &tracks) {
            return Err(IdentifyError::Audio(
                "The selected album no longer fits this file".into(),
            ));
        }
        identified.tracks = (0..segments.len())
            .map(|i| TrackMatch {
                track: Some(i),
                score: 0,
                unmatched: false,
            })
            .collect();
        let mut out = found(points, segments, identified);
        out.auto_picked = false;
        return Ok(out);
    }
    if input.analysis_only() {
        // Cuts removed by hand leave one track.
        let points = if points.is_empty() && !input.hand_points {
            let silence = Silence::from(&input.settings);
            split::detect_silence(&analysis, silence.threshold_db, silence.min_ms)
        } else {
            points
        };
        let segments = segments_until(&points, analysis.length_ms(), input.end_ms);
        let mut out = found(
            points,
            segments,
            Identified {
                candidates: vec![],
                picked: None,
                tracks: vec![],
                releases: vec![],
            },
        );
        out.auto_picked = false;
        return Ok(out);
    }
    match input.need {
        Need::Start | Need::Lookup if points.is_empty() && !input.hand_points => {
            let LongFile {
                split_points,
                segments,
                identified,
                ..
            } = identify::long_file(
                outside,
                path,
                &analysis,
                &input.hints,
                Silence::from(&input.settings),
                levels,
                progress,
            )?;
            Ok(found(split_points, segments, identified))
        }
        Need::Score if !input.segments.is_empty() => {
            let identified = identify::identify(
                outside,
                &input.segments,
                &input.hints,
                Order::InOrder,
                true,
                &[],
                levels,
            )?;
            Ok(found(points, input.segments.clone(), identified))
        }
        Need::Pick => {
            // Split again by the picked release's lengths, unless the split points were set by hand.
            let release = fetch(outside, input.release_id.as_deref(), &[])?;
            let by_release = match (&release, input.hand_points) {
                (Some(r), false) => split::release_points(
                    &analysis,
                    &to_model(r).tracks,
                    input.settings.silence_threshold_db,
                ),
                _ => points.clone(),
            };
            let same = by_release
                .iter()
                .map(|p| p.at_ms)
                .eq(points.iter().map(|p| p.at_ms));
            if same && !input.segments.is_empty() {
                let identified = identify::identify(
                    outside,
                    &input.segments,
                    &input.hints,
                    Order::InOrder,
                    true,
                    release.as_slice(),
                    levels,
                )?;
                Ok(found(by_release, input.segments.clone(), identified))
            } else {
                let (segments, identified) = from_points(
                    outside,
                    input,
                    &analysis,
                    &by_release,
                    release,
                    levels,
                    progress,
                )?;
                Ok(found(by_release, segments, identified))
            }
        }
        _ => {
            match from_points(outside, input, &analysis, &points, None, levels, progress) {
                Ok((segments, identified)) => Ok(found(points, segments, identified)),
                // Saved cuts and a saved release: let choose() try the release
                // cache when fresh fingerprints or searches need the network.
                Err(e)
                    if e.retries()
                        && input.need == Need::Lookup
                        && input.release_id.is_some()
                        && input.hand_points
                        // Opening Check cuts can decode a restored job before lookup.
                        && input.segments.is_empty() =>
                {
                    let segments = segments_until(&points, analysis.length_ms(), input.end_ms);
                    Ok(found(
                        points,
                        segments,
                        Identified {
                            candidates: vec![],
                            picked: None,
                            tracks: vec![],
                            releases: vec![],
                        },
                    ))
                }
                Err(e) => Err(e),
            }
        }
    }
}

/// A long file's segments between `points`, each fingerprinted from its start and looked up, then scored.
fn from_points(
    outside: &dyn Outside,
    input: &Input,
    analysis: &Analysis,
    points: &[Point],
    seed: Option<crate::musicbrainz::Release>,
    levels: Levels,
    progress: &mut dyn FnMut(Phase, usize, usize),
) -> Result<(Vec<Segment>, Identified), IdentifyError> {
    let mut segments = segments_until(points, analysis.length_ms(), input.end_ms);
    progress(Phase::Fingerprinting, 0, segments.len());
    let spans: Vec<Span> = segments
        .iter()
        .map(|s| Span {
            start_ms: s.start_ms,
            end_ms: Some(s.start_ms + s.length_ms),
        })
        .collect();
    let fingerprints = fingerprint_spans(&input.paths[0], &spans)?;
    look_up(outside, &mut segments, &fingerprints, progress)?;
    let identified = identify::identify(
        outside,
        &segments,
        &input.hints,
        Order::InOrder,
        true,
        seed.as_slice(),
        levels,
    )?;
    Ok((segments, identified))
}

// Infer a track number only from a delimited prefix, never from a year
// or a title like "99Balloons". Embedded tags take precedence.
fn filename_number(path: &Path) -> Option<u32> {
    let stem = path.file_stem()?.to_str()?.trim_start();
    let n = stem.bytes().take_while(u8::is_ascii_digit).count();
    if !(1..=3).contains(&n) {
        return None;
    }
    let rest = stem[n..].trim_start_matches([' ', '.', '-', '_', ')']);
    if rest.is_empty() || rest == &stem[n..] {
        return None;
    }
    stem[..n].parse().ok().filter(|n| *n > 0)
}

#[test]
fn track_numbers_in_names_require_a_separator_and_title() {
    for name in [
        "01 Title.mp3",
        "1. Song.wav",
        "01-Title.ogg",
        "01_track.flac",
    ] {
        assert_eq!(filename_number(Path::new(name)), Some(1));
    }
    for name in [
        "00 Song.mp3",
        "1979 Title.wav",
        "99Balloons.mp3",
        "1-.ogg",
        "音楽.mp3",
    ] {
        assert_eq!(filename_number(Path::new(name)), None);
    }
}

fn tracks(
    outside: &dyn Outside,
    input: &Input,
    levels: Levels,
    progress: &mut dyn FnMut(Phase, usize, usize),
) -> Result<Output, IdentifyError> {
    let looked =
        matches!(input.need, Need::Score | Need::Pick) && input.segments.len() == input.paths.len();
    let segments = if looked {
        input.segments.clone()
    } else {
        let known: Vec<(Option<String>, Option<u32>)> = input
            .paths
            .iter()
            .map(|p| {
                let (album, number) = tags::read(p)
                    .map(|v| (v.album, v.track))
                    .unwrap_or((None, None));
                (album, number.or_else(|| filename_number(p)))
            })
            .collect();
        let files: Vec<(&Path, u64, Option<u32>)> = input
            .paths
            .iter()
            .zip(&known)
            .map(|(p, (_, n))| {
                let len = crate::audio::probe_path(p).map_or(0, |i| i.length_ms);
                (p.as_path(), len, *n)
            })
            .collect();
        let segments = look_up_tracks(outside, &files, progress)?;
        if input.need == Need::Start && input.paths.len() > 1 {
            let info: Vec<TrackFile> = input
                .paths
                .iter()
                .zip(&known)
                .map(|(p, (album, number))| TrackFile {
                    album: album.clone(),
                    folder: p
                        .parent()
                        .map(|d| d.display().to_string())
                        .unwrap_or_default(),
                    number: *number,
                })
                .collect();
            let mut groups = group(&info, &segments);
            if groups.len() > 1 {
                let first = groups.remove(0);
                let mine: Vec<Segment> = first.files.iter().map(|&i| segments[i].clone()).collect();
                let identified = identify::identify(
                    outside,
                    &mine,
                    &input.hints,
                    Order::AnyOrder,
                    false,
                    &[],
                    levels,
                )?;
                return Ok(Output {
                    analysis: None,
                    points: None,
                    matches: identified.tracks.clone(),
                    auto_picked: identified.picked.is_some(),
                    segments,
                    identified,
                    cover: None,
                    groups,
                    first: Some(first.files),
                });
            }
        }
        segments
    };
    let identified = identify::identify(
        outside,
        &segments,
        &input.hints,
        Order::AnyOrder,
        false,
        &[],
        levels,
    )?;
    Ok(Output {
        analysis: None,
        points: None,
        matches: identified.tracks.clone(),
        auto_picked: identified.picked.is_some(),
        segments,
        identified,
        cover: None,
        groups: Vec::new(),
        first: None,
    })
}

/// The release `id`, from `known` or fetched.
fn fetch(
    outside: &dyn Outside,
    id: Option<&str>,
    known: &[crate::musicbrainz::Release],
) -> Result<Option<crate::musicbrainz::Release>, IdentifyError> {
    let Some(id) = id else { return Ok(None) };
    match known.iter().find(|r| r.id == id) {
        Some(r) => Ok(Some(r.clone())),
        None => Ok(Some(outside.release(id)?)),
    }
}

/// The user's release (`release_id`) wins over the automatic pick: fetched when not among the candidates' releases,
/// and the segments matched to it.
fn choose(
    outside: &dyn Outside,
    input: &Input,
    levels: Levels,
    out: &mut Output,
) -> Result<(), IdentifyError> {
    let Some(id) = input.release_id.as_deref() else {
        return Ok(());
    };
    if out.identified.picked.as_deref() == Some(id) {
        return Ok(());
    }
    let release = fetch(outside, Some(id), &out.identified.releases)?.expect("an id");
    let segments: Vec<Segment> = match &out.first {
        Some(files) => files.iter().map(|&i| out.segments[i].clone()).collect(),
        None => out.segments.clone(),
    };
    out.matches = match_tracks(
        &release,
        &segments,
        order(input.kind),
        levels.match_threshold,
    );
    if !out.identified.releases.iter().any(|r| r.id == id) {
        out.identified.releases.push(release);
    }
    out.identified.picked = Some(id.to_string());
    out.identified.tracks = out.matches.clone();
    out.auto_picked = false;
    Ok(())
}
