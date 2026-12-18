//! Jobs, their eight states and the split points of a long file (spec §3, §4, §8, §10).

use serde::{Deserialize, Serialize};

use super::{AudioFile, Hints, Id};

/// A job: one long file to split (with its sides), or a group of tracks of one album (§6), or one track alone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub id: Id,
    pub kind: JobKind,
    /// The release's title once known, else the best guess ("Rumours", "1 track").
    pub title: String,
    /// The line under it ("Fleetwood Mac · long file", "The Beatles · 6 tracks").
    pub subtitle: String,
    pub files: Vec<AudioFile>,
    pub hints: Hints,
    pub state: JobState,
    /// Paused by Pause This Job or Pause All; the state stays where it was.
    pub paused: bool,
    /// The split points of a long file, in order; empty for tracks.
    pub split_points: Vec<SplitPoint>,
    /// Set end times (§4): the last track ends here, before the recording's end; the rest goes into no file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_ms: Option<u64>,
    /// The release in use, once picked (by the user or automatically).
    pub release_id: Option<String>,
    /// The user explicitly chose the release's timings and track order.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub album_timings: bool,
    /// Keep the chosen cuts on reopen, even when one track means no cuts.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hand_points: bool,
    /// "Tracklist only" (§9): a long file's job that writes no tracks.
    pub tracklist_only: bool,
    /// When it was added (milliseconds since 1970), so the queue keeps its order.
    pub added_ms: u64,
    /// Imported titles follow the ID of the cut that starts each track (0 for the first).
    /// Some(empty) still means a sheet supplied the cuts, even for one untitled track.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cue_titles: Option<std::collections::HashMap<Id, String>>,
    /// Tags entered by hand (Edit Tags): written instead of a release's, with or without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manual: Option<super::ManualDraft>,
}

impl Job {
    pub(crate) fn cue_title(&self, index: usize) -> Option<&str> {
        let titles = self.cue_titles.as_ref()?;
        let key = if index == 0 {
            0
        } else {
            self.split_points.get(index - 1)?.id
        };
        titles.get(&key).map(String::as_str)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobKind {
    /// A long file (or the sides of one album): Split, Release, Tags.
    SplitLongFile,
    /// Single tracks: Release, Tags.
    TagTracks,
}

/// A job screen's steps (§10.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Step {
    Split,
    Release,
    Tags,
}

impl JobKind {
    pub fn steps(self) -> Vec<Step> {
        match self {
            JobKind::SplitLongFile => vec![Step::Split, Step::Release, Step::Tags],
            JobKind::TagTracks => vec![Step::Release, Step::Tags],
        }
    }
}

/// How far a step has gone: "Fingerprinting 4 of 6".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    pub done: u32,
    pub total: u32,
}

/// What a job waits for the user to do (§8).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PickReason {
    /// No release scored high enough, or reissues can't be told apart: "Needs your pick: 3 versions".
    Release { candidates: u32 },
    /// Split points with no quiet point near the release's offset: "1 split point to check".
    SplitPoints { to_check: u32 },
    /// Tracks below the match threshold: "2 tracks unmatched".
    Unmatched { tracks: u32 },
}

/// A job's state, the eight of spec §8 in their order: Waiting, Fingerprinting, Looking up, Needs your pick, Ready to
/// write, Writing, Done, Failed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobState {
    Waiting,
    Fingerprinting {
        progress: Progress,
    },
    LookingUp,
    NeedsYourPick {
        reason: PickReason,
    },
    ReadyToWrite,
    Writing {
        progress: Progress,
    },
    /// `folder` is where the files went ("Music/Joni Mitchell/Blue (1971)").
    Done {
        folder: String,
    },
    /// `cause` and `next_step` are the message ("No network", "waits to retry"); `retries` says whether the queue
    /// tries again by itself.
    Failed {
        cause: String,
        next_step: String,
        retries: bool,
    },
}

/// The Queue screen's sections, in the order they show (§10.5: what waits for the user first).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum QueueSection {
    WaitingForYou,
    Running,
    Next,
    Done,
}

/// A move between states that the queue never makes.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("a job can't go from {from} to {to}")]
pub struct BadTransition {
    pub from: &'static str,
    pub to: &'static str,
}

impl JobState {
    /// The state's name, as the spec words it.
    pub fn name(&self) -> &'static str {
        match self {
            JobState::Waiting => "Waiting",
            JobState::Fingerprinting { .. } => "Fingerprinting",
            JobState::LookingUp => "Looking up",
            JobState::NeedsYourPick { .. } => "Needs your pick",
            JobState::ReadyToWrite => "Ready to write",
            JobState::Writing { .. } => "Writing",
            JobState::Done { .. } => "Done",
            JobState::Failed { .. } => "Failed",
        }
    }

    /// True while the job waits for the user: the Queue's badge and the notification count these.
    pub fn waits_for_user(&self) -> bool {
        matches!(self, JobState::NeedsYourPick { .. })
    }

    /// True once nothing more happens unless the user asks (Done, or Failed without a retry).
    pub fn is_finished(&self) -> bool {
        matches!(
            self,
            JobState::Done { .. } | JobState::Failed { retries: false, .. }
        )
    }

    /// Where the job shows on the Queue screen. A failed job that retries waits its turn under Next.
    pub fn section(&self) -> QueueSection {
        match self {
            JobState::NeedsYourPick { .. } | JobState::ReadyToWrite => QueueSection::WaitingForYou,
            JobState::Fingerprinting { .. } | JobState::LookingUp | JobState::Writing { .. } => {
                QueueSection::Running
            }
            JobState::Waiting | JobState::Failed { retries: true, .. } => QueueSection::Next,
            JobState::Done { .. } | JobState::Failed { retries: false, .. } => QueueSection::Done,
        }
    }

    /// Whether the queue may move a job from this state to `to` (§3.1, §5, §8, §11):
    /// - a long file fingerprints its first track, looks it up, then fingerprints each track from its split point,
    ///   so Fingerprinting and Looking up alternate;
    /// - a choice (release, split points, unmatched tracks) stops it at Needs your pick until the user answers;
    /// - writing starts only from Ready to write; Change Release on a Done job goes back to Needs your pick;
    /// - any working state can fail; a failure that retries goes back to Waiting.
    pub fn can_go_to(&self, to: &JobState) -> bool {
        use JobState::*;
        match (self, to) {
            (Waiting, Fingerprinting { .. } | LookingUp) => true,
            (Fingerprinting { .. }, Fingerprinting { .. } | LookingUp | NeedsYourPick { .. }) => {
                true
            }
            (LookingUp, Fingerprinting { .. } | NeedsYourPick { .. } | ReadyToWrite) => true,
            (NeedsYourPick { .. }, NeedsYourPick { .. } | LookingUp | ReadyToWrite) => true,
            // ReadyToWrite to itself: the user picks another release or version (Change Release, §11).
            (ReadyToWrite, ReadyToWrite | Writing { .. } | NeedsYourPick { .. } | LookingUp) => {
                true
            }
            (Writing { .. }, Writing { .. } | Done { .. }) => true,
            (Done { .. }, NeedsYourPick { .. }) => true,
            (Failed { .. }, Waiting) => true,
            (Waiting | Fingerprinting { .. } | LookingUp | Writing { .. }, Failed { .. }) => true,
            // No network while waiting for a lookup: back in line.
            (Fingerprinting { .. } | LookingUp, Waiting) => true,
            _ => false,
        }
    }

    /// Moves to `to` if the queue may (see [`JobState::can_go_to`]).
    pub fn go_to(&mut self, to: JobState) -> Result<(), BadTransition> {
        if !self.can_go_to(&to) {
            return Err(BadTransition {
                from: self.name(),
                to: to.name(),
            });
        }
        *self = to;
        Ok(())
    }
}

/// A split point between two tracks of a long file (§3.1, §4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitPoint {
    pub id: Id,
    pub at_ms: u64,
    /// "Check split point": no quiet point within ±10 s of the release's offset, so it kept the offset (§3.1).
    pub check: bool,
    /// The next side or disc starts here (Side B Starts Here, §3.2).
    pub starts_side: bool,
    /// Set end times (§4): the track before ends here, before `at_ms`; the audio between goes into no file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap_from_ms: Option<u64>,
}

/// How far either side of the release's offset a split point looks for a quiet point (§3.1, W1's proof).
pub const SNAP_WINDOW_MS: u64 = 10_000;

/// The number each track gets from the split points' sides (§3.2): "A1, A2, B1…" for a vinyl release, "1-1, 2-1…" for
/// several discs, "1, 2, 3…" otherwise. `vinyl` follows the matched release's media.
pub fn track_numbers(points: &[SplitPoint], vinyl: bool) -> Vec<String> {
    let mut side = 0usize;
    let mut n = 1u32;
    let mut out = Vec::with_capacity(points.len() + 1);
    let any_side = points.iter().any(|p| p.starts_side);
    let label = |side: usize, n: u32| -> String {
        if !any_side {
            n.to_string()
        } else if vinyl {
            let letter = (b'A' + (side % 26) as u8) as char;
            format!("{letter}{n}")
        } else {
            format!("{}-{n}", side + 1)
        }
    };
    out.push(label(side, n));
    for p in points {
        if p.starts_side {
            side += 1;
            n = 1;
        } else {
            n += 1;
        }
        out.push(label(side, n));
    }
    out
}

/// A track of a long file as the Split step lists it: its number, title and length, and the release's length so a
/// track far from it stands out (§4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Segment {
    pub number: String,
    /// The matched title, or "Track 1" before a match.
    pub title: String,
    pub start_ms: u64,
    pub length_ms: u64,
    pub release_length_ms: Option<u64>,
}

/// How far a segment may be from the release's length before its row shows the warning colour (§4).
pub const LENGTH_WARNING_MS: u64 = 5_000;

impl Segment {
    pub fn length_differs(&self) -> bool {
        self.release_length_ms
            .is_some_and(|r| r.abs_diff(self.length_ms) > LENGTH_WARNING_MS)
    }
}
