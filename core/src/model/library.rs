//! History and Trash (spec §10.6, §11).

use serde::{Deserialize, Serialize};

use super::Id;

/// A finished job in History, newest first, with Undo and where its files went.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: Id,
    pub title: String,
    pub artist: String,
    pub what: Done,
    /// When it was written (milliseconds since 1970).
    pub when_ms: u64,
    /// "Music/Joni Mitchell/Blue (1971)/", or the tracklist's file.
    pub folder: String,
    /// When Undo was used (milliseconds since 1970); then Undo is gone and the files are in the Trash.
    pub undone_ms: Option<u64>,
}

/// What a finished job did, for its History line ("10 tracks tagged as copies", "A long file split into 9 tracks").
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Done {
    Split { tracks: u32 },
    TaggedAsCopies { tracks: u32 },
    TaggedInPlace { tracks: u32 },
    TracklistOnly { lines: u32 },
}

impl HistoryEntry {
    pub fn can_undo(&self) -> bool {
        self.undone_ms.is_none()
    }
}

/// An item in the app's Trash (Android has none for ordinary files): a job's files together, or one file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrashItem {
    pub id: Id,
    /// "Thriller", "Mix 2026-10.txt".
    pub title: String,
    pub files: u32,
    pub bytes: u64,
    /// Where they were written, so Restore puts them back.
    pub folder: String,
    pub why: TrashedBy,
    pub when_ms: u64,
}

/// Why something is in the Trash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrashedBy {
    /// History's Undo took a job's written files away.
    Undo { history_id: Id },
    /// A job's output was deleted by hand.
    Deleted,
}
