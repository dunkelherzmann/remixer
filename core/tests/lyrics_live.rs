//! The lyrics study's checklist against the live LRCLIB (E145, docs/studies/lyrics.md): a studio song, a live take of
//! another length, a shifted cut, an instrumental and a file that has lyrics of its own, tagged by hand from their own
//! tags, looked up while the job waits at Ready to Write, written as copies and read back with ffprobe.
//!
//! It needs the network, ffmpeg and ffprobe, so it is ignored by default:
//! `cargo test -p hrx-core --test lyrics_live -- --ignored --nocapture`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use hrx_core::acoustid::Match;
use hrx_core::identify::{IdentifyError, Lookups};
use hrx_core::jobs::{Config, Outside, Runner};
use hrx_core::lyrics::{Lrclib, LyricsError, Outcome, Query};
use hrx_core::model::{
    AddWay, AddedItem, AddedWhat, AudioFile, FileKind, Hints, JobState, LyricsKind,
};
use hrx_core::musicbrainz::Release;
use hrx_core::net::{Connectivity, Net, NetConfig, Network};
use hrx_core::tags::{self, TagValues};

struct Wifi;

impl Connectivity for Wifi {
    fn network(&self) -> Network {
        Network::Wifi
    }
}

/// No release is found (the tracks are tagged by hand); lyrics come from the real LRCLIB.
struct LiveLyrics(Lrclib);

impl Lookups for LiveLyrics {
    fn acoustid(&self, _: &str, _: u32) -> Result<Vec<Match>, IdentifyError> {
        Ok(vec![])
    }
    fn release(&self, id: &str) -> Result<Release, IdentifyError> {
        Err(IdentifyError::Audio(format!("no release {id} here")))
    }
    fn search(&self, _: Option<&str>, _: Option<&str>) -> Result<Vec<Release>, IdentifyError> {
        Ok(vec![])
    }
    fn toc_lookup(&self, _: &[u64]) -> Result<Vec<Release>, IdentifyError> {
        Ok(vec![])
    }
}

impl Outside for LiveLyrics {
    fn lyrics(&self, q: &Query) -> Result<Outcome, LyricsError> {
        self.0.look_up(q)
    }
}

/// A sine tone of `secs` seconds in `name`'s format, tagged with its title, artist and album.
fn song(dir: &Path, name: &str, secs: u32, artist: &str, title: &str, album: &str) -> PathBuf {
    let p = dir.join(name);
    let ok = Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
        .arg(format!("sine=frequency=330:duration={secs}"))
        .args(["-ac", "2", "-ar", "44100"])
        .arg(&p)
        .status()
        .expect("ffmpeg")
        .success();
    assert!(ok, "ffmpeg made {name}");
    let v = TagValues {
        artist: Some(artist.into()),
        title: Some(title.into()),
        album: Some(album.into()),
        ..TagValues::default()
    };
    tags::write(&p, &v, None, hrx_core::model::Id3Version::V24).unwrap();
    p
}

/// The lyrics ffprobe reads in a file (USLT, LYRICS or ©lyr), if any.
fn probed_lyrics(path: &Path) -> Option<String> {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-show_entries", "format_tags", "-of", "json"])
        .arg(path)
        .output()
        .expect("ffprobe");
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    json["format"]["tags"]
        .as_object()?
        .iter()
        .find(|(k, _)| k.to_lowercase().starts_with("lyrics"))
        .and_then(|(_, v)| v.as_str().map(String::from))
}

fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(files_under(&p));
        } else {
            out.push(p);
        }
    }
    out.sort();
    out
}

#[test]
#[ignore = "asks the live LRCLIB; needs ffmpeg and ffprobe"]
fn the_studys_checklist_against_live_lrclib() {
    let dir = std::env::temp_dir().join(format!("hrx-lyrics-live-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("in")).unwrap();
    let input = dir.join("in");
    let beatles = "The Beatles";
    // (file, length, artist, title, album, what LRCLIB should come to). LRCLIB holds this song at many lengths (192 s
    // finds the Love remix, 196 s a remaster, both with the same words); the shifted cut, 39 s too long, matches none
    // of them (checked 2026-12-19), so it waits for a choice.
    let cases = [
        (
            "studio.mp3",
            186,
            beatles,
            "Here Comes the Sun",
            "Abbey Road",
            LyricsKind::Found,
        ),
        (
            "live.flac",
            211,
            "George Harrison",
            "Here Comes the Sun",
            "Live in Japan",
            LyricsKind::Found,
        ),
        (
            "shifted.m4a",
            225,
            beatles,
            "Here Comes the Sun",
            "",
            LyricsKind::Choose,
        ),
        (
            "instrumental.flac",
            136,
            beatles,
            "Flying",
            "Magical Mystery Tour",
            LyricsKind::Instrumental,
        ),
        (
            "own.mp3",
            186,
            beatles,
            "Here Comes the Sun",
            "Abbey Road 2019",
            LyricsKind::Kept,
        ),
    ];
    let mut files = Vec::new();
    for (i, (name, secs, artist, title, album, _)) in cases.iter().enumerate() {
        let p = song(&input, name, *secs, artist, title, album);
        if *name == "own.mp3" {
            // A write sets every field it names: the title, artist and album go with the words.
            let mut own = tags::read(&p).unwrap();
            own.lyrics = Some("My own words\nkept as they are".into());
            tags::write(&p, &own, None, hrx_core::model::Id3Version::V24).unwrap();
        }
        files.push(AudioFile {
            id: 900 + i as u64,
            uri: p.to_string_lossy().into_owned(),
            name: name.to_string(),
            length_ms: u64::from(*secs) * 1000,
            kind: FileKind::Track,
            hints: Hints::default(),
        });
    }
    let mut c = NetConfig::new("0.1.0", dir.join("cache"));
    c.timeout = std::time::Duration::from_secs(60);
    let net = Arc::new(Net::new(c, Arc::new(Wifi)));
    let outside = Arc::new(LiveLyrics(Lrclib::new(net)));
    let r = Runner::open(Config::new(dir.join("data"), dir.join("out")), outside).unwrap();
    let mut s = r.settings();
    s.lyrics_lookup = true;
    s.tag_in_place = false;
    r.set_settings(s).unwrap();
    // One job per song: songs of different albums would be grouped apart anyway.
    let ids: Vec<u64> = files
        .into_iter()
        .enumerate()
        .map(|(i, f)| {
            r.add(&[AddedItem {
                id: 1 + i as u64,
                way: AddWay::TagTracks,
                label: f.name.clone(),
                what: AddedWhat::Tracks { count: 1 },
                length_ms: f.length_ms,
                hints: Hints::default(),
                files: vec![f],
            }])
            .unwrap()[0]
        })
        .collect();
    while r.run_next() {}
    // No release: each is tagged by hand from its own tags (every field at Keep).
    for &id in &ids {
        let draft = r.start_manual(id, vec![]).unwrap();
        r.set_manual(id, draft).unwrap();
    }
    while r.run_next() {}
    let mut live = None;
    for (&id, case) in ids.iter().zip(&cases) {
        assert_eq!(
            r.job(id).unwrap().state,
            JobState::ReadyToWrite,
            "{}",
            case.0
        );
        let preview = r.tag_preview(id).unwrap();
        let l = preview.tracks[0].lyrics.clone().expect("a lyrics line");
        println!(
            "{:18} {:?} {:?}",
            case.0,
            l.kind,
            l.songs
                .iter()
                .map(|s| format!(
                    "{} / {} / {:?} / {}s",
                    s.artist, s.title, s.album, s.duration_s
                ))
                .collect::<Vec<_>>()
        );
        assert_eq!(l.kind, case.5, "{}", case.0);
        if case.0 == "live.flac" {
            live = Some(l.songs[0].clone());
        }
        r.write(id, false).unwrap();
    }
    let live = live.unwrap();
    assert_eq!(live.artist, "George Harrison");
    assert!(
        (209..=213).contains(&live.duration_s),
        "the live take, not the studio one"
    );
    let out = files_under(&dir.join("out"));
    let words = |stem: &str| -> Option<String> {
        let f = out
            .iter()
            .find(|p| {
                p.file_stem()
                    .is_some_and(|s| s.to_string_lossy().contains(stem))
            })
            .unwrap_or_else(|| panic!("{stem} written: {out:?}"));
        let w = probed_lyrics(f);
        println!(
            "{} → {:?}",
            f.display(),
            w.as_deref().map(|w| w.lines().next().unwrap_or(""))
        );
        w
    };
    let written: Vec<(PathBuf, Option<String>)> = out
        .iter()
        .filter(|p| !p.extension().is_some_and(|e| e == "jpg" || e == "png"))
        .map(|p| (p.clone(), probed_lyrics(p)))
        .collect();
    for (p, w) in &written {
        println!(
            "{} → {:?}",
            p.display(),
            w.as_deref().map(|w| w.lines().next().unwrap_or(""))
        );
    }
    let by_ext = |ext: &str, artist: &str| -> Vec<Option<String>> {
        written
            .iter()
            .filter(|(p, _)| {
                p.extension().is_some_and(|e| e == ext) && p.to_string_lossy().contains(artist)
            })
            .map(|(_, w)| w.clone())
            .collect()
    };
    let mp3 = by_ext("mp3", beatles);
    assert_eq!(mp3.len(), 2, "{written:?}");
    assert!(mp3.iter().any(|w| w
        .as_deref()
        .is_some_and(|w| w.starts_with("Here comes the sun"))));
    assert!(mp3
        .iter()
        .any(|w| w.as_deref() == Some("My own words\nkept as they are")));
    let live = by_ext("flac", "George Harrison");
    assert!(live[0]
        .as_deref()
        .is_some_and(|w| w.to_lowercase().contains("here comes the sun")));
    assert_eq!(
        by_ext("m4a", beatles),
        [None],
        "a shifted cut waits for a choice"
    );
    assert_eq!(words("Flying"), None, "an instrumental gets no words");
    // A second pass over the written studio song keeps its words as they are and asks nothing.
    let first = written
        .iter()
        .find(|(p, _)| p.parent().and_then(|d| d.file_name()) == Some("Abbey Road".as_ref()))
        .unwrap()
        .clone();
    let again = r
        .add(&[AddedItem {
            id: 99,
            way: AddWay::TagTracks,
            label: "second pass".into(),
            what: AddedWhat::Tracks { count: 1 },
            length_ms: 186_000,
            hints: Hints::default(),
            files: vec![AudioFile {
                id: 999,
                uri: first.0.to_string_lossy().into_owned(),
                name: "second pass".into(),
                length_ms: 186_000,
                kind: FileKind::Track,
                hints: Hints::default(),
            }],
        }])
        .unwrap()[0];
    while r.run_next() {}
    let draft = r.start_manual(again, vec![]).unwrap();
    r.set_manual(again, draft).unwrap();
    while r.run_next() {}
    let kind = r.tag_preview(again).unwrap().tracks[0]
        .lyrics
        .as_ref()
        .map(|l| l.kind);
    assert_eq!(kind, Some(LyricsKind::Kept));
    r.write(again, false).unwrap();
    let second: Vec<PathBuf> = files_under(&dir.join("out"))
        .into_iter()
        .filter(|p| !written.iter().any(|(w, _)| w == p))
        .collect();
    assert_eq!(second.len(), 1, "{second:?}");
    assert_eq!(
        probed_lyrics(&second[0]),
        first.1,
        "the second pass kept the words"
    );
    println!("second pass {} kept its words", second[0].display());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The same lookups without ffmpeg, for a device (`scripts/android/test-core.sh lookups_answer_live --ignored`).
#[test]
#[ignore = "asks the live LRCLIB"]
fn lookups_answer_live() {
    let dir = std::env::temp_dir().join(format!("hrx-lyrics-lookups-{}", std::process::id()));
    let net = Arc::new(Net::new(
        NetConfig::new("0.1.0", dir.join("cache")),
        Arc::new(Wifi),
    ));
    let lrclib = Lrclib::new(net);
    let ask = |artist: &str, title: &str, album: &str, duration_s: u32| {
        lrclib
            .look_up(&Query {
                artist: artist.into(),
                title: title.into(),
                album: Some(album.into()).filter(|a: &String| !a.is_empty()),
                duration_s,
            })
            .unwrap()
    };
    let studio = ask("The Beatles", "Here Comes the Sun", "Abbey Road", 186);
    assert!(
        matches!(&studio, Outcome::Found(s) if s.plain.starts_with("Here comes the sun")),
        "{studio:?}"
    );
    let live = ask(
        "George Harrison",
        "Here Comes the Sun",
        "Live in Japan",
        211,
    );
    assert!(
        matches!(&live, Outcome::Found(s) if (s.duration_s - 211.0).abs() <= 2.0),
        "{live:?}"
    );
    let shifted = ask("The Beatles", "Here Comes the Sun", "", 225);
    assert!(
        matches!(&shifted, Outcome::Choose(songs) if !songs.is_empty()),
        "{shifted:?}"
    );
    let instrumental = ask("The Beatles", "Flying", "Magical Mystery Tour", 136);
    assert_eq!(instrumental, Outcome::Instrumental);
    println!("live lookups: studio and live found, shifted to choose, instrumental");
    let _ = std::fs::remove_dir_all(&dir);
}
