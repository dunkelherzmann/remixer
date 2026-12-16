//! What was added on the Import screen (spec §1, §2, §10.1).

use serde::{Deserialize, Serialize};

use super::Id;

/// The three ways to add files (spec §1; dunkelherzmann kept all three).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AddWay {
    /// Split One Long File: one file, or its CUE sheet.
    SplitLongFile,
    /// Tag Tracks: one or many files that are already single tracks.
    TagTracks,
    /// Batch: a folder, or many files mixing both kinds; the app sorts them (§6).
    Batch,
}

/// What one file is, read from the file itself (its length and silences), whichever way it was added.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileKind {
    /// A long recording to split (an album as one file, a vinyl side, a DJ mix).
    LongFile,
    /// A single track that only needs identifying and tagging.
    Track,
}

/// One file the app works on. `uri` is Android's content URI (or a path in tests); the source is never changed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioFile {
    pub id: Id,
    pub uri: String,
    /// The file name as the user sees it.
    pub name: String,
    pub kind: FileKind,
    pub length_ms: u64,
    pub hints: Hints,
}

/// One row of the Import screen: a long file, the sides of one album, some tracks, or a batch folder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AddedItem {
    pub id: Id,
    pub way: AddWay,
    /// "Fleetwood Mac - Rumours (1977) [Vinyl Rip].mp3", "Kind of Blue / Side A.mp3, Side B.mp3", "Music/To sort".
    pub label: String,
    pub what: AddedWhat,
    /// The length of everything in it.
    pub length_ms: u64,
    /// The tags from the file name (§2), or what the files' own tags say.
    pub hints: Hints,
    pub files: Vec<AudioFile>,
}

/// What an Import row holds, for its second line ("Long file · 1:22:10", "2 sides of one album", "Track · 3:58",
/// "Batch · 23 tracks in 3 folders").
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AddedWhat {
    LongFile,
    /// Several files that are the sides or discs of one release (§3.2), joined into one job.
    Sides {
        count: u32,
    },
    Tracks {
        count: u32,
    },
    Batch {
        tracks: u32,
        long_files: u32,
        folders: u32,
    },
}

/// Where the hints came from, so the screen can say "from their tags" or "No tags: identified by fingerprint".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HintSource {
    Tags,
    FileName,
    FolderName,
    /// Nothing to go on: the fingerprints alone decide.
    None,
}

/// A guess read from a name or a tag, with how sure the reading is (0–100).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Guess {
    pub text: String,
    pub confidence: u8,
}

/// The vinyl or disc clue in a name ("vinyl rip", "LP", "Side A", "CD2").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaHint {
    Vinyl,
    Cd,
    Cassette,
    Digital,
}

/// Tags from the file name (spec §2): used to search and rank, never as the answer on their own. Editable on the
/// Release step ("Artist", "Album"), which re-runs the search.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Hints {
    pub artist: Option<Guess>,
    pub album: Option<Guess>,
    pub year: Option<u16>,
    pub media: Option<MediaHint>,
    /// "Side A" or "B": which side or disc this file is, when the name says so.
    pub side: Option<String>,
    /// A batch's artists from the files' tags ("The Beatles, Queen, ABBA"), first the most frequent.
    pub artists_in_batch: Vec<String>,
    pub source: Option<HintSource>,
}

impl Hints {
    /// True when nothing was found: the row says "No tags: identified by fingerprint".
    pub fn is_empty(&self) -> bool {
        self.artist.is_none()
            && self.album.is_none()
            && self.year.is_none()
            && self.media.is_none()
            && self.side.is_none()
            && self.artists_in_batch.is_empty()
    }
}
