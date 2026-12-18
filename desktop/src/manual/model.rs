//! What Edit Tags… shows and does, apart from drawing it: each album field's values over the ticked songs, the rows'
//! values, Number from…, moving rows, pasted titles, the warnings and the count of changes. The draft is the core's
//! (`hrx_core::model::ManualDraft`); the order of the rows lives here, since moving a row never renumbers it.
use hrx_core::model::{
    CurrentTags, FieldEdit, ManualDraft, ManualRow, ManualSong, RowSource, SharedFields,
};

/// An album detail, entered once for the ticked songs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shared {
    Album,
    AlbumArtist,
    Artist,
    Year,
    Genre,
    Disc,
    DiscTotal,
    TrackTotal,
}

impl Shared {
    pub const ALL: [Shared; 8] = [
        Shared::Album,
        Shared::AlbumArtist,
        Shared::Artist,
        Shared::Year,
        Shared::Genre,
        Shared::Disc,
        Shared::DiscTotal,
        Shared::TrackTotal,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Shared::Album => "Album",
            Shared::AlbumArtist => "Album artist",
            Shared::Artist => "Track artist",
            Shared::Year => "Year",
            Shared::Genre => "Genre",
            Shared::Disc => "Disc number",
            Shared::DiscTotal => "Disc count",
            Shared::TrackTotal => "Tracks on disc",
        }
    }

    pub fn numeric(self) -> bool {
        matches!(self, Shared::Disc | Shared::DiscTotal | Shared::TrackTotal)
    }

    pub fn edit(self, s: &SharedFields) -> &FieldEdit {
        match self {
            Shared::Album => &s.album,
            Shared::AlbumArtist => &s.album_artist,
            Shared::Artist => &s.artist,
            Shared::Year => &s.date,
            Shared::Genre => &s.genre,
            Shared::Disc => &s.disc,
            Shared::DiscTotal => &s.disc_total,
            Shared::TrackTotal => &s.track_total,
        }
    }

    pub fn edit_mut(self, s: &mut SharedFields) -> &mut FieldEdit {
        match self {
            Shared::Album => &mut s.album,
            Shared::AlbumArtist => &mut s.album_artist,
            Shared::Artist => &mut s.artist,
            Shared::Year => &mut s.date,
            Shared::Genre => &mut s.genre,
            Shared::Disc => &mut s.disc,
            Shared::DiscTotal => &mut s.disc_total,
            Shared::TrackTotal => &mut s.track_total,
        }
    }

    /// The song's value before the draft.
    pub fn current(self, t: &CurrentTags) -> Option<String> {
        let n = |v: Option<u32>| v.map(|n| n.to_string());
        match self {
            Shared::Album => t.album.clone(),
            Shared::AlbumArtist => t.album_artist.clone(),
            Shared::Artist => t.artist.clone(),
            Shared::Year => t.date.clone(),
            Shared::Genre => t.genre.clone(),
            Shared::Disc => n(t.disc),
            Shared::DiscTotal => n(t.disc_total),
            Shared::TrackTotal => n(t.track_total),
        }
        .filter(|v| !v.trim().is_empty())
    }
}

/// A song's own value in the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Column {
    Title,
    Number,
    Artist,
    Disc,
}

impl Column {
    pub fn edit(self, r: &ManualRow) -> &FieldEdit {
        match self {
            Column::Title => &r.title,
            Column::Number => &r.track,
            Column::Artist => &r.artist,
            Column::Disc => &r.disc,
        }
    }

    fn edit_mut(self, r: &mut ManualRow) -> &mut FieldEdit {
        match self {
            Column::Title => &mut r.title,
            Column::Number => &mut r.track,
            Column::Artist => &mut r.artist,
            Column::Disc => &mut r.disc,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Column::Title => "Title",
            Column::Number => "No.",
            Column::Artist => "Artist",
            Column::Disc => "Disc",
        }
    }
}

pub fn songs(n: usize) -> String {
    format!("{n} {}", if n == 1 { "song" } else { "songs" })
}

/// Whether the draft writes the song.
pub fn ticked(draft: &ManualDraft, song: &ManualSong) -> bool {
    draft.selection.is_empty() || draft.selection.contains(&song.file_id)
}

/// Ticks or unticks a song's file. The last ticked song can't be unticked: a draft always writes something.
pub fn tick(draft: &mut ManualDraft, all: &[ManualSong], file: u64, on: bool) {
    let mut files: Vec<u64> = Vec::new();
    for s in all {
        if !files.contains(&s.file_id) {
            files.push(s.file_id);
        }
    }
    let mut chosen: Vec<u64> = files
        .iter()
        .copied()
        .filter(|f| draft.selection.is_empty() || draft.selection.contains(f))
        .collect();
    if on {
        if !chosen.contains(&file) {
            chosen.push(file);
        }
    } else if chosen.len() > 1 {
        chosen.retain(|f| *f != file);
    }
    chosen.sort_by_key(|f| files.iter().position(|x| x == f));
    draft.selection = if chosen.len() == files.len() {
        Vec::new()
    } else {
        chosen
    };
}

/// Each distinct value a field has over `songs` (None: the song has none), most songs first, then in song order.
pub fn values(field: Shared, songs: &[&ManualSong]) -> Vec<(Option<String>, usize)> {
    let mut out: Vec<(Option<String>, usize)> = Vec::new();
    for s in songs {
        let v = field.current(&s.tags);
        match out.iter_mut().find(|(x, _)| *x == v) {
            Some((_, n)) => *n += 1,
            None => out.push((v, 1)),
        }
    }
    out.sort_by_key(|v| std::cmp::Reverse(v.1));
    out
}

/// What a field's box holds when it isn't being typed in: the value it sets, or the songs' common value.
pub fn shared_text(field: Shared, draft: &ManualDraft, songs: &[&ManualSong]) -> String {
    match field.edit(&draft.shared) {
        FieldEdit::Set(v) => v.clone(),
        FieldEdit::Remove => String::new(),
        FieldEdit::Keep => match values(field, songs).as_slice() {
            [(Some(v), _)] => v.clone(),
            _ => String::new(),
        },
    }
}

/// Typing in a field's box: a value sets it, an empty box or the common value keeps the songs' values. Clearing never
/// removes a tag; Remove has to be chosen.
pub fn typed_shared(field: Shared, text: &str, songs: &[&ManualSong]) -> FieldEdit {
    let common = match values(field, songs).as_slice() {
        [(v, _)] => v.clone(),
        _ => None,
    };
    let t = text.trim();
    if t.is_empty() || Some(t) == common.as_deref() {
        FieldEdit::Keep
    } else {
        FieldEdit::Set(t.to_owned())
    }
}

/// The line under a field: what it does to the ticked songs.
pub fn shared_note(field: Shared, draft: &ManualDraft, songs: &[&ManualSong]) -> String {
    let n = songs.len();
    match field.edit(&draft.shared) {
        FieldEdit::Set(_) => format!("Sets {}", self::songs(n)),
        FieldEdit::Remove => format!("Removes {} from {}", field.label(), self::songs(n)),
        FieldEdit::Keep => match values(field, songs).as_slice() {
            [(Some(_), _)] if n == 1 => "Kept as it is".into(),
            [(Some(_), _)] => format!("Same on all {n}"),
            [(None, _)] => "Not set".into(),
            _ => "Keeps each song’s value".into(),
        },
    }
}

fn number(v: &str) -> Option<u32> {
    v.trim().parse::<u32>().ok().filter(|n| *n > 0)
}

/// The value a row ends with, as the write resolves it: the row's own, else the album field's, else the song's.
pub fn resolved(draft: &ManualDraft, song: &ManualSong, column: Column) -> Option<String> {
    let own = draft.row(song.source).map(|r| column.edit(r).clone());
    let shared = match column {
        Column::Artist => Some(Shared::Artist),
        Column::Disc => Some(Shared::Disc),
        _ => None,
    };
    let current = match column {
        Column::Title => song.tags.title.clone(),
        Column::Number => song.tags.track.map(|n| n.to_string()),
        Column::Artist => song.tags.artist.clone(),
        Column::Disc => song.tags.disc.map(|n| n.to_string()),
    };
    match own.unwrap_or_default() {
        FieldEdit::Set(v) => Some(v),
        FieldEdit::Remove => None,
        FieldEdit::Keep => match shared.map(|f| f.edit(&draft.shared).clone()) {
            Some(FieldEdit::Set(v)) => Some(v),
            Some(FieldEdit::Remove) => None,
            _ => current,
        },
    }
    .filter(|v| !v.trim().is_empty())
}

/// The value a cell shows before it is typed in. Title and No. show the song's value; Artist and Disc only an
/// override, the value they inherit being drawn grey behind an empty box.
pub fn row_text(draft: &ManualDraft, song: &ManualSong, column: Column) -> String {
    match column {
        Column::Title | Column::Number => resolved(draft, song, column).unwrap_or_default(),
        Column::Artist | Column::Disc => match draft.row(song.source).map(|r| column.edit(r)) {
            Some(FieldEdit::Set(v)) => v.clone(),
            _ => String::new(),
        },
    }
}

/// The grey value behind an empty Artist or Disc cell: what the row inherits.
pub fn inherited(draft: &ManualDraft, song: &ManualSong, column: Column) -> String {
    let mut bare = draft.clone();
    if let Some(r) = bare.rows.iter_mut().find(|r| r.source == song.source) {
        *column.edit_mut(r) = FieldEdit::Keep;
    }
    resolved(&bare, song, column).unwrap_or_default()
}

/// Sets one cell of a row; the row goes when it edits nothing.
pub fn set_row(draft: &mut ManualDraft, source: RowSource, column: Column, edit: FieldEdit) {
    if !draft.rows.iter().any(|r| r.source == source) {
        draft.rows.push(ManualRow::new(source));
    }
    for r in draft.rows.iter_mut().filter(|r| r.source == source) {
        *column.edit_mut(r) = edit.clone();
    }
    draft.rows.retain(|r| {
        [Column::Title, Column::Number, Column::Artist, Column::Disc]
            .iter()
            .any(|c| !c.edit(r).is_keep())
    });
}

/// Typing in a cell: an empty cell, or the value the song starts with, keeps it.
pub fn typed_row(draft: &mut ManualDraft, song: &ManualSong, column: Column, text: &str) {
    let t = text.trim();
    let start = match column {
        Column::Title => song.tags.title.clone(),
        Column::Number => song.tags.track.map(|n| n.to_string()),
        Column::Artist | Column::Disc => None,
    };
    let edit = if t.is_empty() || Some(t) == start.as_deref() {
        FieldEdit::Keep
    } else {
        FieldEdit::Set(t.to_owned())
    };
    set_row(draft, song.source, column, edit);
}

/// Number from…: numbers the ticked rows in the order shown from `start`, starting again on each disc.
pub fn number_from(draft: &mut ManualDraft, all: &[ManualSong], order: &[usize], start: u32) {
    let mut next: Vec<(Option<String>, u32)> = Vec::new();
    for &i in order {
        let song = &all[i];
        if !ticked(draft, song) {
            continue;
        }
        let disc = resolved(draft, song, Column::Disc);
        let n = match next.iter_mut().find(|(d, _)| *d == disc) {
            Some((_, n)) => {
                *n += 1;
                *n
            }
            None => {
                next.push((disc, start));
                start
            }
        };
        let edit = if song.tags.track == Some(n) {
            FieldEdit::Keep
        } else {
            FieldEdit::Set(n.to_string())
        };
        set_row(draft, song.source, Column::Number, edit);
    }
}

/// Moves the row at `pos` of the order one place up (-1) or down (1). Its number stays. The new place, if it moved.
pub fn move_row(order: &mut [usize], pos: usize, delta: isize) -> Option<usize> {
    let to = pos.checked_add_signed(delta).filter(|t| *t < order.len())?;
    order.swap(pos, to);
    Some(to)
}

/// Pasting several lines in a title: each line titles one row, from the row at `pos` down, in the order shown. Nothing
/// changes when there are more lines than rows.
pub fn paste_titles(
    draft: &mut ManualDraft,
    all: &[ManualSong],
    order: &[usize],
    pos: usize,
    text: &str,
) -> Result<usize, String> {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .skip_while(|l| l.is_empty())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let room = order.len().saturating_sub(pos);
    if lines.len() > room {
        return Err(format!(
            "{} lines but {} from this one: nothing pasted.",
            lines.len(),
            songs(room)
        ));
    }
    for (line, &i) in lines.iter().zip(&order[pos..]) {
        typed_row(draft, &all[i], Column::Title, line);
    }
    Ok(lines.len())
}

fn and_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// What the ticked rows need before they're written well. None of these blocks Apply.
pub fn warnings(draft: &ManualDraft, all: &[ManualSong]) -> Vec<String> {
    let ticked: Vec<&ManualSong> = all.iter().filter(|s| ticked(draft, s)).collect();
    let mut out = Vec::new();
    let name =
        |s: &ManualSong| resolved(draft, s, Column::Title).unwrap_or_else(|| s.file_name.clone());
    let discs: Vec<Option<String>> = ticked
        .iter()
        .map(|s| resolved(draft, s, Column::Disc))
        .collect();
    let several_discs = discs.iter().any(|d| *d != discs[0]);
    let mut seen: Vec<(Option<String>, u32)> = Vec::new();
    for (s, disc) in ticked.iter().zip(&discs) {
        let Some(n) = resolved(draft, s, Column::Number).and_then(|v| number(&v)) else {
            continue;
        };
        if seen.contains(&(disc.clone(), n)) {
            continue;
        }
        seen.push((disc.clone(), n));
        let same: Vec<String> = ticked
            .iter()
            .zip(&discs)
            .filter(|(o, d)| {
                *d == disc && resolved(draft, o, Column::Number).and_then(|v| number(&v)) == Some(n)
            })
            .map(|(o, _)| name(o))
            .collect();
        if same.len() > 1 {
            let place = match disc.as_deref().filter(|_| several_discs) {
                Some(d) => format!("Disc {d} number {n}"),
                None => format!("Number {n}"),
            };
            let times = if same.len() == 2 {
                "twice".to_owned()
            } else {
                format!("{} times", same.len())
            };
            out.push(format!("{place} is used {times}: {}.", and_list(&same)));
        }
    }
    let untitled: Vec<String> = ticked
        .iter()
        .filter(|s| resolved(draft, s, Column::Title).is_none())
        .map(|s| match resolved(draft, s, Column::Number) {
            Some(n) => format!("Track {n}"),
            None => s.file_name.clone(),
        })
        .collect();
    match untitled.len() {
        0 => {}
        1 => out.push(format!("{} has no title.", untitled[0])),
        _ => out.push(format!("{} have no title.", and_list(&untitled))),
    }
    let total = match &draft.shared.track_total {
        FieldEdit::Set(v) => number(v),
        _ => None,
    };
    for s in &ticked {
        let total = total.or(match draft.shared.track_total {
            FieldEdit::Keep => s.tags.track_total,
            _ => None,
        });
        let n = resolved(draft, s, Column::Number).and_then(|v| number(&v));
        if let (Some(total), Some(n)) = (total, n) {
            if n > total {
                out.push(format!(
                    "Tracks on disc is {total}, lower than number {n} ({}).",
                    name(s)
                ));
                break;
            }
        }
    }
    out
}

/// The cells the warnings and the refused numbers name, by song (its index in `all`) and column: they get an amber
/// frame. A ticked song's number used twice on its disc or above Tracks on disc, its empty title, and any number or
/// disc that isn't a number above 0.
pub fn flagged(draft: &ManualDraft, all: &[ManualSong]) -> Vec<(usize, Column)> {
    let num = |s: &ManualSong| resolved(draft, s, Column::Number).and_then(|v| number(&v));
    let total = match &draft.shared.track_total {
        FieldEdit::Set(v) => number(v),
        _ => None,
    };
    let mut out = Vec::new();
    for (i, s) in all.iter().enumerate() {
        for column in [Column::Number, Column::Disc] {
            if let Some(FieldEdit::Set(v)) = draft.row(s.source).map(|r| column.edit(r)) {
                if number(v).is_none() {
                    out.push((i, column));
                }
            }
        }
        if !ticked(draft, s) {
            continue;
        }
        if resolved(draft, s, Column::Title).is_none() {
            out.push((i, Column::Title));
        }
        let Some(n) = num(s) else { continue };
        let disc = resolved(draft, s, Column::Disc);
        let twice = all.iter().enumerate().any(|(j, o)| {
            j != i
                && ticked(draft, o)
                && num(o) == Some(n)
                && resolved(draft, o, Column::Disc) == disc
        });
        let total = total.or(match draft.shared.track_total {
            FieldEdit::Keep => s.tags.track_total,
            _ => None,
        });
        if (twice || total.is_some_and(|t| n > t)) && !out.contains(&(i, Column::Number)) {
            out.push((i, Column::Number));
        }
    }
    out
}

/// Numbers that can't be written: the write would refuse them, so Apply waits until they're fixed.
pub fn invalid(draft: &ManualDraft, all: &[ManualSong]) -> Option<String> {
    for field in Shared::ALL.iter().filter(|f| f.numeric()) {
        if let FieldEdit::Set(v) = field.edit(&draft.shared) {
            if number(v).is_none() {
                return Some(format!("{}: “{v}” isn’t a number above 0.", field.label()));
            }
        }
    }
    for s in all {
        for column in [Column::Number, Column::Disc] {
            if let Some(FieldEdit::Set(v)) = draft.row(s.source).map(|r| column.edit(r)) {
                if number(v).is_none() {
                    return Some(format!(
                        "{} of {}: “{v}” isn’t a number above 0.",
                        column.label(),
                        s.file_name
                    ));
                }
            }
        }
    }
    None
}

/// The line over Cancel and Apply: what Apply changes.
pub fn changes(draft: &ManualDraft, all: &[ManualSong]) -> String {
    let fields = Shared::ALL
        .iter()
        .filter(|f| !f.edit(&draft.shared).is_keep())
        .count()
        + usize::from(draft.cover != hrx_core::model::CoverEdit::Keep);
    let n = all.iter().filter(|s| ticked(draft, s)).count();
    let rows = draft
        .rows
        .iter()
        .filter(|r| all.iter().any(|s| s.source == r.source && ticked(draft, s)))
        .count();
    let fields_text = format!("{fields} {}", if fields == 1 { "field" } else { "fields" });
    let rows_text = format!("{rows} song {}", if rows == 1 { "row" } else { "rows" });
    match (fields, rows) {
        (0, 0) => "No changes yet.".into(),
        (_, 0) => format!("Changes {fields_text} on {}.", songs(n)),
        (0, _) => format!("Changes {rows_text}."),
        _ => format!("Changes {fields_text} on {} and {rows_text}.", songs(n)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: u64, title: Option<&str>, track: Option<u32>, artist: &str) -> ManualSong {
        ManualSong {
            source: RowSource::File(id),
            file_id: id,
            file_name: format!("track{id:02}.flac"),
            length_ms: 200_000,
            tags: CurrentTags {
                title: title.map(Into::into),
                artist: Some(artist.into()),
                album: Some("tidewater".into()),
                genre: Some("Folk".into()),
                track,
                track_total: Some(12),
                disc: Some(1),
                ..Default::default()
            },
            suggested_title: None,
            cover: None,
        }
    }

    fn album() -> Vec<ManualSong> {
        vec![
            song(1, Some("Salt Road"), Some(1), "Mara Lind"),
            song(2, Some("Harbour Lights"), Some(2), "Mara Lind"),
            song(3, Some("Kestrel"), Some(3), "Mara Lind & Oskar Vey"),
            song(4, None, None, "Oskar Vey"),
        ]
    }

    fn refs(all: &[ManualSong]) -> Vec<&ManualSong> {
        all.iter().collect()
    }

    #[test]
    fn a_field_keeps_varies_sets_and_removes_with_counts() {
        let all = album();
        let mut d = ManualDraft::default();
        let s = refs(&all);
        assert_eq!(shared_text(Shared::Album, &d, &s), "tidewater");
        assert_eq!(shared_note(Shared::Album, &d, &s), "Same on all 4");
        assert_eq!(shared_text(Shared::Artist, &d, &s), "");
        assert_eq!(
            shared_note(Shared::Artist, &d, &s),
            "Keeps each song’s value"
        );
        assert_eq!(
            values(Shared::Artist, &s),
            vec![
                (Some("Mara Lind".into()), 2),
                (Some("Mara Lind & Oskar Vey".into()), 1),
                (Some("Oskar Vey".into()), 1)
            ]
        );
        // Typing the common value, or clearing the box, keeps; anything else sets.
        assert_eq!(
            typed_shared(Shared::Album, "tidewater", &s),
            FieldEdit::Keep
        );
        assert_eq!(typed_shared(Shared::Album, "  ", &s), FieldEdit::Keep);
        d.shared.album = typed_shared(Shared::Album, "Tidewater Songs ", &s);
        assert_eq!(d.shared.album, FieldEdit::Set("Tidewater Songs".into()));
        assert_eq!(shared_note(Shared::Album, &d, &s), "Sets 4 songs");
        d.shared.genre = FieldEdit::Remove;
        assert_eq!(
            shared_note(Shared::Genre, &d, &s),
            "Removes Genre from 4 songs"
        );
        assert_eq!(shared_text(Shared::Genre, &d, &s), "");
        assert_eq!(shared_note(Shared::Disc, &d, &[&all[0]]), "Kept as it is");
        assert_eq!(shared_note(Shared::Year, &d, &s), "Not set");
    }

    #[test]
    fn unticking_leaves_a_song_out_but_never_the_last() {
        let all = album();
        let mut d = ManualDraft::default();
        tick(&mut d, &all, 2, false);
        assert_eq!(d.selection, vec![1, 3, 4]);
        assert!(!ticked(&d, &all[1]));
        tick(&mut d, &all, 2, true);
        assert!(d.selection.is_empty(), "all ticked again means all");
        for id in [1, 2, 3, 4] {
            tick(&mut d, &all, id, false);
        }
        assert_eq!(d.selection, vec![4]);
    }

    #[test]
    fn a_row_inherits_the_album_artist_until_it_sets_its_own() {
        let all = album();
        let mut d = ManualDraft::default();
        assert_eq!(row_text(&d, &all[0], Column::Artist), "");
        assert_eq!(inherited(&d, &all[0], Column::Artist), "Mara Lind");
        d.shared.artist = FieldEdit::Set("Various".into());
        assert_eq!(inherited(&d, &all[0], Column::Artist), "Various");
        typed_row(&mut d, &all[3], Column::Artist, "Oskar Vey");
        assert_eq!(
            resolved(&d, &all[3], Column::Artist).as_deref(),
            Some("Oskar Vey")
        );
        // A later album change leaves the override alone.
        d.shared.artist = FieldEdit::Set("Mara Lind".into());
        assert_eq!(
            resolved(&d, &all[3], Column::Artist).as_deref(),
            Some("Oskar Vey")
        );
        assert_eq!(row_text(&d, &all[3], Column::Artist), "Oskar Vey");
        // Typing a song's own title back keeps it, and an empty row is dropped.
        typed_row(&mut d, &all[0], Column::Title, "Salt Road");
        assert!(d.row(all[0].source).is_none());
    }

    #[test]
    fn number_from_counts_in_the_shown_order_and_again_per_disc() {
        let all = album();
        let mut d = ManualDraft::default();
        set_row(
            &mut d,
            all[2].source,
            Column::Disc,
            FieldEdit::Set("2".into()),
        );
        set_row(
            &mut d,
            all[3].source,
            Column::Disc,
            FieldEdit::Set("2".into()),
        );
        let mut order = vec![0, 1, 2, 3];
        assert_eq!(move_row(&mut order, 3, -1), Some(2));
        assert_eq!(order, vec![0, 1, 3, 2]);
        assert_eq!(move_row(&mut order, 0, -1), None);
        // Moving doesn't renumber.
        assert_eq!(resolved(&d, &all[2], Column::Number).as_deref(), Some("3"));
        number_from(&mut d, &all, &order, 1);
        let n = |i: usize| resolved(&d, &all[i], Column::Number);
        assert_eq!((n(0), n(1)).0.as_deref(), Some("1"));
        assert_eq!(n(1).as_deref(), Some("2"));
        assert_eq!(
            n(3).as_deref(),
            Some("1"),
            "disc 2 starts again, in the order shown"
        );
        assert_eq!(n(2).as_deref(), Some("2"));
        // Songs that already had their number keep it as theirs.
        assert!(d.row(all[0].source).is_none_or(|r| r.track.is_keep()));
        // An unticked song isn't numbered.
        let mut e = ManualDraft::default();
        tick(&mut e, &all, 1, false);
        number_from(&mut e, &all, &[0, 1, 2, 3], 5);
        assert_eq!(resolved(&e, &all[0], Column::Number), Some("1".into()));
        assert_eq!(resolved(&e, &all[1], Column::Number), Some("5".into()));
    }

    #[test]
    fn pasted_lines_title_the_rows_below_after_checking_the_count() {
        let all = album();
        let mut d = ManualDraft::default();
        let order = [0, 1, 2, 3];
        assert_eq!(
            paste_titles(&mut d, &all, &order, 2, "Kestrel\nFogbound\n\n"),
            Ok(2)
        );
        assert_eq!(
            resolved(&d, &all[3], Column::Title).as_deref(),
            Some("Fogbound")
        );
        assert!(
            d.row(all[2].source).is_none(),
            "its own title again keeps it"
        );
        let before = d.clone();
        assert_eq!(
            paste_titles(&mut d, &all, &order, 3, "a\nb"),
            Err("2 lines but 1 song from this one: nothing pasted.".into())
        );
        assert_eq!(d, before);
    }

    #[test]
    fn warnings_name_doubled_numbers_missing_titles_and_short_totals() {
        let all = album();
        let mut d = ManualDraft::default();
        assert_eq!(
            warnings(&d, &all),
            vec!["track04.flac has no title.".to_owned()]
        );
        typed_row(&mut d, &all[3], Column::Number, "2");
        typed_row(&mut d, &all[3], Column::Title, "Fogbound");
        assert_eq!(
            warnings(&d, &all),
            vec!["Number 2 is used twice: Harbour Lights and Fogbound.".to_owned()]
        );
        typed_row(&mut d, &all[3], Column::Disc, "2");
        assert!(warnings(&d, &all).is_empty(), "disc 2 has its own numbers");
        d.shared.track_total = FieldEdit::Set("2".into());
        assert_eq!(
            warnings(&d, &all),
            vec!["Tracks on disc is 2, lower than number 3 (Kestrel).".to_owned()]
        );
        // An unticked song isn't counted.
        tick(&mut d, &all, 3, false);
        assert!(warnings(&d, &all).is_empty());
    }

    #[test]
    fn the_cells_a_warning_names_are_flagged() {
        let all = album();
        let mut d = ManualDraft::default();
        assert_eq!(flagged(&d, &all), vec![(3, Column::Title)]);
        typed_row(&mut d, &all[3], Column::Number, "2");
        typed_row(&mut d, &all[3], Column::Title, "Fogbound");
        assert_eq!(
            flagged(&d, &all),
            vec![(1, Column::Number), (3, Column::Number)]
        );
        typed_row(&mut d, &all[3], Column::Disc, "two");
        assert_eq!(flagged(&d, &all), vec![(3, Column::Disc)]);
        typed_row(&mut d, &all[3], Column::Disc, "2");
        d.shared.track_total = FieldEdit::Set("2".into());
        assert_eq!(flagged(&d, &all), vec![(2, Column::Number)]);
        tick(&mut d, &all, 3, false);
        assert!(
            flagged(&d, &all).is_empty(),
            "an unticked song isn't flagged"
        );
    }

    #[test]
    fn numbers_that_cant_be_written_hold_apply() {
        let all = album();
        let mut d = ManualDraft::default();
        assert_eq!(invalid(&d, &all), None);
        d.shared.disc_total = FieldEdit::Set("two".into());
        assert_eq!(
            invalid(&d, &all).unwrap(),
            "Disc count: “two” isn’t a number above 0."
        );
        d.shared.disc_total = FieldEdit::Keep;
        typed_row(&mut d, &all[1], Column::Number, "0");
        assert_eq!(
            invalid(&d, &all).unwrap(),
            "No. of track02.flac: “0” isn’t a number above 0."
        );
    }

    #[test]
    fn the_count_says_what_apply_changes() {
        let all = album();
        let mut d = ManualDraft::default();
        assert_eq!(changes(&d, &all), "No changes yet.");
        d.shared.album = FieldEdit::Set("Tidewater Songs".into());
        d.shared.genre = FieldEdit::Remove;
        assert_eq!(changes(&d, &all), "Changes 2 fields on 4 songs.");
        typed_row(&mut d, &all[3], Column::Title, "Fogbound");
        d.cover = hrx_core::model::CoverEdit::Remove;
        assert_eq!(
            changes(&d, &all),
            "Changes 3 fields on 4 songs and 1 song row."
        );
    }
}

/// How many values the draft sets or removes by hand, a picked or removed cover counting as one: what Find album
/// automatically would drop.
pub fn typed(draft: &ManualDraft) -> usize {
    let shared = Shared::ALL
        .iter()
        .filter(|f| *f.edit(&draft.shared) != FieldEdit::Keep)
        .count();
    let rows: usize = draft
        .rows
        .iter()
        .map(|r| {
            [Column::Title, Column::Number, Column::Artist, Column::Disc]
                .iter()
                .filter(|c| *c.edit(r) != FieldEdit::Keep)
                .count()
        })
        .sum();
    let cover = usize::from(draft.cover != hrx_core::model::CoverEdit::Keep);
    shared + rows + cover
}
