//! Pairing the job's files with an edition's tracks, and bringing the chosen fields into the hand-made draft
//! (docs/studies/manual-tagging.md, "Search explicitly"; build order step 3).
//!
//! [`suggest`] pairs each file or part with at most one track, in this order: the track it is already matched to
//! (its MusicBrainz track or recording ID), then its disc and track number when the lengths agree (or one is
//! unknown), then the closest
//! length, then a title found only once. A pair whose lengths differ by more than [`CLOSE_MS`] is flagged
//! questionable. Files left over stay unmatched and tracks left over are listed, so unequal counts never force a pair.
//! The user can reassign or clear any pair ([`Pairing::assign`]).
//!
//! [`import_release`] and [`import_song`] put only the chosen fields into a copy of the draft and list every value the
//! user had typed that the import replaces, so the preview shows them apart and Cancel (keeping the old draft) loses
//! nothing. They never touch the selection, the cover, the IDs or the cuts.

use crate::model::{FieldEdit, ManualDraft, ManualRow, RowSource};

use super::search::Appearance;
use super::Release;

/// Lengths this close (either way) agree.
pub const CLOSE_MS: u64 = 3_000;
/// Lengths further apart than this never pair by length alone.
pub const TOLERANCE_MS: u64 = 10_000;

/// What the job knows of one file or part before the pairing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalTrack {
    pub source: RowSource,
    pub disc: Option<u32>,
    pub number: Option<u32>,
    pub title: Option<String>,
    pub length_ms: Option<u64>,
    /// The MusicBrainz track and recording it is already matched to, if any.
    pub track_id: Option<String>,
    pub recording_id: Option<String>,
}

/// A track of the edition: its disc (medium position) and its place on that disc.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackRef {
    pub disc: u32,
    pub position: u32,
    pub id: String,
}

/// Why a pair was suggested.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairReason {
    /// The file was already matched to this track or its recording.
    Existing,
    Number,
    Length,
    Title,
    /// The user chose it.
    Chosen,
    /// No track: the file stays unmatched.
    Unmatched,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pair {
    pub source: RowSource,
    pub track: Option<TrackRef>,
    pub reason: PairReason,
    /// The track's length minus the file's, when both are known.
    pub length_gap_ms: Option<i64>,
    /// The lengths differ by more than [`CLOSE_MS`]: worth a look before importing.
    pub questionable: bool,
}

/// One pair per file or part, in the job's order, and the edition's tracks no file took.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pairing {
    pub pairs: Vec<Pair>,
    pub unused: Vec<TrackRef>,
}

/// The fields an import may set; each is off until the user ticks it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImportFields {
    pub album: bool,
    pub album_artist: bool,
    pub date: bool,
    /// The first genre (MusicBrainz's genres are user votes; they stay editable).
    pub genre: bool,
    /// Disc number per file and disc count.
    pub discs: bool,
    /// Tracks on the disc, when every paired file is on one disc.
    pub track_total: bool,
    pub titles: bool,
    pub numbers: bool,
    /// Each file's track artist.
    pub artists: bool,
}

impl ImportFields {
    pub fn all() -> ImportFields {
        ImportFields {
            album: true,
            album_artist: true,
            date: true,
            genre: true,
            discs: true,
            track_total: true,
            titles: true,
            numbers: true,
            artists: true,
        }
    }
}

/// A draft field: a shared one (`row` is `None`) or a row's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftField {
    Album,
    AlbumArtist,
    Artist,
    Date,
    Genre,
    Disc,
    DiscTotal,
    TrackTotal,
    Title,
    Track,
}

/// A value the user had set (or removed) by hand that the import replaces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replaced {
    pub row: Option<RowSource>,
    pub field: DraftField,
    /// What the user had typed; `None` for a deliberate Remove.
    pub typed: Option<String>,
    pub imported: String,
}

/// The draft after an import, and the typed values it replaced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Imported {
    pub draft: ManualDraft,
    pub replaced: Vec<Replaced>,
}

/// The suggested pairing of `local` with `release`'s tracks (the release from [`super::MusicBrainz::release`], with
/// its tracks).
pub fn suggest(local: &[LocalTrack], release: &Release) -> Pairing {
    let tracks: Vec<(TrackRef, &super::Track)> = release
        .media
        .iter()
        .flat_map(|m| {
            m.tracks.iter().map(move |t| {
                (
                    TrackRef {
                        disc: m.position,
                        position: t.position,
                        id: t.id.clone(),
                    },
                    t,
                )
            })
        })
        .collect();
    let one_disc = release.media.len() == 1;
    let mut taken = vec![false; tracks.len()];
    let mut chosen: Vec<Option<(usize, PairReason)>> = vec![None; local.len()];
    let gap = |l: &LocalTrack, t: &super::Track| match (l.length_ms, t.length_ms) {
        (Some(a), Some(b)) => Some(b as i64 - a as i64),
        _ => None,
    };

    // 1. The track it is already matched to, then the first free track of its recording.
    for (i, l) in local.iter().enumerate() {
        let by_track = l
            .track_id
            .as_ref()
            .and_then(|id| tracks.iter().position(|(r, _)| &r.id == id));
        let by_recording = || {
            l.recording_id.as_ref().and_then(|id| {
                (0..tracks.len()).find(|&k| !taken[k] && &tracks[k].1.recording_id == id)
            })
        };
        if let Some(k) = by_track.filter(|&k| !taken[k]).or_else(by_recording) {
            taken[k] = true;
            chosen[i] = Some((k, PairReason::Existing));
        }
    }
    // 2. Disc and number, when the lengths don't disagree. Without a disc, only a one-disc edition can tell.
    for (i, l) in local.iter().enumerate() {
        if chosen[i].is_some() {
            continue;
        }
        let Some(number) = l.number else { continue };
        let disc = match l.disc {
            Some(d) => d,
            None if one_disc => release.media[0].position,
            None => continue,
        };
        let found = (0..tracks.len())
            .find(|&k| !taken[k] && tracks[k].0.disc == disc && tracks[k].0.position == number);
        if let Some(k) = found {
            // A number from a mistaken earlier match is common: unless the lengths agree, leave it to step 3.
            if gap(l, tracks[k].1).is_none_or(|g| g.unsigned_abs() <= CLOSE_MS) {
                taken[k] = true;
                chosen[i] = Some((k, PairReason::Number));
            }
        }
    }
    // 3. The closest lengths, closest pairs first; a tie goes to the same title, then to the job's order.
    let mut candidates: Vec<(u64, bool, usize, usize)> = Vec::new();
    for (i, l) in local.iter().enumerate() {
        if chosen[i].is_some() {
            continue;
        }
        for (k, (_, t)) in tracks.iter().enumerate() {
            if taken[k] {
                continue;
            }
            if let Some(g) = gap(l, t)
                .map(i64::unsigned_abs)
                .filter(|&g| g <= TOLERANCE_MS)
            {
                let same_title = l.title.as_deref().map(normalize) == Some(normalize(&t.title));
                candidates.push((g, !same_title, i, k));
            }
        }
    }
    candidates.sort();
    for (_, _, i, k) in candidates {
        if chosen[i].is_none() && !taken[k] {
            taken[k] = true;
            chosen[i] = Some((k, PairReason::Length));
        }
    }
    // 4. A title that only one free track has.
    for (i, l) in local.iter().enumerate() {
        if chosen[i].is_some() {
            continue;
        }
        let Some(title) = l.title.as_deref().map(normalize).filter(|t| !t.is_empty()) else {
            continue;
        };
        let same: Vec<usize> = (0..tracks.len())
            .filter(|&k| !taken[k] && normalize(&tracks[k].1.title) == title)
            .collect();
        if let [k] = same[..] {
            taken[k] = true;
            chosen[i] = Some((k, PairReason::Title));
        }
    }

    let pairs = local
        .iter()
        .zip(&chosen)
        .map(|(l, c)| match c {
            Some((k, reason)) => {
                let g = gap(l, tracks[*k].1);
                Pair {
                    source: l.source,
                    track: Some(tracks[*k].0.clone()),
                    reason: *reason,
                    length_gap_ms: g,
                    questionable: g.is_some_and(|g| g.unsigned_abs() > CLOSE_MS),
                }
            }
            None => Pair {
                source: l.source,
                track: None,
                reason: PairReason::Unmatched,
                length_gap_ms: None,
                questionable: false,
            },
        })
        .collect();
    let unused = tracks
        .iter()
        .zip(&taken)
        .filter(|(_, t)| !**t)
        .map(|((r, _), _)| r.clone())
        .collect();
    Pairing { pairs, unused }
}

impl Pairing {
    /// The user pairs `source` with `track` (or clears it with `None`). A track can pair with one file only: the file
    /// that had it becomes unmatched. `release` gives the lengths for the new gap.
    pub fn assign(
        &mut self,
        source: RowSource,
        track: Option<TrackRef>,
        local: &[LocalTrack],
        release: &Release,
    ) {
        if let Some(t) = &track {
            for p in self.pairs.iter_mut() {
                if p.source != source && p.track.as_ref() == Some(t) {
                    p.track = None;
                    p.reason = PairReason::Unmatched;
                    p.length_gap_ms = None;
                    p.questionable = false;
                }
            }
        }
        let length = |t: &TrackRef| find(release, t).and_then(|t| t.length_ms);
        let local_length = local
            .iter()
            .find(|l| l.source == source)
            .and_then(|l| l.length_ms);
        if let Some(p) = self.pairs.iter_mut().find(|p| p.source == source) {
            p.length_gap_ms = match (&track, local_length) {
                (Some(t), Some(a)) => length(t).map(|b| b as i64 - a as i64),
                _ => None,
            };
            p.questionable = p.length_gap_ms.is_some_and(|g| g.unsigned_abs() > CLOSE_MS);
            p.reason = if track.is_some() {
                PairReason::Chosen
            } else {
                PairReason::Unmatched
            };
            p.track = track;
        }
        let used: Vec<&TrackRef> = self.pairs.iter().filter_map(|p| p.track.as_ref()).collect();
        self.unused = release
            .media
            .iter()
            .flat_map(|m| {
                m.tracks.iter().map(move |t| TrackRef {
                    disc: m.position,
                    position: t.position,
                    id: t.id.clone(),
                })
            })
            .filter(|t| !used.contains(&t))
            .collect();
    }
}

/// The chosen fields of `release` put into a copy of `draft`: the shared ones from the edition, the row ones from each
/// paired track. Files without a track keep their rows as they are.
pub fn import_release(
    draft: &ManualDraft,
    release: &Release,
    pairing: &Pairing,
    fields: ImportFields,
) -> Imported {
    let mut out = Importer {
        draft: draft.clone(),
        replaced: Vec::new(),
    };
    let s = &mut out.draft.shared;
    let mut shared: Vec<(DraftField, &mut FieldEdit, Option<String>)> = Vec::new();
    let paired: Vec<(&Pair, &TrackRef)> = pairing
        .pairs
        .iter()
        .filter_map(|p| p.track.as_ref().map(|t| (p, t)))
        .collect();
    let discs: Vec<u32> = {
        let mut d: Vec<u32> = paired.iter().map(|(_, t)| t.disc).collect();
        d.sort();
        d.dedup();
        d
    };
    if fields.album {
        shared.push((DraftField::Album, &mut s.album, Some(release.title.clone())));
    }
    if fields.album_artist {
        shared.push((
            DraftField::AlbumArtist,
            &mut s.album_artist,
            Some(release.artist.clone()),
        ));
    }
    if fields.date {
        shared.push((DraftField::Date, &mut s.date, release.date.clone()));
    }
    if fields.genre {
        shared.push((
            DraftField::Genre,
            &mut s.genre,
            release.genres.first().cloned(),
        ));
    }
    if fields.discs {
        shared.push((
            DraftField::DiscTotal,
            &mut s.disc_total,
            Some(release.media.len().to_string()),
        ));
    }
    if fields.track_total {
        let total = match discs[..] {
            [disc] => release
                .media
                .iter()
                .find(|m| m.position == disc)
                .map(|m| m.track_count.to_string()),
            _ => None,
        };
        shared.push((DraftField::TrackTotal, &mut s.track_total, total));
    }
    let mut replaced = Vec::new();
    for (field, edit, value) in shared {
        if let Some(value) = value.filter(|v| !v.trim().is_empty()) {
            set(edit, None, field, value, &mut replaced);
        }
    }
    out.replaced = replaced;
    for (pair, t) in paired {
        let Some(track) = find(release, t) else {
            continue;
        };
        let mut row_values: Vec<(DraftField, String)> = Vec::new();
        if fields.titles {
            row_values.push((DraftField::Title, track.title.clone()));
        }
        if fields.numbers {
            row_values.push((DraftField::Track, t.position.to_string()));
        }
        if fields.artists {
            row_values.push((DraftField::Artist, track.artist.clone()));
        }
        if fields.discs {
            row_values.push((DraftField::Disc, t.disc.to_string()));
        }
        out.set_row(pair.source, row_values);
    }
    Imported {
        draft: out.draft,
        replaced: out.replaced,
    }
}

/// A song search's appearance put into one row: the chosen title, number, artist and disc.
pub fn import_song(
    draft: &ManualDraft,
    source: RowSource,
    artist: &str,
    appearance: &Appearance,
    fields: ImportFields,
) -> Imported {
    let mut out = Importer {
        draft: draft.clone(),
        replaced: Vec::new(),
    };
    let mut values = Vec::new();
    if fields.titles {
        values.push((DraftField::Title, appearance.title.clone()));
    }
    if fields.numbers && appearance.track > 0 {
        values.push((DraftField::Track, appearance.track.to_string()));
    }
    if fields.artists {
        values.push((DraftField::Artist, artist.to_string()));
    }
    if fields.discs && appearance.disc > 0 {
        values.push((DraftField::Disc, appearance.disc.to_string()));
    }
    out.set_row(source, values);
    Imported {
        draft: out.draft,
        replaced: out.replaced,
    }
}

struct Importer {
    draft: ManualDraft,
    replaced: Vec<Replaced>,
}

impl Importer {
    fn set_row(&mut self, source: RowSource, values: Vec<(DraftField, String)>) {
        let values: Vec<_> = values
            .into_iter()
            .filter(|(_, v)| !v.trim().is_empty())
            .collect();
        if values.is_empty() {
            return;
        }
        let at = match self.draft.rows.iter().position(|r| r.source == source) {
            Some(at) => at,
            None => {
                self.draft.rows.push(ManualRow::new(source));
                self.draft.rows.len() - 1
            }
        };
        let row = &mut self.draft.rows[at];
        for (field, value) in values {
            let edit = match field {
                DraftField::Title => &mut row.title,
                DraftField::Track => &mut row.track,
                DraftField::Artist => &mut row.artist,
                DraftField::Disc => &mut row.disc,
                _ => continue,
            };
            set(edit, Some(source), field, value, &mut self.replaced);
        }
    }
}

/// Sets `edit` to `value`, noting a typed value or a deliberate Remove that it replaces.
fn set(
    edit: &mut FieldEdit,
    row: Option<RowSource>,
    field: DraftField,
    value: String,
    replaced: &mut Vec<Replaced>,
) {
    let typed = match &*edit {
        FieldEdit::Keep => None,
        FieldEdit::Set(old) if *old == value => None,
        FieldEdit::Set(old) => Some(Some(old.clone())),
        FieldEdit::Remove => Some(None),
    };
    if let Some(typed) = typed {
        replaced.push(Replaced {
            row,
            field,
            typed,
            imported: value.clone(),
        });
    }
    *edit = FieldEdit::Set(value);
}

fn find<'a>(release: &'a Release, t: &TrackRef) -> Option<&'a super::Track> {
    release
        .media
        .iter()
        .find(|m| m.position == t.disc)?
        .tracks
        .iter()
        .find(|k| k.id == t.id)
}

/// A title for comparing: lower case, letters and digits only.
fn normalize(title: &str) -> String {
    title
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests;
