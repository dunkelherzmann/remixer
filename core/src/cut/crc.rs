//! The checksums the formats carry: FLAC's CRC-8 and CRC-16, LAME's CRC-16 and Ogg's CRC-32.

const fn table8(poly: u8) -> [u8; 256] {
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u8;
        let mut k = 0;
        while k < 8 {
            c = if c & 0x80 != 0 {
                (c << 1) ^ poly
            } else {
                c << 1
            };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}

const fn table16(poly: u16) -> [u16; 256] {
    let mut t = [0u16; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = (i as u16) << 8;
        let mut k = 0;
        while k < 8 {
            c = if c & 0x8000 != 0 {
                (c << 1) ^ poly
            } else {
                c << 1
            };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}

const fn table16_reflected(poly: u16) -> [u16; 256] {
    let mut t = [0u16; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u16;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { (c >> 1) ^ poly } else { c >> 1 };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}

const fn table32(poly: u32) -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = (i as u32) << 24;
        let mut k = 0;
        while k < 8 {
            c = if c & 0x8000_0000 != 0 {
                (c << 1) ^ poly
            } else {
                c << 1
            };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}

static FLAC8: [u8; 256] = table8(0x07);
static FLAC16: [u16; 256] = table16(0x8005);
static LAME16: [u16; 256] = table16_reflected(0xa001);
static OGG32: [u32; 256] = table32(0x04c1_1db7);

/// FLAC's frame-header CRC-8 (polynomial 0x07, from 0).
pub fn flac8(data: &[u8]) -> u8 {
    data.iter().fold(0u8, |c, &b| FLAC8[(c ^ b) as usize])
}

/// FLAC's frame CRC-16 (polynomial 0x8005, not reflected, from 0).
pub fn flac16(data: &[u8]) -> u16 {
    data.iter().fold(0u16, |c, &b| flac16_step(c, b))
}

/// One byte of [`flac16`].
pub fn flac16_step(c: u16, b: u8) -> u16 {
    (c << 8) ^ FLAC16[((c >> 8) as u8 ^ b) as usize]
}

/// LAME's tag and music CRC-16 (CRC-16/ARC: polynomial 0x8005 reflected, from 0), continued from `crc`.
pub fn lame16(crc: u16, data: &[u8]) -> u16 {
    data.iter()
        .fold(crc, |c, &b| (c >> 8) ^ LAME16[((c as u8) ^ b) as usize])
}

/// Ogg's page CRC-32 (polynomial 0x04c11db7, not reflected, from 0, no final xor).
pub fn ogg32(data: &[u8]) -> u32 {
    data.iter().fold(0u32, |c, &b| {
        (c << 8) ^ OGG32[((c >> 24) as u8 ^ b) as usize]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_checksums_match_their_published_check_values() {
        // The check value of each CRC over "123456789" (the CRC catalogue's convention).
        assert_eq!(flac8(b"123456789"), 0xf4); // CRC-8 (SMBus)
        assert_eq!(flac16(b"123456789"), 0xfee8); // CRC-16/UMTS (BUYPASS)
        assert_eq!(lame16(0, b"123456789"), 0xbb3d); // CRC-16/ARC
        assert_eq!(ogg32(b"123456789"), 0x89a1_897f); // CRC-32/MPEG-2 without its init and xor: Ogg's
    }
}
