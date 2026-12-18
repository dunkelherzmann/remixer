//! Split points of a long file (§3.1–3.3, §4's Snap to Silence), from one [`Analysis`] of it: analysis only, the
//! cutting is R10's.
//!
//! - [`release_points`]: the matched release's track lengths give each split point's offset, re-snapped to the
//!   quietest point within ±10 s; with none, the offset stays and the point is marked "Check split point".
//! - [`detect_silence`] and [`gaps`]: Detect Silence, a split point in the middle of each gap.
//! - [`strongest`]: a known number of tracks keeps the longest gaps.
//! - [`trim`]: leading and trailing silence of a track, cut down to a padding.
//!
//! Loudness comes in 10 ms frames ([`Analysis::db`]); a frame is quiet when it is below the silence threshold.

use std::ops::Range;

use crate::audio::{Analysis, FRAME_MS};
use crate::model::{Track, SNAP_WINDOW_MS};

/// A silence this long starts the next side or disc (§3.2): the needle lifted and the record turned over. Gaps
/// between tracks on a record last 1–5 s (The Slip's longest is under 5 s).
pub const SIDE_SILENCE_MS: u64 = 8_000;

/// The shortest quiet stretch a snap takes: a single quiet frame is a dip inside the music, not a pause.
pub const MIN_QUIET_MS: u64 = 20;

/// A stretch of the file quieter than the threshold, between two sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gap {
    pub start_ms: u64,
    pub end_ms: u64,
}

impl Gap {
    pub fn len_ms(&self) -> u64 {
        self.end_ms - self.start_ms
    }

    pub fn middle_ms(&self) -> u64 {
        (self.start_ms + self.end_ms) / 2
    }
}

/// A split point as this module proposes it; the job gives it an id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    pub at_ms: u64,
    /// "Check split point": no quiet point near the release's offset, so it kept the offset (§3.1).
    pub check: bool,
    /// The next side or disc starts here (§3.2).
    pub starts_side: bool,
    /// Set end times (§4): the track before ends here; the audio up to `at_ms` goes into no file.
    pub gap_from_ms: Option<u64>,
}

fn quiet_below(threshold_db: i16) -> f32 {
    threshold_db as f32
}

/// The runs of quiet frames in `frames`, as frame ranges, in order.
fn runs(db: &[f32], frames: Range<usize>, threshold: f32) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut f = frames.start;
    while f < frames.end {
        if db[f] < threshold {
            let s = f;
            while f < frames.end && db[f] < threshold {
                f += 1;
            }
            out.push(s..f);
        } else {
            f += 1;
        }
    }
    out
}

/// Detect Silence's gaps (§3.1 point 3): stretches quieter than `threshold_db` for at least `min_ms`. Silence at
/// the file's start or end is no gap: nothing is split off there.
pub fn gaps(a: &Analysis, threshold_db: i16, min_ms: u64) -> Vec<Gap> {
    let n = a.db.len();
    runs(&a.db, 0..n, quiet_below(threshold_db))
        .into_iter()
        .filter(|r| r.start > 0 && r.end < n)
        .map(|r| Gap {
            start_ms: r.start as u64 * FRAME_MS,
            end_ms: r.end as u64 * FRAME_MS,
        })
        .filter(|g| g.len_ms() >= min_ms)
        .collect()
}

/// Detect Silence: a split point in the middle of each gap; a gap of [`SIDE_SILENCE_MS`] or more starts a side.
pub fn detect_silence(a: &Analysis, threshold_db: i16, min_ms: u64) -> Vec<Point> {
    gaps(a, threshold_db, min_ms)
        .into_iter()
        .map(|g| Point {
            at_ms: g.middle_ms(),
            check: false,
            starts_side: g.len_ms() >= SIDE_SILENCE_MS,
            gap_from_ms: None,
        })
        .collect()
}

/// A known number of tracks (§3.1 point 4): the `tracks − 1` longest gaps, in the file's order (of equal gaps the
/// earlier), and how many split points are still missing when there are fewer gaps than that.
pub fn strongest(found: &[Gap], tracks: u32) -> (Vec<Gap>, u32) {
    let want = tracks.saturating_sub(1) as usize;
    let mut by_length: Vec<Gap> = found.to_vec();
    by_length.sort_by_key(|g| (std::cmp::Reverse(g.len_ms()), g.start_ms));
    by_length.truncate(want);
    by_length.sort_by_key(|g| g.start_ms);
    let missing = want.saturating_sub(by_length.len()) as u32;
    (by_length, missing)
}

/// Snap to Silence (§4): the middle of the quietest gap within ±10 s of `at_ms` that lies strictly between the
/// neighbouring split points `between` (the file's start and end at the ends), or `None` when there is none.
///
/// The quietest gap is the longest stretch below the threshold of at least [`MIN_QUIET_MS`]; each 10 ms of distance
/// from `at_ms` counts against it as 1 ms of length, so of two gaps alike the nearer wins. The silence a neighbour
/// sits in, and silence running into the file's start or end, are not taken.
pub fn snap_point(a: &Analysis, at_ms: u64, threshold_db: i16, between: Range<u64>) -> Option<u64> {
    quietest_gap(a, at_ms, threshold_db, between).map(|g| g.middle_ms())
}

/// [`snap_point`]'s gap, clipped to the window.
fn quietest_gap(a: &Analysis, at_ms: u64, threshold_db: i16, between: Range<u64>) -> Option<Gap> {
    let n = a.db.len();
    if at_ms >= a.length_ms() || !(between.start < at_ms && at_ms < between.end) {
        return None;
    }
    let to_frame = |ms: u64| (ms / FRAME_MS).min(n as u64) as usize;
    // Whole frames inside the window, and after / before the neighbours' own frames.
    let after = to_frame(between.start);
    let before = to_frame(between.end);
    let lo = (at_ms.saturating_sub(SNAP_WINDOW_MS).div_ceil(FRAME_MS) as usize).max(after + 1);
    let hi = to_frame(at_ms + SNAP_WINDOW_MS).min(before);
    if lo >= hi {
        return None;
    }
    let threshold = quiet_below(threshold_db);
    let quiet = |f: usize| f < n && a.db[f] < threshold;
    runs(&a.db, lo..hi, threshold)
        .into_iter()
        .filter(|r| (r.end - r.start) as u64 * FRAME_MS >= MIN_QUIET_MS)
        // Trailing silence of the file (the window starts after frame 0), or a neighbour's own silence carrying on
        // into the window.
        .filter(|r| r.end < n)
        .filter(|r| !(r.start == after + 1 && quiet(after)))
        .filter(|r| !(r.end == before && quiet(before)))
        .map(|r| Gap {
            start_ms: r.start as u64 * FRAME_MS,
            end_ms: r.end as u64 * FRAME_MS,
        })
        // Highest score; then the nearer; then the earlier.
        .min_by_key(|g| {
            let distance = g.middle_ms().abs_diff(at_ms);
            (
                distance as i64 - g.len_ms() as i64 * 10,
                distance,
                g.start_ms,
            )
        })
}

/// Where the silence that runs up to `from_ms` really ends: a snap sees only its window, a turned record's silence
/// can run on past it.
fn silence_end(a: &Analysis, from_ms: u64, threshold_db: i16) -> u64 {
    let threshold = quiet_below(threshold_db);
    let from = (from_ms / FRAME_MS) as usize;
    let quiet = a.db[from..].iter().take_while(|&&d| d < threshold).count();
    (from + quiet) as u64 * FRAME_MS
}

/// The letters a release numbers a side with: "B" of "B1", nothing for "7".
fn side_of(number: &str) -> &str {
    let end = number
        .find(|c: char| !c.is_alphabetic())
        .unwrap_or(number.len());
    &number[..end]
}

/// A whole album, allowing for rounded durations and encoder padding.
pub fn album_fits(length_ms: u64, tracks: &[Track]) -> bool {
    let count = tracks.len() as u64;
    if count < 2 || count > length_ms {
        return false;
    }
    let tolerance = (length_ms / 100).min(count.min(10) * 1000);
    tracks
        .iter()
        .try_fold(0_u64, |sum, t| {
            if t.length_ms == 0 {
                None
            } else {
                sum.checked_add(t.length_ms)
            }
        })
        .is_some_and(|sum| sum.abs_diff(length_ms) <= tolerance)
}

/// Explicit album order. Each search starts from the cumulative published time, so
/// a late snap cannot move the rest of the album. Reserve room for short tracks.
pub(crate) fn album_points(
    a: &Analysis,
    tracks: &[Track],
    threshold_db: i16,
) -> Option<Vec<Point>> {
    let end = a.length_ms();
    if !album_fits(end, tracks) {
        return None;
    }
    let mut offset = 0;
    let mut prev = 0;
    let mut points = Vec::with_capacity(tracks.len() - 1);
    for (i, pair) in tracks.windows(2).enumerate() {
        let (track, next) = (&pair[0], &pair[1]);
        offset += track.length_ms;
        let last = end - (tracks.len() - 1 - i) as u64;
        let expected = offset.min(last);
        let before = (offset + next.length_ms).min(last + 1);
        let snap = snap_point(a, expected, threshold_db, prev..before);
        let at_ms = snap.unwrap_or(expected);
        points.push(Point {
            at_ms,
            check: snap.is_none(),
            starts_side: next.disc != track.disc || side_of(&next.number) != side_of(&track.number),
            gap_from_ms: None,
        });
        prev = at_ms;
    }
    Some(points)
}

/// The split points the matched release's tracks give (§3.1 point 2): each offset is where the track before it
/// starts plus its length, re-snapped to the quietest point within ±10 s; with none, it keeps the offset and is
/// marked. A track starts at the file's start, at the end of the gap its split point snapped to (its first sound),
/// or at a kept offset: so a lead-in, a record turned over or a slightly slow turntable doesn't shift the tracks
/// after it. A side or disc starts where the release's media or side letters change
/// (§3.2). The points stop at the file's end, and at a track of unknown length (0), after which no offset is known.
pub fn release_points(a: &Analysis, tracks: &[Track], threshold_db: i16) -> Vec<Point> {
    let end = a.length_ms();
    // Where the track starts, and the split point before it.
    let (mut start, mut prev) = (0, 0);
    let mut out = Vec::new();
    for pair in tracks.windows(2) {
        let (track, next) = (&pair[0], &pair[1]);
        let offset = start + track.length_ms;
        if track.length_ms == 0 || offset >= end {
            break;
        }
        let gap = quietest_gap(a, offset, threshold_db, prev..end);
        let at_ms = gap.map_or(offset, |g| g.middle_ms());
        out.push(Point {
            at_ms,
            check: gap.is_none(),
            starts_side: next.disc != track.disc || side_of(&next.number) != side_of(&track.number),
            gap_from_ms: None,
        });
        start = gap.map_or(offset, |g| silence_end(a, g.end_ms, threshold_db));
        prev = at_ms;
    }
    out
}

/// Trim Silence (§3.3): the part of `start_ms`–`end_ms` from its first sound to its last, with `padding_ms` of the
/// silence kept at each end. A track with no sound (or none in the file) is kept as it is, never made empty.
pub fn trim(
    a: &Analysis,
    start_ms: u64,
    end_ms: u64,
    threshold_db: i16,
    padding_ms: u64,
) -> (u64, u64) {
    let end_ms_in_file = end_ms.min(a.length_ms());
    if start_ms >= end_ms_in_file {
        return (start_ms, end_ms);
    }
    let threshold = quiet_below(threshold_db);
    let from = (start_ms / FRAME_MS) as usize;
    let to = (end_ms_in_file.div_ceil(FRAME_MS) as usize).min(a.db.len());
    let loud = |f: &usize| a.db[*f] >= threshold;
    let (Some(first), Some(last)) = ((from..to).find(loud), (from..to).rev().find(loud)) else {
        return (start_ms, end_ms);
    };
    let sound_start = first as u64 * FRAME_MS;
    let sound_end = (last as u64 + 1) * FRAME_MS;
    (
        sound_start.saturating_sub(padding_ms).max(start_ms),
        (sound_end + padding_ms).min(end_ms_in_file),
    )
}
