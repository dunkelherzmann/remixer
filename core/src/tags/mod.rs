//! Tag writing, cover art, file naming (R13; SPECIFICATION.md §1, §7, §11, §12), with lofty.
//!
//! - [`read`] and [`existing`]: a file's tags as the app writes them (for the Tags step's old → new), and the
//!   clues R08's hints read.
//! - [`write`]: every field of §7 in each format's own tag kind, the MusicBrainz IDs and the AcoustID in the fields
//!   Picard reads (its source: `picard/formats/{id3,vorbis,mp4,wav}.py`), ID3v2.4 or v2.3 for MP3 and WAV, and the
//!   front cover. A field without a value is removed, so nothing of an earlier release stays behind.
//! - [`file_path`]: the file's place in the output folder from the naming pattern, refused characters replaced.
//! - [`tag_file`]: Write Tags for one file: a tagged copy by default, in place only with "Tag files in place", and
//!   then the old tags kept ([`OldTags`]) so [`undo`] puts them back exactly.
//! - [`save_cover`]: `cover.jpg` (or `cover.png`) beside the tracks.

mod formats;
mod name;
mod undo;

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::hints::ExistingTags;
use crate::model::{Id3Version, Settings};

pub use name::{file_path, safe_name};
pub(crate) use undo::checksum;
pub(crate) use undo::{owns_part, part_path, private_part, publish_restore, undo_verified};
pub use undo::{undo, OldTags};

/// The tags of §7 for one file. Empty fields and lists are left out of the file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagValues {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub track: Option<u32>,
    pub track_total: Option<u32>,
    pub disc: Option<u32>,
    pub disc_total: Option<u32>,
    /// The release date: "1969", "1969-09" or "1969-09-26".
    pub date: Option<String>,
    /// The first release of the release group, in the same form.
    pub original_date: Option<String>,
    /// MusicBrainz's tags for the release, when it has any.
    pub genres: Vec<String>,
    pub label: Option<String>,
    pub catalog_number: Option<String>,
    pub barcode: Option<String>,
    /// "12\" Vinyl", "CD".
    pub media: Option<String>,
    /// "GB", "XE".
    pub release_country: Option<String>,
    pub isrc: Option<String>,
    pub mb_recording_id: Option<String>,
    /// The release's track (not the recording).
    pub mb_track_id: Option<String>,
    pub mb_release_id: Option<String>,
    pub mb_release_group_id: Option<String>,
    /// One for each credited artist.
    pub mb_artist_ids: Vec<String>,
    pub mb_album_artist_ids: Vec<String>,
    pub acoustid_id: Option<String>,
    /// Plain (untimed) lyrics. Written only when set and never removed, so lyrics a file already has stay (E145).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lyrics: Option<String>,
    /// Take the front cover out when no new one is given (a cover chosen by hand set to Remove).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub remove_front_cover: bool,
}

/// A field of [`TagValues`] that holds text, in the order the formats' tables list them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Title,
    Artist,
    Album,
    AlbumArtist,
    Date,
    OriginalDate,
    Genre,
    Label,
    CatalogNumber,
    Barcode,
    Media,
    ReleaseCountry,
    Isrc,
    MbRecordingId,
    MbTrackId,
    MbReleaseId,
    MbReleaseGroupId,
    MbArtistId,
    MbAlbumArtistId,
    AcoustId,
}

const FIELDS: [Field; 20] = [
    Field::Title,
    Field::Artist,
    Field::Album,
    Field::AlbumArtist,
    Field::Date,
    Field::OriginalDate,
    Field::Genre,
    Field::Label,
    Field::CatalogNumber,
    Field::Barcode,
    Field::Media,
    Field::ReleaseCountry,
    Field::Isrc,
    Field::MbRecordingId,
    Field::MbTrackId,
    Field::MbReleaseId,
    Field::MbReleaseGroupId,
    Field::MbArtistId,
    Field::MbAlbumArtistId,
    Field::AcoustId,
];

impl Field {
    /// The name a message uses.
    fn label(self) -> &'static str {
        match self {
            Field::Title => "Title",
            Field::Artist => "Artist",
            Field::Album => "Album",
            Field::AlbumArtist => "Album artist",
            Field::Date => "Date",
            Field::OriginalDate => "Original date",
            Field::Genre => "Genre",
            Field::Label => "Label",
            Field::CatalogNumber => "Catalogue number",
            Field::Barcode => "Barcode",
            Field::Media => "Media",
            Field::ReleaseCountry => "Release country",
            Field::Isrc => "ISRC",
            Field::MbRecordingId => "MusicBrainz recording ID",
            Field::MbTrackId => "MusicBrainz track ID",
            Field::MbReleaseId => "MusicBrainz release ID",
            Field::MbReleaseGroupId => "MusicBrainz release group ID",
            Field::MbArtistId => "MusicBrainz artist ID",
            Field::MbAlbumArtistId => "MusicBrainz album artist ID",
            Field::AcoustId => "AcoustID",
        }
    }

    /// Dates, written as dates (ID3v2's timestamp frames).
    fn is_date(self) -> bool {
        matches!(self, Field::Date | Field::OriginalDate)
    }

    /// MusicBrainz and AcoustID identifiers: never hold a "/", so ID3v2.3's "/" between values splits them back.
    fn is_id(self) -> bool {
        matches!(
            self,
            Field::MbRecordingId
                | Field::MbTrackId
                | Field::MbReleaseId
                | Field::MbReleaseGroupId
                | Field::MbArtistId
                | Field::MbAlbumArtistId
                | Field::AcoustId
        )
    }
}

impl TagValues {
    /// The field's values, without empty ones.
    fn get(&self, field: Field) -> Vec<&str> {
        fn one(v: &Option<String>) -> Vec<&str> {
            v.iter().map(String::as_str).collect()
        }
        let values = match field {
            Field::Title => one(&self.title),
            Field::Artist => one(&self.artist),
            Field::Album => one(&self.album),
            Field::AlbumArtist => one(&self.album_artist),
            Field::Date => one(&self.date),
            Field::OriginalDate => one(&self.original_date),
            Field::Genre => self.genres.iter().map(String::as_str).collect(),
            Field::Label => one(&self.label),
            Field::CatalogNumber => one(&self.catalog_number),
            Field::Barcode => one(&self.barcode),
            Field::Media => one(&self.media),
            Field::ReleaseCountry => one(&self.release_country),
            Field::Isrc => one(&self.isrc),
            Field::MbRecordingId => one(&self.mb_recording_id),
            Field::MbTrackId => one(&self.mb_track_id),
            Field::MbReleaseId => one(&self.mb_release_id),
            Field::MbReleaseGroupId => one(&self.mb_release_group_id),
            Field::MbArtistId => self.mb_artist_ids.iter().map(String::as_str).collect(),
            Field::MbAlbumArtistId => self
                .mb_album_artist_ids
                .iter()
                .map(String::as_str)
                .collect(),
            Field::AcoustId => one(&self.acoustid_id),
        };
        values
            .into_iter()
            .filter(|v| !v.trim().is_empty())
            .collect()
    }

    /// Sets the field from what a file holds (a single field keeps the first value).
    fn set(&mut self, field: Field, values: Vec<String>) {
        let values: Vec<String> = values.into_iter().filter(|v| !v.is_empty()).collect();
        let first = values.first().cloned();
        let slot = match field {
            Field::Genre => return self.genres = values,
            Field::MbArtistId => return self.mb_artist_ids = values,
            Field::MbAlbumArtistId => return self.mb_album_artist_ids = values,
            Field::Title => &mut self.title,
            Field::Artist => &mut self.artist,
            Field::Album => &mut self.album,
            Field::AlbumArtist => &mut self.album_artist,
            Field::Date => &mut self.date,
            Field::OriginalDate => &mut self.original_date,
            Field::Label => &mut self.label,
            Field::CatalogNumber => &mut self.catalog_number,
            Field::Barcode => &mut self.barcode,
            Field::Media => &mut self.media,
            Field::ReleaseCountry => &mut self.release_country,
            Field::Isrc => &mut self.isrc,
            Field::MbRecordingId => &mut self.mb_recording_id,
            Field::MbTrackId => &mut self.mb_track_id,
            Field::MbReleaseId => &mut self.mb_release_id,
            Field::MbReleaseGroupId => &mut self.mb_release_group_id,
            Field::AcoustId => &mut self.acoustid_id,
        };
        *slot = first;
    }

    /// The year of the release date, else of the original date.
    pub fn year(&self) -> Option<u16> {
        [&self.date, &self.original_date]
            .into_iter()
            .flatten()
            .find_map(|d| year_of(d))
    }

    /// Checks every value at the boundary, before anything is written: dates as MusicBrainz gives them, numbers
    /// above 0, no line breaks or NULs in text.
    pub fn validate(&self) -> Result<(), TagError> {
        for field in FIELDS {
            for value in self.get(field) {
                let bad = value.chars().any(|c| c.is_control());
                let bad_date = field.is_date() && !is_date(value);
                if bad || bad_date {
                    return Err(TagError::BadValue {
                        field: field.label(),
                        value: value.to_string(),
                    });
                }
            }
        }
        let numbers = [
            ("Track", self.track),
            ("Track total", self.track_total),
            ("Disc", self.disc),
            ("Disc total", self.disc_total),
        ];
        for (field, n) in numbers {
            if n == Some(0) {
                return Err(TagError::BadValue {
                    field,
                    value: "0".into(),
                });
            }
        }
        Ok(())
    }
}

/// "1969", "1969-09" or "1969-09-26", as MusicBrainz gives dates, or a full day with a time as ID3v2.4 allows and
/// other taggers write ("2009-08-05T17:32", "2009-08-05T17:32:17"): a file keeping its own date must stay writable.
fn is_date(s: &str) -> bool {
    let digits = |p: &str, n: usize| p.len() == n && p.bytes().all(|b| b.is_ascii_digit());
    let (day, time) = match s.split_once('T') {
        Some((day, time)) => (day, Some(time)),
        None => (s, None),
    };
    let parts: Vec<&str> = day.split('-').collect();
    let ok = match parts.as_slice() {
        [y] => digits(y, 4) && time.is_none(),
        [y, m] => digits(y, 4) && digits(m, 2) && time.is_none(),
        [y, m, d] => digits(y, 4) && digits(m, 2) && digits(d, 2),
        _ => false,
    };
    let time_ok = time.is_none_or(|t| {
        let hms: Vec<&str> = t.split(':').collect();
        (1..=3).contains(&hms.len()) && hms.iter().all(|p| digits(p, 2))
    });
    ok && time_ok
}

#[test]
fn dates_with_an_id3_time_are_well_formed() {
    for good in [
        "1969",
        "1969-09",
        "1969-09-26",
        "2009-08-05T17",
        "2009-08-05T17:32",
        "2009-08-05T17:32:17",
    ] {
        assert!(is_date(good), "{good}");
    }
    for bad in [
        "",
        "69",
        "1969-9",
        "1969-09T17",
        "1969T17",
        "2009-08-05T",
        "2009-08-05T7:32",
        "2009-08-05T17:32:17:00",
        "2009-08-05 17:32",
    ] {
        assert!(!is_date(bad), "{bad}");
    }
}

fn year_of(date: &str) -> Option<u16> {
    let y = date.get(..4)?;
    if !y.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    y.parse().ok().filter(|y| *y > 0)
}

/// Why tags couldn't be read or written; each names the file or the field.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TagError {
    #[error("{path}: {message}")]
    Io { path: String, message: String },
    #[error("{path}: its tags can't be read: {message}")]
    Read { path: String, message: String },
    #[error("{path}: its tags can't be written: {message}")]
    Write { path: String, message: String },
    #[error("{path}: tags can only be written to MP3, FLAC, M4A, Ogg Vorbis, Opus and WAV files")]
    Unsupported { path: String },
    #[error("{field} can't be written as \"{value}\"")]
    BadValue { field: &'static str, value: String },
    #[error("the cover is neither a JPEG nor a PNG picture")]
    BadCover,
    #[error("the track has no title to name its file by")]
    NoTitle,
    #[error("{path} already exists")]
    Exists { path: String },
    #[error("{path} has changed since it was tagged, so its old tags can't be put back")]
    Changed { path: String },
}

impl TagError {
    fn io(path: &Path, e: impl std::fmt::Display) -> TagError {
        TagError::Io {
            path: path.display().to_string(),
            message: e.to_string(),
        }
    }
}

/// The file's tags, as [`write`] writes them (other fields and tag kinds are not read).
pub fn read(path: &Path) -> Result<TagValues, TagError> {
    Ok(formats::read(path)?.0)
}

/// The file's front cover, when it has one.
pub fn front_cover(path: &Path) -> Result<Option<Vec<u8>>, TagError> {
    Ok(formats::read(path)?.1)
}

/// What R08's hints read from the file's tags.
pub fn existing(path: &Path) -> Result<ExistingTags, TagError> {
    let v = read(path)?;
    Ok(ExistingTags {
        artist: v.artist.clone(),
        album_artist: v.album_artist.clone(),
        album: v.album.clone(),
        title: v.title.clone(),
        year: v.year(),
        track: v.track,
        disc: v.disc,
        disc_total: v.disc_total,
    })
}

/// Writes the tags into the file itself (and the front cover, when given; without one the file's pictures stay).
/// Other tags in the file are left as they are.
pub fn write(
    path: &Path,
    values: &TagValues,
    cover: Option<&[u8]>,
    id3: Id3Version,
) -> Result<(), TagError> {
    validate_write(values, cover)?;
    formats::write(path, values, cover, id3)
}

/// Probe, read and save through the same verified read-write handle.
pub(crate) fn write_handle(
    path: &Path,
    file: std::fs::File,
    values: &TagValues,
    cover: Option<&[u8]>,
    id3: Id3Version,
) -> Result<(), TagError> {
    validate_write(values, cover)?;
    formats::write_handle(path, file, values, cover, id3)
}

fn validate_write(values: &TagValues, cover: Option<&[u8]>) -> Result<(), TagError> {
    values.validate()?;
    if let Some(c) = cover {
        cover_kind(c)?;
    }
    Ok(())
}

/// "jpg" or "png", from the picture's own first bytes.
pub(crate) fn cover_kind(cover: &[u8]) -> Result<&'static str, TagError> {
    if cover.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Ok("jpg")
    } else if cover.starts_with(b"\x89PNG\r\n\x1a\n") {
        Ok("png")
    } else {
        Err(TagError::BadCover)
    }
}

#[cfg(windows)]
mod copy_acl;

/// Copies `source` to `dest` (making its folders) and tags the copy; the source is never changed. An existing
/// `dest` is refused, and a failure leaves nothing at `dest`.
pub fn tag_copy(
    source: &Path,
    dest: &Path,
    values: &TagValues,
    cover: Option<&[u8]>,
    id3: Id3Version,
) -> Result<(), TagError> {
    values.validate()?;
    if let Some(c) = cover {
        cover_kind(c)?;
    }
    if dest.exists() {
        return Err(TagError::Exists {
            path: dest.display().to_string(),
        });
    }
    let dir = dest.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir).map_err(|e| TagError::io(dir, e))?;
    let part = undo::part_path(dest);
    let mut input = crate::audio::open_regular(source).map_err(|e| TagError::io(source, e))?;
    #[cfg(windows)]
    let mut output = copy_acl::create(&input, &part).map_err(|e| TagError::io(&part, e))?;
    #[cfg(not(windows))]
    let mut output = private_part(&part, true).map_err(|e| TagError::io(&part, e))?;
    let result = (|| {
        std::io::copy(&mut input, &mut output).map_err(|e| TagError::io(source, e))?;
        formats::write_handle(
            &part,
            output.try_clone().map_err(|e| TagError::io(&part, e))?,
            values,
            cover,
            id3,
        )?;
        let permissions = input
            .metadata()
            .map_err(|e| TagError::io(source, e))?
            .permissions();
        output
            .set_permissions(permissions)
            .and_then(|_| output.sync_all())
            .map_err(|e| TagError::io(&part, e))?;
        if !owns_part(&part, &output) {
            return Err(TagError::Changed {
                path: part.display().to_string(),
            });
        }
        #[cfg(any(target_os = "android", target_os = "linux", target_os = "macos"))]
        let publish = {
            use rustix::fs::{renameat_with, RenameFlags, CWD};
            renameat_with(CWD, &part, CWD, dest, RenameFlags::NOREPLACE)
                .map_err(std::io::Error::from)
        };
        #[cfg(windows)]
        let publish = {
            use std::os::windows::ffi::OsStrExt;
            let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
            let src = wide(&part);
            let dst = wide(dest);
            // SAFETY: NUL-terminated buffers live until MoveFileW returns.
            if unsafe {
                windows_sys::Win32::Storage::FileSystem::MoveFileW(src.as_ptr(), dst.as_ptr())
            } == 0
            {
                Err(std::io::Error::last_os_error())
            } else {
                Ok(())
            }
        };
        #[cfg(not(any(
            windows,
            target_os = "android",
            target_os = "linux",
            target_os = "macos"
        )))]
        let publish = Err(std::io::Error::other("Exclusive rename is unavailable."));
        publish.map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                TagError::Exists {
                    path: dest.display().to_string(),
                }
            } else {
                TagError::io(dest, e)
            }
        })
    })();
    if owns_part(&part, &output) {
        let _ = fs::remove_file(&part);
    }
    result
}

/// Tags the file itself and gives back its old tags for [`undo`]. When writing fails, the old tags are put back
/// before the error is returned.
pub fn tag_in_place(
    path: &Path,
    values: &TagValues,
    cover: Option<&[u8]>,
    id3: Id3Version,
) -> Result<OldTags, TagError> {
    values.validate()?;
    if let Some(c) = cover {
        cover_kind(c)?;
    }
    let old = OldTags::take(path)?;
    if let Err(e) = formats::write(path, values, cover, id3) {
        let _ = undo(path, &old);
        return Err(e);
    }
    Ok(old)
}

/// What [`tag_file`] did with one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tagged {
    /// The tagged file: the copy, or the source itself when tagged in place.
    pub path: PathBuf,
    /// The old tags, when tagged in place (History ▸ Undo).
    pub old: Option<OldTags>,
    /// The `cover.jpg` written beside it, if one was.
    pub cover_file: Option<PathBuf>,
}

/// Write Tags for one file, as Settings say (§1, §7, §12): in place when "Tag files in place" is on, else a copy in
/// `output_dir` named by the pattern, with `cover.jpg` beside it when that setting is on.
pub fn tag_file(
    source: &Path,
    values: &TagValues,
    cover: Option<&[u8]>,
    settings: &Settings,
    output_dir: &Path,
) -> Result<Tagged, TagError> {
    let id3 = settings.id3_version;
    let (path, old) = if settings.tag_in_place {
        let old = tag_in_place(source, values, cover, id3)?;
        (source.to_path_buf(), Some(old))
    } else {
        let ext = source
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        let dest = output_dir.join(file_path(&settings.file_naming, values, &ext)?);
        tag_copy(source, &dest, values, cover, id3)?;
        (dest, None)
    };
    let cover_file = match (cover, settings.save_cover_jpg, path.parent()) {
        (Some(c), true, Some(dir)) => save_cover(dir, c)?,
        _ => None,
    };
    Ok(Tagged {
        path,
        old,
        cover_file,
    })
}

/// Saves the cover as `cover.jpg` in `dir` (`cover.png` for a PNG, which is never converted). A cover already
/// there is kept; the path is given only when one was written.
pub fn save_cover(dir: &Path, cover: &[u8]) -> Result<Option<PathBuf>, TagError> {
    let path = dir.join(format!("cover.{}", cover_kind(cover)?));
    use std::io::Write;
    // A concurrent job's cover must never be replaced or claimed by this job.
    let mut file = match fs::File::create_new(&path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Ok(None),
        Err(e) => return Err(TagError::io(&path, e)),
    };
    if let Err(e) = file.write_all(cover).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(&path);
        return Err(TagError::io(&path, e));
    }
    Ok(Some(path))
}
