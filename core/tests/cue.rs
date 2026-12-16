//! CUE sheets (R14, §3.4): sheets as the common rippers and players write them (EAC single-file and its two
//! multi-file layouts, foobar2000, XLD, CDRWIN, a DJ mix past 99 minutes, a hand-written one in lower case), read in
//! UTF-8, UTF-8 with a BOM, UTF-16 and Windows-1252. Done means: written again and read back, every index is the same
//! to the frame.

use hrx_core::cue::{
    frames_to_ms, ms_to_frames, parse, parse_bytes, CueError, CueSheet, CueTrackIn,
    FRAMES_PER_SECOND,
};

// ---- real-world sheets ----------------------------------------------------------------------------------------

/// Exact Audio Copy, one image file, gaps appended to the previous track (its default "Image + CUE").
const EAC_IMAGE: &str = "REM GENRE Rock
REM DATE 1969
REM DISCID 610A9C08
REM COMMENT \"ExactAudioCopy v1.6\"
CATALOG 0077774644624
PERFORMER \"The Beatles\"
TITLE \"Abbey Road\"
FILE \"The Beatles - Abbey Road.flac\" WAVE
  TRACK 01 AUDIO
    TITLE \"Come Together\"
    PERFORMER \"The Beatles\"
    ISRC GBAYE0601690
    INDEX 01 00:00:00
  TRACK 02 AUDIO
    TITLE \"Something\"
    PERFORMER \"The Beatles\"
    INDEX 00 04:19:52
    INDEX 01 04:20:05
  TRACK 03 AUDIO
    TITLE \"Maxwell's Silver Hammer\"
    PERFORMER \"The Beatles\"
    FLAGS DCP
    INDEX 01 07:23:01
  TRACK 04 AUDIO
    TITLE \"Oh! Darling\"
    PERFORMER \"The Beatles\"
    INDEX 00 10:49:70
    INDEX 01 10:50:74
";

/// EAC's "multiple files with gaps (noncompliant)": a track's INDEX 00 stays at the end of the previous file.
const EAC_NONCOMPLIANT: &str = "REM GENRE Electronic
REM DATE 1997
PERFORMER \"Daft Punk\"
TITLE \"Homework\"
FILE \"01 - Daftendirekt.wav\" WAVE
  TRACK 01 AUDIO
    TITLE \"Daftendirekt\"
    INDEX 01 00:00:00
  TRACK 02 AUDIO
    TITLE \"WDPK 83.7 FM\"
    INDEX 00 02:44:20
FILE \"02 - WDPK 83.7 FM.wav\" WAVE
    INDEX 01 00:00:00
  TRACK 03 AUDIO
    TITLE \"Revolution 909\"
    INDEX 00 00:28:43
FILE \"03 - Revolution 909.wav\" WAVE
    INDEX 01 00:00:00
";

/// EAC's "multiple files with left-out gaps": one FILE per track, PREGAP for the gap.
const EAC_SPLIT: &str = "PERFORMER \"Massive Attack\"
TITLE \"Mezzanine\"
FILE \"01 Angel.flac\" WAVE
  TRACK 01 AUDIO
    TITLE \"Angel\"
    INDEX 01 00:00:00
FILE \"02 Risingson.flac\" WAVE
  TRACK 02 AUDIO
    TITLE \"Risingson\"
    PREGAP 00:01:33
    INDEX 01 00:00:00
";

/// foobar2000's "Create CUE sheet": REPLAYGAIN lines and quoted REM values.
const FOOBAR: &str = "REM GENRE \"Trip Hop\"
REM DATE 1994
REM REPLAYGAIN_ALBUM_GAIN -6.12 dB
REM REPLAYGAIN_ALBUM_PEAK 0.988525
PERFORMER \"Portishead\"
TITLE \"Dummy\"
FILE \"Dummy.flac\" WAVE
  TRACK 01 AUDIO
    TITLE \"Mysterons\"
    REM REPLAYGAIN_TRACK_GAIN -5.31 dB
    REM REPLAYGAIN_TRACK_PEAK 0.962402
    INDEX 01 00:00:00
  TRACK 02 AUDIO
    TITLE \"Sour Times\"
    REM REPLAYGAIN_TRACK_GAIN -6.70 dB
    INDEX 01 05:02:30
";

/// XLD on a Mac: CRLF line ends, a SONGWRITER, the file type AIFF.
const XLD: &str = "REM DATE 1971\r\nPERFORMER \"Carole King\"\r\nTITLE \"Tapestry\"\r\n\
FILE \"Tapestry.aiff\" AIFF\r\n  TRACK 01 AUDIO\r\n    TITLE \"I Feel the Earth Move\"\r\n\
    SONGWRITER \"Carole King\"\r\n    INDEX 01 00:00:00\r\n  TRACK 02 AUDIO\r\n    TITLE \"So Far Away\"\r\n\
    INDEX 00 02:58:10\r\n    INDEX 01 02:59:00\r\n    POSTGAP 00:02:00\r\n";

/// CDRWIN's own sheet for a BIN with a data track first, tab-indented.
const CDRWIN: &str = "FILE \"GAME.BIN\" BINARY\n\tTRACK 01 MODE1/2352\n\t\tINDEX 01 00:00:00\n\
\tTRACK 02 AUDIO\n\t\tPREGAP 00:02:00\n\t\tINDEX 01 41:12:45\n";

/// A DJ mix exported from mixing software: two hours, minutes past 99, an MP3, no quotes on one title.
const DJ_MIX: &str = "PERFORMER \"DJ Example\"
TITLE \"Live at the Warehouse\"
FILE \"warehouse.mp3\" MP3
  TRACK 01 AUDIO
    PERFORMER \"Moby\"
    TITLE \"Porcelain\"
    INDEX 01 00:00:00
  TRACK 02 AUDIO
    PERFORMER \"Underworld\"
    TITLE Born Slippy .NUXX
    INDEX 01 58:30:00
  TRACK 03 AUDIO
    PERFORMER \"Orbital\"
    TITLE \"Halcyon + On + On\"
    INDEX 01 104:05:37
";

/// Typed by hand: lower-case keywords, odd spacing, a blank line, no file type, a title with quotes inside.
const HAND: &str = "title \"Side A\"

file \"tape side a.wav\"
 track 1 audio
   title \"Intro\"
   index 1 0:00:00
 track 2 audio
   title \"The \"Real\" Thing\"
   index 1   3:15:12
";

// ---- reading --------------------------------------------------------------------------------------------------

#[test]
fn eac_image_reads_titles_and_times() {
    let s = parse(EAC_IMAGE).unwrap();
    assert_eq!(s.title.as_deref(), Some("Abbey Road"));
    assert_eq!(s.performer.as_deref(), Some("The Beatles"));
    assert_eq!(s.catalog.as_deref(), Some("0077774644624"));
    assert_eq!(s.rem("DATE"), Some("1969"));
    assert_eq!(s.rem("COMMENT"), Some("ExactAudioCopy v1.6"));
    assert_eq!(s.files.len(), 1);
    assert_eq!(s.files[0].name, "The Beatles - Abbey Road.flac");
    assert_eq!(s.files[0].kind, "WAVE");
    assert_eq!(s.tracks.len(), 4);
    assert_eq!(s.tracks[0].isrc.as_deref(), Some("GBAYE0601690"));
    assert_eq!(s.tracks[2].flags, vec!["DCP".to_string()]);
    // 04:20:05 = (4*60 + 20)*75 + 5 frames
    assert_eq!(s.tracks[1].start().unwrap().frames, (260 * 75 + 5) as u64);
    assert_eq!(s.tracks[1].indexes[0].number, 0);
    assert_eq!(s.tracks[3].start().unwrap().frames, (650 * 75 + 74) as u64);
}

#[test]
fn eac_image_gives_the_split_points_and_titles() {
    let s = parse(EAC_IMAGE).unwrap();
    let imp = s.import_for("The Beatles - Abbey Road.mp3").unwrap();
    let titles: Vec<_> = imp
        .tracks
        .iter()
        .map(|t| t.title.clone().unwrap())
        .collect();
    assert_eq!(
        titles,
        [
            "Come Together",
            "Something",
            "Maxwell's Silver Hammer",
            "Oh! Darling"
        ]
    );
    // Track performers fall back to the sheet's.
    assert!(imp
        .tracks
        .iter()
        .all(|t| t.performer.as_deref() == Some("The Beatles")));
    // Split points start at INDEX 01 (the gap stays with the track before), the first track starts at 0.
    assert_eq!(imp.split_points_ms(), vec![260_067, 443_013, 650_987]);
    assert_eq!(imp.tracks[0].start_ms, 0);
}

#[test]
fn eac_noncompliant_puts_each_track_in_the_file_of_its_index_01() {
    let s = parse(EAC_NONCOMPLIANT).unwrap();
    assert_eq!(s.files.len(), 3);
    assert_eq!(s.tracks[1].indexes[0].file, 0); // INDEX 00 at the end of the first file
    assert_eq!(s.tracks[1].indexes[1].file, 1);
    assert_eq!(s.tracks[1].file(), Some(1));
    let imp = s.import_for("02 - WDPK 83.7 FM.flac").unwrap();
    assert_eq!(imp.file, "02 - WDPK 83.7 FM.wav");
    assert_eq!(imp.tracks.len(), 1);
    assert_eq!(imp.tracks[0].title.as_deref(), Some("WDPK 83.7 FM"));
    assert!(imp.split_points_ms().is_empty());
    // A multi-file sheet with no file of that name gives nothing.
    assert!(s.import_for("Homework.flac").is_none());
}

#[test]
fn eac_split_keeps_the_pregap() {
    let s = parse(EAC_SPLIT).unwrap();
    assert_eq!(s.files.len(), 2);
    assert_eq!(s.tracks[1].pregap.map(|f| f.frames), Some(108));
    assert_eq!(s.tracks[1].file(), Some(1));
}

#[test]
fn foobar_keeps_replaygain_rems() {
    let s = parse(FOOBAR).unwrap();
    assert_eq!(s.rem("GENRE"), Some("Trip Hop"));
    assert_eq!(s.rem("replaygain_album_gain"), Some("-6.12 dB"));
    assert_eq!(s.tracks[0].rem("REPLAYGAIN_TRACK_PEAK"), Some("0.962402"));
    assert_eq!(s.tracks[1].start().unwrap().frames, (302 * 75 + 30) as u64);
}

#[test]
fn xld_crlf_songwriter_postgap() {
    let s = parse(XLD).unwrap();
    assert_eq!(s.files[0].kind, "AIFF");
    assert_eq!(s.tracks[0].songwriter.as_deref(), Some("Carole King"));
    assert_eq!(s.tracks[1].postgap.map(|f| f.frames), Some(150));
    assert_eq!(s.tracks[1].title.as_deref(), Some("So Far Away"));
}

#[test]
fn cdrwin_data_track_and_tabs() {
    let s = parse(CDRWIN).unwrap();
    assert_eq!(s.tracks[0].kind, "MODE1/2352");
    assert_eq!(s.files[0].kind, "BINARY");
    assert_eq!(
        s.tracks[1].start().unwrap().frames,
        (41 * 60 + 12) * 75 + 45
    );
}

#[test]
fn dj_mix_past_99_minutes_and_an_unquoted_title() {
    let s = parse(DJ_MIX).unwrap();
    assert_eq!(s.files[0].kind, "MP3");
    assert_eq!(s.tracks[1].title.as_deref(), Some("Born Slippy .NUXX"));
    assert_eq!(
        s.tracks[2].start().unwrap().frames,
        (104 * 60 + 5) * 75 + 37
    );
    let imp = s.import_for("renamed by hand.mp3").unwrap(); // one file: whatever the long file is called
    assert_eq!(imp.tracks[2].performer.as_deref(), Some("Orbital"));
    assert_eq!(imp.split_points_ms(), vec![3_510_000, 6_245_493]);
}

#[test]
fn hand_written_lower_case() {
    let s = parse(HAND).unwrap();
    assert_eq!(s.title.as_deref(), Some("Side A"));
    assert_eq!(s.files[0].name, "tape side a.wav");
    assert_eq!(s.files[0].kind, "WAVE");
    assert_eq!(s.tracks[1].number, 2);
    assert_eq!(s.tracks[1].title.as_deref(), Some("The \"Real\" Thing"));
    assert_eq!(s.tracks[1].start().unwrap().frames, 195 * 75 + 12);
}

#[test]
fn encodings_bom_utf16_and_windows_1252() {
    let text = "PERFORMER \"Sigur Rós\"\nTITLE \"Ágætis byrjun\"\nFILE \"a.flac\" WAVE\n  TRACK 01 AUDIO\n    TITLE \"Svefn-g-englar\"\n    INDEX 01 00:00:00\n";
    let mut bom = vec![0xEF, 0xBB, 0xBF];
    bom.extend_from_slice(text.as_bytes());
    assert_eq!(
        parse_bytes(&bom).unwrap().performer.as_deref(),
        Some("Sigur Rós")
    );

    let mut le = vec![0xFF, 0xFE];
    le.extend(text.encode_utf16().flat_map(|u| u.to_le_bytes()));
    assert_eq!(
        parse_bytes(&le).unwrap().title.as_deref(),
        Some("Ágætis byrjun")
    );
    let mut be = vec![0xFE, 0xFF];
    be.extend(text.encode_utf16().flat_map(|u| u.to_be_bytes()));
    assert_eq!(
        parse_bytes(&be).unwrap().title.as_deref(),
        Some("Ágætis byrjun")
    );

    // EAC on a Western Windows: CP1252, with an en dash (0x96) that Latin-1 lacks.
    let cp: Vec<u8> =
        b"TITLE \"Caf\xe9 \x96 Live\"\nFILE \"a.wav\" WAVE\n TRACK 01 AUDIO\n  INDEX 01 00:00:00\n"
            .to_vec();
    assert_eq!(
        parse_bytes(&cp).unwrap().title.as_deref(),
        Some("Café – Live")
    );
}

#[test]
fn bad_sheets_say_which_line() {
    let e = parse("FILE \"a.wav\" WAVE\n TRACK 01 AUDIO\n  INDEX 01 00:61:00\n").unwrap_err();
    assert_eq!(e.line, 3);
    let e = parse("FILE \"a.wav\" WAVE\n TRACK 01 AUDIO\n  INDEX 01 00:00:75\n").unwrap_err();
    assert_eq!(e.line, 3);
    let e = parse("FILE \"a.wav\" WAVE\n TRACK 01 AUDIO\n  INDEX 01 xx\n").unwrap_err();
    assert_eq!(e.line, 3);
    let e: CueError = parse("INDEX 01 00:00:00\n").unwrap_err();
    assert_eq!(e.line, 1);
    let e = parse("TRACK 01 AUDIO\n INDEX 01 00:00:00\n").unwrap_err(); // a track before any FILE
    assert_eq!(e.line, 1);
    assert!(parse("TITLE \"nothing\"\n").is_err()); // no tracks at all
    let e = parse("FILE \"a.wav\" WAVE\n TRACK 01 AUDIO\n TITLE \"x\"\n").unwrap_err(); // a track with no index
    assert_eq!(e.line, 2);
    // Later index times must not go back within one file.
    let e = parse("FILE \"a.wav\" WAVE\n TRACK 01 AUDIO\n  INDEX 01 01:00:00\n TRACK 02 AUDIO\n  INDEX 01 00:30:00\n")
        .unwrap_err();
    assert_eq!(e.line, 5);
}

#[test]
fn unknown_commands_are_skipped() {
    let s = parse("ARRANGER \"x\"\nFILE \"a.wav\" WAVE\n TRACK 01 AUDIO\n  MESSAGE \"hi\"\n  INDEX 01 00:00:00\n")
        .unwrap();
    assert_eq!(s.tracks.len(), 1);
}

// ---- round trips ----------------------------------------------------------------------------------------------

fn all_indexes(s: &CueSheet) -> Vec<(u32, u32, u64, usize)> {
    s.tracks
        .iter()
        .flat_map(|t| {
            t.indexes
                .iter()
                .map(move |i| (t.number, i.number, i.at.frames, i.file))
        })
        .collect()
}

#[test]
fn every_sheet_round_trips_to_the_frame() {
    for (name, text) in [
        ("eac image", EAC_IMAGE),
        ("eac noncompliant", EAC_NONCOMPLIANT),
        ("eac split", EAC_SPLIT),
        ("foobar", FOOBAR),
        ("xld", XLD),
        ("cdrwin", CDRWIN),
        ("dj mix", DJ_MIX),
        ("hand", HAND),
    ] {
        let a = parse(text).unwrap();
        let written = a.to_text();
        let b = parse(&written).unwrap_or_else(|e| panic!("{name}: {e}\n{written}"));
        assert_eq!(all_indexes(&a), all_indexes(&b), "{name}");
        assert_eq!(a, b, "{name}: everything read is written back\n{written}");
        assert_eq!(written, b.to_text(), "{name}: writing is stable");
    }
}

#[test]
fn noncompliant_layout_is_written_back_the_same_way() {
    let w = parse(EAC_NONCOMPLIANT).unwrap().to_text();
    let pos = |s: &str| w.find(s).unwrap();
    assert!(pos("INDEX 00 02:44:20") < pos("FILE \"02 - WDPK 83.7 FM.wav\" WAVE"));
    assert!(pos("FILE \"02 - WDPK 83.7 FM.wav\" WAVE") < pos("TRACK 03"));
}

#[test]
fn ms_and_frames() {
    assert_eq!(FRAMES_PER_SECOND, 75);
    assert_eq!(ms_to_frames(1000), 75);
    assert_eq!(frames_to_ms(75), 1000);
    assert_eq!(frames_to_ms(1), 13);
    assert_eq!(frames_to_ms(2), 27);
    // Every frame of three hours survives frames → ms → frames.
    for f in 0..(3 * 3600 * 75) {
        assert_eq!(ms_to_frames(frames_to_ms(f)), f);
    }
}

// ---- writing from a job ---------------------------------------------------------------------------------------

fn job_tracks() -> Vec<CueTrackIn> {
    vec![
        CueTrackIn {
            start_ms: 0,
            title: "Speak to Me".into(),
            performer: None,
        },
        CueTrackIn {
            start_ms: 67_960,
            title: "Breathe (In the Air)".into(),
            performer: None,
        },
        CueTrackIn {
            start_ms: 237_013,
            title: "Track 3".into(),
            performer: Some("Unknown".into()),
        },
        CueTrackIn {
            start_ms: 7_200_000,
            title: "Line\nbreak".into(),
            performer: None,
        },
    ]
}

#[test]
fn a_job_writes_a_sheet_for_the_long_file() {
    let s = CueSheet::for_long_file(
        "/storage/emulated/0/Music/Dark Side.mp3",
        Some("Pink Floyd"),
        Some("The Dark Side of the Moon"),
        Some("1973"),
        &job_tracks(),
    );
    let text = s.to_text();
    assert!(
        text.starts_with(
            "REM DATE 1973\nPERFORMER \"Pink Floyd\"\nTITLE \"The Dark Side of the Moon\"\n"
        ),
        "{text}"
    );
    assert!(text.contains("FILE \"Dark Side.mp3\" MP3\n"), "{text}");
    assert!(
        text.contains(
            "  TRACK 02 AUDIO\n    TITLE \"Breathe (In the Air)\"\n    INDEX 01 01:07:72\n"
        ),
        "{text}"
    );
    assert!(text.contains("    PERFORMER \"Unknown\"\n"));
    assert!(text.contains("INDEX 01 120:00:00"), "{text}");
    assert!(text.contains("TITLE \"Line break\""), "{text}");
    // Read back, the split points are the job's to the frame (13⅓ ms).
    let imp = parse(&text).unwrap().import_for("Dark Side.mp3").unwrap();
    let back = imp.split_points_ms();
    for (a, b) in back.iter().zip(job_tracks().iter().skip(1)) {
        assert!(a.abs_diff(b.start_ms) <= 7, "{a} vs {}", b.start_ms);
    }
    assert_eq!(imp.tracks[0].performer.as_deref(), Some("Pink Floyd"));
}

#[test]
fn file_types_from_the_extension() {
    for (name, kind) in [
        ("a.wav", "WAVE"),
        ("a.MP3", "MP3"),
        ("a.aiff", "AIFF"),
        ("a.aif", "AIFF"),
        ("a.flac", "WAVE"),
        ("a", "WAVE"),
    ] {
        let s = CueSheet::for_long_file(name, None, None, None, &job_tracks()[..1]);
        assert_eq!(s.files[0].kind, kind, "{name}");
    }
}

#[test]
fn parts_closer_than_a_frame_make_one_track() {
    // A frame is 1/75 s (13.3 ms): two starts 5 ms apart fall on one frame; the part that holds the audio stays.
    let t = |start_ms: u64, title: &str| CueTrackIn {
        start_ms,
        title: title.into(),
        performer: None,
    };
    let s = CueSheet::for_long_file(
        "a.wav",
        None,
        None,
        None,
        &[
            t(0, "Blip"),
            t(5, "One"),
            t(60_000, "Two"),
            t(60_005, "Three"),
        ],
    );
    let names: Vec<_> = s.tracks.iter().map(|t| t.title.clone().unwrap()).collect();
    assert_eq!(names, ["One", "Three"]);
    let text = s.to_text();
    assert!(text.contains("INDEX 01 00:00:00"), "{text}");
    assert!(text.contains("INDEX 01 01:00:00"), "{text}");
    let parsed = parse(&text).unwrap();
    assert_eq!(parsed.tracks.len(), 2);
}

#[test]
fn a_job_with_no_tracks_still_writes_one() {
    let s = CueSheet::for_long_file("a.wav", None, None, None, &[]);
    assert_eq!(s.tracks.len(), 1);
    assert!(parse(&s.to_text()).is_ok());
}

#[test]
fn import_skips_data_tracks_and_repeated_starts() {
    // CDRWIN: a data track first; only the audio is a part.
    let imp = parse(CDRWIN).unwrap().import_for("GAME.BIN").unwrap();
    assert_eq!(imp.tracks.len(), 1);
    assert_eq!(imp.tracks[0].number, 2);
    assert!(imp.split_points_ms().is_empty());
    // Two tracks at one time: the first keeps it, no zero-length part.
    let s = parse("FILE \"a.wav\" WAVE\n TRACK 01 AUDIO\n  INDEX 01 00:00:00\n TRACK 02 AUDIO\n  TITLE \"b\"\n  INDEX 01 05:00:00\n TRACK 03 AUDIO\n  TITLE \"c\"\n  INDEX 01 05:00:00\n TRACK 04 AUDIO\n  INDEX 01 00:00:00\n")
        .unwrap_err();
    assert_eq!(s.line, 11);
    let s = parse("FILE \"a.wav\" WAVE\n TRACK 01 AUDIO\n  INDEX 01 00:00:00\n TRACK 02 AUDIO\n  TITLE \"b\"\n  INDEX 01 05:00:00\n TRACK 03 AUDIO\n  TITLE \"c\"\n  INDEX 01 05:00:00\n")
        .unwrap();
    let imp = s.import_for("a.wav").unwrap();
    assert_eq!(imp.split_points_ms(), vec![300_000]);
    assert_eq!(imp.tracks[1].title.as_deref(), Some("b"));
}
