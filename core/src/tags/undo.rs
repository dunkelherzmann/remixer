//! The old tags of a file tagged in place, kept so Undo puts them back (§11).
//!
//! Writing tags changes only what lies around a file's audio: in an MP3 the ID3v2 tag before it and the APE and
//! ID3v1 tags after it, in a FLAC the metadata blocks before it, in an M4A the boxes around its `mdat` boxes, in a
//! WAV the chunks around its `data` chunk. So the old tags are those bytes, exactly as they were, with the audio's
//! length and a checksum; Undo puts the bytes back around the audio, after checking the audio is still the same.
//! An Ogg file's pages are numbered through the audio, so there the Vorbis comments themselves are kept.

use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use lofty::config::{ParseOptions, WriteOptions};
use lofty::file::AudioFile;
use lofty::ogg::{OpusFile, VorbisComments, VorbisFile};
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
    /// An Ogg file's comment header as it was (pictures are comments there too), read from the file's own packet
    /// (lofty's reader would rewrite "TRACKNUMBER=4/9"), with the length and checksum of the packets after it.
    Ogg {
        vendor: String,
        items: Vec<(String, String)>,
        audio_len: u64,
        audio_sum: u64,
    },
}

impl OldTags {
    /// Keeps the file's tags as they are now.
    pub fn take(path: &Path) -> Result<OldTags, TagError> {
        let kind = kind(path)?;
        if is_ogg(kind) {
            let scan = ogg_scan(path, kind).map_err(|e| read_err(path, e))?;
            return Ok(OldTags::Ogg {
                vendor: scan.vendor,
                items: scan.items,
                audio_len: scan.audio_len,
                audio_sum: scan.audio_sum,
            });
        }
        let mut file = crate::audio::open_regular(path).map_err(|e| TagError::io(path, e))?;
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

pub(crate) fn private_part(path: &Path, read: bool) -> std::io::Result<File> {
    let mut options = File::options();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.create_new(true).read(read).write(true).open(path)
}

// Keep the handle returned by create_new alive until publication. Never
// rename or unlink a different file that has taken the temporary name.
pub(crate) fn owns_part(part: &Path, out: &File) -> bool {
    let Ok(meta) = part.symlink_metadata() else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        out.metadata()
            .is_ok_and(|m| m.dev() == meta.dev() && m.ino() == meta.ino() && meta.nlink() == 1)
    }
    #[cfg(windows)]
    {
        use winapi_util::file::information;
        let Ok(current) = crate::audio::open_regular(part) else {
            return false;
        };
        matches!((information(&current),information(out)),(Ok(a),Ok(b)) if a.file_index()==b.file_index() && a.volume_serial_number()==b.volume_serial_number() && a.number_of_links()==1)
    }
    #[cfg(not(any(unix, windows)))]
    {
        false
    }
}

#[cfg(target_os = "linux")]
fn copy_attributes(file: &File, out: &File) -> std::io::Result<()> {
    use rustix::fs::{fgetxattr, fgetxattr_query, flistxattr, fsetxattr, XattrFlags};
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    // Linux limits the complete list and each attribute to 64 KiB.
    let mut list = vec![0; 65536];
    let size = match flistxattr(file, list.as_mut_slice()) {
        Err(rustix::io::Errno::NOTSUP) => return Ok(()),
        result => result?,
    };
    for key in list[..size].split(|b| *b == 0).filter(|k| !k.is_empty()) {
        let name = OsStr::from_bytes(key);
        let mut value = vec![0; fgetxattr_query(file, name)?];
        let n = fgetxattr(file, name, value.as_mut_slice())?;
        if n != value.len() {
            return Err(std::io::Error::other("File attributes changed."));
        }
        fsetxattr(out, name, &value, XattrFlags::empty())?;
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn copy_attributes(file: &File, out: &File) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    // SAFETY: both descriptors stay open throughout the metadata-only copy.
    if unsafe {
        libc::fcopyfile(
            file.as_raw_fd(),
            out.as_raw_fd(),
            std::ptr::null_mut(),
            libc::COPYFILE_ACL | libc::COPYFILE_XATTR,
        )
    } != 0
    {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(windows)]
fn replace(part: &Path, path: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::ReplaceFileW;
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let dest = wide(path);
    let source = wide(part);
    // SAFETY: live NUL-terminated buffers. Require Windows to merge the
    // original DACL and named streams without ignoring metadata errors.
    if unsafe {
        ReplaceFileW(
            dest.as_ptr(),
            source.as_ptr(),
            std::ptr::null(),
            0,
            std::ptr::null(),
            std::ptr::null(),
        )
    } == 0
    {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

fn changed_since(before: &fs::Metadata, file: &File) -> std::io::Result<bool> {
    let now = file.metadata()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if (before.ctime(), before.ctime_nsec()) != (now.ctime(), now.ctime_nsec()) {
            return Ok(true);
        }
    }
    Ok(before.len() != now.len() || before.modified()? != now.modified()?)
}

pub(crate) fn publish_restore(
    path: &Path,
    part: &Path,
    file: &File,
    out: &mut File,
    unchanged: impl Fn() -> bool,
    prepare: impl FnOnce(&Path, &File) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let original = file.metadata()?;
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        use std::os::unix::fs::MetadataExt;
        let temp = out.metadata()?;
        if original.uid() != temp.uid() || original.gid() != temp.gid() {
            return Err(std::io::Error::other(
                "Cannot preserve the recording's owner and group.",
            ));
        }
        copy_attributes(file, out)?;
    }
    out.set_permissions(original.permissions())?;
    out.sync_all()?;
    let staged = out.metadata()?;
    let len = staged.len();
    let sum = checksum(out, 0, len)?;
    prepare(part, out)?;
    if checksum(out, 0, len)? != sum
        || !unchanged()
        || changed_since(&staged, out)?
        || changed_since(&original, file)?
        || !owns_part(part, out)
        || !owns_part(path, file)
    {
        return Err(std::io::Error::other(
            "A recording changed while saving tags.",
        ));
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // ReplaceFileW requires exclusive data access to the replacement.
        // Keep its identity pinned with a metadata-only handle instead.
        let pin = File::options().access_mode(0).read(true).open(part)?;
        if !owns_part(part, &pin) || !owns_part(part, out) {
            return Err(std::io::Error::other("The temporary recording changed."));
        }
        *out = pin;
        return replace(part, path);
    }
    #[cfg(not(windows))]
    fs::rename(part, path)
}

fn is_ogg(kind: Kind) -> bool {
    matches!(kind, Kind::Vorbis | Kind::Opus)
}

/// Puts the old tags back. Refused, with nothing changed, when the file's audio is no longer what it was.
pub fn undo(path: &Path, old: &OldTags) -> Result<(), TagError> {
    undo_inner(path, old, None, || true, |_, _| Ok(()), |_, _| Ok(()))
}

pub(crate) fn undo_verified(
    path: &Path,
    old: &OldTags,
    file: File,
    mark: impl FnOnce(&Path, &File) -> std::io::Result<()>,
    unchanged: impl Fn() -> bool,
    prepare: impl FnOnce(&Path, &File) -> std::io::Result<()>,
) -> Result<(), TagError> {
    undo_inner(path, old, Some(file), unchanged, prepare, mark)
}

fn undo_inner(
    path: &Path,
    old: &OldTags,
    verified: Option<File>,
    unchanged: impl Fn() -> bool,
    prepare: impl FnOnce(&Path, &File) -> std::io::Result<()>,
    mark: impl FnOnce(&Path, &File) -> std::io::Result<()>,
) -> Result<(), TagError> {
    let desktop = verified.is_some();
    let kind = kind(path)?;
    match old {
        OldTags::Ogg {
            vendor,
            items,
            audio_len,
            audio_sum,
        } => {
            if !is_ogg(kind) {
                return Err(changed(path));
            }
            let scan = ogg_scan(path, kind).map_err(|e| read_err(path, e))?;
            if scan.audio_len != *audio_len || scan.audio_sum != *audio_sum {
                return Err(changed(path));
            }
            let mut vc = VorbisComments::new();
            vc.set_vendor(vendor.clone());
            for (k, v) in items {
                vc.push(k.clone(), v.clone());
            }
            if !unchanged() {
                return Err(changed(path));
            }
            let Some(mut file) = verified else {
                return save_ogg(
                    path,
                    kind,
                    vc,
                    crate::audio::open_regular_mut(path).map_err(|e| TagError::io(path, e))?,
                );
            };
            let part = part_path(path);
            let mut out = private_part(&part, true).map_err(|e| TagError::io(&part, e))?;
            let result = (|| -> Result<(), TagError> {
                mark(&part, &out).map_err(|e| TagError::io(&part, e))?;
                std::io::copy(&mut file, &mut out).map_err(|e| TagError::io(&part, e))?;
                out.rewind().map_err(|e| TagError::io(&part, e))?;
                save_ogg(
                    &part,
                    kind,
                    vc,
                    out.try_clone().map_err(|e| TagError::io(&part, e))?,
                )?;
                publish_restore(path, &part, &file, &mut out, unchanged, prepare)
                    .map_err(|e| TagError::io(path, e))
            })();
            if result.is_err() && owns_part(&part, &out) {
                let _ = fs::remove_file(&part);
            }
            result
        }
        OldTags::Around {
            head,
            tail,
            audio_len,
            audio_sum,
        } => {
            if is_ogg(kind) {
                return Err(changed(path));
            }
            let mut file = match verified {
                Some(f) => f,
                None => crate::audio::open_regular(path).map_err(|e| TagError::io(path, e))?,
            };
            let (start, end) = audio_span(&mut file, kind).map_err(|e| read_err(path, e))?;
            let same = end - start == *audio_len
                && checksum(&mut file, start, end).map_err(|e| TagError::io(path, e))?
                    == *audio_sum;
            if !same {
                return Err(changed(path));
            }
            let part = part_path(path);
            let mut output = private_part(&part, desktop).map_err(|e| TagError::io(&part, e))?;
            let written = (|| -> std::io::Result<()> {
                mark(&part, &output)?;
                let mut out = BufWriter::new(&mut output);
                out.write_all(head)?;
                file.seek(SeekFrom::Start(start))?;
                std::io::copy(&mut (&mut file).take(end - start), &mut out)?;
                out.write_all(tail)?;
                out.into_inner()?.sync_all()?;
                if desktop {
                    publish_restore(path, &part, &file, &mut output, unchanged, prepare)
                } else {
                    fs::rename(&part, path)
                }
            })();
            written.map_err(|e| {
                if owns_part(&part, &output) {
                    let _ = fs::remove_file(&part);
                }
                TagError::io(path, e)
            })
        }
    }
}

/// A file being written beside `path`: hidden, named so a cut-off write is easy to spot, and short, so a `path` of
/// the longest name allowed still has one.
/// It ends in the file's own extension: Android's shared Music folder lets an app create only audio files there (any other name is refused with EPERM; seen on
/// Android 16).
pub(crate) fn part_path(path: &Path) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    path.with_file_name(format!(".hrx-part-{}-{n}{ext}", std::process::id()))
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

fn save_ogg(path: &Path, kind: Kind, vc: VorbisComments, mut file: File) -> Result<(), TagError> {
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

/// FNV-1a (64-bit).
struct Fnv(u64);

impl Fnv {
    fn new() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }

    fn add(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

/// FNV-1a over `start..end` of the file.
pub(crate) fn checksum(file: &mut File, start: u64, end: u64) -> std::io::Result<u64> {
    file.seek(SeekFrom::Start(start))?;
    let mut reader = BufReader::with_capacity(1 << 16, file.take(end - start));
    let mut sum = Fnv::new();
    loop {
        let buf = reader.fill_buf()?;
        if buf.is_empty() {
            return Ok(sum.0);
        }
        sum.add(buf);
        let n = buf.len();
        reader.consume(n);
    }
}

/// What an Ogg file's first stream holds: its comment header's vendor and items, and the length and checksum of
/// the packets after it (the setup header and the audio), which re-paging for new tags doesn't change.
/// Reads a comment header's little-endian lengths and texts.
struct Cursor<'a>(&'a [u8]);

impl Cursor<'_> {
    fn take(&mut self, n: usize) -> std::io::Result<&[u8]> {
        if self.0.len() < n {
            return Err(bad("the comment header is cut short"));
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }

    fn u32(&mut self) -> std::io::Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn text(&mut self) -> std::io::Result<String> {
        let n = self.u32()? as usize;
        Ok(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
}

struct OggScan {
    vendor: String,
    items: Vec<(String, String)>,
    audio_len: u64,
    audio_sum: u64,
}

fn ogg_scan(path: &Path, kind: Kind) -> std::io::Result<OggScan> {
    let mut reader = BufReader::with_capacity(1 << 16, crate::audio::open_regular(path)?);
    let mut serial = None;
    let mut packet = Vec::new();
    let mut index = 0usize;
    let mut comment = None;
    let (mut audio_len, mut audio_sum) = (0u64, Fnv::new());
    loop {
        let mut h = [0u8; 27];
        match reader.read_exact(&mut h) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(e),
        }
        if &h[..4] != b"OggS" {
            return Err(bad("an Ogg page doesn't start with OggS"));
        }
        let page_serial = u32::from_le_bytes(h[14..18].try_into().unwrap());
        let mut lacing = vec![0u8; usize::from(h[26])];
        reader.read_exact(&mut lacing)?;
        let mut body = vec![0u8; lacing.iter().map(|&l| usize::from(l)).sum()];
        reader.read_exact(&mut body)?;
        if *serial.get_or_insert(page_serial) != page_serial {
            continue; // another stream's page
        }
        let mut at = 0;
        for &l in &lacing {
            let segment = &body[at..at + usize::from(l)];
            at += usize::from(l);
            if index == 1 {
                packet.extend_from_slice(segment);
            } else if index >= 2 {
                audio_sum.add(segment);
                audio_len += segment.len() as u64;
            }
            if l < 255 {
                if index == 1 {
                    comment = Some(std::mem::take(&mut packet));
                }
                index += 1;
            }
        }
    }
    let comment = comment.ok_or_else(|| bad("no comment header"))?;
    let prefix: &[u8] = match kind {
        Kind::Vorbis => b"\x03vorbis",
        Kind::Opus => b"OpusTags",
        _ => b"",
    };
    let rest = comment
        .strip_prefix(prefix)
        .ok_or_else(|| bad("the comment header has the wrong mark"))?;
    let mut cursor = Cursor(rest);
    let vendor = cursor.text()?;
    let count = cursor.u32()?;
    let mut items = Vec::new();
    for _ in 0..count {
        let item = cursor.text()?;
        let (k, v) = item.split_once('=').unwrap_or((item.as_str(), ""));
        items.push((k.to_string(), v.to_string()));
    }
    Ok(OggScan {
        vendor,
        items,
        audio_len,
        audio_sum: audio_sum.0,
    })
}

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
        Kind::Vorbis | Kind::Opus => Err(bad("an Ogg file's audio moves with its tags")),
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
        // `at + 8 <= len`, so `len - at` can't wrap, and a huge 64-bit size can't wrap `at + size` past the check.
        if size < 8 || size > len - at {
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

#[cfg(test)]
mod tests {
    use super::{audio_span, Fnv, Kind};
    use std::fs::File;
    use std::io::ErrorKind;

    #[test]
    fn a_part_keeps_the_files_extension() {
        // Android's Music folder refuses any file that isn't audio by its name.
        let p = super::part_path(std::path::Path::new("/m/01 Title.flac"));
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            name.starts_with(".hrx-part-") && name.ends_with(".flac"),
            "{name}"
        );
        assert_eq!(p.parent(), Some(std::path::Path::new("/m")));
    }

    /// The span `audio_span` finds in a file made of `bytes`.
    fn span(kind: Kind, bytes: &[u8]) -> std::io::Result<(u64, u64)> {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "hrx-span-{}-{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        std::fs::write(&path, bytes).unwrap();
        let found = audio_span(&mut File::open(&path).unwrap(), kind);
        std::fs::remove_file(&path).unwrap();
        found
    }

    /// An ID3v2 tag: `flags` 0x10 adds a footer; `size` is written syncsafe.
    fn id3v2(flags: u8, size: u32, fill: u8) -> Vec<u8> {
        let mut t = b"ID3\x04\x00".to_vec();
        t.push(flags);
        t.extend((0..4).rev().map(|i| ((size >> (7 * i)) & 0x7f) as u8));
        t.extend(vec![fill; size as usize]);
        if flags & 0x10 != 0 {
            t.extend(b"3DI\x04\x00\x10\x00\x00\x00\x00");
        }
        t
    }

    /// An APE tag of `items` bytes, with its header when `header`.
    fn ape(items: usize, header: bool) -> Vec<u8> {
        let size = (items + 32) as u32;
        let flags: u32 = if header { 0x8000_0000 } else { 0 };
        let block = |is_header: u32| {
            let mut b = b"APETAGEX".to_vec();
            b.extend(2000u32.to_le_bytes());
            b.extend(size.to_le_bytes());
            b.extend(1u32.to_le_bytes());
            b.extend((flags | is_header).to_le_bytes());
            b.extend([0; 8]);
            b
        };
        let mut t = if header {
            block(0x2000_0000)
        } else {
            Vec::new()
        };
        t.extend(vec![b'i'; items]);
        t.extend(block(0));
        t
    }

    fn id3v1() -> Vec<u8> {
        let mut t = b"TAG".to_vec();
        t.extend([b' '; 125]);
        t
    }

    #[test]
    fn mp3_audio_lies_between_its_tags() {
        // Two ID3v2 tags (the first with a footer), the audio, an APE tag with its header, ID3v1.
        let mut f = id3v2(0x10, 257, 0);
        f.extend(id3v2(0, 5, 0));
        let start = f.len() as u64;
        assert_eq!(start, 277 + 15);
        f.extend([0xff; 300]);
        let end = f.len() as u64;
        f.extend(ape(20, true));
        f.extend(id3v1());
        assert_eq!(span(Kind::Mp3, &f).unwrap(), (start, end));

        // An APE tag without its header, last.
        let mut f = vec![0xff; 100];
        f.extend(ape(10, false));
        assert_eq!(span(Kind::Mp3, &f).unwrap(), (0, 100));

        // Only an ID3v2 tag, whose body holds "TAG" where an ID3v1 tag would start: no audio, nothing cut.
        let mut f = id3v2(0, 200, b' ');
        let len = f.len();
        f[len - 128..len - 125].copy_from_slice(b"TAG");
        assert_eq!(span(Kind::Mp3, &f).unwrap(), (len as u64, len as u64));

        // An ID3v2 tag longer than the file.
        let mut f = id3v2(0, 200, 0);
        f.truncate(100);
        assert_eq!(
            span(Kind::Mp3, &f).unwrap_err().kind(),
            ErrorKind::InvalidData
        );
    }

    #[test]
    fn flac_audio_follows_the_last_metadata_block() {
        let block = |last: bool, size: u32| {
            let mut b = vec![if last { 0x84 } else { 0x00 }];
            b.extend(&size.to_be_bytes()[1..]);
            // Bodies of 0xff: a misread size lands in one and stops at a false "last block".
            b.extend(vec![0xff; size as usize]);
            b
        };
        let mut f = id3v2(0, 0, 0);
        f.extend(b"fLaC");
        f.extend(block(false, 0x01_00_05));
        f.extend(block(true, 0x00_01_02));
        let start = f.len() as u64;
        assert_eq!(start, 10 + 4 + 4 + 0x01_00_05 + 4 + 0x102);
        f.extend([0xff; 50]);
        assert_eq!(span(Kind::Flac, &f).unwrap(), (start, start + 50));
        // No audio: the span is empty at the end.
        f.truncate(start as usize);
        assert_eq!(span(Kind::Flac, &f).unwrap(), (start, start));
        // A block running past the end.
        f.truncate(start as usize - 1);
        assert_eq!(
            span(Kind::Flac, &f).unwrap_err().kind(),
            ErrorKind::InvalidData
        );
    }

    fn mp4_box(name: &[u8; 4], body: usize) -> Vec<u8> {
        let mut b = ((body + 8) as u32).to_be_bytes().to_vec();
        b.extend(name);
        b.extend(vec![0; body]);
        b
    }

    #[test]
    fn mp4_audio_runs_from_the_first_mdat_to_the_end_of_the_last() {
        let mut f = mp4_box(b"ftyp", 8);
        // An mdat with a 64-bit size.
        f.extend(1u32.to_be_bytes());
        f.extend(b"mdat");
        f.extend(40u64.to_be_bytes());
        f.extend([0xff; 24]);
        f.extend(mp4_box(b"moov", 12));
        // The last mdat, size 0: to the end of the file.
        f.extend(0u32.to_be_bytes());
        f.extend(b"mdat");
        f.extend([0xff; 30]);
        assert_eq!(span(Kind::Mp4, &f).unwrap(), (16, f.len() as u64));

        let bad = |f: &[u8]| span(Kind::Mp4, f).unwrap_err().kind();
        // A box running past the end.
        let mut f = mp4_box(b"mdat", 20);
        f.truncate(20);
        assert_eq!(bad(&f), ErrorKind::InvalidData);
        // A 64-bit size so large that adding it to the offset wraps around.
        let mut f = mp4_box(b"ftyp", 16);
        f.extend(1u32.to_be_bytes());
        f.extend(b"free");
        f.extend((u64::MAX - 23).to_be_bytes());
        f.extend(mp4_box(b"mdat", 8));
        assert_eq!(bad(&f), ErrorKind::InvalidData);
        // A box shorter than its own header.
        let mut f = mp4_box(b"mdat", 8);
        f.extend(4u32.to_be_bytes());
        f.extend(b"free");
        f.extend(mp4_box(b"mdat", 0));
        assert_eq!(bad(&f), ErrorKind::InvalidData);
    }

    #[test]
    fn wav_audio_is_the_data_chunk() {
        let chunk = |name: &[u8; 4], size: u32| {
            let mut c = name.to_vec();
            c.extend(size.to_le_bytes());
            c.extend(vec![0; (size + (size & 1)) as usize]);
            c
        };
        let mut f = b"RIFF\0\0\0\0WAVE".to_vec();
        f.extend(chunk(b"fmt ", 16));
        f.extend(chunk(b"LIST", 5));
        assert_eq!(f.len(), 50);
        f.extend(chunk(b"data", 7));
        f.extend(chunk(b"id3 ", 4));
        assert_eq!(span(Kind::Wav, &f).unwrap(), (50, 66));

        let mut not_wave = f.clone();
        not_wave[8..12].copy_from_slice(b"AVI ");
        assert_eq!(
            span(Kind::Wav, &not_wave).unwrap_err().kind(),
            ErrorKind::InvalidData
        );
        let mut no_data = b"RIFF\0\0\0\0WAVE".to_vec();
        no_data.extend(chunk(b"fmt ", 16));
        assert_eq!(
            span(Kind::Wav, &no_data).unwrap_err().kind(),
            ErrorKind::InvalidData
        );
    }

    /// FNV-1a's published 64-bit test vectors.
    #[test]
    fn fnv_1a_known_answers() {
        for (input, want) in [
            (&b""[..], 0xcbf2_9ce4_8422_2325),
            (b"a", 0xaf63_dc4c_8601_ec8c),
            (b"foobar", 0x8594_4171_f739_67e8),
        ] {
            let mut h = Fnv::new();
            h.add(input);
            assert_eq!(h.0, want, "{input:?}");
        }
    }
}
