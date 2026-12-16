//! M4A (AAC): whole AAC packets copied as they are, from the packet before the first sample's (an AAC packet's first
//! half overlaps the one before), under a new sample table and an edit list that says which samples play.
//!
//! The file is the source's `ftyp`, a `moov` with the first sound track alone (its `stsd` codec setup copied, its
//! sample table rebuilt with every packet in one chunk) and one `mdat`. Tags are R13's to write.

use std::fs::File;
use std::io::{Seek, SeekFrom, Write};

use super::{bad, copy_range, read_at, CutError, Piece};

#[derive(Clone, Copy)]
struct Sample {
    at: u64,
    size: u32,
    /// When the sample starts, in the track's timescale, from the track's start.
    start: u64,
    duration: u32,
}

pub struct Index {
    ftyp: Vec<u8>,
    mvhd: Vec<u8>,
    tkhd: Vec<u8>,
    mdhd: Vec<u8>,
    hdlr: Vec<u8>,
    /// `minf`'s boxes but its sample table (`smhd`, `dinf`), whole.
    minf_rest: Vec<u8>,
    stsd: Vec<u8>,
    samples: Vec<Sample>,
    media_scale: u32,
    /// Where the music starts (the encoder's priming), and how long it plays (`None`: to the end), in the track's
    /// timescale.
    prime: u64,
    play: Option<u64>,
}

/// A box: its type, where its body starts and where it ends.
#[derive(Clone, Copy)]
struct Bx {
    kind: [u8; 4],
    at: u64,
    body: u64,
    end: u64,
}

fn children(file: &mut File, from: u64, to: u64) -> Result<Vec<Bx>, CutError> {
    let mut out = Vec::new();
    let mut at = from;
    while at + 8 <= to {
        let h = read_at(file, at, 8)?;
        let size = u32::from_be_bytes(h[..4].try_into().unwrap()) as u64;
        let kind: [u8; 4] = h[4..8].try_into().unwrap();
        let (body, end) = match size {
            0 => (at + 8, to),
            1 => {
                let big = read_at(file, at + 8, 8)?;
                let size = u64::from_be_bytes(big.try_into().unwrap());
                (at + 16, at.saturating_add(size))
            }
            s => (at + 8, at + s),
        };
        if end > to || end < body {
            return Err(bad("an MP4 box runs past its parent"));
        }
        out.push(Bx {
            kind,
            at,
            body,
            end,
        });
        at = end;
    }
    Ok(out)
}

fn find(boxes: &[Bx], kind: &[u8; 4]) -> Result<Bx, CutError> {
    boxes
        .iter()
        .find(|b| &b.kind == kind)
        .copied()
        .ok_or_else(|| {
            bad(format!(
                "the M4A file has no {} box",
                String::from_utf8_lossy(kind)
            ))
        })
}

fn body(file: &mut File, b: Bx) -> Result<Vec<u8>, CutError> {
    Ok(read_at(file, b.body, (b.end - b.body) as usize)?)
}

fn whole(file: &mut File, b: Bx) -> Result<Vec<u8>, CutError> {
    Ok(read_at(file, b.at, (b.end - b.at) as usize)?)
}

fn be32(b: &[u8], at: usize) -> Result<u32, CutError> {
    b.get(at..at + 4)
        .map(|s| u32::from_be_bytes(s.try_into().unwrap()))
        .ok_or_else(|| bad("an MP4 table is cut short"))
}

fn be64(b: &[u8], at: usize) -> Result<u64, CutError> {
    b.get(at..at + 8)
        .map(|s| u64::from_be_bytes(s.try_into().unwrap()))
        .ok_or_else(|| bad("an MP4 table is cut short"))
}

/// The timescale in an `mvhd` or `mdhd` body.
fn timescale(b: &[u8]) -> Result<u32, CutError> {
    be32(b, if b.first() == Some(&1) { 20 } else { 12 })
}

/// The bytes an `mvhd`, `mdhd` or (`track`) `tkhd` body needs for its fields up to the duration.
fn holds_duration(b: &[u8], track: bool) -> Result<(), CutError> {
    let need = match (b.first() == Some(&1), track) {
        (false, false) => 20,
        (true, false) => 32,
        (false, true) => 24,
        (true, true) => 36,
    };
    if b.len() < need {
        return Err(bad("an MP4 header box is cut short"));
    }
    Ok(())
}

/// Sets the duration in an `mvhd` or `mdhd` body (`tkhd`: `track` true) that [`holds_duration`].
fn set_duration(b: &mut [u8], track: bool, duration: u64) {
    let v1 = b[0] == 1;
    let at = match (v1, track) {
        (false, false) => 16,
        (true, false) => 24,
        (false, true) => 20,
        (true, true) => 28,
    };
    if v1 {
        b[at..at + 8].copy_from_slice(&duration.to_be_bytes());
    } else {
        b[at..at + 4].copy_from_slice(&(duration.min(u32::MAX as u64) as u32).to_be_bytes());
    }
}

fn bx(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + 8);
    out.extend_from_slice(&(body.len() as u32 + 8).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    out
}

impl Index {
    pub fn read(file: &mut File) -> Result<Index, CutError> {
        let len = file.seek(SeekFrom::End(0))?;
        let top = children(file, 0, len)?;
        let ftyp = whole(file, find(&top, b"ftyp")?)?;
        let moov = find(&top, b"moov")?;
        let in_moov = children(file, moov.body, moov.end)?;
        let mvhd = body(file, find(&in_moov, b"mvhd")?)?;
        let mut sound = None;
        for trak in in_moov.iter().filter(|b| &b.kind == b"trak") {
            let in_trak = children(file, trak.body, trak.end)?;
            let mdia = find(&in_trak, b"mdia")?;
            let in_mdia = children(file, mdia.body, mdia.end)?;
            let hdlr = find(&in_mdia, b"hdlr")?;
            if read_at(file, hdlr.body + 8, 4)? == b"soun" {
                sound = Some((in_trak, in_mdia));
                break;
            }
        }
        let (in_trak, in_mdia) = sound.ok_or_else(|| bad("the M4A file has no sound track"))?;
        let tkhd = body(file, find(&in_trak, b"tkhd")?)?;
        let mdhd = body(file, find(&in_mdia, b"mdhd")?)?;
        holds_duration(&mvhd, false)?;
        holds_duration(&tkhd, true)?;
        holds_duration(&mdhd, false)?;
        let hdlr = whole(file, find(&in_mdia, b"hdlr")?)?;
        let minf = find(&in_mdia, b"minf")?;
        let in_minf = children(file, minf.body, minf.end)?;
        let mut minf_rest = Vec::new();
        for b in in_minf.iter().filter(|b| &b.kind != b"stbl") {
            minf_rest.extend(whole(file, *b)?);
        }
        let stbl = find(&in_minf, b"stbl")?;
        let in_stbl = children(file, stbl.body, stbl.end)?;
        let stsd = whole(file, find(&in_stbl, b"stsd")?)?;
        let stts = body(file, find(&in_stbl, b"stts")?)?;
        let stsc = body(file, find(&in_stbl, b"stsc")?)?;
        let stsz = body(file, find(&in_stbl, b"stsz")?)?;
        let chunks = match find(&in_stbl, b"stco") {
            Ok(b) => {
                let t = body(file, b)?;
                (0..be32(&t, 4)? as usize)
                    .map(|i| be32(&t, 8 + 4 * i).map(u64::from))
                    .collect::<Result<Vec<_>, _>>()?
            }
            Err(_) => {
                let t = body(file, find(&in_stbl, b"co64")?)?;
                (0..be32(&t, 4)? as usize)
                    .map(|i| be64(&t, 8 + 8 * i))
                    .collect::<Result<Vec<_>, _>>()?
            }
        };
        let samples = sample_table(&stts, &stsc, &stsz, &chunks)?;
        if samples.is_empty() {
            return Err(bad(
                "the M4A file's sound track has no samples (a fragmented MP4?)",
            ));
        }
        let media_scale = timescale(&mdhd)?;
        let movie_scale = timescale(&mvhd)?;
        if media_scale == 0 || movie_scale == 0 {
            return Err(bad("the M4A file states no timescale"));
        }
        let (prime, play) = match find(&in_trak, b"edts") {
            Ok(edts) => {
                let in_edts = children(file, edts.body, edts.end)?;
                match find(&in_edts, b"elst") {
                    Ok(elst) => edit(&body(file, elst)?, media_scale, movie_scale)?,
                    Err(_) => (0, None),
                }
            }
            Err(_) => (0, None),
        };
        Ok(Index {
            ftyp,
            mvhd,
            tkhd,
            mdhd,
            hdlr,
            minf_rest,
            stsd,
            samples,
            media_scale,
            prime,
            play,
        })
    }

    pub fn rate(&self) -> u32 {
        self.media_scale
    }

    pub fn samples(&self) -> u64 {
        let last = self.samples.last().unwrap();
        let all = (last.start + last.duration as u64).saturating_sub(self.prime);
        self.play.map_or(all, |p| p.min(all))
    }

    pub fn cut(
        &self,
        file: &mut File,
        start: u64,
        end: u64,
        out: &mut dyn Write,
    ) -> Result<Piece, CutError> {
        let r = start + self.prime;
        let re = end + self.prime;
        let s = &self.samples;
        let f0 = s.partition_point(|x| x.start <= r).max(1) - 1;
        let fl = (s.partition_point(|x| x.start < re).max(1) - 1).max(f0);
        let g = f0.saturating_sub(1);
        let part = &s[g..=fl];
        let media_time = r - s[g].start;
        let media_duration: u64 = part.iter().map(|x| x.duration as u64).sum();
        // The movie's clock is set to the track's, so the edit list states its length in samples, not milliseconds.
        let movie_duration = end - start;
        let edit_duration = u32::try_from(movie_duration)
            .map_err(|_| bad("the part is too long for this M4A writer (its edit list)"))?;

        let moov = |chunk_at: u32| -> Result<Vec<u8>, CutError> {
            let mut mvhd = self.mvhd.clone();
            set_duration(&mut mvhd, false, movie_duration);
            let scale_at = if mvhd.first() == Some(&1) { 20 } else { 12 };
            mvhd[scale_at..scale_at + 4].copy_from_slice(&self.media_scale.to_be_bytes());
            let mut tkhd = self.tkhd.clone();
            set_duration(&mut tkhd, true, movie_duration);
            let mut mdhd = self.mdhd.clone();
            set_duration(&mut mdhd, false, media_duration);
            let mut elst = vec![0u8; 4];
            elst.extend_from_slice(&1u32.to_be_bytes());
            elst.extend_from_slice(&edit_duration.to_be_bytes());
            let media_time = i32::try_from(media_time)
                .map_err(|_| bad("the M4A part's start doesn't fit its edit list"))?;
            elst.extend_from_slice(&media_time.to_be_bytes());
            elst.extend_from_slice(&0x0001_0000u32.to_be_bytes());

            let mut stts = vec![0u8; 8];
            let mut runs = 0u32;
            let mut i = 0;
            while i < part.len() {
                let d = part[i].duration;
                let n = part[i..].iter().take_while(|x| x.duration == d).count();
                stts.extend_from_slice(&(n as u32).to_be_bytes());
                stts.extend_from_slice(&d.to_be_bytes());
                runs += 1;
                i += n;
            }
            stts[4..8].copy_from_slice(&runs.to_be_bytes());
            let mut stsc = vec![0u8; 4];
            for v in [1u32, 1, part.len() as u32, 1] {
                stsc.extend_from_slice(&v.to_be_bytes());
            }
            let mut stsz = vec![0u8; 8];
            stsz.extend_from_slice(&(part.len() as u32).to_be_bytes());
            for x in part {
                stsz.extend_from_slice(&x.size.to_be_bytes());
            }
            let mut stco = vec![0u8; 4];
            stco.extend_from_slice(&1u32.to_be_bytes());
            stco.extend_from_slice(&chunk_at.to_be_bytes());
            // Every packet needs the one before it decoded first ("roll" -1). Apple's decoder follows the edit list
            // only in a file that says so; without it it drops its own default of 2112 samples.
            let mut sgpd = vec![1u8, 0, 0, 0];
            sgpd.extend_from_slice(b"roll");
            sgpd.extend_from_slice(&2u32.to_be_bytes());
            sgpd.extend_from_slice(&1u32.to_be_bytes());
            sgpd.extend_from_slice(&(-1i16).to_be_bytes());
            let mut sbgp = vec![0u8; 4];
            sbgp.extend_from_slice(b"roll");
            for v in [1u32, part.len() as u32, 1] {
                sbgp.extend_from_slice(&v.to_be_bytes());
            }

            let stbl = [
                self.stsd.clone(),
                bx(b"stts", &stts),
                bx(b"stsc", &stsc),
                bx(b"stsz", &stsz),
                bx(b"stco", &stco),
                bx(b"sgpd", &sgpd),
                bx(b"sbgp", &sbgp),
            ]
            .concat();
            let minf = [self.minf_rest.clone(), bx(b"stbl", &stbl)].concat();
            let mdia = [bx(b"mdhd", &mdhd), self.hdlr.clone(), bx(b"minf", &minf)].concat();
            let trak = [
                bx(b"tkhd", &tkhd),
                bx(b"edts", &bx(b"elst", &elst)),
                bx(b"mdia", &mdia),
            ]
            .concat();
            Ok(bx(
                b"moov",
                &[bx(b"mvhd", &mvhd), bx(b"trak", &trak)].concat(),
            ))
        };
        let moov_len = moov(0)?.len();
        let data: u64 = part.iter().map(|x| x.size as u64).sum();
        let chunk_at = self.ftyp.len() as u64 + moov_len as u64 + 8;
        if chunk_at + data > u32::MAX as u64 {
            return Err(bad("the part is too long for this M4A writer (4 GB)"));
        }
        out.write_all(&self.ftyp)?;
        out.write_all(&moov(chunk_at as u32)?)?;
        out.write_all(&((data + 8) as u32).to_be_bytes())?;
        out.write_all(b"mdat")?;
        let mut run: Option<(u64, u64)> = None;
        for x in part {
            run = match run {
                Some((at, len)) if at.checked_add(len) == Some(x.at) => {
                    Some((at, len + x.size as u64))
                }
                Some((at, len)) => {
                    copy_range(file, at, len, out)?;
                    Some((x.at, x.size as u64))
                }
                None => Some((x.at, x.size as u64)),
            };
        }
        if let Some((at, len)) = run {
            copy_range(file, at, len, out)?;
        }
        Ok(Piece {
            start,
            end,
            rate: self.media_scale,
        })
    }
}

/// More AAC packets than 100 hours hold at 44.1 kHz: a table stating more is damaged.
const MAX_SAMPLES: usize = 1 << 24;

/// Every sample's place, size and time from the sample table.
fn sample_table(
    stts: &[u8],
    stsc: &[u8],
    stsz: &[u8],
    chunks: &[u64],
) -> Result<Vec<Sample>, CutError> {
    let fixed = be32(stsz, 4)?;
    let count = be32(stsz, 8)? as usize;
    if count > MAX_SAMPLES {
        return Err(bad("the M4A file states more packets than it can hold"));
    }
    let size = |i: usize| -> Result<u32, CutError> {
        if fixed != 0 {
            Ok(fixed)
        } else {
            be32(stsz, 12 + 4 * i)
        }
    };
    let mut durations = Vec::new();
    for e in 0..be32(stts, 4)? as usize {
        let n = be32(stts, 8 + 8 * e)?;
        let d = be32(stts, 12 + 8 * e)?;
        durations.extend(std::iter::repeat_n(
            d,
            (n as usize).min(count - durations.len()),
        ));
    }
    let runs: Vec<(u32, u32)> = (0..be32(stsc, 4)? as usize)
        .map(|e| Ok((be32(stsc, 8 + 12 * e)?, be32(stsc, 12 + 12 * e)?)))
        .collect::<Result<_, CutError>>()?;
    let mut samples = Vec::new();
    let mut start = 0u64;
    let mut run = 0;
    'chunks: for (c, &chunk_at) in chunks.iter().enumerate() {
        while run + 1 < runs.len() && runs[run + 1].0 as usize <= c + 1 {
            run += 1;
        }
        let per = runs.get(run).map_or(0, |r| r.1);
        let mut at = chunk_at;
        for _ in 0..per {
            let i = samples.len();
            if i == count {
                break 'chunks;
            }
            let size = size(i)?;
            let duration = *durations
                .get(i)
                .ok_or_else(|| bad("the M4A file's sample times are cut short"))?;
            samples.push(Sample {
                at,
                size,
                start,
                duration,
            });
            at = at.saturating_add(size as u64);
            start += duration as u64;
        }
    }
    Ok(samples)
}

/// The first edit that plays media: where it starts in the track and how long it plays, in the track's timescale.
fn edit(elst: &[u8], media_scale: u32, movie_scale: u32) -> Result<(u64, Option<u64>), CutError> {
    let v1 = elst.first() == Some(&1);
    let entry = if v1 { 20 } else { 12 };
    for e in 0..be32(elst, 4)? as usize {
        let at = 8 + entry * e;
        let (duration, time) = if v1 {
            (be64(elst, at)?, be64(elst, at + 8)? as i64)
        } else {
            (be32(elst, at)? as u64, be32(elst, at + 4)? as i32 as i64)
        };
        if time < 0 {
            continue; // an empty edit: a delay before the track
        }
        let play = (duration > 0).then(|| {
            ((duration as u128 * media_scale as u128 + movie_scale as u128 / 2)
                / movie_scale as u128) as u64
        });
        return Ok((time as u64, play));
    }
    Ok((0, None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(words: &[u32]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_be_bytes()).collect()
    }

    #[test]
    fn a_table_stating_billions_of_packets_is_refused_or_cut_to_what_is_there() {
        let stsc = table(&[0, 1, 1, u32::MAX, 1]);
        let stts = table(&[0, 1, u32::MAX, 1024]);
        let huge = table(&[0, 7, u32::MAX]);
        assert!(sample_table(&stts, &stsc, &huge, &[0]).is_err());
        let three = table(&[0, 7, 3]);
        let samples = sample_table(&stts, &stsc, &three, &[u64::MAX - 5]).unwrap();
        assert_eq!(samples.len(), 3);
        assert_eq!(samples[2].start, 2048);
    }
}
