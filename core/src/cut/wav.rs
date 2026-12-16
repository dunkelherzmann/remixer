//! WAV: the samples between the two points, under the source's own `fmt ` chunk. Exact to the sample.

use std::fs::File;
use std::io::{Seek, SeekFrom, Write};

use super::{bad, copy_range, read_at, CutError, Piece};

pub struct Index {
    fmt: Vec<u8>,
    data_at: u64,
    data_len: u64,
    block_align: u64,
    pub rate: u32,
}

impl Index {
    pub fn read(file: &mut File) -> Result<Index, CutError> {
        let len = file.seek(SeekFrom::End(0))?;
        let mut at = 12u64;
        let (mut fmt, mut data) = (None, None);
        while at + 8 <= len {
            let head = read_at(file, at, 8)?;
            let size = u32::from_le_bytes(head[4..8].try_into().unwrap()) as u64;
            match &head[..4] {
                b"fmt " => fmt = Some(read_at(file, at + 8, size.min(64 * 1024) as usize)?),
                b"data" => {
                    // A data chunk cut short (a recording that stopped) still holds what's there.
                    data = Some((at + 8, size.min(len - at - 8)));
                    break;
                }
                _ => {}
            }
            at += 8 + size + (size & 1);
        }
        let fmt = fmt.ok_or_else(|| bad("the WAV file has no fmt chunk"))?;
        let (data_at, data_len) = data.ok_or_else(|| bad("the WAV file has no data chunk"))?;
        if fmt.len() < 16 {
            return Err(bad("the WAV file's fmt chunk is too short"));
        }
        let rate = u32::from_le_bytes(fmt[4..8].try_into().unwrap());
        let block_align = u16::from_le_bytes(fmt[12..14].try_into().unwrap()) as u64;
        // PCM, float or extensible: in a compressed WAV a block isn't a sample.
        if !matches!(u16::from_le_bytes([fmt[0], fmt[1]]), 1 | 3 | 0xfffe) {
            return Err(bad("the WAV file's audio is compressed"));
        }
        if rate == 0 || block_align == 0 {
            return Err(bad("the WAV file's fmt chunk states no rate or frame size"));
        }
        Ok(Index {
            fmt,
            data_at,
            data_len,
            block_align,
            rate,
        })
    }

    pub fn samples(&self) -> u64 {
        self.data_len / self.block_align
    }

    pub fn cut(
        &self,
        file: &mut File,
        start: u64,
        end: u64,
        out: &mut dyn Write,
    ) -> Result<Piece, CutError> {
        let bytes = (end - start) * self.block_align;
        if bytes > u32::MAX as u64 - 64 - self.fmt.len() as u64 {
            return Err(bad("the part is too long for a WAV file (4 GB)"));
        }
        let fmt_len = self.fmt.len() as u64;
        let riff = 4 + 8 + fmt_len + (fmt_len & 1) + 8 + bytes + (bytes & 1);
        out.write_all(b"RIFF")?;
        out.write_all(&(riff as u32).to_le_bytes())?;
        out.write_all(b"WAVEfmt ")?;
        out.write_all(&(fmt_len as u32).to_le_bytes())?;
        out.write_all(&self.fmt)?;
        if fmt_len & 1 == 1 {
            out.write_all(&[0])?;
        }
        out.write_all(b"data")?;
        out.write_all(&(bytes as u32).to_le_bytes())?;
        copy_range(file, self.data_at + start * self.block_align, bytes, out)?;
        if bytes & 1 == 1 {
            out.write_all(&[0])?;
        }
        Ok(Piece {
            start,
            end,
            rate: self.rate,
        })
    }
}
