//! Tagging by hand (docs/studies/manual-tagging.md, "Recommended workflow"): a job's draft of shared fields, rows and
//! cover, saved with the job so it survives navigation and a restart. The job runner resolves it into each file's
//! tags (`jobs::manual`).

use serde::{Deserialize, Serialize};

use super::Id;

/// What a field of the draft does to each file: leave it as the file has it, set it, or take it out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldEdit {
    #[default]
    Keep,
    Set(String),
    Remove,
}

impl FieldEdit {
    pub fn is_keep(&self) -> bool {
        matches!(self, FieldEdit::Keep)
    }
}

/// The values entered once for the whole selection. Each starts at Keep.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedFields {
    pub album: FieldEdit,
    pub album_artist: FieldEdit,
    /// The track artist for every row that doesn't set its own.
    pub artist: FieldEdit,
    /// "1969", "1969-09" or "1969-09-26".
    pub date: FieldEdit,
    /// One genre; several are written as one value.
    pub genre: FieldEdit,
    pub disc: FieldEdit,
    pub disc_total: FieldEdit,
    /// Tracks on the disc.
    pub track_total: FieldEdit,
}

/// What a row is bound to: a file of the job, or the part of a long file that starts at a cut (0 for the first part,
/// as `Job::cue_titles` keys them). A row follows its file or cut, not its place in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RowSource {
    File(Id),
    Segment(Id),
}

/// One file's or part's own values; each overrides the shared field of the same name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManualRow {
    pub source: RowSource,
    #[serde(default)]
    pub title: FieldEdit,
    #[serde(default)]
    pub track: FieldEdit,
    #[serde(default)]
    pub artist: FieldEdit,
    #[serde(default)]
    pub disc: FieldEdit,
}

impl ManualRow {
    pub fn new(source: RowSource) -> ManualRow {
        ManualRow {
            source,
            title: FieldEdit::Keep,
            track: FieldEdit::Keep,
            artist: FieldEdit::Keep,
            disc: FieldEdit::Keep,
        }
    }
}

/// The front cover the write gives every selected file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoverEdit {
    /// Each file keeps the picture it has.
    #[default]
    Keep,
    /// A JPEG or PNG the user picked, staged privately with the job's draft.
    Picked,
    /// The front cover is taken out.
    Remove,
}

/// The MusicBrainz and AcoustID IDs the files already hold. They are never made up; when a draft changes what a
/// file is (its title, artist or album), the preview flags the IDs it keeps for review.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum IdsEdit {
    #[default]
    Keep,
    Remove,
}

/// A job's hand-entered tags.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManualDraft {
    /// The files to write, by id; empty means all of the job's files. Files left out are not touched.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub selection: Vec<Id>,
    #[serde(default)]
    pub shared: SharedFields,
    /// Rows with edits; a file or part without one keeps its values, apart from the shared fields.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<ManualRow>,
    #[serde(default)]
    pub cover: CoverEdit,
    #[serde(default)]
    pub ids: IdsEdit,
}

impl ManualDraft {
    pub fn row(&self, source: RowSource) -> Option<&ManualRow> {
        self.rows.iter().find(|r| r.source == source)
    }
}
