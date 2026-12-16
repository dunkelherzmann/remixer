//! FLAC: whole frames, from the frame boundary nearest each point. Each frame's header is renumbered from 0 (its
//! CRCs recomputed) and STREAMINFO states the new length; the audio inside the frames is the source's.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};

use super::crc::{flac16, flac16_step, flac8};
use super::{bad, id3v2_len, read_at, read_up_to, CutError, Piece, Window};

/// Whether the file starts with an ID3v2 tag followed by a FLAC stream (some taggers put one there).
pub fn after_id3(file: &mut File) -> std::io::Result<bool> {
    let mut head = [0u8; 10];
    file.seek(SeekFrom::Start(0))?;
    let n = read_up_to(file, &mut head)?;
    let skip = id3v2_len(&head[..n]);
    if skip == 0 {
        return Ok(false);
    }
    let mut magic = [0u8; 4];
    file.seek(SeekFrom::Start(skip))?;
    Ok(read_up_to(file, &mut magic)? == 4 && &magic == b"fLaC")
}

#[derive(Clone, Copy)]
struct Frame {
    at: u64,
    len: u32,
    /// The first sample, counted from the stream's start.
    first: u64,
    samples: u32,
}

pub struct Index {
    streaminfo: [u8; 34],
    frames: Vec<Frame>,
    pub rate: u32,
}

/// What a frame header says, and where its number is coded.
struct Header {
    variable: bool,
    number: u64,
    samples: u32,
    /// Bytes from the frame start to the coded number, and the coded number's length.
    number_at: usize,
    number_len: usize,
    /// The header's length, its CRC-8 included.
    len: usize,
}

/// Reads a frame header at the start of `b`, checking its CRC-8 (`None`: not a frame header).
fn header(b: &[u8]) -> Option<Header> {
    if b.len() < 6 || b[0] != 0xff || b[1] & 0xfe != 0xf8 {
        return None;
    }
    let variable = b[1] & 1 == 1;
    let bs_code = b[2] >> 4;
    let sr_code = b[2] & 0x0f;
    if bs_code == 0 || sr_code == 0x0f || b[3] >> 4 >= 11 || b[3] & 1 != 0 || (b[3] >> 1) & 7 == 3 {
        return None;
    }
    let (number, number_len) = utf8_number(&b[4..])?;
    let mut at = 4 + number_len;
    let samples = match bs_code {
        1 => 192,
        2..=5 => 576 << (bs_code - 2),
        6 => {
            at += 1;
            *b.get(at - 1)? as u32 + 1
        }
        7 => {
            at += 2;
            u16::from_be_bytes([*b.get(at - 2)?, *b.get(at - 1)?]) as u32 + 1
        }
        _ => 256 << (bs_code - 8),
    };
    at += match sr_code {
        12 => 1,
        13 | 14 => 2,
        _ => 0,
    };
    if flac8(b.get(..at)?) != *b.get(at)? {
        return None;
    }
    Some(Header {
        variable,
        number,
        samples,
        number_at: 4,
        number_len,
        len: at + 1,
    })
}

/// FLAC's UTF-8-like number coding (up to 36 bits in 7 bytes).
fn utf8_number(b: &[u8]) -> Option<(u64, usize)> {
    let first = *b.first()?;
    let extra = match first.leading_ones() {
        0 => return Some((first as u64, 1)),
        n @ 2..=7 => n as usize - 1,
        _ => return None,
    };
    let mut v = (first as u64) & (0x7f >> (extra + 1));
    for i in 1..=extra {
        let c = *b.get(i)?;
        if c & 0xc0 != 0x80 {
            return None;
        }
        v = (v << 6) | (c & 0x3f) as u64;
    }
    Some((v, extra + 1))
}

fn encode_number(v: u64) -> Vec<u8> {
    if v < 0x80 {
        return vec![v as u8];
    }
    let mut extra = 1;
    while v >> (6 * extra + (6 - extra)) != 0 {
        extra += 1;
    }
    let mut out = vec![0u8; extra + 1];
    for i in (1..=extra).rev() {
        out[i] = 0x80 | ((v >> (6 * (extra - i))) & 0x3f) as u8;
    }
    let lead = !(0xffu8 >> (extra + 1));
    out[0] = lead | (v >> (6 * extra)) as u8;
    out
}

impl Index {
    pub fn read(file: &mut File) -> Result<Index, CutError> {
        let mut head = [0u8; 10];
        file.seek(SeekFrom::Start(0))?;
        let n = read_up_to(file, &mut head)?;
        let mut at = id3v2_len(&head[..n]) + 4;
        let mut streaminfo = None;
        loop {
            let b = read_at(file, at, 4)?;
            let len = u32::from_be_bytes([0, b[1], b[2], b[3]]) as u64;
            if b[0] & 0x7f == 0 && len == 34 {
                streaminfo = Some(read_at(file, at + 4, 34)?);
            }
            at += 4 + len;
            if b[0] & 0x80 != 0 {
                break;
            }
        }
        let streaminfo: [u8; 34] = streaminfo
            .ok_or_else(|| bad("the FLAC file has no STREAMINFO"))?
            .try_into()
            .unwrap();
        let rate = (u32::from_be_bytes(streaminfo[10..14].try_into().unwrap())) >> 12;
        let frames = scan(file, at)?;
        if frames.is_empty() || rate == 0 {
            return Err(bad("the FLAC file holds no frames"));
        }
        // STREAMINFO's count (0: unknown) shows a file damaged in its middle, whose later frames weren't found.
        let stated = u64::from_be_bytes(streaminfo[10..18].try_into().unwrap()) & 0xf_ffff_ffff;
        let found: u64 = frames.iter().map(|f| f.samples as u64).sum();
        if found < stated {
            return Err(bad("the FLAC file is damaged or cut short"));
        }
        Ok(Index {
            streaminfo,
            frames,
            rate,
        })
    }

    pub fn samples(&self) -> u64 {
        let last = self.frames.last().unwrap();
        last.first + last.samples as u64 - self.frames[0].first
    }

    /// The frame starting nearest to `sample` (counted from the first frame), or one past the last for the end.
    fn nearest(&self, sample: u64) -> usize {
        let base = self.frames[0].first;
        let i = self
            .frames
            .partition_point(|f| f.first - base <= sample)
            .max(1)
            - 1;
        let f = self.frames[i];
        let into = sample - (f.first - base);
        if into * 2 >= f.samples as u64 {
            i + 1
        } else {
            i
        }
    }

    pub fn cut(
        &self,
        file: &mut File,
        start: u64,
        end: u64,
        out: &mut dyn Write,
    ) -> Result<Piece, CutError> {
        let base = self.frames[0].first;
        let first = self.nearest(start).min(self.frames.len() - 1);
        let last = self.nearest(end).max(first + 1);
        let frames = &self.frames[first..last];
        let total: u64 = frames.iter().map(|f| f.samples as u64).sum();
        let mut info = self.streaminfo;
        let (min_len, max_len) = frames
            .iter()
            .fold((u32::MAX, 0), |(lo, hi), f| (lo.min(f.len), hi.max(f.len)));
        info[4..7].copy_from_slice(&min_len.to_be_bytes()[1..]);
        info[7..10].copy_from_slice(&max_len.to_be_bytes()[1..]);
        // The 36-bit sample count shares a byte with the bits per sample.
        info[13] = (info[13] & 0xf0) | ((total >> 32) & 0x0f) as u8;
        info[14..18].copy_from_slice(&(total as u32).to_be_bytes());
        // The MD5 of the source's audio isn't this part's: 0 says unknown.
        info[18..34].fill(0);
        out.write_all(b"fLaC")?;
        out.write_all(&[0x80, 0, 0, 34])?;
        out.write_all(&info)?;
        let mut buf = Vec::new();
        for (i, f) in frames.iter().enumerate() {
            buf.resize(f.len as usize, 0);
            file.seek(SeekFrom::Start(f.at))?;
            file.read_exact(&mut buf)?;
            let h = header(&buf).ok_or_else(|| bad("a FLAC frame changed while cutting"))?;
            let number = if h.variable {
                f.first - frames[0].first
            } else {
                i as u64
            };
            let mut frame = Vec::with_capacity(buf.len() + 8);
            frame.extend_from_slice(&buf[..h.number_at]);
            frame.extend_from_slice(&encode_number(number));
            frame.extend_from_slice(&buf[h.number_at + h.number_len..h.len - 1]);
            frame.push(flac8(&frame));
            frame.extend_from_slice(&buf[h.len..buf.len() - 2]);
            frame.extend_from_slice(&flac16(&frame).to_be_bytes());
            out.write_all(&frame)?;
        }
        Ok(Piece {
            start: frames[0].first - base,
            end: frames[0].first - base + total,
            rate: self.rate,
        })
    }
}

/// The longest frame looked for: FLAC's limit is 16 MiB, real encoders stay far below 1 MiB.
const MAX_FRAME: usize = 16 << 20;

/// Where the frame at the start of `rest` ends, at least `least` bytes in: where its CRC-16 checks to 0 and the file
/// ends or a tag starts. In a long tail other places check to 0 by chance, so without such a mark the last one counts.
fn last_end(rest: &[u8], least: usize) -> Option<usize> {
    let mut crc = 0u16;
    let mut end = None;
    for (i, &b) in rest.iter().enumerate() {
        let before = crc;
        crc = flac16_step(crc, b);
        // After a true end, zero bytes go on checking to 0: the first counts.
        if crc != 0 || i + 1 < least || (before == 0 && i + 1 > least) {
            continue;
        }
        let tail = &rest[i + 1..];
        end = Some(i + 1);
        if [&b"TAG"[..], b"APETAGEX", b"ID3"]
            .iter()
            .any(|t| tail.starts_with(t))
            || tail.iter().all(|&b| b == 0)
        {
            break;
        }
    }
    end
}

/// Finds every frame from `at` to the file's end. A frame ends where the next valid header with the next number
/// starts (a header's CRC-8 alone lets a stray sync through now and then; the number rules it out).
fn scan(file: &mut File, at: u64) -> Result<Vec<Frame>, CutError> {
    let mut w = Window::new(file, at)?;
    let mut cur = header(w.at(at, 64)?)
        .ok_or_else(|| bad("the FLAC file's first frame header is damaged"))?;
    let variable = cur.variable;
    // A fixed-blocksize stream numbers frames; every frame but the last holds the first frame's size.
    let size = cur.samples as u64;
    let mut frames = Vec::new();
    let mut pos = at;
    loop {
        let first = if variable {
            cur.number
        } else {
            cur.number * size
        };
        let expect = if variable {
            first + cur.samples as u64
        } else {
            cur.number + 1
        };
        let mut next = pos + cur.len as u64 + 2;
        let found = loop {
            let ahead = w.at(next, 64)?;
            if ahead.len() < 6 {
                break None;
            }
            if next - pos > MAX_FRAME as u64 {
                return Err(bad("a FLAC frame runs past FLAC's 16 MiB limit"));
            }
            match ahead.iter().position(|&b| b == 0xff) {
                None => next += ahead.len() as u64,
                Some(k) => {
                    next += k as u64;
                    let here = w.at(next, 64)?;
                    if let Some(h) = header(here) {
                        if h.variable == variable && h.number == expect {
                            break Some(h);
                        }
                    }
                    next += 1;
                }
            }
        };
        let end = match found {
            Some(_) => next,
            // The last frame ends where its CRC-16 does: a frame with its CRC appended checks to 0. Whatever follows
            // (an ID3v1 tag, junk) is left out.
            None => {
                let rest = w.at(pos, MAX_FRAME)?;
                let end = last_end(rest, cur.len + 2);
                pos + end.ok_or_else(|| bad("the FLAC file's last frame is damaged"))? as u64
            }
        };
        frames.push(Frame {
            at: pos,
            len: (end - pos) as u32,
            first,
            samples: cur.samples,
        });
        match found {
            Some(h) => {
                pos = next;
                cur = h;
            }
            None => break,
        }
    }
    Ok(frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_code_and_decode_alike() {
        for v in [
            0u64,
            1,
            0x7f,
            0x80,
            0x7ff,
            0x800,
            0xffff,
            0x10000,
            0x1f_ffff,
            0x3ff_ffff,
            0xf_ffff_ffff,
        ] {
            let coded = encode_number(v);
            assert_eq!(utf8_number(&coded), Some((v, coded.len())), "{v:#x}");
        }
        assert_eq!(encode_number(0x80), vec![0xc2, 0x80]);
    }
}
