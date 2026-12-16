//! Cutting without re-encoding (R10).
//!
//! A track is written from the source between two points in the source's own format, its audio copied byte for byte
//! (SPECIFICATION.md §1: never transcoded). What each format allows, measured in `docs/cut-proof.md`:
//!
//! - **WAV**: cut on the exact sample.
//! - **MP3**: whole frames are copied, starting a few frames early so the decoder's bit reservoir and overlap are
//!   filled; a new Xing/LAME header's encoder delay and padding tell a gapless decoder which samples to play. Cut on
//!   the exact sample for players that read it (ffmpeg does), on frame boundaries for others.
//! - **M4A (AAC)**: whole AAC packets, one early for the decoder's overlap, and an edit list saying which samples
//!   play. Exact for players that follow edit lists.
//! - **Ogg Vorbis**: whole packets, one early; starts at the packet boundary nearest the point (within ~12 ms at
//!   44.1 kHz), and the last granule position trims the end on the exact sample.
//! - **Ogg Opus**: whole packets from a second early, so the decoder has converged on the source's samples; the
//!   pre-skip and the last granule trim the start and the end. Exact.
//! - **FLAC**: whole frames (4096 samples, ~93 ms, from most encoders), cut at the frame boundary nearest each point.
//!
//! The source file is only read. [`Source`] reads its frame or packet index once, so a long file is cut into many
//! tracks without scanning it again.

mod crc;
mod flac;
mod mp3;
mod mp4;
mod ogg;
mod wav;

use std::fs::File;
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::audio::Codec;

/// Why a file couldn't be cut.
#[derive(Debug, thiserror::Error)]
pub enum CutError {
    #[error("the file couldn't be read or written: {0}")]
    Io(#[from] io::Error),
    /// The file isn't one of the formats the app cuts, or its structure is damaged.
    #[error("the file can't be cut: {0}")]
    NotCuttable(String),
    /// The range holds no audio: its start is at or after its end, or after the file's end.
    #[error("the part to cut is empty: {start_ms}–{end_ms} ms of a {length_ms} ms file")]
    Empty {
        start_ms: u64,
        end_ms: u64,
        length_ms: u64,
    },
}

fn bad(why: impl Into<String>) -> CutError {
    CutError::NotCuttable(why.into())
}

/// The part of the source a cut track plays, in the source's samples (per channel) from its first played sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    /// The first sample played.
    pub start: u64,
    /// One past the last sample played.
    pub end: u64,
    /// Samples per second of `start` and `end` (48 000 for Opus, whatever the source's input rate was).
    pub rate: u32,
}

impl Piece {
    pub fn samples(&self) -> u64 {
        self.end - self.start
    }
}

enum Index {
    Wav(wav::Index),
    Flac(flac::Index),
    Mp3(mp3::Index),
    Mp4(mp4::Index),
    Ogg(ogg::Index),
}

/// A file opened for cutting, its frames or packets indexed.
pub struct Source {
    file: File,
    index: Index,
}

impl Source {
    /// Reads the file's format and indexes its frames. The format comes from the content, not the name.
    pub fn open(mut file: File) -> Result<Source, CutError> {
        let mut head = [0u8; 12];
        file.seek(SeekFrom::Start(0))?;
        let n = read_up_to(&mut file, &mut head)?;
        let head = &head[..n];
        let index = if head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WAVE") {
            Index::Wav(wav::Index::read(&mut file)?)
        } else if head.starts_with(b"OggS") {
            Index::Ogg(ogg::Index::read(&mut file)?)
        } else if head.get(4..8) == Some(b"ftyp") {
            Index::Mp4(mp4::Index::read(&mut file)?)
        } else if head.starts_with(b"fLaC") || flac::after_id3(&mut file)? {
            Index::Flac(flac::Index::read(&mut file)?)
        } else {
            Index::Mp3(mp3::Index::read(&mut file)?)
        };
        Ok(Source { file, index })
    }

    /// [`Source::open`] on a path.
    pub fn open_path(path: &Path) -> Result<Source, CutError> {
        Source::open(crate::audio::open_regular(path)?)
    }

    pub fn codec(&self) -> Codec {
        match &self.index {
            Index::Wav(_) => Codec::Pcm,
            Index::Flac(_) => Codec::Flac,
            Index::Mp3(_) => Codec::Mp3,
            Index::Mp4(_) => Codec::Aac,
            Index::Ogg(o) => o.codec(),
        }
    }

    /// The rate of the source's sample positions (48 000 for Opus).
    pub fn rate(&self) -> u32 {
        match &self.index {
            Index::Wav(i) => i.rate,
            Index::Flac(i) => i.rate,
            Index::Mp3(i) => i.rate,
            Index::Mp4(i) => i.rate(),
            Index::Ogg(i) => i.rate(),
        }
    }

    /// The samples the source plays (per channel).
    pub fn samples(&self) -> u64 {
        match &self.index {
            Index::Wav(i) => i.samples(),
            Index::Flac(i) => i.samples(),
            Index::Mp3(i) => i.samples(),
            Index::Mp4(i) => i.samples(),
            Index::Ogg(i) => i.samples(),
        }
    }

    /// Writes the part from `start_ms` to `end_ms` (`None`: to the end) to `out`, in the source's format. Returns the
    /// part it plays, moved to the nearest boundaries for FLAC (frames) and Vorbis's start (packets).
    pub fn cut(
        &mut self,
        start_ms: u64,
        end_ms: Option<u64>,
        out: &mut dyn Write,
    ) -> Result<Piece, CutError> {
        let rate = self.rate() as u64;
        let total = self.samples();
        let at = |ms: u64| ((ms as u128 * rate as u128 + 500) / 1000) as u64;
        let start = at(start_ms).min(total);
        let end = end_ms.map_or(total, at).min(total);
        if start >= end {
            return Err(CutError::Empty {
                start_ms,
                end_ms: end_ms.unwrap_or(total * 1000 / rate.max(1)),
                length_ms: total * 1000 / rate.max(1),
            });
        }
        let mut out = BufWriter::with_capacity(1 << 16, out);
        let file = &mut self.file;
        let piece = match &self.index {
            Index::Wav(i) => i.cut(file, start, end, &mut out)?,
            Index::Flac(i) => i.cut(file, start, end, &mut out)?,
            Index::Mp3(i) => i.cut(file, start, end, &mut out)?,
            Index::Mp4(i) => i.cut(file, start, end, &mut out)?,
            Index::Ogg(i) => i.cut(file, start, end, &mut out)?,
        };
        out.flush()?;
        Ok(piece)
    }

    /// [`Source::cut`] into a new file at `path`, written under a temporary name in its folder first so a failed cut
    /// leaves nothing half written. A file already there, the source included, is never replaced.
    pub fn cut_to_path(
        &mut self,
        start_ms: u64,
        end_ms: Option<u64>,
        path: &Path,
    ) -> Result<Piece, CutError> {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let free = || match path.symlink_metadata() {
            Ok(_) => Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "a file of that name exists",
            )),
            Err(_) => Ok(()),
        };
        free()?;
        // A short name of its own: the part's may already be as long as the file system allows. It ends in the
        // part's extension: Android's shared Music folder lets an app create only audio files there.
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let ext = path
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        let tmp = path.with_file_name(format!(".hrx-{}-{n}{ext}", std::process::id()));
        let mut f = File::create_new(&tmp)?;
        let written = (|| {
            let piece = self.cut(start_ms, end_ms, &mut f)?;
            f.sync_all()?;
            free()?;
            std::fs::rename(&tmp, path)?;
            Ok(piece)
        })();
        if written.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        written
    }
}

/// A window over the file for scanning, so a long file is never held whole.
pub(crate) struct Window<'a> {
    r: io::BufReader<&'a mut File>,
    data: Vec<u8>,
    /// The file offset of `data[0]`.
    base: u64,
    done: bool,
}

impl Window<'_> {
    pub(crate) fn new(file: &mut File, at: u64) -> io::Result<Window<'_>> {
        file.seek(SeekFrom::Start(at))?;
        Ok(Window {
            r: io::BufReader::with_capacity(1 << 16, file),
            data: Vec::new(),
            base: at,
            done: false,
        })
    }

    /// The bytes from file offset `at`, at least `len` of them unless the file ends first. Offsets mostly move
    /// forward; one behind the window reads it again.
    pub(crate) fn at(&mut self, at: u64, len: usize) -> io::Result<&[u8]> {
        if at < self.base {
            self.r.seek(SeekFrom::Start(at))?;
            self.data.clear();
            self.base = at;
            self.done = false;
        } else if at - self.base > (4 << 20) {
            // Drop what's behind in large steps: draining per call would copy the window each time.
            let drop = ((at - self.base) as usize).min(self.data.len());
            self.data.drain(..drop);
            self.base += drop as u64;
            if self.data.is_empty() && at > self.base {
                self.r.seek(SeekFrom::Start(at))?;
                self.base = at;
                self.done = false;
            }
        }
        let from = (at - self.base) as usize;
        while self.data.len() < from + len && !self.done {
            let old = self.data.len();
            self.data.resize(old + (1 << 20), 0);
            let n = read_up_to(&mut self.r, &mut self.data[old..])?;
            self.data.truncate(old + n);
            self.done = n == 0;
        }
        Ok(&self.data[from.min(self.data.len())..])
    }
}

/// Reads as much of `buf` as the file holds.
fn read_up_to(r: &mut impl Read, buf: &mut [u8]) -> io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match r.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    Ok(n)
}

fn read_at(file: &mut File, offset: u64, len: usize) -> io::Result<Vec<u8>> {
    let mut buf = vec![0u8; len];
    file.seek(SeekFrom::Start(offset))?;
    file.read_exact(&mut buf)?;
    Ok(buf)
}

/// Copies `len` bytes from `offset` in the source to `out`.
fn copy_range(file: &mut File, offset: u64, len: u64, out: &mut dyn Write) -> io::Result<()> {
    file.seek(SeekFrom::Start(offset))?;
    let copied = io::copy(&mut (&mut *file).take(len), out)?;
    if copied != len {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "the file ended early",
        ));
    }
    Ok(())
}

/// The size of an ID3v2 tag at the start of `head`, header and footer included (0: none).
fn id3v2_len(head: &[u8]) -> u64 {
    if head.len() < 10 || &head[..3] != b"ID3" {
        return 0;
    }
    let size = head[6..10]
        .iter()
        .fold(0u64, |a, &b| (a << 7) | (b & 0x7f) as u64);
    let footer = if head[5] & 0x10 != 0 { 10 } else { 0 };
    10 + size + footer
}
