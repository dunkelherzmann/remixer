//! The old tags of a file tagged in place, kept so Undo puts them back (§11).
//!
//! Writing tags changes only what lies around a file's audio: in an MP3 the ID3v2 tag before it and the APE and
//! ID3v1 tags after it, in a FLAC the metadata blocks before it, in an M4A the boxes around its `mdat` boxes, in a
//! WAV the chunks around its `data` chunk. So the old tags are those bytes, exactly as they were, with the audio's
//! length and a checksum; Undo puts the bytes back around the audio, after checking the audio is still the same.
//! An Ogg file's pages are numbered through the audio, so there the Vorbis comments themselves are kept.

use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use lofty::config::{ParseOptions, WriteOptions};
use lofty::file::AudioFile;
use lofty::ogg::{OggPictureStorage, OpusFile, SpeexFile, VorbisComments, VorbisFile};
use lofty::picture::{MimeType, Picture, PictureInformation, PictureType};
use serde::{Deserialize, Serialize};

use super::formats::{kind, Kind};
use super::TagError;

/// A file's tags before it was tagged in place. Saved with the job in History (R15), so it is plain data.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OldTags {
    /// The bytes before and after the audio (MP3, FLAC, M4A, WAV).
    Around {
        head: Vec<u8>,
        tail: Vec<u8>,
        audio_len: u64,
        /// FNV-1a over the audio bytes.
        audio_sum: u64,
    },
    /// An Ogg file's Vorbis comments.
    Ogg {
        vendor: String,
        items: Vec<(String, String)>,
        pictures: Vec<OldPicture>,
    },
}

/// A picture of an Ogg file's comments, with what its block said about it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OldPicture {
    pub kind: u8,
    pub mime: Option<String>,
    pub description: Option<String>,
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub color_depth: u32,
    pub num_colors: u32,
}

impl OldTags {
    /// Keeps the file's tags as they are now.
    pub fn take(path: &Path) -> Result<OldTags, TagError> {
        let kind = kind(path)?;
        if let Some(vc) = ogg_comments(path, kind)? {
            return Ok(OldTags::Ogg {
                vendor: vc.vendor().to_string(),
                items: vc
                    .items()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
                pictures: vc
                    .pictures()
                    .iter()
                    .map(|(p, i)| OldPicture {
                        kind: p.pic_type().as_u8(),
                        mime: p.mime_type().map(|m| m.as_str().to_string()),
                        description: p.description().map(str::to_string),
                        data: p.data().to_vec(),
                        width: i.width,
                        height: i.height,
                        color_depth: i.color_depth,
                        num_colors: i.num_colors,
                    })
                    .collect(),
            });
        }
        let mut file = File::open(path).map_err(|e| TagError::io(path, e))?;
        let (start, end) = audio_span(&mut file, kind).map_err(|e| read_err(path, e))?;
        let len = file.metadata().map_err(|e| TagError::io(path, e))?.len();
        let head = read_range(&mut file, 0, start).map_err(|e| TagError::io(path, e))?;
        let tail = read_range(&mut file, end, len).map_err(|e| TagError::io(path, e))?;
        let audio_sum = checksum(&mut file, start, end).map_err(|e| TagError::io(path, e))?;
        Ok(OldTags::Around {
            head,
            tail,
            audio_len: end - start,
            audio_sum,
        })
    }
}

/// Puts the old tags back. Refused, with nothing changed, when the file's audio is no longer what it was.
pub fn undo(path: &Path, old: &OldTags) -> Result<(), TagError> {
    let kind = kind(path)?;
    match old {
        OldTags::Ogg {
            vendor,
            items,
            pictures,
        } => {
            if ogg_comments(path, kind)?.is_none() {
                return Err(changed(path));
            }
            let mut vc = VorbisComments::new();
            vc.set_vendor(vendor.clone());
            for (k, v) in items {
                vc.push(k.clone(), v.clone());
            }
            for p in pictures {
                let picture = Picture::new_unchecked(
                    PictureType::from_u8(p.kind),
                    p.mime.as_deref().map(MimeType::from_str),
                    p.description.clone(),
                    p.data.clone(),
                );
                let info = PictureInformation {
                    width: p.width,
                    height: p.height,
                    color_depth: p.color_depth,
                    num_colors: p.num_colors,
                };
                vc.insert_picture(picture, Some(info))
                    .map_err(|e| write_err(path, e))?;
            }
            save_ogg(path, kind, vc)
        }
        OldTags::Around {
            head,
            tail,
            audio_len,
            audio_sum,
        } => {
            if kind == Kind::Vorbis || kind == Kind::Opus || kind == Kind::Speex {
                return Err(changed(path));
            }
            let mut file = File::open(path).map_err(|e| TagError::io(path, e))?;
            let (start, end) = audio_span(&mut file, kind).map_err(|e| read_err(path, e))?;
            let same = end - start == *audio_len
                && checksum(&mut file, start, end).map_err(|e| TagError::io(path, e))?
                    == *audio_sum;
            if !same {
                return Err(changed(path));
            }
            let part = part_path(path);
            let written = (|| -> std::io::Result<()> {
                let mut out = BufWriter::new(File::create(&part)?);
                out.write_all(head)?;
                file.seek(SeekFrom::Start(start))?;
                std::io::copy(&mut (&mut file).take(end - start), &mut out)?;
                out.write_all(tail)?;
                out.into_inner()?.sync_all()?;
                fs::rename(&part, path)
            })();
            written.map_err(|e| {
                let _ = fs::remove_file(&part);
                TagError::io(path, e)
            })
        }
    }
}

/// A file being written beside `path`: hidden, and named so a cut-off write is easy to spot.
pub(super) fn part_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    path.with_file_name(format!(".{name}.hrx-part"))
}

fn changed(path: &Path) -> TagError {
    TagError::Changed {
        path: path.display().to_string(),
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

/// The Vorbis comments of an Ogg file (`None` for other formats; an Ogg file without them has empty ones).
fn ogg_comments(path: &Path, kind: Kind) -> Result<Option<VorbisComments>, TagError> {
    let open = || File::open(path).map_err(|e| TagError::io(path, e));
    let options = ParseOptions::new().read_properties(false);
    let vc = match kind {
        Kind::Vorbis => {
            VorbisFile::read_from(&mut open()?, options).map(|f| f.vorbis_comments().clone())
        }
        Kind::Opus => {
            OpusFile::read_from(&mut open()?, options).map(|f| f.vorbis_comments().clone())
        }
        Kind::Speex => {
            SpeexFile::read_from(&mut open()?, options).map(|f| f.vorbis_comments().clone())
        }
        _ => return Ok(None),
    };
    vc.map(Some).map_err(|e| read_err(path, e))
}

fn save_ogg(path: &Path, kind: Kind, vc: VorbisComments) -> Result<(), TagError> {
    let mut file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .map_err(|e| TagError::io(path, e))?;
    let options = ParseOptions::new().read_properties(false);
    let result = match kind {
        Kind::Vorbis => VorbisFile::read_from(&mut file, options).and_then(|mut f| {
            *f.vorbis_comments_mut() = vc;
            file.rewind()?;
            f.save_to(&mut file, WriteOptions::default())
        }),
        Kind::Opus => OpusFile::read_from(&mut file, options).and_then(|mut f| {
            *f.vorbis_comments_mut() = vc;
            file.rewind()?;
            f.save_to(&mut file, WriteOptions::default())
        }),
        Kind::Speex => SpeexFile::read_from(&mut file, options).and_then(|mut f| {
            *f.vorbis_comments_mut() = vc;
            file.rewind()?;
            f.save_to(&mut file, WriteOptions::default())
        }),
        _ => return Err(changed(path)),
    };
    result.map_err(|e| write_err(path, e))
}

fn read_range(file: &mut File, start: u64, end: u64) -> std::io::Result<Vec<u8>> {
    let mut buf = vec![0; usize::try_from(end - start).map_err(std::io::Error::other)?];
    file.seek(SeekFrom::Start(start))?;
    file.read_exact(&mut buf)?;
    Ok(buf)
}

/// FNV-1a (64-bit) over `start..end` of the file.
fn checksum(file: &mut File, start: u64, end: u64) -> std::io::Result<u64> {
    file.seek(SeekFrom::Start(start))?;
    let mut reader = BufReader::with_capacity(1 << 16, file.take(end - start));
    let mut sum: u64 = 0xcbf2_9ce4_8422_2325;
    loop {
        let buf = reader.fill_buf()?;
        if buf.is_empty() {
            return Ok(sum);
        }
        for &b in buf {
            sum ^= u64::from(b);
            sum = sum.wrapping_mul(0x0000_0100_0000_01b3);
        }
        let n = buf.len();
        reader.consume(n);
    }
}

use std::io::BufRead;

fn bad(what: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, what.to_string())
}

/// Where the audio starts and ends: what tagging never changes.
fn audio_span(file: &mut File, kind: Kind) -> std::io::Result<(u64, u64)> {
    let len = file.metadata()?.len();
    match kind {
        Kind::Mp3 => {
            let start = skip_id3v2(file, 0, len)?;
            let end = mp3_end(file, start, len)?;
            Ok((start, end))
        }
        Kind::Flac => flac_span(file, len),
        Kind::Mp4 => mp4_span(file, len),
        Kind::Wav => wav_span(file, len),
        Kind::Vorbis | Kind::Opus | Kind::Speex => {
            Err(bad("an Ogg file's audio moves with its tags"))
        }
    }
}

fn read_at<const N: usize>(file: &mut File, at: u64) -> std::io::Result<[u8; N]> {
    let mut buf = [0; N];
    file.seek(SeekFrom::Start(at))?;
    file.read_exact(&mut buf)?;
    Ok(buf)
}

/// Past every ID3v2 tag at `at` (there may be more than one).
fn skip_id3v2(file: &mut File, mut at: u64, len: u64) -> std::io::Result<u64> {
    while at + 10 <= len {
        let h: [u8; 10] = read_at(file, at)?;
        if &h[..3] != b"ID3" {
            break;
        }
        let size = h[6..10]
            .iter()
            .fold(0u64, |s, b| (s << 7) | u64::from(b & 0x7f));
        let footer = if h[5] & 0x10 != 0 { 10 } else { 0 };
        at += 10 + size + footer;
    }
    if at > len {
        return Err(bad("the ID3v2 tag runs past the end of the file"));
    }
    Ok(at)
}

/// Before the tags at the end of an MP3: ID3v1 last, an APE tag before it (or last).
fn mp3_end(file: &mut File, start: u64, len: u64) -> std::io::Result<u64> {
    let mut end = len;
    if end >= start + 128 && &read_at::<3>(file, end - 128)? == b"TAG" {
        end -= 128;
    }
    if end >= start + 32 {
        let footer: [u8; 32] = read_at(file, end - 32)?;
        if &footer[..8] == b"APETAGEX" {
            let size = u64::from(u32::from_le_bytes(footer[12..16].try_into().unwrap()));
            let flags = u32::from_le_bytes(footer[20..24].try_into().unwrap());
            let header = if flags & 0x8000_0000 != 0 { 32 } else { 0 };
            end = end
                .checked_sub(size + header)
                .filter(|e| *e >= start)
                .ok_or_else(|| bad("the APE tag runs past the start of the audio"))?;
        }
    }
    Ok(end)
}

/// After "fLaC" and its metadata blocks (an ID3v2 tag may come first).
fn flac_span(file: &mut File, len: u64) -> std::io::Result<(u64, u64)> {
    let mut at = skip_id3v2(file, 0, len)?;
    if &read_at::<4>(file, at)? != b"fLaC" {
        return Err(bad("no fLaC marker"));
    }
    at += 4;
    loop {
        let h: [u8; 4] = read_at(file, at)?;
        let size = (u64::from(h[1]) << 16) | (u64::from(h[2]) << 8) | u64::from(h[3]);
        at += 4 + size;
        if at > len {
            return Err(bad("a metadata block runs past the end of the file"));
        }
        if h[0] & 0x80 != 0 {
            return Ok((at, len));
        }
    }
}

/// From the first `mdat` box to the end of the last.
fn mp4_span(file: &mut File, len: u64) -> std::io::Result<(u64, u64)> {
    let mut at = 0;
    let mut span: Option<(u64, u64)> = None;
    while at + 8 <= len {
        let h: [u8; 8] = read_at(file, at)?;
        let mut size = u64::from(u32::from_be_bytes(h[..4].try_into().unwrap()));
        if size == 1 {
            size = u64::from_be_bytes(read_at::<8>(file, at + 8)?);
        } else if size == 0 {
            size = len - at;
        }
        if size < 8 || at + size > len {
            return Err(bad("a box runs past the end of the file"));
        }
        if &h[4..8] == b"mdat" {
            let start = span.map_or(at, |(s, _)| s);
            span = Some((start, at + size));
        }
        at += size;
    }
    span.ok_or_else(|| bad("no mdat box"))
}

/// The `data` chunk, its header and padding included.
fn wav_span(file: &mut File, len: u64) -> std::io::Result<(u64, u64)> {
    let riff: [u8; 12] = read_at(file, 0)?;
    if &riff[..4] != b"RIFF" || &riff[8..12] != b"WAVE" {
        return Err(bad("no RIFF WAVE header"));
    }
    let mut at = 12;
    while at + 8 <= len {
        let h: [u8; 8] = read_at(file, at)?;
        let size = u64::from(u32::from_le_bytes(h[4..8].try_into().unwrap()));
        let end = (at + 8 + size + (size & 1)).min(len);
        if &h[..4] == b"data" {
            return Ok((at, end));
        }
        at = end;
    }
    Err(bad("no data chunk"))
}
