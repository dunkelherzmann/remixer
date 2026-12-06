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
        // `to - at` rather than `at + size`: a damaged 64-bit size must not wrap round and send the scan back to the start.
        if size < head || size > to - at {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// A box: its size, its kind, its contents.
    fn mp4_box(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut b = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        b.extend_from_slice(kind);
        b.extend_from_slice(body);
        b
    }

    /// An `mvhd` or `mdhd` with this timescale: version 0 (4-byte times) or 1 (8-byte times).
    fn header(kind: &[u8; 4], version: u8, scale: u32) -> Vec<u8> {
        // Version, flags, creation and modification times; the times are 1 so a misread lands on them, not on 0.
        let mut body = vec![version, 0, 0, 0];
        let time: &[u8] = if version == 1 {
            &[0, 0, 0, 0, 0, 0, 0, 1]
        } else {
            &[0, 0, 0, 1]
        };
        body.extend_from_slice(&[time, time].concat());
        body.extend_from_slice(&scale.to_be_bytes());
        body.extend_from_slice(&[0u8; 8]);
        mp4_box(kind, &body)
    }

    /// The edit list's file: the movie and media timescales, and the `elst` contents.
    fn file(movie_scale: u32, media_scale: u32, elst: &[u8]) -> File {
        file_v(0, movie_scale, media_scale, elst)
    }

    /// [`file`] with headers of this version.
    fn file_v(version: u8, movie_scale: u32, media_scale: u32, elst: &[u8]) -> File {
        let mdia = mp4_box(b"mdia", &header(b"mdhd", version, media_scale));
        let edts = mp4_box(b"edts", &mp4_box(b"elst", elst));
        let trak = mp4_box(b"trak", &[mdia, edts].concat());
        let moov = mp4_box(
            b"moov",
            &[header(b"mvhd", version, movie_scale), trak].concat(),
        );
        let bytes = [mp4_box(b"ftyp", b"M4A \0\0\0\0"), moov].concat();
        let mut f = tempfile();
        f.write_all(&bytes).unwrap();
        f
    }

    fn tempfile() -> File {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("hrx-mp4-{}-{n}.m4a", std::process::id()));
        let f = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
            .unwrap();
        std::fs::remove_file(&path).unwrap(); // gone when the handle closes
        f
    }

    /// An `elst` entry, version 0: duration, media time, rate 1.0.
    fn entry(duration: u32, media_time: i32) -> Vec<u8> {
        [
            duration.to_be_bytes(),
            media_time.to_be_bytes(),
            [0, 1, 0, 0],
        ]
        .concat()
    }

    #[test]
    fn an_empty_edit_first_is_passed_over_and_a_zero_duration_plays_to_the_end() {
        let elst = [
            vec![0, 0, 0, 0, 0, 0, 0, 2],
            entry(1000, -1),
            entry(0, 2112),
        ]
        .concat();
        let mut f = file(1000, 44_100, &elst);
        let edit = edit(&mut f).unwrap();
        assert_eq!(edit.samples(44_100), (2112, None));
        assert_eq!(
            f.stream_position().unwrap(),
            0,
            "the decoder starts at the top"
        );
    }

    #[test]
    fn version_1_boxes_convert_from_each_timescale() {
        // Version 1: 8-byte duration and media time. 5 s in the movie's ms; the priming in a 48 kHz media timescale.
        let mut elst = vec![1, 0, 0, 0, 0, 0, 0, 1];
        elst.extend_from_slice(&5000u64.to_be_bytes());
        elst.extend_from_slice(&2112u64.to_be_bytes());
        elst.extend_from_slice(&[0, 1, 0, 0]);
        let edit = edit(&mut file_v(1, 1000, 48_000, &elst)).unwrap();
        assert_eq!(edit.samples(48_000), (2112, Some(240_000)));
        assert_eq!(
            edit.samples(24_000),
            (1056, Some(120_000)),
            "a decoder at half the rate"
        );
    }

    #[test]
    fn an_edit_from_the_first_sample_drops_nothing() {
        let elst = [vec![0, 0, 0, 0, 0, 0, 0, 1], entry(1000, 0)].concat();
        let edit = edit(&mut file(1000, 44_100, &elst)).unwrap();
        assert_eq!(edit.samples(44_100), (0, Some(44_100)));
    }

    #[test]
    fn a_last_box_of_size_0_runs_to_the_end_of_the_file() {
        let elst = [vec![0, 0, 0, 0, 0, 0, 0, 1], entry(1000, 1024)].concat();
        let mut f = file(1000, 44_100, &elst);
        // The moov box after the 16-byte ftyp: its size 0 means "to the end".
        f.seek(SeekFrom::Start(16)).unwrap();
        f.write_all(&[0, 0, 0, 0]).unwrap();
        assert_eq!(edit(&mut f).unwrap().samples(44_100), (1024, Some(44_100)));
    }

    #[test]
    fn a_damaged_box_size_gives_no_edit() {
        let elst = [vec![0, 0, 0, 0, 0, 0, 0, 1], entry(1000, 1024)].concat();
        let len = file(1000, 44_100, &elst).metadata().unwrap().len() as u32;
        // The moov box (at 16) claims a size shorter than its own header, the whole file's length (16 bytes past the
        // end), or far longer than the file.
        for size in [4u32, len, 1 << 20] {
            let mut f = file(1000, 44_100, &elst);
            f.seek(SeekFrom::Start(16)).unwrap();
            f.write_all(&size.to_be_bytes()).unwrap();
            assert_eq!(edit(&mut f), None, "moov size {size}");
        }
    }

    #[test]
    fn the_search_stays_inside_the_first_track() {
        // The first track has no edit list; an `edts` right after it, outside any track, isn't its.
        let elst = [vec![0, 0, 0, 0, 0, 0, 0, 1], entry(1000, 1024)].concat();
        let first = mp4_box(b"trak", &mp4_box(b"mdia", &header(b"mdhd", 0, 44_100)));
        let stray = mp4_box(b"edts", &mp4_box(b"elst", &elst));
        let moov = mp4_box(b"moov", &[header(b"mvhd", 0, 1000), first, stray].concat());
        let mut f = tempfile();
        f.write_all(&[mp4_box(b"ftyp", b"M4A \0\0\0\0"), moov].concat())
            .unwrap();
        assert_eq!(edit(&mut f), None);
    }

    #[test]
    fn a_64_bit_size_that_would_wrap_gives_no_edit() {
        // ftyp at 0 (16 bytes), then a box with a 64-bit size of 2^64 − 16: at + size wraps to exactly 0.
        let mut bytes = mp4_box(b"ftyp", b"M4A \0\0\0\0");
        bytes.extend_from_slice(&1u32.to_be_bytes());
        bytes.extend_from_slice(b"free");
        bytes.extend_from_slice(&(u64::MAX - 15).to_be_bytes());
        let mut f = tempfile();
        f.write_all(&bytes).unwrap();
        assert_eq!(edit(&mut f), None);
    }

    #[test]
    fn no_edit_list_drops_nothing() {
        assert_eq!(edit(&mut tempfile()), None);
    }
}
