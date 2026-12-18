//! Study step 3's cases: a mistaken automatic choice, duplicate titles, unequal track counts, and an import that
//! keeps what the user typed visible and leaves the old draft whole for Cancel.

use super::*;
use crate::model::{CoverEdit, ManualDraft, ManualRow, RowSource};
use crate::musicbrainz::{parse, Medium, RawRelease, Release, Track};

const OUT_OF_IT: &str = include_str!("../fixtures/rel-outofit.json");
const OK_COMPUTER_VINYL: &str = include_str!("../fixtures/rel-okc-vinyl.json");

fn release(json: &str) -> Release {
    parse::<RawRelease>(json.as_bytes()).unwrap().into_release()
}

fn lengths(r: &Release) -> Vec<u64> {
    r.media[0]
        .tracks
        .iter()
        .map(|t| t.length_ms.unwrap())
        .collect()
}

fn file(n: u64) -> LocalTrack {
    LocalTrack {
        source: RowSource::File(n),
        disc: None,
        number: None,
        title: None,
        length_ms: None,
        track_id: None,
        recording_id: None,
    }
}

fn positions(p: &Pairing) -> Vec<Option<(u32, u32)>> {
    p.pairs
        .iter()
        .map(|p| p.track.as_ref().map(|t| (t.disc, t.position)))
        .collect()
}

#[test]
fn numbers_from_a_mistaken_automatic_choice_give_way_to_the_lengths() {
    // An earlier, wrong edition had a bonus track first: every file's number is one too high, and its IDs aren't on
    // this edition. The lengths are the real tracks'.
    let r = release(OUT_OF_IT);
    let l = lengths(&r);
    let local: Vec<LocalTrack> = (0..10)
        .map(|i| LocalTrack {
            number: Some(i as u32 + 2),
            length_ms: Some(l[i]),
            track_id: Some(format!("wrong-track-{i}")),
            recording_id: Some(format!("wrong-recording-{i}")),
            ..file(i as u64)
        })
        .collect();
    let p = suggest(&local, &r);
    assert_eq!(
        positions(&p),
        (1..=10).map(|n| Some((1, n))).collect::<Vec<_>>()
    );
    assert!(p
        .pairs
        .iter()
        .all(|p| p.reason == PairReason::Length && !p.questionable));
    assert!(p.unused.is_empty());
}

#[test]
fn an_existing_match_wins_over_numbers_and_lengths() {
    let r = release(OUT_OF_IT);
    let t = &r.media[0].tracks;
    let local = vec![
        // Already matched to track 5 by its recording, though its number says 1.
        LocalTrack {
            number: Some(1),
            length_ms: t[0].length_ms,
            recording_id: Some(t[4].recording_id.clone()),
            ..file(0)
        },
        // Matched to track 9 by its track ID.
        LocalTrack {
            track_id: Some(t[8].id.clone()),
            ..file(1)
        },
        // Number 3 with a length that agrees.
        LocalTrack {
            number: Some(3),
            length_ms: t[2].length_ms.map(|l| l + 2_000),
            ..file(2)
        },
    ];
    let p = suggest(&local, &r);
    assert_eq!(positions(&p), [Some((1, 5)), Some((1, 9)), Some((1, 3))]);
    assert_eq!(
        p.pairs.iter().map(|p| p.reason).collect::<Vec<_>>(),
        [
            PairReason::Existing,
            PairReason::Existing,
            PairReason::Number
        ]
    );
    // File 0's own length is track 1's: the pair is kept (it was matched) but flagged.
    assert!(p.pairs[0].questionable);
    assert_eq!(p.pairs[2].length_gap_ms, Some(-2_000));
    assert!(!p.pairs[2].questionable);
    assert_eq!(p.unused.len(), 7);
}

fn duplicate_titles() -> Release {
    let track = |n: u32, title: &str, length: u64| Track {
        id: format!("t{n}"),
        recording_id: format!("r{n}"),
        position: n,
        number: n.to_string(),
        title: title.into(),
        artist: "Band".into(),
        artists: Vec::new(),
        length_ms: Some(length),
        isrcs: Vec::new(),
    };
    let mut r = release(OUT_OF_IT);
    r.media = vec![Medium {
        position: 1,
        format: Some("CD".into()),
        title: None,
        track_count: 4,
        tracks: vec![
            track(1, "Intro", 60_000),
            track(2, "Song", 200_000),
            track(3, "Intro", 90_000),
            track(4, "Outro", 120_000),
        ],
    }];
    r
}

#[test]
fn a_duplicate_title_alone_pairs_nothing_but_lengths_tell_the_two_apart() {
    let r = duplicate_titles();
    let titled = |n, title: &str| LocalTrack {
        title: Some(title.into()),
        ..file(n)
    };
    // Titles only: "Intro" is on two tracks, so neither file guesses; "OUTRO!" is on one.
    let p = suggest(
        &[titled(0, "Intro"), titled(1, "intro"), titled(2, "OUTRO!")],
        &r,
    );
    assert_eq!(positions(&p), [None, None, Some((1, 4))]);
    assert_eq!(p.pairs[2].reason, PairReason::Title);
    assert_eq!(p.pairs[0].reason, PairReason::Unmatched);

    // With lengths each "Intro" goes to its own track, whatever the files' order.
    let timed = |n, length| LocalTrack {
        title: Some("Intro".into()),
        length_ms: Some(length),
        ..file(n)
    };
    let p = suggest(&[timed(0, 91_000), timed(1, 59_500)], &r);
    assert_eq!(positions(&p), [Some((1, 3)), Some((1, 1))]);
    assert_eq!(
        p.unused.iter().map(|t| t.position).collect::<Vec<_>>(),
        [2, 4]
    );
}

#[test]
fn unequal_track_counts_leave_files_unmatched_or_tracks_unused() {
    let r = release(OUT_OF_IT);
    let l = lengths(&r);
    // Twelve files for ten tracks: two have lengths nothing is near.
    let mut local: Vec<LocalTrack> = (0..10)
        .map(|i| LocalTrack {
            length_ms: Some(l[i] + 500),
            ..file(i as u64)
        })
        .collect();
    local.insert(
        3,
        LocalTrack {
            length_ms: Some(30_000),
            ..file(100)
        },
    );
    local.push(LocalTrack {
        length_ms: Some(600_000),
        ..file(101)
    });
    let p = suggest(&local, &r);
    assert_eq!(p.pairs.len(), 12);
    assert_eq!(p.pairs[3].track, None);
    assert_eq!(p.pairs[11].track, None);
    assert_eq!(p.pairs.iter().filter(|p| p.track.is_some()).count(), 10);
    assert!(p.unused.is_empty());

    // Three files for ten tracks: seven are left for the user.
    let p = suggest(&local[..3], &r);
    assert_eq!(positions(&p), [Some((1, 1)), Some((1, 2)), Some((1, 3))]);
    assert_eq!(p.unused.len(), 7);
}

#[test]
fn without_a_disc_a_number_only_pairs_on_a_one_disc_edition() {
    let r = release(OK_COMPUTER_VINYL);
    assert_eq!(r.media.len(), 2);
    let numbered = |n, disc| LocalTrack {
        number: Some(2),
        disc,
        ..file(n)
    };
    let p = suggest(&[numbered(0, None), numbered(1, Some(2))], &r);
    assert_eq!(positions(&p), [None, Some((2, 2))]);
}

#[test]
fn reassigning_a_track_takes_it_from_the_file_that_had_it() {
    let r = release(OUT_OF_IT);
    let l = lengths(&r);
    let local: Vec<LocalTrack> = (0..3)
        .map(|i| LocalTrack {
            length_ms: Some(l[i]),
            ..file(i as u64)
        })
        .collect();
    let mut p = suggest(&local, &r);
    let third = p.pairs[2].track.clone().unwrap();
    p.assign(RowSource::File(0), Some(third.clone()), &local, &r);
    assert_eq!(p.pairs[0].track, Some(third));
    assert_eq!(p.pairs[0].reason, PairReason::Chosen);
    assert!(p.pairs[0].questionable, "track 3 is 8.5 s shorter");
    assert_eq!(p.pairs[2].track, None);
    assert_eq!(p.pairs[2].reason, PairReason::Unmatched);
    assert_eq!(p.unused.len(), 8, "track 1 is free again");
    p.assign(RowSource::File(1), None, &local, &r);
    assert_eq!(p.pairs[1].track, None);
    assert_eq!(p.unused.len(), 9);
}

#[test]
fn an_import_sets_only_the_chosen_fields_and_lists_what_it_replaces() {
    let r = release(OK_COMPUTER_VINYL);
    let side_b: Vec<&Track> = r.media[0]
        .tracks
        .iter()
        .filter(|t| t.number.starts_with('B'))
        .collect();
    let local: Vec<LocalTrack> = side_b
        .iter()
        .enumerate()
        .map(|(i, t)| LocalTrack {
            length_ms: t.length_ms,
            ..file(i as u64)
        })
        .collect();
    let pairing = suggest(&local, &r);
    let mut draft = ManualDraft {
        selection: vec![0, 1],
        cover: CoverEdit::Picked,
        ..ManualDraft::default()
    };
    draft.shared.album = FieldEdit::Set("OK Comp".into());
    draft.shared.genre = FieldEdit::Remove;
    draft.shared.date = FieldEdit::Set("1997".into());
    let mut typed = ManualRow::new(RowSource::File(0));
    typed.title = FieldEdit::Set("my title".into());
    typed.track = FieldEdit::Set(side_b[0].position.to_string());
    draft.rows.push(typed);
    let before = draft.clone();

    let fields = ImportFields {
        album: true,
        titles: true,
        numbers: true,
        discs: true,
        track_total: true,
        ..ImportFields::default()
    };
    let got = import_release(&draft, &r, &pairing, fields);
    assert_eq!(draft, before, "the old draft stays whole for Cancel");
    let d = &got.draft;
    assert_eq!(d.shared.album, FieldEdit::Set("OK Computer".into()));
    assert_eq!(d.shared.disc_total, FieldEdit::Set("2".into()));
    assert_eq!(
        d.shared.track_total,
        FieldEdit::Set(r.media[0].track_count.to_string())
    );
    // Not chosen: untouched, typed or not.
    assert_eq!(d.shared.date, FieldEdit::Set("1997".into()));
    assert_eq!(d.shared.genre, FieldEdit::Remove);
    assert_eq!(d.shared.album_artist, FieldEdit::Keep);
    assert_eq!(
        (d.selection.clone(), d.cover.clone()),
        (vec![0, 1], CoverEdit::Picked)
    );
    for (i, t) in side_b.iter().enumerate() {
        let row = d.row(RowSource::File(i as u64)).unwrap();
        assert_eq!(row.title, FieldEdit::Set(t.title.clone()));
        assert_eq!(row.track, FieldEdit::Set(t.position.to_string()));
        assert_eq!(row.disc, FieldEdit::Set("1".into()));
        assert_eq!(row.artist, FieldEdit::Keep);
    }
    // Only real changes of typed values are listed; the typed track number was already right.
    assert_eq!(
        got.replaced,
        [
            Replaced {
                row: None,
                field: DraftField::Album,
                typed: Some("OK Comp".into()),
                imported: "OK Computer".into(),
            },
            Replaced {
                row: Some(RowSource::File(0)),
                field: DraftField::Title,
                typed: Some("my title".into()),
                imported: side_b[0].title.clone(),
            },
        ]
    );

    // Genre chosen over a deliberate Remove: listed with no typed text.
    let got = import_release(
        &draft,
        &r,
        &pairing,
        ImportFields {
            genre: true,
            ..ImportFields::default()
        },
    );
    if let Some(g) = r.genres.first() {
        assert_eq!(got.draft.shared.genre, FieldEdit::Set(g.clone()));
        assert_eq!(got.replaced[0].typed, None);
    }
}

#[test]
fn files_on_two_discs_get_no_tracks_on_the_disc_and_unpaired_rows_stay() {
    let r = release(OK_COMPUTER_VINYL);
    let pick = |disc: usize, k: usize| r.media[disc].tracks[k].length_ms;
    let local = vec![
        LocalTrack {
            length_ms: pick(0, 0),
            ..file(0)
        },
        LocalTrack {
            length_ms: pick(1, 0),
            ..file(1)
        },
        LocalTrack {
            length_ms: Some(5_000),
            ..file(2)
        },
    ];
    let pairing = suggest(&local, &r);
    let mut draft = ManualDraft::default();
    let mut kept = ManualRow::new(RowSource::File(2));
    kept.title = FieldEdit::Set("hidden track".into());
    draft.rows.push(kept.clone());
    let got = import_release(&draft, &r, &pairing, ImportFields::all());
    assert_eq!(got.draft.shared.track_total, FieldEdit::Keep);
    assert_eq!(
        got.draft.row(RowSource::File(1)).unwrap().disc,
        FieldEdit::Set("2".into())
    );
    assert_eq!(got.draft.row(RowSource::File(2)), Some(&kept));
    assert_eq!(
        got.draft.row(RowSource::File(0)).unwrap().artist,
        FieldEdit::Set("Radiohead".into())
    );
}

#[test]
fn a_song_fills_one_row_only() {
    let mut draft = ManualDraft::default();
    draft.shared.album = FieldEdit::Set("typed album".into());
    let a = Appearance {
        release_id: "x".into(),
        title: "Making Me Nervous".into(),
        disc: 1,
        track: 11,
        number: "11".into(),
        ..Appearance::default()
    };
    let got = import_song(
        &draft,
        RowSource::Segment(4),
        "Brad Sucks",
        &a,
        ImportFields::all(),
    );
    assert_eq!(got.draft.shared, draft.shared);
    assert_eq!(got.draft.rows.len(), 1);
    let row = &got.draft.rows[0];
    assert_eq!(row.source, RowSource::Segment(4));
    assert_eq!(row.title, FieldEdit::Set("Making Me Nervous".into()));
    assert_eq!(row.track, FieldEdit::Set("11".into()));
    assert_eq!(row.artist, FieldEdit::Set("Brad Sucks".into()));
    assert_eq!(row.disc, FieldEdit::Set("1".into()));
    assert!(got.replaced.is_empty());
}
