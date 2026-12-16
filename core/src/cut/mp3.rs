//! MP3: whole frames copied as they are, under a new Xing/LAME frame whose encoder delay and padding say which
//! samples play, so a gapless decoder plays exactly the part asked for.
//!
//! A Layer III frame can't be decoded on its own: its main data may start up to 511 bytes back, in earlier frames
//! (the bit reservoir), and its first half overlaps the frame before (the MDCT). So a cut starts a frame or two
//! before the one that holds the first sample, with enough frames before that to hold its reservoir; the decoder's
//! output of those lead-in frames falls inside the encoder delay and is dropped. At low bitrates the reservoir spans
//! more frames than the delay field can skip; then one silent frame of our own carries its bytes instead.

use std::fs::File;
use std::io::Write;

use super::crc::lame16;
use super::{bad, copy_range, id3v2_len, read_at, read_up_to, CutError, Piece, Window};

/// Samples every MP3 decoder outputs before the first encoded one (LAME's and ffmpeg's figure).
const DECODER_DELAY: u64 = 529;
/// The LAME tag holds the delay and the padding in 12 bits each.
const MAX_DELAY: u64 = 4095;
/// The Xing tag's size with every field (frames, bytes, TOC, quality), and the LAME extension after it.
const XING_LEN: usize = 120;
const LAME_LEN: usize = 36;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Hdr {
    mpeg1: bool,
    rate: u32,
    len: u32,
    spf: u32,
    side: u32,
    crc: bool,
    bitrate: u8,
}

impl Hdr {
    fn parse(h: &[u8]) -> Option<Hdr> {
        if h.len() < 4 || h[0] != 0xff || h[1] & 0xe0 != 0xe0 {
            return None;
        }
        let version = (h[1] >> 3) & 3;
        let layer = (h[1] >> 1) & 3;
        let bitrate = h[2] >> 4;
        let rate_index = (h[2] >> 2) & 3;
        if version == 1 || layer != 1 || bitrate == 0 || bitrate == 15 || rate_index == 3 {
            return None;
        }
        let mpeg1 = version == 3;
        let base = [44_100, 48_000, 32_000][rate_index as usize];
        let rate = match version {
            3 => base,
            2 => base / 2,
            _ => base / 4,
        };
        let kbps = if mpeg1 {
            [
                0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
            ][bitrate as usize]
        } else {
            [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160][bitrate as usize]
        };
        let padding = ((h[2] >> 1) & 1) as u32;
        let mono = h[3] >> 6 == 3;
        let len = if mpeg1 { 144_000 } else { 72_000 } * kbps / rate + padding;
        Some(Hdr {
            mpeg1,
            rate,
            len,
            spf: if mpeg1 { 1152 } else { 576 },
            side: match (mpeg1, mono) {
                (true, true) => 17,
                (true, false) => 32,
                (false, true) => 9,
                (false, false) => 17,
            },
            crc: h[1] & 1 == 0,
            bitrate,
        })
    }

    /// Whether `other` belongs to the same stream (frames differ only in bitrate and padding).
    fn same_stream(&self, other: &Hdr) -> bool {
        self.mpeg1 == other.mpeg1 && self.rate == other.rate && self.side == other.side
    }

    /// Where the side information starts.
    fn side_at(&self) -> usize {
        4 + if self.crc { 2 } else { 0 }
    }

    fn main_len(&self) -> u32 {
        self.len.saturating_sub(self.side_at() as u32 + self.side)
    }
}

#[derive(Clone, Copy)]
struct Frame {
    at: u64,
    len: u32,
    bitrate: u8,
    /// How far back this frame's main data starts, in bytes of earlier frames' main data.
    main_begin: u16,
    main_len: u16,
}

pub struct Index {
    frames: Vec<Frame>,
    /// The first audio frame's header, the model for the new Xing frame.
    head: [u8; 4],
    spf: u64,
    pub rate: u32,
    /// Where the music's first sample is in the decoder's output: the encoder delay plus the decoder's, when the
    /// source's LAME tag states it; 0 without one (then every decoded sample counts, as ffmpeg plays such a file).
    offset: u64,
    music: u64,
    /// The source's LAME tag, kept for its encoder fields.
    lame: Option<[u8; LAME_LEN]>,
}

impl Index {
    pub fn read(file: &mut File) -> Result<Index, CutError> {
        let mut head = [0u8; 10];
        let n = read_up_to(&mut *file, &mut head)?;
        let start = id3v2_len(&head[..n]);
        let mut w = Window::new(file, start)?;
        let (mut pos, first) =
            sync(&mut w, start, None)?.ok_or_else(|| bad("no MP3 frames found"))?;
        let b = w.at(pos, first.len as usize)?.to_vec();
        let head: [u8; 4] = b[..4].try_into().unwrap();
        let x = first.side_at() + first.side as usize;
        let mut lame = None;
        let mut delay_padding = None;
        let tagged = matches!(b.get(x..x + 4), Some(b"Xing") | Some(b"Info"))
            || b.get(36..40) == Some(b"VBRI");
        if b.get(x..x + 4)
            .is_some_and(|t| t == b"Xing" || t == b"Info")
        {
            let flags = b.get(x + 7).map_or(0, |&f| f as u32);
            let mut p = x + 8;
            for (bit, size) in [(1, 4), (2, 4), (4, 100), (8, 4)] {
                if flags & bit != 0 {
                    p += size;
                }
            }
            if let Some(ext) = b.get(p..p + LAME_LEN) {
                // ffmpeg reads the delay from these encoders' tags.
                if [&b"LAME"[..], b"Lavf", b"Lavc"].contains(&&ext[..4]) {
                    let ext: [u8; LAME_LEN] = ext.try_into().unwrap();
                    let delay = ((ext[21] as u64) << 4) | (ext[22] as u64 >> 4);
                    let padding = (((ext[22] & 0x0f) as u64) << 8) | ext[23] as u64;
                    delay_padding = Some((delay, padding));
                    lame = Some(ext);
                }
            }
        }
        if tagged {
            pos += first.len as u64;
        }
        let mut frames = Vec::new();
        let mut cur = Hdr::parse(w.at(pos, 4)?);
        loop {
            let Some(h) = cur.filter(|h| h.same_stream(&first)) else {
                match sync(&mut w, pos, Some(first))? {
                    Some((p, h)) => {
                        pos = p;
                        cur = Some(h);
                        continue;
                    }
                    None => break,
                }
            };
            let b = w.at(pos, h.len as usize)?;
            if b.len() < h.len as usize {
                break; // cut short at the end
            }
            let s = h.side_at();
            let main_begin = if h.mpeg1 {
                ((b[s] as u16) << 1) | (b[s + 1] as u16 >> 7)
            } else {
                b[s] as u16
            };
            frames.push(Frame {
                at: pos,
                len: h.len,
                bitrate: h.bitrate,
                main_begin,
                main_len: h.main_len() as u16,
            });
            pos += h.len as u64;
            let next = w.at(pos, 8)?;
            if next.starts_with(b"TAG") || next.starts_with(b"APETAGEX") || next.len() < 4 {
                break;
            }
            cur = Hdr::parse(next);
        }
        if frames.is_empty() {
            return Err(bad("the MP3 file holds no audio frames"));
        }
        let spf = first.spf as u64;
        let all = frames.len() as u64 * spf;
        let (offset, music) = match delay_padding {
            Some((d, p)) => (d + DECODER_DELAY, all.saturating_sub(d + p)),
            None => (0, all),
        };
        Ok(Index {
            frames,
            head,
            spf,
            rate: first.rate,
            offset,
            music,
            lame,
        })
    }

    pub fn samples(&self) -> u64 {
        self.music
    }

    pub fn cut(
        &self,
        file: &mut File,
        start: u64,
        end: u64,
        out: &mut dyn Write,
    ) -> Result<Piece, CutError> {
        let spf = self.spf;
        let last = self.frames.len() - 1;
        let r = start + self.offset;
        let re = end + self.offset;
        let f0 = ((r / spf) as usize).min(last);
        // The two granules before the first sample's go in, whole with their reservoir: the first gives the second its
        // overlap, the second fills the filterbank. That is one frame, or two at the MPEG-2 rates.
        let t = f0.saturating_sub(if spf == 1152 { 1 } else { 2 });
        let mut g = t;
        let mut held = 0u64;
        while held < self.frames[t].main_begin as u64 && g > 0 {
            g -= 1;
            held += self.frames[g].main_len as u64;
        }
        let first = Hdr::parse(&self.head).unwrap();
        let mut filler = Vec::new();
        let mut from = g;
        if r.saturating_sub(g as u64 * spf) > MAX_DELAY + DECODER_DELAY {
            // The filler stands in the place of the frame before `t` (there is one: `g` is before it).
            filler = self.filler(file, t, &first)?;
            g = t - 1;
            from = t;
        }
        let into = r - g as u64 * spf;
        let delay = into.saturating_sub(DECODER_DELAY);
        // Without a LAME tag in the source and a cut in its first frame, the delay can't go below 0: the part
        // starts that much later.
        let played_from = (g as u64 * spf + delay + DECODER_DELAY).saturating_sub(self.offset);
        let fl = (re.div_ceil(spf) as usize)
            .saturating_sub(1)
            .clamp(f0, last);
        if played_from >= end {
            return Err(bad("the MP3 part ends before its decoder's first sample"));
        }
        let frames = &self.frames[from..=fl];
        let length = end - played_from;
        let padding = (fl + 1 - g) as u64 * spf - delay - length;
        if padding > MAX_DELAY {
            return Err(bad("the MP3 part's padding doesn't fit its LAME tag"));
        }

        let info = self.info_frame(file, &filler, frames, &first, (delay, padding))?;
        out.write_all(&info)?;
        out.write_all(&filler)?;
        let mut run: Option<(u64, u64)> = None;
        for f in frames {
            run = match run {
                Some((at, len)) if at + len == f.at => Some((at, len + f.len as u64)),
                Some((at, len)) => {
                    copy_range(file, at, len, out)?;
                    Some((f.at, f.len as u64))
                }
                None => Some((f.at, f.len as u64)),
            };
        }
        if let Some((at, len)) = run {
            copy_range(file, at, len, out)?;
        }
        Ok(Piece {
            start: played_from,
            end,
            rate: self.rate,
        })
    }

    /// An empty frame of the stream's kind, at least `len` bytes long: the smallest bitrate that fits, the header's
    /// other fields kept, no CRC. Its side information is all zeros, which decodes to silence.
    fn empty_frame(&self, len: usize) -> Result<Vec<u8>, CutError> {
        let mut head = self.head;
        head[1] |= 1;
        let size = (1u8..15)
            .find_map(|bitrate| {
                head[2] = (self.head[2] & 0x0d) | (bitrate << 4);
                Hdr::parse(&head).filter(|h| h.len as usize >= len)
            })
            .ok_or_else(|| bad("no MP3 frame is large enough for the part's header"))?
            .len;
        let mut b = vec![0u8; size as usize];
        b[..4].copy_from_slice(&head);
        Ok(b)
    }

    /// A silent frame that ends with the main data frame `t` refers back to.
    fn filler(&self, file: &mut File, t: usize, first: &Hdr) -> Result<Vec<u8>, CutError> {
        let mut need = self.frames[t].main_begin as usize;
        let mut b = self.empty_frame(4 + first.side as usize + need)?;
        let mut to = b.len();
        for f in self.frames[..t].iter().rev() {
            let n = need.min(f.main_len as usize);
            if n > 0 {
                let bytes = read_at(file, f.at + f.len as u64 - n as u64, n)?;
                b[to - n..to].copy_from_slice(&bytes);
            }
            to -= n;
            need -= n;
            if need == 0 {
                break;
            }
        }
        Ok(b)
    }

    /// The Xing (or, at a constant bitrate, Info) frame with its LAME tag for `filler` (may be empty) and `frames`.
    fn info_frame(
        &self,
        file: &mut File,
        filler: &[u8],
        frames: &[Frame],
        first: &Hdr,
        (delay, padding): (u64, u64),
    ) -> Result<Vec<u8>, CutError> {
        let x = 4 + first.side as usize;
        let mut b = self.empty_frame(x + XING_LEN + LAME_LEN)?;

        let audio: u64 = frames.iter().map(|f| f.len as u64).sum();
        let total = (b.len() + filler.len()) as u64 + audio;
        let constant = filler.is_empty() && frames.iter().all(|f| f.bitrate == frames[0].bitrate);
        b[x..x + 4].copy_from_slice(if constant { b"Info" } else { b"Xing" });
        b[x + 4..x + 8].copy_from_slice(&15u32.to_be_bytes());
        let count = frames.len() + usize::from(!filler.is_empty());
        b[x + 8..x + 12].copy_from_slice(&(count as u32).to_be_bytes());
        b[x + 12..x + 16].copy_from_slice(&(total as u32).to_be_bytes());
        // The TOC: for each percent of the time, the file offset of its frame in 256ths of the file.
        let mut offsets = Vec::with_capacity(count);
        let mut at = b.len() as u64;
        if !filler.is_empty() {
            offsets.push(at);
            at += filler.len() as u64;
        }
        for f in frames {
            offsets.push(at);
            at += f.len as u64;
        }
        for i in 0..100 {
            let k = i * count / 100;
            b[x + 16 + i] = (offsets[k] * 256 / total).min(255) as u8;
        }
        let l = x + XING_LEN;
        let mut lame = self.lame.unwrap_or_else(|| {
            let mut t = [0u8; LAME_LEN];
            t[..9].copy_from_slice(b"LAME3.100");
            t
        });
        // The source's ReplayGain was measured on the whole file, not this part.
        lame[11..19].fill(0);
        lame[21] = (delay >> 4) as u8;
        lame[22] = (((delay & 0x0f) << 4) | (padding >> 8)) as u8;
        lame[23] = padding as u8;
        lame[28..32].copy_from_slice(&(total as u32).to_be_bytes());
        let mut music_crc = lame16(0, filler);
        for f in frames {
            music_crc = lame16(music_crc, &read_at(file, f.at, f.len as usize)?);
        }
        lame[32..34].copy_from_slice(&music_crc.to_be_bytes());
        b[l..l + LAME_LEN].copy_from_slice(&lame);
        let tag_crc = lame16(0, &b[..l + 34]);
        b[l + 34..l + 36].copy_from_slice(&tag_crc.to_be_bytes());
        Ok(b)
    }
}

/// Finds the next frame from `from`: a header whose next frame's header follows it (or the file ends), of the same
/// stream as `like`. Looks at most 1 MiB ahead.
fn sync(w: &mut Window, from: u64, like: Option<Hdr>) -> Result<Option<(u64, Hdr)>, CutError> {
    let mut pos = from;
    while pos < from + (1 << 20) {
        let b = w.at(pos, 4)?;
        if b.len() < 4 {
            return Ok(None);
        }
        if let Some(h) = Hdr::parse(b).filter(|h| like.is_none_or(|l| l.same_stream(h))) {
            let next = w.at(pos + h.len as u64, 4)?;
            let fits = next.is_empty()
                || next.starts_with(b"TAG")
                || Hdr::parse(next).is_some_and(|n| n.same_stream(&h));
            if fits {
                return Ok(Some((pos, h)));
            }
        }
        pos += 1;
    }
    Ok(None)
}
