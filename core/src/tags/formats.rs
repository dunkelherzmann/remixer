//! Each format's own tag kind, in the fields Picard reads and writes. The names come from Picard's source
//! (github.com/metabrainz/picard, master at 5f675b9, 2026-12-05): `formats/id3.py` (`__translate`,
//! `__translate_freetext`, the UFID owner), `formats/vorbis.py` (`__translate`), `formats/mp4.py`
//! (`__text_tags`, `__freeform_tags`) and `formats/wav.py` (`TRANSLATE_RIFF_INFO`).

use std::borrow::Cow;
use std::fs::File;
use std::io::{BufReader, Seek};
use std::path::Path;

use lofty::config::{ParseOptions, WriteOptions};
use lofty::file::{AudioFile, FileType};
use lofty::flac::FlacFile;
use lofty::id3::v2::{
    Frame, FrameId, Id3v2Tag, TextInformationFrame, TimestampFrame, UniqueFileIdentifierFrame,
    UnsynchronizedTextFrame,
};
use lofty::iff::wav::{RiffInfoList, WavFile};
use lofty::mp4::{Atom, AtomData, AtomIdent, Ilst, Mp4File};
use lofty::mpeg::MpegFile;
use lofty::ogg::{OggPictureStorage, OpusFile, VorbisComments, VorbisFile};
use lofty::picture::{Picture, PictureInformation, PictureType};
use lofty::probe::Probe;
use lofty::tag::items::Timestamp;
use lofty::tag::Accessor;
use lofty::TextEncoding;

use super::{Field, TagError, TagValues, FIELDS};
use crate::model::Id3Version;

/// Picard's owner of the UFID frame that holds the recording ID.
const UFID_OWNER: &str = "http://musicbrainz.org";
/// The `mean` of iTunes-style freeform MP4 atoms.
const ITUNES: &str = "com.apple.iTunes";

/// The tag formats the app writes, from the file's own content (not its name).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Mp3,
    Flac,
    Mp4,
    Vorbis,
    Opus,
    Wav,
}

pub(super) fn kind(path: &Path) -> Result<Kind, TagError> {
    let mut file = crate::audio::open_regular(path).map_err(|e| TagError::io(path, e))?;
    kind_handle(path, &mut file)
}

fn kind_handle(path: &Path, file: &mut File) -> Result<Kind, TagError> {
    file.rewind().map_err(|e| TagError::io(path, e))?;
    let reader = BufReader::new(file);
    let probe = match FileType::from_path(path) {
        Some(kind) => Probe::with_file_type(reader, kind),
        None => Probe::new(reader),
    };
    let probe = probe.guess_file_type().map_err(|e| TagError::io(path, e))?;
    match probe.file_type() {
        Some(FileType::Mpeg) => Ok(Kind::Mp3),
        Some(FileType::Flac) => Ok(Kind::Flac),
        Some(FileType::Mp4) => Ok(Kind::Mp4),
        Some(FileType::Vorbis) => Ok(Kind::Vorbis),
        Some(FileType::Opus) => Ok(Kind::Opus),
        Some(FileType::Wav) => Ok(Kind::Wav),
        _ => Err(TagError::Unsupported {
            path: path.display().to_string(),
        }),
    }
}

fn read_err(path: &Path, e: impl std::fmt::Display) -> TagError {
    TagError::Read {
        path: path.display().to_string(),
        message: e.to_string(),
    }
}

fn write_err(path: &Path, e: impl std::fmt::Display) -> TagError {
    TagError::Write {
        path: path.display().to_string(),
        message: e.to_string(),
    }
}

fn parse<F: AudioFile>(path: &Path) -> Result<F, TagError> {
    let mut file = crate::audio::open_regular(path).map_err(|e| TagError::io(path, e))?;
    parse_handle(path, &mut file)
}

fn parse_handle<F: AudioFile>(path: &Path, file: &mut File) -> Result<F, TagError> {
    file.rewind().map_err(|e| TagError::io(path, e))?;
    F::read_from(file, ParseOptions::new().read_properties(false)).map_err(|e| read_err(path, e))
}

fn save<F: AudioFile>(
    path: &Path,
    mut file: File,
    tagged: &F,
    id3: Id3Version,
) -> Result<(), TagError> {
    file.rewind().map_err(|e| TagError::io(path, e))?;
    let options = WriteOptions::default().use_id3v23(id3 == Id3Version::V23);
    tagged
        .save_to(&mut file, options)
        .map_err(|e| write_err(path, e))
}

/// The file's values and its front cover.
pub(super) fn read(path: &Path) -> Result<(TagValues, Option<Vec<u8>>), TagError> {
    Ok(match kind(path)? {
        Kind::Mp3 => read_id3(parse::<MpegFile>(path)?.id3v2()),
        Kind::Wav => {
            let wav = parse::<WavFile>(path)?;
            let (mut values, cover) = read_id3(wav.id3v2());
            if let Some(info) = wav.riff_info() {
                read_riff(info, &mut values);
            }
            (values, cover)
        }
        Kind::Flac => {
            let flac = parse::<FlacFile>(path)?;
            let mut values = TagValues::default();
            if let Some(vc) = flac.vorbis_comments() {
                read_vorbis(vc, &mut values);
            }
            let cover = front(flac.pictures())
                .or_else(|| flac.vorbis_comments().and_then(|vc| front(vc.pictures())));
            (values, cover)
        }
        Kind::Vorbis => ogg(parse::<VorbisFile>(path)?.vorbis_comments()),
        Kind::Opus => ogg(parse::<OpusFile>(path)?.vorbis_comments()),
        Kind::Mp4 => read_mp4(parse::<Mp4File>(path)?.ilst()),
    })
}

/// Writes the values (and the cover, when given) into the file's own tag kind.
pub(super) fn write(
    path: &Path,
    values: &TagValues,
    cover: Option<&[u8]>,
    id3: Id3Version,
) -> Result<(), TagError> {
    let file = crate::audio::open_regular_mut(path).map_err(|e| TagError::io(path, e))?;
    write_handle(path, file, values, cover, id3)
}

pub(super) fn write_handle(
    path: &Path,
    mut file: File,
    values: &TagValues,
    cover: Option<&[u8]>,
    id3: Id3Version,
) -> Result<(), TagError> {
    let picture = cover.map(front_picture).transpose()?;
    match kind_handle(path, &mut file)? {
        Kind::Mp3 => {
            let mut mp3 = parse_handle::<MpegFile>(path, &mut file)?;
            let mut tag = mp3.remove_id3v2().unwrap_or_default();
            write_id3(&mut tag, values, picture, id3);
            mp3.set_id3v2(tag);
            if let Some(v1) = mp3.id3v1_mut() {
                // An old ID3v1 tag must not disagree; none is added.
                v1.title = values.title.clone();
                v1.artist = values.artist.clone();
                v1.album = values.album.clone();
                v1.year = values.year().map(|y| y.to_string());
                v1.track_number = values.track.and_then(|t| u8::try_from(t).ok());
            }
            save(path, file, &mp3, id3)
        }
        Kind::Wav => {
            let mut wav = parse_handle::<WavFile>(path, &mut file)?;
            let mut tag = wav.remove_id3v2().unwrap_or_default();
            write_id3(&mut tag, values, picture, id3);
            wav.set_id3v2(tag);
            let mut info = wav.remove_riff_info().unwrap_or_default();
            write_riff(&mut info, values);
            wav.set_riff_info(info);
            save(path, file, &wav, id3)
        }
        Kind::Flac => {
            let mut flac = parse_handle::<FlacFile>(path, &mut file)?;
            let mut vc = flac.remove_vorbis_comments().unwrap_or_default();
            write_vorbis(&mut vc, values);
            if let Some(picture) = picture {
                vc.remove_picture_type(PictureType::CoverFront);
                flac.remove_picture_type(PictureType::CoverFront);
                let info = PictureInformation::from_picture(&picture).ok();
                flac.insert_picture(picture, info)
                    .map_err(|e| write_err(path, e))?;
            } else if values.remove_front_cover {
                vc.remove_picture_type(PictureType::CoverFront);
                flac.remove_picture_type(PictureType::CoverFront);
            }
            flac.set_vorbis_comments(vc);
            save(path, file, &flac, id3)
        }
        Kind::Vorbis => {
            let mut ogg = parse_handle::<VorbisFile>(path, &mut file)?;
            write_ogg(ogg.vorbis_comments_mut(), values, picture, path)?;
            save(path, file, &ogg, id3)
        }
        Kind::Opus => {
            let mut ogg = parse_handle::<OpusFile>(path, &mut file)?;
            write_ogg(ogg.vorbis_comments_mut(), values, picture, path)?;
            save(path, file, &ogg, id3)
        }
        Kind::Mp4 => {
            let mut mp4 = parse_handle::<Mp4File>(path, &mut file)?;
            let mut ilst = mp4.remove_ilst().unwrap_or_default();
            write_mp4(&mut ilst, values, picture);
            mp4.set_ilst(ilst);
            save(path, file, &mp4, id3)
        }
    }
}

fn front_picture(cover: &[u8]) -> Result<Picture, TagError> {
    let mut picture = Picture::from_reader(&mut &cover[..]).map_err(|_| TagError::BadCover)?;
    picture.set_pic_type(PictureType::CoverFront);
    Ok(picture)
}

fn front(pictures: &[(Picture, PictureInformation)]) -> Option<Vec<u8>> {
    pictures
        .iter()
        .find(|(p, _)| p.pic_type() == PictureType::CoverFront)
        .map(|(p, _)| p.data().to_vec())
}

/// The track or disc number and total as ID3v2 and RIFF INFO write them: "3/12", "3".
fn number_pair(n: Option<u32>, total: Option<u32>) -> Option<String> {
    let n = n?;
    Some(match total {
        Some(t) => format!("{n}/{t}"),
        None => n.to_string(),
    })
}

fn parse_pair(s: &str) -> (Option<u32>, Option<u32>) {
    let mut parts = s.splitn(2, '/');
    let n = parts.next().and_then(|p| p.trim().parse().ok());
    let t = parts.next().and_then(|p| p.trim().parse().ok());
    (n.filter(|n| *n > 0), t.filter(|t| *t > 0))
}

// ID3v2 (MP3 and WAV).

enum Id3Key {
    /// A standard text frame.
    Frame(&'static str),
    /// A TXXX frame, by its description.
    User(&'static str),
    /// The UFID frame owned by MusicBrainz.
    Ufid,
}

fn id3_key(field: Field) -> Id3Key {
    use Id3Key::{Frame as F, User as U};
    match field {
        Field::Title => F("TIT2"),
        Field::Artist => F("TPE1"),
        Field::Album => F("TALB"),
        Field::AlbumArtist => F("TPE2"),
        Field::Date => F("TDRC"),
        Field::OriginalDate => F("TDOR"),
        Field::Genre => F("TCON"),
        Field::Label => F("TPUB"),
        Field::CatalogNumber => U("CATALOGNUMBER"),
        Field::Barcode => U("BARCODE"),
        Field::Media => F("TMED"),
        Field::ReleaseCountry => U("MusicBrainz Album Release Country"),
        Field::Isrc => F("TSRC"),
        Field::MbRecordingId => Id3Key::Ufid,
        Field::MbTrackId => U("MusicBrainz Release Track Id"),
        Field::MbReleaseId => U("MusicBrainz Album Id"),
        Field::MbReleaseGroupId => U("MusicBrainz Release Group Id"),
        Field::MbArtistId => U("MusicBrainz Artist Id"),
        Field::MbAlbumArtistId => U("MusicBrainz Album Artist Id"),
        Field::AcoustId => U("Acoustid Id"),
    }
}

fn frame_id(id: &'static str) -> FrameId<'static> {
    FrameId::Valid(Cow::Borrowed(id))
}

fn is_mb_ufid(frame: &Frame<'_>) -> bool {
    matches!(frame, Frame::UniqueFileIdentifier(u) if u.owner == UFID_OWNER)
}

fn write_id3(tag: &mut Id3v2Tag, values: &TagValues, picture: Option<Picture>, id3: Id3Version) {
    // lofty reads an unsynchronised tag (archive.org's MP3s have one) and keeps its flag, but writes the frames
    // plain: with the flag left on, every reader undoes an unsynchronisation that isn't there and finds no frames.
    let mut flags = *tag.flags();
    flags.unsynchronisation = false;
    tag.set_flags(flags);
    // ID3v2.4 keeps several values apart with a NUL; v2.3 has no such thing, and Picard joins them with "/".
    let join = match id3 {
        Id3Version::V24 => "\0",
        Id3Version::V23 => "/",
    };
    for field in FIELDS {
        let vals = values.get(field);
        let text = vals.join(join);
        match id3_key(field) {
            Id3Key::Frame(id) => {
                let _ = tag.remove(&frame_id(id));
                if vals.is_empty() {
                    continue;
                }
                let frame = if field.is_date() {
                    match text.parse::<Timestamp>() {
                        Ok(t) => Frame::Timestamp(TimestampFrame::new(
                            frame_id(id),
                            TextEncoding::UTF8,
                            t,
                        )),
                        Err(_) => continue, // validate() lets only well-formed dates through
                    }
                } else {
                    Frame::Text(TextInformationFrame::new(
                        frame_id(id),
                        TextEncoding::UTF8,
                        text,
                    ))
                };
                tag.insert(frame);
            }
            Id3Key::User(desc) => {
                let _ = tag.remove_user_text(desc);
                if !vals.is_empty() {
                    tag.insert_user_text(desc.to_string(), text);
                }
            }
            Id3Key::Ufid => {
                tag.retain(|f| !is_mb_ufid(f));
                if let Some(id) = vals.first() {
                    tag.insert(Frame::UniqueFileIdentifier(UniqueFileIdentifierFrame::new(
                        UFID_OWNER.to_string(),
                        id.as_bytes().to_vec(),
                    )));
                }
            }
        }
    }
    for (id, n, total) in [
        ("TRCK", values.track, values.track_total),
        ("TPOS", values.disc, values.disc_total),
    ] {
        let _ = tag.remove(&frame_id(id));
        if let Some(text) = number_pair(n, total) {
            tag.insert(Frame::Text(TextInformationFrame::new(
                frame_id(id),
                TextEncoding::UTF8,
                text,
            )));
        }
    }
    if let Some(text) = lyrics(values) {
        tag.retain(|f| !matches!(f, Frame::UnsynchronizedText(_)));
        // "XXX": the language isn't known (ID3v2's own word for that).
        tag.insert(Frame::UnsynchronizedText(UnsynchronizedTextFrame::new(
            TextEncoding::UTF8,
            *b"XXX",
            String::new(),
            text.to_string(),
        )));
    }
    if let Some(picture) = picture {
        tag.remove_picture_type(PictureType::CoverFront);
        tag.insert_picture(picture);
    } else if values.remove_front_cover {
        tag.remove_picture_type(PictureType::CoverFront);
    }
}

/// The lyrics to write: only set, non-blank lyrics replace a file's own; nothing else touches them.
fn lyrics(values: &TagValues) -> Option<&str> {
    values.lyrics.as_deref().filter(|t| !t.trim().is_empty())
}

fn has_text(s: &str) -> Option<String> {
    (!s.trim().is_empty()).then(|| s.to_string())
}

fn read_id3(tag: Option<&Id3v2Tag>) -> (TagValues, Option<Vec<u8>>) {
    let mut values = TagValues::default();
    let Some(tag) = tag else {
        return (values, None);
    };
    let split = |field: Field, s: &str| -> Vec<String> {
        s.split(|c| c == '\0' || (field.is_id() && c == '/'))
            .map(|v| v.trim().to_string())
            .collect()
    };
    for field in FIELDS {
        let text = match id3_key(field) {
            Id3Key::Frame(id) => tag.get(&frame_id(id)).and_then(|f| match f {
                Frame::Text(t) => Some(t.value.clone()),
                Frame::Timestamp(t) => Some(t.timestamp.to_string()),
                _ => None,
            }),
            Id3Key::User(desc) => tag.get_user_text(desc).map(str::to_string),
            Id3Key::Ufid => tag.into_iter().find_map(|f| match f {
                Frame::UniqueFileIdentifier(u) if u.owner == UFID_OWNER => {
                    Some(String::from_utf8_lossy(&u.identifier).into_owned())
                }
                _ => None,
            }),
        };
        if let Some(text) = text {
            values.set(field, split(field, &text));
        }
    }
    let pair = |id| {
        tag.get_text(&frame_id(id))
            .map(parse_pair)
            .unwrap_or_default()
    };
    (values.track, values.track_total) = pair("TRCK");
    (values.disc, values.disc_total) = pair("TPOS");
    values.lyrics = tag.into_iter().find_map(|f| match f {
        Frame::UnsynchronizedText(u) => has_text(&u.content),
        _ => None,
    });
    let cover = tag.into_iter().find_map(|f| match f {
        Frame::Picture(p) if p.picture.pic_type() == PictureType::CoverFront => {
            Some(p.picture.data().to_vec())
        }
        _ => None,
    });
    (values, cover)
}

// RIFF INFO (WAV, beside its ID3v2 chunk, as Picard writes it).

fn riff_key(field: Field) -> Option<&'static str> {
    Some(match field {
        Field::Title => "INAM",
        Field::Artist => "IART",
        Field::Album => "IPRD",
        Field::Date => "ICRD",
        Field::Genre => "IGNR",
        Field::ReleaseCountry => "ICNT",
        Field::Media => "IMED",
        _ => return None,
    })
}

fn write_riff(info: &mut RiffInfoList, values: &TagValues) {
    for field in FIELDS {
        if let Some(key) = riff_key(field) {
            let _ = info.remove(key);
            let vals = values.get(field);
            if !vals.is_empty() {
                info.insert(key.to_string(), vals.join("; "));
            }
        }
    }
    // Picard reads ITRK; TagLib and ffmpeg write the track as IPRT.
    for key in ["ITRK", "IPRT"] {
        let _ = info.remove(key);
        if let Some(n) = values.track {
            info.insert(key.to_string(), n.to_string());
        }
    }
}

/// Only what the ID3v2 chunk lacks.
fn read_riff(info: &RiffInfoList, values: &mut TagValues) {
    for field in FIELDS {
        if let Some(key) = riff_key(field) {
            if values.get(field).is_empty() {
                if let Some(v) = info.get(key) {
                    values.set(field, vec![v.to_string()]);
                }
            }
        }
    }
    if values.track.is_none() {
        values.track = ["ITRK", "IPRT"]
            .into_iter()
            .find_map(|k| info.get(k).and_then(|t| parse_pair(t).0));
    }
}

// Vorbis comments (FLAC, Ogg Vorbis, Opus).

fn vorbis_key(field: Field) -> &'static str {
    match field {
        Field::Title => "TITLE",
        Field::Artist => "ARTIST",
        Field::Album => "ALBUM",
        Field::AlbumArtist => "ALBUMARTIST",
        Field::Date => "DATE",
        Field::OriginalDate => "ORIGINALDATE",
        Field::Genre => "GENRE",
        Field::Label => "LABEL",
        Field::CatalogNumber => "CATALOGNUMBER",
        Field::Barcode => "BARCODE",
        Field::Media => "MEDIA",
        Field::ReleaseCountry => "RELEASECOUNTRY",
        Field::Isrc => "ISRC",
        // Picard's own swap: the recording ID is MUSICBRAINZ_TRACKID, the track's is MUSICBRAINZ_RELEASETRACKID.
        Field::MbRecordingId => "MUSICBRAINZ_TRACKID",
        Field::MbTrackId => "MUSICBRAINZ_RELEASETRACKID",
        Field::MbReleaseId => "MUSICBRAINZ_ALBUMID",
        Field::MbReleaseGroupId => "MUSICBRAINZ_RELEASEGROUPID",
        Field::MbArtistId => "MUSICBRAINZ_ARTISTID",
        Field::MbAlbumArtistId => "MUSICBRAINZ_ALBUMARTISTID",
        Field::AcoustId => "ACOUSTID_ID",
    }
}

const VORBIS_NUMBERS: [&str; 4] = ["TRACKNUMBER", "TRACKTOTAL", "DISCNUMBER", "DISCTOTAL"];

fn write_vorbis(vc: &mut VorbisComments, values: &TagValues) {
    for field in FIELDS {
        let key = vorbis_key(field);
        let _ = vc.remove(key).count();
        for v in values.get(field) {
            vc.push(key.to_string(), v.to_string());
        }
    }
    let numbers = [
        values.track,
        values.track_total,
        values.disc,
        values.disc_total,
    ];
    for (key, n) in VORBIS_NUMBERS.into_iter().zip(numbers) {
        let _ = vc.remove(key).count();
        if let Some(n) = n {
            vc.push(key.to_string(), n.to_string());
        }
    }
    // Other spellings of the totals would disagree with the new ones.
    for key in ["TOTALTRACKS", "TOTALDISCS"] {
        let _ = vc.remove(key).count();
    }
    if let Some(text) = lyrics(values) {
        for key in VORBIS_LYRICS {
            let _ = vc.remove(key).count();
        }
        vc.push(VORBIS_LYRICS[0].to_string(), text.to_string());
    }
}

/// Picard's key first; foobar2000 writes the second.
const VORBIS_LYRICS: [&str; 2] = ["LYRICS", "UNSYNCEDLYRICS"];

fn read_vorbis(vc: &VorbisComments, values: &mut TagValues) {
    for field in FIELDS {
        let all: Vec<String> = vc
            .get_all(vorbis_key(field))
            .map(|v| v.trim().to_string())
            .collect();
        if !all.is_empty() {
            values.set(field, all);
        }
    }
    let number = |keys: &[&str]| {
        keys.iter()
            .find_map(|k| vc.get(k))
            .map(parse_pair)
            .unwrap_or_default()
    };
    let (track, total_in_track) = number(&["TRACKNUMBER"]);
    let (disc, total_in_disc) = number(&["DISCNUMBER"]);
    values.track = track;
    values.disc = disc;
    values.track_total = number(&["TRACKTOTAL", "TOTALTRACKS"]).0.or(total_in_track);
    values.disc_total = number(&["DISCTOTAL", "TOTALDISCS"]).0.or(total_in_disc);
    values.lyrics = VORBIS_LYRICS
        .iter()
        .find_map(|k| vc.get(k).and_then(has_text));
}

fn write_ogg(
    vc: &mut VorbisComments,
    values: &TagValues,
    picture: Option<Picture>,
    path: &Path,
) -> Result<(), TagError> {
    write_vorbis(vc, values);
    if let Some(picture) = picture {
        vc.remove_picture_type(PictureType::CoverFront);
        let info = PictureInformation::from_picture(&picture).ok();
        vc.insert_picture(picture, info)
            .map_err(|e| write_err(path, e))?;
    } else if values.remove_front_cover {
        vc.remove_picture_type(PictureType::CoverFront);
    }
    Ok(())
}

fn ogg(vc: &VorbisComments) -> (TagValues, Option<Vec<u8>>) {
    let mut values = TagValues::default();
    read_vorbis(vc, &mut values);
    (values, front(vc.pictures()))
}

// MP4 atoms (M4A).

fn mp4_ident(field: Field) -> AtomIdent<'static> {
    let free = |name: &'static str| AtomIdent::Freeform {
        mean: Cow::Borrowed(ITUNES),
        name: Cow::Borrowed(name),
    };
    match field {
        Field::Title => AtomIdent::Fourcc(*b"\xa9nam"),
        Field::Artist => AtomIdent::Fourcc(*b"\xa9ART"),
        Field::Album => AtomIdent::Fourcc(*b"\xa9alb"),
        Field::AlbumArtist => AtomIdent::Fourcc(*b"aART"),
        Field::Date => AtomIdent::Fourcc(*b"\xa9day"),
        Field::Genre => AtomIdent::Fourcc(*b"\xa9gen"),
        // Picard reads freeform names in any case; TagLib and lofty read this spelling.
        Field::OriginalDate => free("ORIGINALDATE"),
        Field::Label => free("LABEL"),
        Field::CatalogNumber => free("CATALOGNUMBER"),
        Field::Barcode => free("BARCODE"),
        Field::Media => free("MEDIA"),
        Field::ReleaseCountry => free("MusicBrainz Album Release Country"),
        Field::Isrc => free("ISRC"),
        Field::MbRecordingId => free("MusicBrainz Track Id"),
        Field::MbTrackId => free("MusicBrainz Release Track Id"),
        Field::MbReleaseId => free("MusicBrainz Album Id"),
        Field::MbReleaseGroupId => free("MusicBrainz Release Group Id"),
        Field::MbArtistId => free("MusicBrainz Artist Id"),
        Field::MbAlbumArtistId => free("MusicBrainz Album Artist Id"),
        Field::AcoustId => free("Acoustid Id"),
    }
}

/// Matches a freeform atom whatever the case of its name, as Picard reads them.
fn same_ident(a: &AtomIdent<'_>, b: &AtomIdent<'_>) -> bool {
    match (a, b) {
        (AtomIdent::Fourcc(x), AtomIdent::Fourcc(y)) => x == y,
        (
            AtomIdent::Freeform { mean: m1, name: n1 },
            AtomIdent::Freeform { mean: m2, name: n2 },
        ) => m1 == m2 && n1.eq_ignore_ascii_case(n2),
        _ => false,
    }
}

const MP4_LYRICS: [u8; 4] = *b"\xa9lyr";

fn write_mp4(ilst: &mut Ilst, values: &TagValues, picture: Option<Picture>) {
    for field in FIELDS {
        let ident = mp4_ident(field);
        ilst.retain(|atom| !same_ident(atom.ident(), &ident));
        let data: Vec<AtomData> = values
            .get(field)
            .into_iter()
            .map(|v| AtomData::UTF8(v.to_string()))
            .collect();
        if let Some(atom) = Atom::from_collection(ident, data) {
            ilst.insert(atom);
        }
    }
    ilst.remove_track();
    ilst.remove_track_total();
    ilst.remove_disk();
    ilst.remove_disk_total();
    if let Some(n) = values.track {
        ilst.set_track(n);
        if let Some(t) = values.track_total {
            ilst.set_track_total(t);
        }
    }
    if let Some(n) = values.disc {
        ilst.set_disk(n);
        if let Some(t) = values.disc_total {
            ilst.set_disk_total(t);
        }
    }
    if let Some(text) = lyrics(values) {
        let ident = AtomIdent::Fourcc(MP4_LYRICS);
        ilst.retain(|atom| !same_ident(atom.ident(), &ident));
        ilst.insert(Atom::new(ident, AtomData::UTF8(text.to_string())));
    }
    if let Some(picture) = picture {
        // MP4 covers have no picture type: the new one replaces them.
        ilst.remove_pictures();
        ilst.insert_picture(picture);
    } else if values.remove_front_cover {
        ilst.remove_pictures();
    }
}

fn read_mp4(ilst: Option<&Ilst>) -> (TagValues, Option<Vec<u8>>) {
    let mut values = TagValues::default();
    let Some(ilst) = ilst else {
        return (values, None);
    };
    for field in FIELDS {
        let ident = mp4_ident(field);
        let texts: Vec<String> = ilst
            .into_iter()
            .filter(|atom| same_ident(atom.ident(), &ident))
            .flat_map(|atom| atom.data())
            .filter_map(|d| match d {
                AtomData::UTF8(s) | AtomData::UTF16(s) => Some(s.trim().to_string()),
                _ => None,
            })
            .collect();
        if !texts.is_empty() {
            values.set(field, texts);
        }
    }
    values.track = ilst.track().filter(|n| *n > 0);
    values.track_total = ilst.track_total().filter(|n| *n > 0);
    values.disc = ilst.disk().filter(|n| *n > 0);
    values.disc_total = ilst.disk_total().filter(|n| *n > 0);
    values.lyrics = ilst
        .get(&AtomIdent::Fourcc(MP4_LYRICS))
        .and_then(|atom| atom.data().next())
        .and_then(|d| match d {
            AtomData::UTF8(s) | AtomData::UTF16(s) => has_text(s),
            _ => None,
        });
    let cover = ilst
        .pictures()
        .and_then(|mut p| p.next())
        .map(|p| p.data().to_vec());
    (values, cover)
}
