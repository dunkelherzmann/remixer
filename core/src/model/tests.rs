use super::*;

fn running() -> JobState {
    JobState::Fingerprinting {
        progress: Progress { done: 1, total: 6 },
    }
}

fn failed(retries: bool) -> JobState {
    JobState::Failed {
        cause: "No network".into(),
        next_step: "waits to retry".into(),
        retries,
    }
}

fn pick() -> JobState {
    JobState::NeedsYourPick {
        reason: PickReason::Release { candidates: 3 },
    }
}

fn done() -> JobState {
    JobState::Done {
        folder: "Music/Joni Mitchell/Blue (1971)".into(),
    }
}

fn writing() -> JobState {
    JobState::Writing {
        progress: Progress { done: 0, total: 11 },
    }
}

#[test]
fn settings_defaults_follow_the_spec() {
    let s = Settings::default();
    assert_eq!(s.language, Language::FollowPhone);
    assert_eq!(s.output_folder, "Music");
    assert_eq!(s.file_naming, "Artist/Album (Year)/NN Title");
    assert!(!s.tag_in_place, "single tracks are tagged as copies");
    assert_eq!(s.id3_version, Id3Version::V24);
    assert_eq!(s.cover_size, CoverSize::Px500);
    assert_eq!(s.cover_size.px(), Some(500));
    assert!(!s.save_cover_jpg);
    assert!(s.trim_silence);
    assert_eq!(s.padding_ms, 300);
    assert_eq!(s.silence_threshold_db, -50);
    assert_eq!(s.min_silence_ms, 1500);
    assert!(s.auto_best_match);
    assert_eq!((s.best_match_level, s.best_match_lead), (85, 10));
    assert_eq!(s.match_threshold, 60);
    assert!(!s.click_removal, "click removal is off until turned on");
    assert!(
        !s.lyrics_lookup,
        "lyrics lookups are off until turned on (E145)"
    );
    assert_eq!(s.acoustid_api_key, None);
    assert!(!s.wifi_only);
    assert_eq!(s.validate(), Ok(()));
}

#[test]
fn settings_saved_before_a_new_field_load_with_its_default() {
    let s: Settings = serde_json::from_str(r#"{"padding_ms": 500}"#).unwrap();
    assert_eq!(s.padding_ms, 500);
    assert_eq!(s.match_threshold, 60);
}

#[test]
fn settings_out_of_range_are_refused_by_name() {
    let check = |f: fn(&mut Settings), name: &str| {
        let mut s = Settings::default();
        f(&mut s);
        assert_eq!(s.validate().unwrap_err().setting, name);
    };
    check(|s| s.output_folder = " ".into(), "Output folder");
    check(|s| s.file_naming = "Artist/Album".into(), "File naming");
    check(|s| s.file_naming = "../Title".into(), "File naming");
    check(|s| s.file_naming = "/Title".into(), "File naming");
    check(|s| s.padding_ms = 5_001, "Padding");
    check(|s| s.silence_threshold_db = -10, "Silence threshold");
    check(|s| s.min_silence_ms = 100, "Minimum silence duration");
    check(|s| s.best_match_level = 100, "Best match level");
    check(|s| s.best_match_lead = 51, "Best match lead");
    check(|s| s.match_threshold = 101, "Match threshold");
    check(
        |s| s.acoustid_api_key = Some("a b".into()),
        "AcoustID API key",
    );
}

#[test]
fn states_run_in_the_spec_order() {
    let mut s = JobState::Waiting;
    for next in [
        running(),
        JobState::LookingUp,
        pick(),
        JobState::ReadyToWrite,
        writing(),
        done(),
    ] {
        s.go_to(next).unwrap();
    }
    assert_eq!(s.name(), "Done");
}

#[test]
fn a_long_file_alternates_fingerprinting_and_looking_up() {
    let mut s = running();
    s.go_to(JobState::LookingUp).unwrap();
    s.go_to(running()).unwrap();
    s.go_to(JobState::LookingUp).unwrap();
    s.go_to(JobState::ReadyToWrite).unwrap();
}

#[test]
fn nothing_is_written_without_ready_to_write() {
    for from in [
        JobState::Waiting,
        running(),
        JobState::LookingUp,
        pick(),
        done(),
        failed(true),
    ] {
        assert!(!from.can_go_to(&writing()), "{} → Writing", from.name());
    }
    assert!(JobState::ReadyToWrite.can_go_to(&writing()));
}

#[test]
fn a_ready_job_takes_another_pick() {
    let mut s = JobState::ReadyToWrite;
    s.go_to(JobState::ReadyToWrite).unwrap();
    s.go_to(pick()).unwrap();
}

#[test]
fn bad_moves_are_refused_and_named() {
    let mut s = JobState::Waiting;
    let err = s.go_to(done()).unwrap_err();
    assert_eq!((err.from, err.to), ("Waiting", "Done"));
    assert_eq!(s, JobState::Waiting, "the state stays as it was");
    assert!(!done().can_go_to(&JobState::Waiting));
    assert!(
        !pick().can_go_to(&failed(false)),
        "a job waiting for the user doesn't fail"
    );
}

#[test]
fn failures_retry_through_waiting_and_change_release_reopens_a_done_job() {
    let mut s = JobState::LookingUp;
    s.go_to(failed(true)).unwrap();
    s.go_to(JobState::Waiting).unwrap();
    let mut d = done();
    d.go_to(pick()).unwrap();
}

#[test]
fn sections_put_what_waits_for_the_user_first() {
    assert_eq!(pick().section(), QueueSection::WaitingForYou);
    assert_eq!(
        JobState::ReadyToWrite.section(),
        QueueSection::WaitingForYou
    );
    assert_eq!(running().section(), QueueSection::Running);
    assert_eq!(writing().section(), QueueSection::Running);
    assert_eq!(JobState::Waiting.section(), QueueSection::Next);
    assert_eq!(failed(true).section(), QueueSection::Next);
    assert_eq!(failed(false).section(), QueueSection::Done);
    assert_eq!(done().section(), QueueSection::Done);
    assert!(QueueSection::WaitingForYou < QueueSection::Running);
    assert!(pick().waits_for_user() && !JobState::ReadyToWrite.waits_for_user());
    assert!(done().is_finished() && failed(false).is_finished() && !failed(true).is_finished());
}

#[test]
fn steps_per_kind() {
    assert_eq!(
        JobKind::SplitLongFile.steps(),
        vec![Step::Split, Step::Release, Step::Tags]
    );
    assert_eq!(JobKind::TagTracks.steps(), vec![Step::Release, Step::Tags]);
}

fn point(id: Id, side: bool) -> SplitPoint {
    SplitPoint {
        id,
        at_ms: id * 1000,
        check: false,
        starts_side: side,
        gap_from_ms: None,
    }
}

#[test]
fn tracks_are_numbered_per_side_or_disc() {
    let pts: Vec<_> = (1..=4).map(|i| point(i, i == 2)).collect();
    assert_eq!(track_numbers(&pts, true), ["A1", "A2", "B1", "B2", "B3"]);
    assert_eq!(
        track_numbers(&pts, false),
        ["1-1", "1-2", "2-1", "2-2", "2-3"]
    );
    let plain: Vec<_> = (1..=2).map(|i| point(i, false)).collect();
    assert_eq!(track_numbers(&plain, true), ["1", "2", "3"]);
    assert_eq!(track_numbers(&[], false), ["1"]);
}

#[test]
fn a_segment_far_from_the_release_length_stands_out() {
    let seg = |len, rel| Segment {
        number: "A6".into(),
        title: "Songbird".into(),
        start_ms: 0,
        length_ms: len,
        release_length_ms: rel,
    };
    assert!(seg(224_000, Some(200_000)).length_differs());
    assert!(!seg(204_000, Some(200_000)).length_differs());
    assert!(!seg(224_000, None).length_differs());
}

fn cand(id: &str, score: u8) -> Candidate {
    Candidate {
        release: Release {
            id: id.into(),
            release_group_id: "g".into(),
            title: id.into(),
            artist: "Fleetwood Mac".into(),
            year: Some(1977),
            date: None,
            country: None,
            label: None,
            catalog_number: None,
            barcode: None,
            media: "12″ Vinyl".into(),
            tracks: vec![],
            cover_url: None,
        },
        score,
        versions: vec![],
    }
}

#[test]
fn the_best_match_is_used_only_above_the_level_and_far_enough_ahead() {
    let pick = |c: &[Candidate], on| auto_pick(c, on, 85, 10).map(|c| c.release.id.clone());
    assert_eq!(
        pick(&[cand("b", 71), cand("a", 96)], true).as_deref(),
        Some("a")
    );
    assert_eq!(
        pick(&[cand("a", 96), cand("b", 71)], false),
        None,
        "switched off"
    );
    assert_eq!(pick(&[cand("a", 85)], true), None, "not above the level");
    assert_eq!(
        pick(&[cand("a", 92), cand("b", 83)], true),
        None,
        "only 9 ahead"
    );
    assert_eq!(
        pick(&[cand("a", 93), cand("b", 83)], true).as_deref(),
        Some("a")
    );
    assert_eq!(pick(&[], true), None);
}

#[test]
fn history_and_hints() {
    let mut h = HistoryEntry {
        id: 1,
        title: "Blue".into(),
        artist: "Joni Mitchell".into(),
        what: Done::TaggedAsCopies { tracks: 10 },
        when_ms: 0,
        folder: "Music/Joni Mitchell/Blue (1971)/".into(),
        undone_ms: None,
    };
    assert!(h.can_undo());
    h.undone_ms = Some(1);
    assert!(!h.can_undo());
    assert!(Hints::default().is_empty());
    let hints = Hints {
        year: Some(1977),
        ..Hints::default()
    };
    assert!(!hints.is_empty());
}
