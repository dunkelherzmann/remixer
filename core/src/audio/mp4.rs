//! The edit list of an M4A file, which Symphonia's MP4 reader ignores.
//!
//! An AAC encoder adds priming samples before the music (1024 for ffmpeg's, 2112 for Apple's) and padding after it.
//! The file's edit list (`moov/trak/edts/elst`) says which part is the music; ffmpeg and every player play only that.
//! Without it the decoded audio runs ~23–48 ms late and a little long, and split points would be off by as much.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

/// The part of the first track that plays, in the file's own time units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edit {
    /// Where the music starts, in the track's timescale (the priming before it).
    media_time: u64,
    media_scale: u32,
    /// How long it plays, in the movie's timescale (0: to the end).
    duration: u64,
    movie_scale: u32,
}

impl Edit {
    /// Samples to drop at the start, and how many play after them (`None`: all the rest).
    pub fn samples(&self, rate: u32) -> (u64, Option<u64>) {
        let rate = rate as u128;
        let skip = self.media_time as u128 * rate / self.media_scale.max(1) as u128;
        let play = (self.duration > 0)
            .then(|| (self.duration as u128 * rate / self.movie_scale.max(1) as u128) as u64);
        (skip as u64, play)
    }
}

/// Reads the edit list of the file's first track. `None` when the file isn't an MP4 or states no edit (then nothing
/// is dropped). Leaves the file's position at the start, for the decoder.
pub fn edit(file: &mut File) -> Option<Edit> {
    let found = read(file);
    file.seek(SeekFrom::Start(0)).ok()?;
    found
}

fn read(file: &mut File) -> Option<Edit> {
    file.seek(SeekFrom::Start(0)).ok()?;
    let len = file.metadata().ok()?.len();
    let moov = find(file, 0, len, b"moov")?;
    let movie_scale = {
        let mvhd = find(file, moov.0, moov.1, b"mvhd")?;
        timescale(file, mvhd.0)?
    };
    let trak = find(file, moov.0, moov.1, b"trak")?;
    let media_scale = {
        let mdia = find(file, trak.0, trak.1, b"mdia")?;
        let mdhd = find(file, mdia.0, mdia.1, b"mdhd")?;
        timescale(file, mdhd.0)?
    };
    let edts = find(file, trak.0, trak.1, b"edts")?;
    let elst = find(file, edts.0, edts.1, b"elst")?;
    file.seek(SeekFrom::Start(elst.0)).ok()?;
    let version = u8_at(file)?;
    skip(file, 3)?;
    let entries = u32_at(file)?;
    // An empty edit (media time −1) first is a delay before the track starts: rare in audio, and nothing to drop.
    for _ in 0..entries.min(4) {
        let (duration, media_time) = if version == 1 {
            (u64_at(file)?, u64_at(file)? as i64)
        } else {
            (u32_at(file)? as u64, u32_at(file)? as i32 as i64)
        };
        skip(file, 4)?; // the rate
        if media_time < 0 {
            continue;
        }
        return Some(Edit {
            media_time: media_time as u64,
            media_scale,
            duration,
            movie_scale,
        });
    }
    None
}

/// The first box of `kind` between `from` and `to`: where its contents start and end.
fn find(file: &mut File, from: u64, to: u64, kind: &[u8; 4]) -> Option<(u64, u64)> {
    let mut at = from;
    while at + 8 <= to {
        file.seek(SeekFrom::Start(at)).ok()?;
        let size = u32_at(file)? as u64;
        let mut name = [0u8; 4];
        file.read_exact(&mut name).ok()?;
        let (head, size) = match size {
            1 => (16, u64_at(file)?),
            0 => (8, to - at),
            s => (8, s),
        };
        if size < head || at + size > to {
            return None;
        }
        if &name == kind {
            return Some((at + head, at + size));
        }
        at += size;
    }
    None
}

/// The timescale of an `mvhd` or `mdhd` box whose contents start at `at`.
fn timescale(file: &mut File, at: u64) -> Option<u32> {
    file.seek(SeekFrom::Start(at)).ok()?;
    let version = u8_at(file)?;
    // Flags, then the creation and modification times (8 bytes each in version 1, 4 in version 0).
    skip(file, if version == 1 { 3 + 16 } else { 3 + 8 })?;
    u32_at(file)
}

fn skip(file: &mut File, n: i64) -> Option<()> {
    file.seek(SeekFrom::Current(n)).ok().map(|_| ())
}

fn u8_at(file: &mut File) -> Option<u8> {
    let mut b = [0u8; 1];
    file.read_exact(&mut b).ok()?;
    Some(b[0])
}

fn u32_at(file: &mut File) -> Option<u32> {
    let mut b = [0u8; 4];
    file.read_exact(&mut b).ok()?;
    Some(u32::from_be_bytes(b))
}

fn u64_at(file: &mut File) -> Option<u64> {
    let mut b = [0u8; 8];
    file.read_exact(&mut b).ok()?;
    Some(u64::from_be_bytes(b))
}
