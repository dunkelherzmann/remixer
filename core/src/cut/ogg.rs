//! Ogg Vorbis and Ogg Opus: the stream's header packets, then whole audio packets copied as they are, put on new
//! pages whose granule positions (and, for Opus, the pre-skip) say which samples play.
//!
//! - Vorbis: a packet's first half overlaps the packet before, and the first packet a decoder sees outputs nothing,
//!   so the part starts one packet early. Vorbis can also trim the start with a low first granule position
//!   (Vorbis I §A.2), but ffmpeg ignores that, so the part starts at the packet boundary nearest the point. A smaller
//!   last granule trims the end.
//! - Opus: the part starts a second early for the decoder to converge (`OPUS_PREROLL`); the pre-skip drops it, and
//!   the last granule trims the end (RFC 7845 §4.5).

use std::fs::File;
use std::io::Write;

use super::crc::ogg32;
use super::{bad, read_at, CutError, Piece, Window};
use crate::audio::Codec;

/// Opus's granule positions count 48 kHz samples whatever the input's rate was.
const OPUS_RATE: u32 = 48_000;
/// The decoder's run-up before the first played sample. RFC 7845 §4.6 asks for at least 80 ms, which leaves
/// differences of up to 0.08 of full scale; after a second the samples are the source's (docs/cut-proof.md). The
/// pre-skip field holds at most 65 535, so there is room for it and one 120 ms packet.
const OPUS_PREROLL: u64 = 48_000;
/// No audio packet comes near this; a header packet holding cover art stays below it.
const MAX_PACKET: u32 = 64 << 20;
/// About how much audio goes on a page.
const PAGE_BODY: usize = 4096;

#[derive(Clone, Copy)]
struct Packet {
    /// Its spans in `Index::spans`.
    first_span: u32,
    spans: u32,
    len: u32,
    /// The decoded samples it ends at, and those it starts at (equal for Vorbis's first packet).
    start: i64,
    end: i64,
}

enum Kind {
    Vorbis { rate: u32 },
    Opus { pre_skip: u64 },
}

pub struct Index {
    kind: Kind,
    serial: u32,
    /// The header packets, whole (2 for Opus, 3 for Vorbis).
    headers: Vec<Vec<u8>>,
    packets: Vec<Packet>,
    spans: Vec<(u64, u32)>,
    /// The last granule position: where the music ends, in decoded samples.
    last: i64,
}

/// One page's fields and where its segments lie.
struct Page {
    flags: u8,
    granule: i64,
    serial: u32,
    lacing: Vec<u8>,
    body: u64,
    len: u64,
}

fn page(w: &mut Window, at: u64) -> Result<Option<Page>, CutError> {
    let h = w.at(at, 27)?;
    if h.len() < 27 {
        return Ok(None);
    }
    if &h[..4] != b"OggS" || h[4] != 0 {
        return Err(bad("the Ogg file's pages are damaged"));
    }
    let flags = h[5];
    let granule = i64::from_le_bytes(h[6..14].try_into().unwrap());
    let serial = u32::from_le_bytes(h[14..18].try_into().unwrap());
    let n = h[26] as usize;
    let lacing = w.at(at + 27, n)?;
    if lacing.len() < n {
        return Ok(None);
    }
    let lacing = lacing[..n].to_vec();
    let body: u64 = lacing.iter().map(|&l| l as u64).sum();
    Ok(Some(Page {
        flags,
        granule,
        serial,
        lacing,
        body: at + 27 + n as u64,
        len: 27 + n as u64 + body,
    }))
}

impl Index {
    pub fn read(file: &mut File) -> Result<Index, CutError> {
        let mut w = Window::new(file, 0)?;
        let mut spans: Vec<(u64, u32)> = Vec::new();
        // Packets as (first span, spans, length), and for each page that completes a packet: (packet, granule).
        let mut raw: Vec<(u32, u32, u32)> = Vec::new();
        let mut marks: Vec<(usize, i64)> = Vec::new();
        let mut open: Option<(u32, u32, u32)> = None;
        let mut at = 0u64;
        let mut serial = None;
        while let Some(p) = page(&mut w, at)? {
            if *serial.get_or_insert(p.serial) != p.serial {
                return Err(bad("the Ogg file holds more than one stream"));
            }
            let mut off = p.body;
            let mut completed = false;
            for &l in &p.lacing {
                let (first, n, len) = open.unwrap_or((spans.len() as u32, 0, 0));
                let mut n = n;
                if l > 0 {
                    match spans.last_mut() {
                        Some((a, b)) if n > 0 && *a + *b as u64 == off => *b += l as u32,
                        _ => {
                            spans.push((off, l as u32));
                            n += 1;
                        }
                    }
                }
                if len > MAX_PACKET {
                    return Err(bad("an Ogg packet is too long"));
                }
                let packet = (first, n, len + l as u32);
                off += l as u64;
                if l < 255 {
                    raw.push(packet);
                    open = None;
                    completed = true;
                } else {
                    open = Some(packet);
                }
            }
            if completed && p.granule >= 0 {
                marks.push((raw.len() - 1, p.granule));
            }
            at += p.len;
            if p.flags & 4 != 0 {
                break; // the end of the stream (a chained file's next stream isn't read)
            }
        }
        let serial = serial.ok_or_else(|| bad("the Ogg file holds no pages"))?;
        let bytes = |w: &mut Window, (first, n, _): (u32, u32, u32)| -> Result<Vec<u8>, CutError> {
            let mut out = Vec::new();
            for &(a, l) in &spans[first as usize..first as usize + n as usize] {
                let b = w.at(a, l as usize)?;
                out.extend_from_slice(&b[..(l as usize).min(b.len())]);
            }
            Ok(out)
        };
        let first = bytes(
            &mut w,
            *raw.first()
                .ok_or_else(|| bad("the Ogg file holds no packets"))?,
        )?;
        let (kind, header_count) = if first.starts_with(b"OpusHead") && first.len() >= 19 {
            let pre_skip = u16::from_le_bytes([first[10], first[11]]) as u64;
            (Kind::Opus { pre_skip }, 2)
        } else if first.len() >= 30 && first[0] == 1 && &first[1..7] == b"vorbis" {
            let rate = u32::from_le_bytes(first[12..16].try_into().unwrap());
            (Kind::Vorbis { rate }, 3)
        } else {
            return Err(bad("the Ogg file holds neither Vorbis nor Opus"));
        };
        if raw.len() <= header_count {
            return Err(bad("the Ogg file holds no audio"));
        }
        let headers = raw[..header_count]
            .iter()
            .map(|&p| bytes(&mut w, p))
            .collect::<Result<Vec<_>, _>>()?;

        // Each audio packet's length in samples, from its first bytes.
        let mut durations = Vec::with_capacity(raw.len() - header_count);
        match kind {
            Kind::Opus { .. } => {
                for &p in &raw[header_count..] {
                    let head = first_bytes(&mut w, &spans, p, 2)?;
                    durations.push(opus_samples(&head));
                }
            }
            Kind::Vorbis { .. } => {
                let blocks = first[28];
                let sizes = [1i64 << (blocks & 0x0f), 1i64 << (blocks >> 4)];
                let modes = vorbis_modes(&headers[2])?;
                let bits = ilog(modes.len() as u32 - 1);
                let mut prev = None;
                for &p in &raw[header_count..] {
                    let head = first_bytes(&mut w, &spans, p, 2)?;
                    let word = head.first().copied().unwrap_or(1) as u32
                        | (head.get(1).copied().unwrap_or(0) as u32) << 8;
                    if word & 1 != 0 {
                        durations.push(0); // not an audio packet: no samples
                        continue;
                    }
                    let mode = ((word >> 1) & ((1 << bits) - 1)) as usize;
                    let size = sizes[*modes.get(mode).unwrap_or(&false) as usize];
                    durations.push(prev.map_or(0, |pr: i64| pr / 4 + size / 4));
                    prev = Some(size);
                }
            }
        }
        // Positions from the stream's own count, then moved so the first granule position says where they are.
        let mut packets = Vec::with_capacity(durations.len());
        let mut pos = 0i64;
        for (i, &(first_span, n, len)) in raw[header_count..].iter().enumerate() {
            let start = pos;
            pos += durations[i];
            packets.push(Packet {
                first_span,
                spans: n,
                len,
                start,
                end: pos,
            });
        }
        let anchor = marks
            .iter()
            .find(|(k, _)| *k >= header_count)
            .ok_or_else(|| bad("the Ogg file's audio pages state no position"))?;
        let mut shift = anchor.1 - packets[anchor.0 - header_count].end;
        let mut last = marks.last().map_or(pos, |m| m.1);
        if shift > 0 {
            // A recording joined midway (web radio) starts at a high position: its music still starts at its start.
            last -= shift;
            shift = 0;
        } else if marks.last() == Some(anchor) {
            // The only audio page: its low position trims the end, not the start (RFC 7845 §4.5).
            shift = 0;
        }
        // A damaged last position can't promise more than the packets hold.
        last = last.min(pos + shift);
        // A start-trimmed stream (a first granule below its samples) moves the packets back.
        for p in &mut packets {
            p.start += shift;
            p.end += shift;
        }
        Ok(Index {
            kind,
            serial,
            headers,
            packets,
            spans,
            last,
        })
    }

    pub fn codec(&self) -> Codec {
        match self.kind {
            Kind::Vorbis { .. } => Codec::Vorbis,
            Kind::Opus { .. } => Codec::Opus,
        }
    }

    pub fn rate(&self) -> u32 {
        match self.kind {
            Kind::Vorbis { rate } => rate,
            Kind::Opus { .. } => OPUS_RATE,
        }
    }

    /// Where music sample 0 is among the decoded samples.
    fn lead(&self) -> u64 {
        match self.kind {
            Kind::Vorbis { .. } => 0,
            Kind::Opus { pre_skip } => pre_skip,
        }
    }

    pub fn samples(&self) -> u64 {
        (self.last.max(0) as u64).saturating_sub(self.lead())
    }

    pub fn cut(
        &self,
        file: &mut File,
        start: u64,
        end: u64,
        out: &mut dyn Write,
    ) -> Result<Piece, CutError> {
        let r = (start + self.lead()) as i64;
        let re = (end + self.lead()) as i64;
        let ps = &self.packets;
        let last = ps.len() - 1;
        let (g, zero, headers) = match self.kind {
            Kind::Vorbis { .. } => {
                // The last packet that ends at or before the point, or the next if its end is nearer.
                let i = ps.partition_point(|p| p.end <= r).clamp(1, last.max(1)) - 1;
                let g = match ps.get(i + 1) {
                    Some(n) if n.end < re && n.end - r < r - ps[i].end => i + 1,
                    _ => i,
                };
                (g, ps[g].end, self.headers.clone())
            }
            Kind::Opus { .. } => {
                let g = ps
                    .partition_point(|p| p.start <= r - OPUS_PREROLL as i64)
                    .max(1)
                    - 1;
                let zero = ps[g].start;
                let pre_skip = u16::try_from(r - zero)
                    .map_err(|_| bad("the Opus part's pre-skip doesn't fit its header"))?;
                let mut head = self.headers[0].clone();
                head[10..12].copy_from_slice(&pre_skip.to_le_bytes());
                (g, zero, vec![head, self.headers[1].clone()])
            }
        };
        let l = ps.partition_point(|p| p.end < re).clamp(g, last);
        let mut w = Pages {
            out,
            serial: self.serial,
            seq: 0,
            lacing: Vec::new(),
            body: Vec::new(),
            continued: false,
            granule: None,
        };
        w.packet(&headers[0], 0)?;
        w.flush(2)?;
        for h in &headers[1..] {
            w.packet(h, 0)?;
        }
        w.flush(0)?;
        let mut buf = Vec::new();
        for (j, p) in ps[g..=l].iter().enumerate() {
            buf.clear();
            for &(a, n) in
                &self.spans[p.first_span as usize..p.first_span as usize + p.spans as usize]
            {
                buf.extend(read_at(file, a, n as usize)?);
            }
            if buf.len() != p.len as usize {
                return Err(bad("an Ogg packet changed while cutting"));
            }
            let granule = if g + j == l { re - zero } else { p.end - zero };
            w.packet(&buf, granule.max(0))?;
            // Vorbis's first audio page must hold a packet that makes samples, so its granule isn't negative.
            if w.body.len() >= PAGE_BODY && j > 0 && g + j < l {
                w.flush(0)?;
            }
        }
        w.flush(4)?;
        Ok(Piece {
            start: match self.kind {
                Kind::Vorbis { .. } => zero.max(0) as u64,
                Kind::Opus { .. } => start,
            },
            end,
            rate: self.rate(),
        })
    }
}

/// The first `n` bytes of a packet (fewer if it's shorter).
fn first_bytes(
    w: &mut Window,
    spans: &[(u64, u32)],
    (first, count, _): (u32, u32, u32),
    n: usize,
) -> Result<Vec<u8>, CutError> {
    let mut out = Vec::with_capacity(n);
    for &(a, l) in &spans[first as usize..first as usize + count as usize] {
        if out.len() >= n {
            break;
        }
        let want = (n - out.len()).min(l as usize);
        let b = w.at(a, want)?;
        out.extend_from_slice(&b[..want.min(b.len())]);
    }
    Ok(out)
}

/// An Opus packet's length in 48 kHz samples, from its TOC byte (RFC 6716 §3.1).
fn opus_samples(head: &[u8]) -> i64 {
    let Some(&toc) = head.first() else {
        return 0;
    };
    let config = toc >> 3;
    let frame: i64 = match config {
        0..=11 => [480, 960, 1920, 2880][(config % 4) as usize],
        12..=15 => [480, 960][(config % 2) as usize],
        _ => [120, 240, 480, 960][(config % 4) as usize],
    };
    let frames = match toc & 3 {
        0 => 1,
        1 | 2 => 2,
        _ => head.get(1).map_or(0, |&b| (b & 0x3f) as i64),
    };
    frame * frames
}

fn ilog(v: u32) -> u32 {
    32 - v.leading_zeros()
}

/// Each Vorbis mode's block flag (true: the long block), read backwards from the setup header's end as ffmpeg's
/// vorbis_parser does: the modes are the setup header's last field, and reading it forwards would mean decoding
/// every codebook first.
fn vorbis_modes(setup: &[u8]) -> Result<Vec<bool>, CutError> {
    let last = setup
        .iter()
        .rposition(|&b| b != 0)
        .ok_or_else(|| bad("the Vorbis setup header is empty"))?;
    // The framing bit is the last set bit; read from the bit before it, backwards.
    let mut bit = last as i64 * 8 + 7 - setup[last].leading_zeros() as i64 - 1;
    let read = |bit: &mut i64, n: u32| -> Option<u32> {
        let mut v = 0u32;
        for _ in 0..n {
            if *bit < 0 {
                return None;
            }
            let b = (setup[(*bit / 8) as usize] >> (*bit % 8)) & 1;
            v = (v << 1) | b as u32;
            *bit -= 1;
        }
        Some(v)
    };
    // Backwards, a mode is its mapping (8 bits), transform type (16, always 0), window type (16, always 0) and
    // block flag (1); before the first mode comes the count less one (6 bits).
    let mut flags = Vec::new();
    let mut found = None;
    while let (Some(mapping), Some(transform), Some(window), Some(block)) = (
        read(&mut bit, 8),
        read(&mut bit, 16),
        read(&mut bit, 16),
        read(&mut bit, 1),
    ) {
        if mapping > 63 || transform != 0 || window != 0 || flags.len() == 64 {
            break;
        }
        flags.push(block == 1);
        // Peek at the count: a match is a candidate; the last candidate wins.
        let mut peek = bit;
        if read(&mut peek, 6).map(|c| c as usize + 1) == Some(flags.len()) {
            found = Some(flags.len());
        }
    }
    let n = found.ok_or_else(|| bad("the Vorbis setup header's modes can't be read"))?;
    let mut modes: Vec<bool> = flags[..n].to_vec();
    modes.reverse();
    Ok(modes)
}

/// Writes packets onto Ogg pages.
struct Pages<'a> {
    out: &'a mut dyn Write,
    serial: u32,
    seq: u32,
    lacing: Vec<u8>,
    body: Vec<u8>,
    /// The page starts with the rest of a packet.
    continued: bool,
    /// The position after the last packet that ends on this page.
    granule: Option<i64>,
}

impl Pages<'_> {
    fn packet(&mut self, data: &[u8], granule: i64) -> Result<(), CutError> {
        if self.lacing.len() == 255 {
            // Full, and its last packet ended there: the next page starts a packet, not the rest of one.
            self.flush(0)?;
        }
        let mut rest = data;
        loop {
            while self.lacing.len() < 255 {
                let take = rest.len().min(255);
                self.lacing.push(take as u8);
                self.body.extend_from_slice(&rest[..take]);
                rest = &rest[take..];
                if take < 255 {
                    self.granule = Some(granule);
                    return Ok(());
                }
            }
            self.flush(0)?;
            self.continued = true;
        }
    }

    /// Writes the page (with `flags`: 2 the first, 4 the last) and starts the next.
    fn flush(&mut self, flags: u8) -> Result<(), CutError> {
        if self.lacing.is_empty() && flags & 4 == 0 {
            return Ok(());
        }
        let mut p = Vec::with_capacity(27 + self.lacing.len() + self.body.len());
        p.extend_from_slice(b"OggS\0");
        p.push(flags | self.continued as u8);
        p.extend_from_slice(&self.granule.unwrap_or(-1).to_le_bytes());
        p.extend_from_slice(&self.serial.to_le_bytes());
        p.extend_from_slice(&self.seq.to_le_bytes());
        p.extend_from_slice(&[0; 4]);
        p.push(self.lacing.len() as u8);
        p.extend_from_slice(&self.lacing);
        p.extend_from_slice(&self.body);
        let crc = ogg32(&p);
        p[22..26].copy_from_slice(&crc.to_le_bytes());
        self.out.write_all(&p)?;
        self.seq += 1;
        self.lacing.clear();
        self.body.clear();
        self.continued = false;
        self.granule = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An Opus stream of 20 ms packets, a page each, whose positions start at `offset`; `per_page` packets a page.
    fn opus_index(packets: i64, per_page: i64, offset: i64, trim: i64) -> Index {
        let mut bytes = Vec::new();
        let mut w = Pages {
            out: &mut bytes,
            serial: 7,
            seq: 0,
            lacing: Vec::new(),
            body: Vec::new(),
            continued: false,
            granule: None,
        };
        let mut head = b"OpusHead\x01\x02".to_vec();
        head.extend_from_slice(&312u16.to_le_bytes());
        head.extend_from_slice(&[0; 7]);
        w.packet(&head, 0).unwrap();
        w.flush(2).unwrap();
        w.packet(b"OpusTags", 0).unwrap();
        w.flush(0).unwrap();
        for i in 1..=packets {
            let end = if i == packets { trim } else { 0 };
            w.packet(&[0xfc, 1, 2], offset + i * 960 - end).unwrap();
            if i % per_page == 0 && i < packets {
                w.flush(0).unwrap();
            }
        }
        w.flush(4).unwrap();
        let path = std::env::temp_dir().join(format!(
            "hrx-ogg-{}-{packets}-{per_page}-{offset}",
            std::process::id()
        ));
        std::fs::write(&path, bytes).unwrap();
        let index = Index::read(&mut File::open(&path).unwrap()).unwrap();
        std::fs::remove_file(&path).unwrap();
        index
    }

    #[test]
    fn a_stream_joined_midway_starts_at_its_first_packet() {
        let i = opus_index(100, 10, 5_000_000, 100);
        assert_eq!(i.samples(), 100 * 960 - 100 - 312);
        assert_eq!(i.packets[0].start, 0);
    }

    #[test]
    fn a_stream_of_one_audio_page_is_trimmed_at_its_end() {
        let i = opus_index(5, 10, 0, 100);
        assert_eq!(i.samples(), 5 * 960 - 100 - 312);
        assert_eq!(i.packets[0].start, 0);
    }

    #[test]
    fn opus_packet_lengths_follow_the_toc_byte() {
        assert_eq!(opus_samples(&[0xfc]), 960); // CELT 20 ms, one frame
        assert_eq!(opus_samples(&[0xf8 | 1]), 1920); // two frames of 20 ms
        assert_eq!(opus_samples(&[0x03 << 3 | 3, 3]), 3 * 2880); // SILK 60 ms, three frames
        assert_eq!(opus_samples(&[16 << 3]), 120); // CELT 2.5 ms
    }
}
