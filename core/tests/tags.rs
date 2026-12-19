//! Tag writing (R13) on real files of every format, made by ffmpeg from a tone. Ground truth is outside this code:
//! mutagen (the library Picard itself reads and writes tags with) reads what was written, and the fields it must
//! find are Picard's, copied from Picard's source (github.com/metabrainz/picard, master at 5f675b9, 2026-12-05):
//! `formats/id3.py` (`__translate`, `__translate_freetext`, UFID owner `http://musicbrainz.org`),
//! `formats/vorbis.py` (upper-cased names; `musicbrainz_trackid` is the recording), `formats/mp4.py`
//! (`__text_tags`, `__freeform_tags`; other freeform names are read in any case) and `formats/wav.py`
//! (`TRANSLATE_RIFF_INFO`). ffmpeg's decode shows the audio is untouched.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

use hrx_core::model::{Id3Version, Settings};
use hrx_core::tags::{
    self, existing, file_path, front_cover, read, safe_name, save_cover, tag_copy, tag_file,
    tag_in_place, undo, write, TagError, TagValues,
};

// Test files.

fn cache() -> PathBuf {
    let home = PathBuf::from(std::env::var("HOME").expect("HOME"));
    let base = if home.join("Library/Caches").is_dir() {
        home.join("Library/Caches")
    } else {
        home.join(".cache")
    };
    let dir = base.join("herbs-remixer/test-tags");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(cmd: &mut Command) -> Vec<u8> {
    let out = cmd.output().unwrap_or_else(|e| panic!("{cmd:?}: {e}"));
    assert!(
        out.status.success(),
        "{cmd:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

/// Makes `path` once with `make`, through a temporary name, one at a time.
fn cached(path: PathBuf, make: impl FnOnce(&Path)) -> PathBuf {
    static MAKING: Mutex<()> = Mutex::new(());
    let _turn = MAKING.lock().unwrap_or_else(|e| e.into_inner());
    if !path.exists() {
        let ext = path.extension().unwrap().to_str().unwrap();
        let tmp = path.with_extension(format!("part.{ext}"));
        make(&tmp);
        std::fs::rename(&tmp, &path).unwrap();
    }
    path
}

fn ffmpeg() -> Command {
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-nostdin", "-v", "error", "-y"]);
    cmd
}

/// A 64×64 picture, JPEG or PNG.
fn picture(ext: &str, colour: &str) -> Vec<u8> {
    let path = cached(cache().join(format!("cover-{colour}.{ext}")), |tmp| {
        run(ffmpeg()
            .args(["-f", "lavfi", "-i"])
            .arg(format!("color=c={colour}:s=64x64"))
            .args(["-frames:v", "1", "-update", "1"])
            .arg(tmp));
    });
    std::fs::read(path).unwrap()
}

/// The formats, each with ffmpeg's encoder arguments.
const FORMATS: [(&str, &str, &[&str]); 7] = [
    ("mp3", "mp3", &["-c:a", "libmp3lame", "-b:a", "128k"]),
    ("flac", "flac", &["-c:a", "flac"]),
    // ffmpeg puts the moov box after the audio unless asked.
    ("m4a", "m4a", &["-c:a", "aac", "-b:a", "128k"]),
    (
        "m4a-faststart",
        "m4a",
        &["-c:a", "aac", "-b:a", "128k", "-movflags", "+faststart"],
    ),
    (
        "ogg",
        "ogg",
        &["-c:a", "vorbis", "-strict", "experimental", "-ac", "2"],
    ),
    ("opus", "opus", &["-c:a", "libopus", "-b:a", "96k"]),
    ("wav", "wav", &["-c:a", "pcm_s16le"]),
];

/// A 3-second tone in the format, without tags.
fn tone(name: &str) -> PathBuf {
    let (_, ext, codec) = FORMATS.iter().find(|f| f.0 == name).unwrap();
    cached(cache().join(format!("tone-{name}.{ext}")), |tmp| {
        run(ffmpeg()
            .args(["-f", "lavfi", "-i", "sine=frequency=440:duration=3"])
            .args(["-map_metadata", "-1", "-fflags", "+bitexact"])
            .args(*codec)
            .arg(tmp));
    })
}

/// The same tone tagged by ffmpeg (another tagger), with a cover where the format takes one through ffmpeg, so
/// there are old tags to keep and put back.
fn pretagged(name: &str) -> PathBuf {
    let (_, ext, codec) = FORMATS.iter().find(|f| f.0 == name).unwrap();
    picture("jpg", "blue");
    let cover = cache().join("cover-blue.jpg");
    cached(cache().join(format!("old-{name}.{ext}")), |tmp| {
        let mut cmd = ffmpeg();
        cmd.args(["-f", "lavfi", "-i", "sine=frequency=330:duration=3"]);
        let with_cover = matches!(*ext, "mp3" | "flac" | "m4a");
        if with_cover {
            cmd.arg("-i")
                .arg(&cover)
                .args(["-map", "0:a", "-map", "1:v", "-c:v", "copy"])
                .args(["-disposition:v", "attached_pic"]);
            cmd.args(["-metadata:s:v", "comment=Cover (front)"]);
        }
        if *ext == "mp3" {
            cmd.args(["-write_id3v1", "1", "-id3v2_version", "3"]);
        }
        for (k, v) in [
            ("title", "Old Title"),
            ("artist", "Old Artist"),
            ("album", "Old Album"),
            ("date", "1999"),
            ("track", "4/9"),
            ("disc", "2/3"),
            ("BARCODE", "0000000000000"),
            ("comment", "kept"),
        ] {
            cmd.args(["-metadata", &format!("{k}={v}")]);
        }
        run(cmd.args(*codec).arg(tmp));
    })
}

/// A fresh folder for one test.
fn scratch() -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "hrx-tags-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn copy_to(src: &Path, dir: &Path) -> PathBuf {
    let dest = dir.join(src.file_name().unwrap());
    std::fs::copy(src, &dest).unwrap();
    dest
}

/// ffmpeg's decode of the audio, as an MD5.
fn audio_md5(path: &Path) -> String {
    let out = run(ffmpeg()
        .arg("-i")
        .arg(path)
        .args(["-map", "0:a", "-f", "md5", "-"]));
    String::from_utf8(out).unwrap().trim().to_string()
}

// Mutagen, in its own environment in the cache.

const MUTAGEN: &str = "1.48.1";

const DUMP: &str = r#"
import base64, hashlib, json, sys
import mutagen
from mutagen.id3 import ID3
from mutagen.flac import FLAC, Picture
from mutagen.mp3 import MP3
from mutagen.mp4 import MP4
from mutagen.wave import WAVE

path = sys.argv[1]
f = mutagen.File(path)
keys, pics = {}, []
def pic(kind, data):
    pics.append([kind, hashlib.sha256(bytes(data)).hexdigest()])
def add(k, vals):
    keys.setdefault(k, []).extend(vals)
version = None
if isinstance(f, (MP3, WAVE)):
    tags = ID3(path, translate=False) if isinstance(f, MP3) else f.tags
    version = list(tags.version) if tags is not None else None
    for frame in (tags.values() if tags is not None else []):
        if frame.FrameID == "APIC":
            pic(int(frame.type), frame.data)
        elif frame.FrameID == "UFID":
            add(frame.HashKey, [frame.data.decode()])
        elif hasattr(frame, "text"):
            add(frame.HashKey, [str(t) for t in frame.text])
elif isinstance(f, MP4):
    for k, v in f.tags.items():
        if k == "covr":
            for c in v: pic(3, c)
        elif k in ("trkn", "disk"):
            add(k, ["%d/%d" % t for t in v])
        else:
            add(k, [x.decode() if isinstance(x, bytes) else str(x) for x in v])
else:
    for k, v in f.tags:
        if k.upper() == "METADATA_BLOCK_PICTURE":
            p = Picture(base64.b64decode(v))
            pic(int(p.type), p.data)
        else:
            add(k.upper(), [v])
    if isinstance(f, FLAC):
        for p in f.pictures: pic(int(p.type), p.data)
print(json.dumps({"keys": keys, "pictures": pics, "version": version}))
"#;

fn python() -> PathBuf {
    let venv = cache().join(format!("mutagen-{MUTAGEN}"));
    static MAKING: Mutex<()> = Mutex::new(());
    let _turn = MAKING.lock().unwrap_or_else(|e| e.into_inner());
    let python = venv.join("bin/python3");
    if !python.exists() {
        let tmp = cache().join(format!("mutagen-{MUTAGEN}.part"));
        let _ = std::fs::remove_dir_all(&tmp);
        run(Command::new("python3").args(["-m", "venv"]).arg(&tmp));
        run(Command::new(tmp.join("bin/python3")).args([
            "-m",
            "pip",
            "install",
            "-q",
            &format!("mutagen=={MUTAGEN}"),
        ]));
        std::fs::rename(&tmp, &venv).unwrap();
    }
    python
}

#[derive(Debug)]
struct Dump {
    keys: BTreeMap<String, Vec<String>>,
    pictures: Vec<(u8, String)>,
    version: Option<Vec<u8>>,
}

/// What mutagen reads from the file.
fn mutagen(path: &Path) -> Dump {
    let out = run(Command::new(python()).args(["-I", "-c", DUMP]).arg(path));
    let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
    Dump {
        keys: serde_json::from_value(v["keys"].clone()).unwrap(),
        pictures: serde_json::from_value(v["pictures"].clone()).unwrap(),
        version: serde_json::from_value(v["version"].clone()).unwrap(),
    }
}

fn sha256(data: &[u8]) -> String {
    let out = Command::new("shasum")
        .args(["-a", "256"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            child.stdin.take().unwrap().write_all(data)?;
            child.wait_with_output()
        })
        .unwrap();
    String::from_utf8(out.stdout).unwrap()[..64].to_string()
}

// The values.

const RECORDING: &str = "c11b0a6c-7f71-4ac3-a3d6-8b5c3d7e4a11";
const TRACK: &str = "1e0f8a37-49b7-3a52-bf5e-0d2a3f6c9b22";
const RELEASE: &str = "2a6f2c4e-1b3d-4f5a-9c8e-7d6b5a4c3b33";
const GROUP: &str = "3b7a3d5f-2c4e-4a6b-8d9f-8e7c6b5a4d44";
const ARTIST_1: &str = "b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d";
const ARTIST_2: &str = "4d5447d7-c61c-4120-ba1b-d7f471d385b9";
const ACOUSTID: &str = "5c8b4e6a-3d5f-4b7c-9e0a-9f8d7c6b5e55";

fn values() -> TagValues {
    TagValues {
        title: Some("Here Comes the Sun (Café mix)".into()),
        artist: Some("The Beatles & Billy Preston".into()),
        album: Some("Abbey Road".into()),
        album_artist: Some("The Beatles".into()),
        track: Some(7),
        track_total: Some(17),
        disc: Some(1),
        disc_total: Some(2),
        date: Some("1969-09-26".into()),
        original_date: Some("1969-09-26".into()),
        genres: vec!["rock".into(), "pop".into()],
        label: Some("Apple Records".into()),
        catalog_number: Some("PCS 7088".into()),
        barcode: Some("077774644624".into()),
        media: Some("12\" Vinyl".into()),
        release_country: Some("GB".into()),
        isrc: Some("GBAYE0601696".into()),
        mb_recording_id: Some(RECORDING.into()),
        mb_track_id: Some(TRACK.into()),
        mb_release_id: Some(RELEASE.into()),
        mb_release_group_id: Some(GROUP.into()),
        mb_artist_ids: vec![ARTIST_1.into(), ARTIST_2.into()],
        mb_album_artist_ids: vec![ARTIST_1.into()],
        acoustid_id: Some(ACOUSTID.into()),
        lyrics: None,
        remove_front_cover: false,
    }
}

fn v(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

/// Picard's fields for `values()`, by format (the table in the file's header names where each comes from).
fn picard_fields(ext: &str) -> Vec<(&'static str, Vec<String>)> {
    match ext {
        "mp3" | "wav" => vec![
            ("TIT2", v(&["Here Comes the Sun (Café mix)"])),
            ("TPE1", v(&["The Beatles & Billy Preston"])),
            ("TALB", v(&["Abbey Road"])),
            ("TPE2", v(&["The Beatles"])),
            ("TRCK", v(&["7/17"])),
            ("TPOS", v(&["1/2"])),
            ("TDRC", v(&["1969-09-26"])),
            ("TDOR", v(&["1969-09-26"])),
            ("TCON", v(&["rock", "pop"])),
            ("TPUB", v(&["Apple Records"])),
            ("TXXX:CATALOGNUMBER", v(&["PCS 7088"])),
            ("TXXX:BARCODE", v(&["077774644624"])),
            ("TMED", v(&["12\" Vinyl"])),
            ("TXXX:MusicBrainz Album Release Country", v(&["GB"])),
            ("TSRC", v(&["GBAYE0601696"])),
            ("UFID:http://musicbrainz.org", v(&[RECORDING])),
            ("TXXX:MusicBrainz Release Track Id", v(&[TRACK])),
            ("TXXX:MusicBrainz Album Id", v(&[RELEASE])),
            ("TXXX:MusicBrainz Release Group Id", v(&[GROUP])),
            ("TXXX:MusicBrainz Artist Id", v(&[ARTIST_1, ARTIST_2])),
            ("TXXX:MusicBrainz Album Artist Id", v(&[ARTIST_1])),
            ("TXXX:Acoustid Id", v(&[ACOUSTID])),
        ],
        "m4a" => {
            let free = |name: &str| -> &'static str {
                Box::leak(format!("----:com.apple.iTunes:{name}").into_boxed_str())
            };
            vec![
                ("©nam", v(&["Here Comes the Sun (Café mix)"])),
                ("©ART", v(&["The Beatles & Billy Preston"])),
                ("©alb", v(&["Abbey Road"])),
                ("aART", v(&["The Beatles"])),
                ("trkn", v(&["7/17"])),
                ("disk", v(&["1/2"])),
                ("©day", v(&["1969-09-26"])),
                (free("ORIGINALDATE"), v(&["1969-09-26"])),
                ("©gen", v(&["rock", "pop"])),
                (free("LABEL"), v(&["Apple Records"])),
                (free("CATALOGNUMBER"), v(&["PCS 7088"])),
                (free("BARCODE"), v(&["077774644624"])),
                (free("MEDIA"), v(&["12\" Vinyl"])),
                (free("MusicBrainz Album Release Country"), v(&["GB"])),
                (free("ISRC"), v(&["GBAYE0601696"])),
                (free("MusicBrainz Track Id"), v(&[RECORDING])),
                (free("MusicBrainz Release Track Id"), v(&[TRACK])),
                (free("MusicBrainz Album Id"), v(&[RELEASE])),
                (free("MusicBrainz Release Group Id"), v(&[GROUP])),
                (free("MusicBrainz Artist Id"), v(&[ARTIST_1, ARTIST_2])),
                (free("MusicBrainz Album Artist Id"), v(&[ARTIST_1])),
                (free("Acoustid Id"), v(&[ACOUSTID])),
            ]
        }
        _ => vec![
            ("TITLE", v(&["Here Comes the Sun (Café mix)"])),
            ("ARTIST", v(&["The Beatles & Billy Preston"])),
            ("ALBUM", v(&["Abbey Road"])),
            ("ALBUMARTIST", v(&["The Beatles"])),
            ("TRACKNUMBER", v(&["7"])),
            ("TRACKTOTAL", v(&["17"])),
            ("DISCNUMBER", v(&["1"])),
            ("DISCTOTAL", v(&["2"])),
            ("DATE", v(&["1969-09-26"])),
            ("ORIGINALDATE", v(&["1969-09-26"])),
            ("GENRE", v(&["rock", "pop"])),
            ("LABEL", v(&["Apple Records"])),
            ("CATALOGNUMBER", v(&["PCS 7088"])),
            ("BARCODE", v(&["077774644624"])),
            ("MEDIA", v(&["12\" Vinyl"])),
            ("RELEASECOUNTRY", v(&["GB"])),
            ("ISRC", v(&["GBAYE0601696"])),
            ("MUSICBRAINZ_TRACKID", v(&[RECORDING])),
            ("MUSICBRAINZ_RELEASETRACKID", v(&[TRACK])),
            ("MUSICBRAINZ_ALBUMID", v(&[RELEASE])),
            ("MUSICBRAINZ_RELEASEGROUPID", v(&[GROUP])),
            ("MUSICBRAINZ_ARTISTID", v(&[ARTIST_1, ARTIST_2])),
            ("MUSICBRAINZ_ALBUMARTISTID", v(&[ARTIST_1])),
            ("ACOUSTID_ID", v(&[ACOUSTID])),
        ],
    }
}

fn ext_of(path: &Path) -> &str {
    path.extension().unwrap().to_str().unwrap()
}

/// The RIFF INFO chunk's items, read straight from the WAV's bytes.
fn riff_info(path: &Path) -> BTreeMap<String, String> {
    let bytes = std::fs::read(path).unwrap();
    let mut items = BTreeMap::new();
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
        if id == b"LIST" && &bytes[at + 8..at + 12] == b"INFO" {
            let mut i = at + 12;
            while i + 8 <= at + 8 + size {
                let key = String::from_utf8_lossy(&bytes[i..i + 4]).into_owned();
                let n = u32::from_le_bytes(bytes[i + 4..i + 8].try_into().unwrap()) as usize;
                let value = String::from_utf8_lossy(&bytes[i + 8..i + 8 + n]);
                items.insert(key, value.trim_end_matches('\0').to_string());
                i += 8 + n + (n & 1);
            }
        }
        at += 8 + size + (size & 1);
    }
    items
}

// The tests.

/// Every field of §7 and the front cover, in each format: read back the same by the app, found by mutagen in
/// Picard's fields, and the audio untouched.
#[test]
fn every_format_round_trips_in_picards_fields() {
    let jpg = picture("jpg", "red");
    let dir = scratch();
    for (name, _, _) in FORMATS {
        let src = tone(name);
        let file = copy_to(&src, &dir);
        let before = audio_md5(&file);
        write(&file, &values(), Some(&jpg), Id3Version::V24).unwrap();

        assert_eq!(read(&file).unwrap(), values(), "{name}: read back");
        assert_eq!(
            front_cover(&file).unwrap(),
            Some(jpg.clone()),
            "{name}: cover"
        );
        let dump = mutagen(&file);
        let ext = ext_of(&file);
        for (key, want) in picard_fields(ext) {
            assert_eq!(dump.keys.get(key), Some(&want), "{name}: {key} in {dump:?}");
        }
        assert_eq!(
            dump.pictures,
            vec![(3, sha256(&jpg))],
            "{name}: one front cover"
        );
        if ext == "mp3" {
            assert_eq!(dump.version, Some(vec![2, 4, 0]), "ID3v2.4 by default");
        }
        if ext == "wav" {
            let info = riff_info(&file);
            for (key, want) in [
                ("INAM", "Here Comes the Sun (Café mix)"),
                ("IART", "The Beatles & Billy Preston"),
                ("IPRD", "Abbey Road"),
                ("ICRD", "1969-09-26"),
                ("IGNR", "rock; pop"),
                ("ITRK", "7"),
                ("ICNT", "GB"),
                ("IMED", "12\" Vinyl"),
            ] {
                assert_eq!(info.get(key).map(String::as_str), Some(want), "wav {key}");
            }
        }
        assert_eq!(audio_md5(&file), before, "{name}: audio untouched");
        assert_eq!(
            audio_md5(&file),
            audio_md5(&src),
            "{name}: same as the source"
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// Plain lyrics (E145) in Picard's fields: ID3 USLT (MP3, WAV's ID3 chunk, v2.4 and v2.3), Vorbis LYRICS (FLAC,
/// Ogg, Opus) and MP4 ©lyr. A write without lyrics keeps the file's own; new lyrics replace them, one copy only.
#[test]
fn lyrics_are_written_kept_and_replaced_in_every_format() {
    const WORDS: &str = "Here comes the sun\nLittle darling, it's been a long cold lonely winter";
    let dir = scratch();
    let mut runs: Vec<(&str, Id3Version)> =
        FORMATS.iter().map(|f| (f.0, Id3Version::V24)).collect();
    runs.push(("mp3", Id3Version::V23));
    runs.push(("wav", Id3Version::V23));
    for (name, id3) in runs {
        let file = copy_to(&tone(name), &dir);
        let mut with = values();
        with.lyrics = Some(WORDS.into());
        write(&file, &with, None, id3).unwrap();
        assert_eq!(
            read(&file).unwrap().lyrics.as_deref(),
            Some(WORDS),
            "{name} {id3:?}: read back"
        );
        let lyrics_in = |file: &Path| -> Vec<String> {
            let dump = mutagen(file);
            ["USLT::XXX", "LYRICS", "UNSYNCEDLYRICS", "©lyr"]
                .iter()
                .filter_map(|k| dump.keys.get(*k))
                // mutagen's USLT text is one string, which the dump lists by character.
                .map(|v| {
                    if v.len() > 1 && v.iter().all(|c| c.chars().count() == 1) {
                        v.concat()
                    } else {
                        v.join("|")
                    }
                })
                .collect()
        };
        assert_eq!(
            lyrics_in(&file),
            vec![WORDS.to_string()],
            "{name} {id3:?}: Picard's field"
        );

        write(&file, &values(), None, id3).unwrap();
        assert_eq!(
            read(&file).unwrap().lyrics.as_deref(),
            Some(WORDS),
            "{name} {id3:?}: kept"
        );

        let mut other = values();
        other.lyrics = Some("Sun, sun, sun, here it comes".into());
        write(&file, &other, None, id3).unwrap();
        assert_eq!(
            lyrics_in(&file),
            vec!["Sun, sun, sun, here it comes".to_string()],
            "{name} {id3:?}: replaced"
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// ID3v2.3 for older players (§7): Picard's v2.3 forms, several values joined with "/", and the app reads it back.
#[test]
fn id3v23_on_request() {
    let dir = scratch();
    for name in ["mp3", "wav"] {
        let file = copy_to(&tone(name), &dir);
        write(&file, &values(), None, Id3Version::V23).unwrap();
        if name == "mp3" {
            let dump = mutagen(&file);
            assert_eq!(dump.version, Some(vec![2, 3, 0]));
            let k = |key: &str| dump.keys.get(key).cloned();
            assert_eq!(k("TYER"), Some(v(&["1969"])));
            assert_eq!(k("TDAT"), Some(v(&["2609"])));
            assert_eq!(k("TORY"), Some(v(&["1969"])));
            assert_eq!(k("TDRC"), None);
            assert_eq!(
                k("TXXX:MusicBrainz Artist Id"),
                Some(vec![format!("{ARTIST_1}/{ARTIST_2}")])
            );
            assert_eq!(k("UFID:http://musicbrainz.org"), Some(v(&[RECORDING])));
        }
        let mut want = values();
        // ID3v2.3 keeps only the original year (Picard writes the same), and its genres are one text.
        want.original_date = Some("1969".into());
        want.genres = vec!["rock/pop".into()];
        assert_eq!(read(&file).unwrap(), want, "{name}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// A field without a value leaves the file, so nothing of the old tags disagrees; other tags stay.
#[test]
fn missing_fields_are_removed_and_others_kept() {
    let dir = scratch();
    for (name, _, _) in FORMATS {
        let file = copy_to(&pretagged(name), &dir);
        let few = TagValues {
            title: Some("New".into()),
            ..TagValues::default()
        };
        write(&file, &few, None, Id3Version::V24).unwrap();
        let back = read(&file).unwrap();
        assert_eq!(back, few, "{name}");
        let dump = mutagen(&file);
        let has = |k: &str| dump.keys.keys().any(|key| key.eq_ignore_ascii_case(k));
        assert!(
            !has("TXXX:BARCODE") && !has("BARCODE") && !has("----:com.apple.iTunes:BARCODE"),
            "{name}: {dump:?}"
        );
        let comment = dump
            .keys
            .values()
            .any(|vals| vals.iter().any(|v| v == "kept"));
        if name != "wav" {
            assert!(comment, "{name}: another tag is kept: {dump:?}");
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// Tagging in place keeps the old tags, and Undo puts them back: the very same bytes where the audio doesn't move
/// with the tags, the same tags and audio in Ogg.
#[test]
fn undo_puts_the_old_tags_back() {
    let jpg = picture("jpg", "red");
    let dir = scratch();
    for (name, _, _) in FORMATS {
        let original = pretagged(name);
        let file = copy_to(&original, &dir);
        let old_bytes = std::fs::read(&file).unwrap();
        let old_dump = mutagen(&file);
        let old = tag_in_place(&file, &values(), Some(&jpg), Id3Version::V24).unwrap();
        assert_ne!(std::fs::read(&file).unwrap(), old_bytes, "{name}: tagged");
        assert_eq!(read(&file).unwrap(), values(), "{name}");

        // The kept tags survive being saved with History (R15) as JSON.
        let old: tags::OldTags =
            serde_json::from_str(&serde_json::to_string(&old).unwrap()).unwrap();
        undo(&file, &old).unwrap();
        if matches!(name, "ogg" | "opus") {
            let dump = mutagen(&file);
            assert_eq!(dump.keys, old_dump.keys, "{name}");
            assert_eq!(dump.pictures, old_dump.pictures, "{name}");
            assert_eq!(audio_md5(&file), audio_md5(&original), "{name}");
        } else {
            assert!(
                std::fs::read(&file).unwrap() == old_bytes,
                "{name}: the same bytes"
            );
        }
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().starts_with(".hrx-part"))
            .collect();
        assert!(leftovers.is_empty(), "{name}: nothing half-written left");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// Undo refuses, changing nothing, when the audio is no longer what was tagged.
#[test]
fn undo_refuses_changed_audio() {
    let dir = scratch();
    for name in ["mp3", "flac", "m4a", "wav"] {
        let file = copy_to(&pretagged(name), &dir);
        let old = tag_in_place(&file, &values(), None, Id3Version::V24).unwrap();
        let mut bytes = std::fs::read(&file).unwrap();
        let middle = bytes.len() * 2 / 3;
        bytes[middle] ^= 0x55;
        std::fs::write(&file, &bytes).unwrap();
        let err = undo(&file, &old).unwrap_err();
        assert!(matches!(err, TagError::Changed { .. }), "{name}: {err}");
        assert_eq!(std::fs::read(&file).unwrap(), bytes, "{name}: left alone");
    }
    // Ogg keeps only its comment packet: a change in the last page's audio is still seen.
    for name in ["ogg", "opus"] {
        let file = copy_to(&pretagged(name), &dir);
        let old = tag_in_place(&file, &values(), None, Id3Version::V24).unwrap();
        let mut bytes = std::fs::read(&file).unwrap();
        let near_end = bytes.len() - 10;
        bytes[near_end] ^= 0x55;
        std::fs::write(&file, &bytes).unwrap();
        let err = undo(&file, &old).unwrap_err();
        assert!(matches!(err, TagError::Changed { .. }), "{name}: {err}");
        assert_eq!(std::fs::read(&file).unwrap(), bytes, "{name}: left alone");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// Tagging a copy (the default, §1): the source keeps every byte, an existing file is never replaced, and a
/// failure leaves nothing behind.
#[test]
fn copies_leave_the_source_alone() {
    let dir = scratch();
    let src = copy_to(&pretagged("mp3"), &dir);
    let src_bytes = std::fs::read(&src).unwrap();
    let dest = dir.join("out/The Beatles/x.mp3");
    tag_copy(&src, &dest, &values(), None, Id3Version::V24).unwrap();
    assert_eq!(std::fs::read(&src).unwrap(), src_bytes);
    assert_eq!(read(&dest).unwrap(), values());

    let before = std::fs::read(&dest).unwrap();
    let err = tag_copy(&src, &dest, &TagValues::default(), None, Id3Version::V24).unwrap_err();
    assert!(matches!(err, TagError::Exists { .. }), "{err}");
    assert_eq!(std::fs::read(&dest).unwrap(), before);

    // A name of the longest length allowed (255 bytes) is tagged, and its Undo works.
    let long = dir.join(format!("out/{}.mp3", "a".repeat(251)));
    tag_copy(&src, &long, &values(), None, Id3Version::V24).unwrap();
    let copied = std::fs::read(&long).unwrap();
    let old = tag_in_place(&long, &TagValues::default(), None, Id3Version::V24).unwrap();
    undo(&long, &old).unwrap();
    assert_eq!(std::fs::read(&long).unwrap(), copied);
    std::fs::remove_file(&long).unwrap();

    let text = dir.join("notes.mp3");
    std::fs::write(&text, b"not audio at all").unwrap();
    let dest2 = dir.join("out/notes.mp3");
    assert!(tag_copy(&text, &dest2, &values(), None, Id3Version::V24).is_err());
    let names: Vec<_> = std::fs::read_dir(dir.join("out"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        vec!["The Beatles".to_string()],
        "nothing left from the failure"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

/// Write Tags as Settings say: a copy named by the pattern with cover.jpg beside it, or the file itself with its
/// old tags kept.
#[test]
fn tag_file_follows_settings() {
    let jpg = picture("jpg", "red");
    let png = picture("png", "green");
    let dir = scratch();
    let src = copy_to(&tone("mp3"), &dir);
    let out = dir.join("Music");

    let mut settings = Settings {
        save_cover_jpg: true,
        ..Settings::default()
    };
    let tagged = tag_file(&src, &values(), Some(&jpg), &settings, &out).unwrap();
    let album = out.join("The Beatles/Abbey Road (1969)");
    assert_eq!(
        tagged.path,
        album.join("1-07 Here Comes the Sun (Café mix).mp3")
    );
    assert_eq!(tagged.old, None);
    assert_eq!(tagged.cover_file, Some(album.join("cover.jpg")));
    assert_eq!(std::fs::read(album.join("cover.jpg")).unwrap(), jpg);
    // The cover already there is kept.
    assert_eq!(save_cover(&album, &jpg).unwrap(), None);
    assert_eq!(
        save_cover(&album, &png).unwrap(),
        Some(album.join("cover.png"))
    );

    settings.tag_in_place = true;
    settings.save_cover_jpg = false;
    let in_place = tag_file(&src, &values(), None, &settings, &out).unwrap();
    assert_eq!(in_place.path, src);
    assert!(in_place.old.is_some());
    assert_eq!(read(&src).unwrap(), values());
    std::fs::remove_dir_all(dir).unwrap();
}

/// What R08's hints read, from tags another tagger (ffmpeg) wrote.
#[test]
fn existing_tags_for_hints() {
    for (name, _, _) in FORMATS {
        let tags = existing(&pretagged(name)).unwrap();
        assert_eq!(tags.title.as_deref(), Some("Old Title"), "{name}");
        assert_eq!(tags.artist.as_deref(), Some("Old Artist"), "{name}");
        assert_eq!(tags.album.as_deref(), Some("Old Album"), "{name}");
        assert_eq!(tags.year, Some(1999), "{name}");
        assert_eq!(tags.track, Some(4), "{name}");
        if name != "wav" {
            // ffmpeg's WAV muxer writes RIFF INFO only, which has no disc.
            assert_eq!((tags.disc, tags.disc_total), (Some(2), Some(3)), "{name}");
        }
    }
    let untagged = existing(&tone("mp3")).unwrap();
    assert_eq!(untagged, Default::default());
}

/// Values are checked before anything is written.
#[test]
fn bad_values_are_refused() {
    let dir = scratch();
    let file = copy_to(&tone("mp3"), &dir);
    let bytes = std::fs::read(&file).unwrap();
    let bad = [
        TagValues {
            date: Some("26/09/1969".into()),
            ..values()
        },
        TagValues {
            title: Some("two\nlines".into()),
            ..values()
        },
        TagValues {
            track: Some(0),
            ..values()
        },
    ];
    for (values, field) in bad.into_iter().zip(["Date", "Title", "Track"]) {
        let err = write(&file, &values, None, Id3Version::V24).unwrap_err();
        assert!(
            matches!(&err, TagError::BadValue { field: f, .. } if *f == field),
            "{err}"
        );
    }
    let err = write(&file, &values(), Some(b"GIF89a....."), Id3Version::V24).unwrap_err();
    assert_eq!(err, TagError::BadCover);
    assert_eq!(std::fs::read(&file).unwrap(), bytes, "nothing written");

    let text = dir.join("notes.txt");
    std::fs::write(&text, b"hello").unwrap();
    assert!(read(&text).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

/// Dates are "YYYY", "YYYY-MM" or "YYYY-MM-DD", as MusicBrainz gives them; year 0 is no year.
#[test]
fn dates_as_musicbrainz_gives_them() {
    let with = |date: &str| TagValues {
        original_date: Some(date.into()),
        ..values()
    };
    for good in ["1969", "1969-09", "1969-09-26"] {
        assert_eq!(with(good).validate(), Ok(()), "{good}");
    }
    for bad in [
        "19a9",
        "196",
        "19690",
        "1969-9",
        "1969-1a",
        "1969-09-2",
        "1969-09-2a",
        "19a9-09-26",
        "1969-0a-26",
        "1969-09-26-01",
    ] {
        let err = with(bad).validate().unwrap_err();
        assert_eq!(
            err,
            TagError::BadValue {
                field: "Original date",
                value: bad.into()
            },
            "{bad}"
        );
    }
    let year_zero = TagValues {
        date: Some("0000".into()),
        original_date: None,
        ..values()
    };
    assert_eq!(year_zero.year(), None);
}

/// Frames another tagger may leave: a UFID of another owner, a back cover before the front, and zero track and
/// disc numbers (no number). MP4's zero numbers too.
#[test]
fn other_taggers_frames_are_read_right() {
    let dir = scratch();
    let mp3 = copy_to(&tone("mp3"), &dir);
    picture("jpg", "blue");
    picture("png", "red");
    let back = std::fs::read(cache().join("cover-blue.jpg")).unwrap();
    let front = std::fs::read(cache().join("cover-red.png")).unwrap();
    run(Command::new(python())
        .args(["-I", "-c", ID3_OTHERS])
        .arg(&mp3)
        .arg(cache().join("cover-blue.jpg"))
        .arg(cache().join("cover-red.png")));
    let got = read(&mp3).unwrap();
    assert_eq!(got.mb_recording_id.as_deref(), Some("old-recording"));
    assert_eq!((got.track, got.track_total), (None, None));
    assert_eq!((got.disc, got.disc_total), (None, None));
    assert_eq!(front_cover(&mp3).unwrap(), Some(front));
    assert_ne!(front_cover(&mp3).unwrap(), Some(back));
    // Writing replaces MusicBrainz's UFID and keeps the other owner's.
    write(&mp3, &values(), None, Id3Version::V24).unwrap();
    let dump = mutagen(&mp3);
    assert_eq!(dump.keys["UFID:http://musicbrainz.org"], [RECORDING]);
    assert_eq!(dump.keys["UFID:http://example.com"], ["other"]);
    assert_eq!(
        run(Command::new(python())
            .args(["-I", "-c", "import sys; from mutagen.id3 import ID3; print(len(ID3(sys.argv[1]).getall('UFID')))"])
            .arg(&mp3)),
        b"2\n"
    );

    // Without a recording ID, MusicBrainz's UFID goes and the other owner's stays.
    let no_recording = TagValues {
        mb_recording_id: None,
        ..values()
    };
    write(&mp3, &no_recording, None, Id3Version::V24).unwrap();
    let dump = mutagen(&mp3);
    assert!(!dump.keys.contains_key("UFID:http://musicbrainz.org"));
    assert_eq!(dump.keys["UFID:http://example.com"], ["other"]);

    let m4a = copy_to(&tone("m4a"), &dir);
    run(Command::new(python())
        .args(["-I", "-c", MP4_ZEROS])
        .arg(&m4a));
    let got = read(&m4a).unwrap();
    assert_eq!((got.track, got.track_total), (None, None));
    assert_eq!((got.disc, got.disc_total), (None, None));
    std::fs::remove_dir_all(dir).unwrap();
}

const ID3_OTHERS: &str = r#"
import sys
from mutagen.id3 import ID3, UFID, APIC, TPOS, TRCK
tags = ID3()
tags.add(UFID(owner="http://example.com", data=b"other"))
tags.add(UFID(owner="http://musicbrainz.org", data=b"old-recording"))
tags.add(APIC(encoding=3, mime="image/jpeg", type=4, desc="back", data=open(sys.argv[2], "rb").read()))
tags.add(APIC(encoding=3, mime="image/png", type=3, desc="front", data=open(sys.argv[3], "rb").read()))
tags.add(TRCK(encoding=3, text="0/0"))
tags.add(TPOS(encoding=3, text="0"))
tags.save(sys.argv[1], v2_version=4)
"#;

const MP4_ZEROS: &str = r#"
import sys
from mutagen.mp4 import MP4
f = MP4(sys.argv[1])
f["trkn"] = [(0, 0)]
f["disk"] = [(0, 0)]
f.save()
"#;

// File names (§7).

fn named(pattern: &str, values: &TagValues) -> String {
    file_path(pattern, values, "mp3").unwrap()
}

#[test]
fn file_names_from_the_pattern() {
    let one_disc = TagValues {
        disc: Some(1),
        disc_total: Some(1),
        ..values()
    };
    let default = Settings::default().file_naming;
    let cases: Vec<(&str, TagValues, &str)> = vec![
        (
            &default,
            one_disc.clone(),
            "The Beatles/Abbey Road (1969)/07 Here Comes the Sun (Café mix).mp3",
        ),
        // With discs, NN becomes D-NN.
        (
            &default,
            values(),
            "The Beatles/Abbey Road (1969)/1-07 Here Comes the Sun (Café mix).mp3",
        ),
        // Disc 2 of an unknown number of discs.
        (
            &default,
            TagValues {
                disc: Some(2),
                disc_total: None,
                ..values()
            },
            "The Beatles/Abbey Road (1969)/2-07 Here Comes the Sun (Café mix).mp3",
        ),
        // Disc 1 of an unknown number of discs: one disc.
        (
            &default,
            TagValues {
                disc: Some(1),
                disc_total: None,
                ..values()
            },
            "The Beatles/Abbey Road (1969)/07 Here Comes the Sun (Café mix).mp3",
        ),
        // Text around words, any letters: a word glued to text is text; text after the last word is kept.
        (
            "Música/XArtist/Artist – Title (rip)",
            one_disc.clone(),
            "Música/XArtist/The Beatles – Here Comes the Sun (Café mix) (rip).mp3",
        ),
        // A pattern with its own D leaves NN alone; "Disc" is text, not the word D.
        (
            "Album/Disc D/NN Title",
            values(),
            "Abbey Road/Disc 1/07 Here Comes the Sun (Café mix).mp3",
        ),
        // 100 tracks or more: three digits.
        (
            "NN Title",
            TagValues {
                track: Some(5),
                track_total: Some(120),
                disc_total: Some(1),
                ..values()
            },
            "005 Here Comes the Sun (Café mix).mp3",
        ),
        // No year: the empty brackets go. No album artist: the artist.
        (
            &default,
            TagValues {
                date: None,
                original_date: None,
                album_artist: None,
                ..one_disc.clone()
            },
            "The Beatles & Billy Preston/Abbey Road/07 Here Comes the Sun (Café mix).mp3",
        ),
        // The year falls back to the original date.
        (
            &default,
            TagValues {
                date: None,
                original_date: Some("1970".into()),
                ..one_disc.clone()
            },
            "The Beatles/Abbey Road (1970)/07 Here Comes the Sun (Café mix).mp3",
        ),
        // No artist at all: that folder goes. No track: no number.
        (
            &default,
            TagValues {
                artist: None,
                album_artist: None,
                track: None,
                ..one_disc.clone()
            },
            "Abbey Road (1969)/Here Comes the Sun (Café mix).mp3",
        ),
        // Refused characters and "/" in values; a leading dot would hide the folder; trailing dots go.
        (
            &default,
            TagValues {
                album: Some("...And Justice for All".into()),
                album_artist: Some("AC/DC".into()),
                title: Some("What? <Live> \"1\": a|b*c\\d.".into()),
                ..one_disc.clone()
            },
            "AC_DC/And Justice for All (1969)/07 What_ _Live_ _1__ a_b_c_d.mp3",
        ),
        // The pattern's own text is cleaned too.
        (
            "Artist: Album?/Title",
            one_disc.clone(),
            "The Beatles_ Abbey Road_/Here Comes the Sun (Café mix).mp3",
        ),
        // Text in the pattern is kept as written.
        (
            "Rips/Artist - Album/NN - Title",
            one_disc.clone(),
            "Rips/The Beatles - Abbey Road/07 - Here Comes the Sun (Café mix).mp3",
        ),
    ];
    for (pattern, values, want) in cases {
        assert_eq!(named(pattern, &values), want, "{pattern}");
    }
}

#[test]
fn file_names_fit_and_need_a_title() {
    let long = TagValues {
        title: Some("é".repeat(300)),
        album: Some("a".repeat(400)),
        disc_total: Some(1),
        ..values()
    };
    let path = named(&Settings::default().file_naming, &long);
    for part in path.split('/') {
        assert!(part.len() <= 255, "{} bytes", part.len());
    }
    assert!(path.ends_with(".mp3"));
    assert!(path.split('/').nth(1).unwrap().starts_with("aaaa"));
    // The name and its extension take all 255 bytes; a two-byte letter isn't cut in half.
    let ascii = TagValues {
        title: Some("a".repeat(300)),
        ..long.clone()
    };
    assert_eq!(named("Title", &ascii).len(), 255);
    assert_eq!(named("Title", &long), format!("{}.mp3", "é".repeat(125)));

    let untitled = TagValues {
        title: Some("  ".into()),
        ..values()
    };
    assert_eq!(
        file_path("NN Title", &untitled, "mp3"),
        Err(TagError::NoTitle)
    );
    // A title of only dots still names the file.
    let dots = TagValues {
        title: Some("...".into()),
        disc_total: Some(1),
        ..values()
    };
    assert_eq!(named("Title", &dots), "_.mp3");
    assert_eq!(safe_name("a:b/c"), "a_b/c");
}

/// archive.org's MP3 of The Slip's "Letting You": its ID3v2.3 tag is unsynchronised (flag 0x80, as the release's
/// tracks there all are).
fn unsynchronised() -> PathBuf {
    let file = cached(cache().join("slip-03_letting_you.mp3"), |tmp| {
        run(Command::new("curl")
            .args(["-sfL", "-A", "HerbsRemixerTests/0.1", "-o"])
            .arg(tmp)
            .arg("https://archive.org/download/nine_inch_nails_the_slip/03_letting_you.mp3"));
    });
    let head = std::fs::read(&file).unwrap();
    assert_eq!(&head[..4], b"ID3\x03", "not an ID3v2.3 file");
    assert_eq!(
        head[5] & 0x80,
        0x80,
        "the test file is no longer unsynchronised"
    );
    file
}

/// Tags written over an unsynchronised ID3v2.3 tag read back, here and in another tagger, in both versions, and the
/// audio is untouched (bugs.md, found by R16).
#[test]
fn an_unsynchronised_tag_is_written_and_read_back() {
    let dir = scratch();
    for id3 in [Id3Version::V24, Id3Version::V23] {
        let file = copy_to(&unsynchronised(), &dir);
        let before = audio_md5(&file);
        write(&file, &values(), None, id3).unwrap();
        let back = read(&file).unwrap();
        assert_eq!(back.title, values().title, "{id3:?}");
        assert_eq!(back.album, values().album, "{id3:?}");
        assert_eq!(back.track, Some(7), "{id3:?}");
        let dump = mutagen(&file);
        assert_eq!(
            dump.keys.get("TIT2").cloned(),
            Some(v(&["Here Comes the Sun (Café mix)"])),
            "{id3:?}"
        );
        assert_eq!(audio_md5(&file), before, "{id3:?}: the audio changed");
        std::fs::remove_file(&file).unwrap();
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// ---------- tagging by hand (MT3): a job with no release, written and read back by mutagen ----------

mod manual {
    use super::*;
    use hrx_core::acoustid::{AcoustIdError, Match};
    use hrx_core::identify::{IdentifyError, Lookups};
    use hrx_core::jobs::{Config, Outside, Runner};
    use hrx_core::model::{
        AddWay, AddedItem, AddedWhat, AudioFile, CoverEdit, CoverSize, FieldEdit, FileKind, Hints,
        ManualDraft, ManualRow, RowSource,
    };
    use hrx_core::musicbrainz::Release;
    use hrx_core::net::NetError;
    use std::sync::Arc;

    /// No network at all: nothing is ever identified.
    struct Offline;

    fn offline() -> IdentifyError {
        IdentifyError::AcoustId(AcoustIdError::Net(NetError::Offline))
    }

    impl Lookups for Offline {
        fn acoustid(&self, _: &str, _: u32) -> Result<Vec<Match>, IdentifyError> {
            Err(offline())
        }
        fn release(&self, _: &str) -> Result<Release, IdentifyError> {
            Err(offline())
        }
        fn search(&self, _: Option<&str>, _: Option<&str>) -> Result<Vec<Release>, IdentifyError> {
            Err(offline())
        }
        fn toc_lookup(&self, _: &[u64]) -> Result<Vec<Release>, IdentifyError> {
            Err(offline())
        }
    }

    impl Outside for Offline {
        fn front_cover(&self, _: &str, _: CoverSize) -> Result<Option<Vec<u8>>, IdentifyError> {
            Err(offline())
        }
    }

    fn job(r: &Runner, sources: &[PathBuf], first_id: u64) -> u64 {
        let files: Vec<AudioFile> = sources
            .iter()
            .enumerate()
            .map(|(n, p)| AudioFile {
                id: first_id + n as u64,
                uri: p.display().to_string(),
                name: p.file_name().unwrap().to_string_lossy().into_owned(),
                kind: FileKind::Track,
                length_ms: 3_000,
                hints: Hints::default(),
            })
            .collect();
        let item = AddedItem {
            id: first_id + 100,
            way: AddWay::TagTracks,
            label: "Tracks".into(),
            what: AddedWhat::Tracks {
                count: files.len() as u32,
            },
            length_ms: 3_000 * files.len() as u64,
            hints: Hints::default(),
            files,
        };
        r.add(&[item]).unwrap()[0]
    }

    /// Edit Tags on the job: album fields once, a title and number per file, the given cover choice.
    fn tag_by_hand(r: &Runner, id: u64, prefix: &str, cover: Option<&[u8]>, remove: bool) {
        r.start_manual(id, vec![]).unwrap();
        let mut d = ManualDraft::default();
        d.shared.album = FieldEdit::Set(format!("{prefix} Album"));
        d.shared.date = FieldEdit::Set("2001".into());
        d.shared.genre = FieldEdit::Set("Jazz".into());
        for (n, f) in r.job(id).unwrap().files.iter().enumerate() {
            let mut row = ManualRow::new(RowSource::File(f.id));
            row.title = FieldEdit::Set(format!("{prefix} {}", n + 1));
            row.track = FieldEdit::Set((n + 1).to_string());
            d.rows.push(row);
        }
        if remove {
            d.cover = CoverEdit::Remove;
        }
        r.set_manual(id, d).unwrap();
        if let Some(c) = cover {
            r.set_manual_cover(id, c).unwrap();
        }
        r.write(id, false).unwrap();
    }

    fn keys(ext: &str) -> [&'static str; 4] {
        match ext {
            "mp3" | "wav" => ["TIT2", "TALB", "TPE1", "TCON"],
            "m4a" => ["©nam", "©alb", "©ART", "©gen"],
            _ => ["TITLE", "ALBUM", "ARTIST", "GENRE"],
        }
    }

    fn written(dir: &Path, album: &str) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.to_string_lossy().contains(album) {
                    out.push(p);
                }
            }
        }
        out.sort();
        out
    }

    #[test]
    fn an_album_with_no_release_tagged_by_hand_reads_back_in_every_format() {
        let dir = scratch();
        let names: Vec<&str> = FORMATS.iter().map(|f| f.0).collect();
        let sources: Vec<PathBuf> = names.iter().map(|n| copy_to(&pretagged(n), &dir)).collect();
        let before: Vec<Vec<u8>> = sources.iter().map(|p| std::fs::read(p).unwrap()).collect();
        let r = Runner::open(
            Config::new(dir.join("data"), dir.join("out")),
            Arc::new(Offline),
        )
        .unwrap();
        let png = picture("png", "red");

        let picked = job(&r, &sources, 1_000);
        assert!(r.run_next(), "one offline try");
        assert!(r.tag_preview(picked).is_err(), "no release to write");
        tag_by_hand(&r, picked, "Picked", Some(&png), false);
        let outs = written(&dir.join("out"), "Picked Album");
        assert_eq!(outs.len(), names.len(), "{outs:?}");
        for out in &outs {
            let ext = out.extension().unwrap().to_str().unwrap();
            let dump = mutagen(out);
            let [title, album, artist, genre] = keys(ext);
            let one = |k: &str| dump.keys.get(k).and_then(|v| v.first().cloned());
            assert!(
                one(title).is_some_and(|t| t.starts_with("Picked ")),
                "{out:?}: {dump:?}"
            );
            assert_eq!(one(album).as_deref(), Some("Picked Album"), "{out:?}");
            assert_eq!(one(genre).as_deref(), Some("Jazz"), "{out:?}");
            // A field the draft keeps stays as the file had it.
            assert_eq!(
                one(artist).as_deref(),
                Some("Old Artist"),
                "{out:?}: {dump:?}"
            );
            // No MusicBrainz ID is made up.
            assert!(
                !dump
                    .keys
                    .keys()
                    .any(|k| k.to_lowercase().contains("musicbrainz")),
                "{out:?}: {dump:?}"
            );
            let fronts: Vec<_> = dump.pictures.iter().filter(|p| p.0 == 3).collect();
            assert_eq!(fronts, [&(3, sha256(&png))], "{out:?}");
        }

        // Remove takes the old front cover out of the formats that had one.
        let covered: Vec<PathBuf> = sources
            .iter()
            .filter(|p| {
                matches!(
                    p.extension().unwrap().to_str().unwrap(),
                    "mp3" | "flac" | "m4a"
                )
            })
            .cloned()
            .collect();
        assert!(covered.iter().all(|p| !mutagen(p).pictures.is_empty()));
        let removed = job(&r, &covered, 2_000);
        tag_by_hand(&r, removed, "Plain", None, true);
        let outs = written(&dir.join("out"), "Plain Album");
        assert_eq!(outs.len(), covered.len(), "{outs:?}");
        for out in &outs {
            assert!(mutagen(out).pictures.iter().all(|p| p.0 != 3), "{out:?}");
        }

        let after: Vec<Vec<u8>> = sources.iter().map(|p| std::fs::read(p).unwrap()).collect();
        assert!(before == after, "the originals are untouched");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
