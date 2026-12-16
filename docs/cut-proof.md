# Cutting without re-encoding: what was measured (R10, 2026-12-14)

Every format the app reads can be cut without re-encoding. A part's audio is the source's own packets, copied, and it
decodes to the source's own samples. This was measured on files ffmpeg made and on one FLAC from the band.

## Where cuts land

| Format | Start | End | Samples against the source's |
|---|---|---|---|
| WAV | exact sample | exact sample | identical |
| FLAC | nearest frame (4096 samples in most files: within 46 ms at 44.1 kHz) | nearest frame | identical |
| MP3 | exact sample | exact sample | identical |
| M4A (AAC) | exact sample | exact sample | identical |
| Ogg Vorbis | nearest packet (within 12 ms at 44.1 kHz) | exact sample | identical |
| Ogg Opus | exact sample | exact sample | identical |

MP3, M4A and Opus hold whole packets with a few extra at the ends. The file says which samples to skip: the Xing/LAME
header's delay and padding, the edit list, or the pre-skip. A player that ignores an MP3's header plays the extra
frames too. From an MP3 without a LAME tag, a part that starts at 0 skips the decoder's own first 529 samples (12 ms).

An MP3 frame can need data from frames before it. At low bitrates those reach back further than the header can skip.
The part then starts with one silent frame of ours that carries the source's bytes; every frame after it is the
source's.

## How it was measured

- Source: track 4 of Nine Inch Nails' "The Slip" (the band's free FLAC, 4 min 19 s), turned into each format by
  ffmpeg. MP3 as VBR, 128 kb/s with and without a LAME tag, 48 kb/s, 32 kb/s mono, 32 kb/s at 22.05 kHz, and with
  ID3 tags at both ends. Opus at 128 kb/s stereo and as 14 kb/s mono speech. M4A also with a video track first. Opus
  and Vorbis also with 23 s of silence in the middle.
- Three parts of each: the first 10 s, 61.234 to 93.210 s, and the last 7 s.
- ffmpeg decoded the source and each part. The part's length had to match the stated one, and every sample had to be
  equal (difference 0).
- For MP3, M4A, Vorbis and Opus, the MD5 of every packet in the part had to appear in the source, in the same order
  with none missing. WAV and FLAC are lossless, so equal samples are enough.
- On the Mac, the test compares both channels of the first two parts with Apple's decoder (`afconvert`).
  FLAC, VBR MP3 and Opus must match exactly at 16 bits. AAC uses the floating-point check below.
  A separate manual check covered the left channel of the middle part of WAV, Vorbis and 128 kb/s MP3.
- 5,400 damaged copies of one-second files (cut short, or with bytes replaced) were refused or cut; none crashed.
- The source file's bytes were the same before and after.

`core/tests/cut.rs` repeats all of this but that run by hand. Apple's decoder is tested on a Mac only.

## Apple AAC rounding (2026-12-16)

On the test Mac, varying the length of an environment variable when running `afconvert` on the same
unchanged AAC recording produced two decodes. In the first ten seconds, 697 of 882,000 stereo values
differed by one 16-bit step. That reproduced the intermittent failure when the source and cut decoded
differently. The files from the two failed cuts were byte-identical.

With `afconvert -f WAVE -d LEF32`, the largest difference between the two decodes of the full recording
was 0.000000775. Only this Apple AAC comparison allows up to 0.000001 per sample (less than 1/30 of a
16-bit step). Both channels and the exact frame count must still match. The independent ffmpeg check
requires identical samples and checks the compressed packets against the source.

## What the measurements changed

- **Opus run-up.** An Opus decoder that starts mid-stream needs time to settle. RFC 7845 asks for at least 80 ms. The
  largest difference left after each run-up, over seven starting points in each of three Opus files (full scale is 1):

  | Run-up | Largest difference |
  |---|---|
  | 20 ms | 0.57 |
  | 80 ms | 0.077 |
  | 160 ms | 0.0063 |
  | 300 ms | 0.000043 |
  | 500 ms | 0.00000018 |
  | 1 s | 0 |

  Parts start 1 s early, about 16 KB more at 128 kb/s.
- **Vorbis start.** Vorbis can trim a start through the first page's position, but ffmpeg ignores it. So the part
  starts on a packet boundary.
- **M4A on Apple's decoder.** It ignored the edit list and started 22 ms late until the part carried the "roll" sample
  group, as ffmpeg's files do.

## Refused

Fragmented MP4, compressed WAV, free-format MP3, an Ogg file with several streams at once, and a FLAC with frames
missing. A FLAC with a long tail of unmarked junk after its last frame may end with a damaged frame.

## Not measured

- Playing the parts on an Android phone.
- Files from other encoders than ffmpeg's and the band's FLAC.
