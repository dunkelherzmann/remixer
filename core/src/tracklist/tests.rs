use super::*;

fn e(start_ms: u64, artist: &str, title: &str) -> Entry {
    Entry {
        start_ms,
        artist: Some(artist.into()),
        title: Some(title.into()),
    }
}

fn unknown(start_ms: u64) -> Entry {
    Entry {
        start_ms,
        artist: None,
        title: None,
    }
}

#[test]
fn timestamps_mm_ss_then_h_mm_ss_past_an_hour() {
    assert_eq!(timestamp(0), "00:00");
    assert_eq!(timestamp(59_999), "00:59");
    assert_eq!(timestamp(754_000), "12:34");
    assert_eq!(timestamp(3_599_999), "59:59");
    assert_eq!(timestamp(3_600_000), "1:00:00");
    assert_eq!(timestamp(3_723_000), "1:02:03");
    assert_eq!(timestamp(36_000_000), "10:00:00");
}

#[test]
fn lines_artist_dash_title_and_unknown() {
    assert_eq!(line(&e(0, "Moby", "Porcelain")), "00:00 Moby – Porcelain");
    assert_eq!(line(&unknown(65_000)), "01:05 Unknown");
    assert_eq!(
        line(&Entry {
            start_ms: 0,
            artist: None,
            title: Some("Intro".into())
        }),
        "00:00 Intro"
    );
    assert_eq!(
        line(&Entry {
            start_ms: 0,
            artist: Some("Moby".into()),
            title: None
        }),
        "00:00 Moby – Unknown"
    );
    // Blank tags are no tags; a line break can't split an entry.
    assert_eq!(
        line(&Entry {
            start_ms: 0,
            artist: Some(" ".into()),
            title: Some("".into())
        }),
        "00:00 Unknown"
    );
    assert_eq!(line(&e(0, "A\nB", "C")), "00:00 A B – C");
}

#[test]
fn a_mix_past_an_hour() {
    let text = render(&[
        e(0, "Moby", "Porcelain"),
        unknown(1_800_000),
        e(3_930_000, "Orbital", "Halcyon"),
    ]);
    assert_eq!(
        text,
        "00:00 Moby – Porcelain\n30:00 Unknown\n1:05:30 Orbital – Halcyon\n"
    );
}

#[test]
fn the_same_track_twice_in_a_row_is_one_entry() {
    let m = merge(&[
        e(0, "A", "x"),
        e(20_000, "a", "X "),
        e(40_000, "B", "y"),
        unknown(60_000),
        unknown(80_000),
    ]);
    assert_eq!(
        m,
        vec![e(0, "A", "x"), e(40_000, "B", "y"), unknown(60_000)]
    );
}

#[test]
fn windows_flipping_between_two_tracks_merge() {
    // A B A: the B window is a misreading inside A.
    let m = merge(&[
        e(0, "A", "a"),
        e(60_000, "B", "b"),
        e(80_000, "A", "a"),
        e(200_000, "C", "c"),
    ]);
    assert_eq!(m, vec![e(0, "A", "a"), e(200_000, "C", "c")]);
    // A B A B …: the mix from A into B; B starts where it holds.
    let m = merge(&[
        e(0, "A", "a"),
        e(100_000, "B", "b"),
        e(120_000, "A", "a"),
        e(140_000, "B", "b"),
        e(160_000, "A", "a"),
        e(180_000, "B", "b"),
        e(400_000, "C", "c"),
    ]);
    assert_eq!(
        m,
        vec![e(0, "A", "a"), e(180_000, "B", "b"), e(400_000, "C", "c")]
    );
    // An unknown window inside a track is the same.
    let m = merge(&[e(0, "A", "a"), unknown(50_000), e(70_000, "A", "a")]);
    assert_eq!(m, vec![e(0, "A", "a")]);
}

#[test]
fn a_track_played_again_later_stays() {
    // B ran long enough to be real: A came back.
    let m = merge(&[
        e(0, "A", "a"),
        e(60_000, "B", "b"),
        e(60_000 + FLIP_MAX_MS + 1, "A", "a"),
    ]);
    assert_eq!(m.len(), 3);
    // A real short track (an 80 s interlude) between two parts of the same track stays.
    let m = merge(&[
        e(0, "A", "a"),
        e(200_000, "B", "interlude"),
        e(280_000, "A", "a"),
    ]);
    assert_eq!(m.len(), 3);
    // A match between two unknowns is kept, not taken as noise.
    let m = merge(&[unknown(0), e(10_000, "B", "b"), unknown(20_000)]);
    assert_eq!(m.len(), 3);
}

#[test]
fn out_of_order_entries_are_sorted() {
    let text = render(&[e(120_000, "B", "b"), e(0, "A", "a")]);
    assert_eq!(text, "00:00 A – a\n02:00 B – b\n");
}

#[test]
fn nothing_gives_nothing() {
    assert_eq!(render(&[]), "");
}

#[test]
fn inner_spacing_does_not_split_a_track() {
    let m = merge(&[
        e(0, "Daft  Punk", "One More Time"),
        e(20_000, "Daft Punk", "One  More\tTime"),
    ]);
    assert_eq!(m.len(), 1);
    assert_eq!(line(&m[0]), "00:00 Daft Punk – One More Time");
}
