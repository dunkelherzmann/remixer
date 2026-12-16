# Proof of the identification pipeline, 2026-12-06

Before the app is designed: can a phone fingerprint audio well enough for the free services (AcoustID, MusicBrainz)
to name the tracks and the album, and what has to happen to a long album file first? Everything here was run, and
every number comes from a file in `proof/results/` or a table next to the script that made it.

## The answer in short

- **A whole track matches.** 12 of 12 test tracks were found on AcoustID by their fingerprint, with scores around 0.99,
  from the phone (cy745/fpcalc on the emulator) and from the Rust fingerprinter alike. Tracks cut from the joined album 2 s early or late matched too (20 of 20).
- **A mid-track window never matches.** 0 of 72 windows (30 s and 60 s, taken at 25 %, 50 % and 75 % of each track)
  were found, even when the lookup was given the track's true length. Matches came only from fingerprints that begin
  near a track's start (next point), so "listen at a few points of the long file", Shazam-style, doesn't work with
  the free service.
- **A fingerprint that starts near a track's real start does match**: on the joined album, a 120 s fingerprint taken
  from 5 s early to 10 s late still found all 9 tracks tested (8 of 9 at 10 s early, 5 of 9 at 20 s late), as long as the lookup's duration
  was within about 7 s of the track's real length (10 of 10 from −7 s to +5 s, 5 of 10 at ±10 s).
- **Silence alone can't split an album that runs track into track.** On The Slip, ffmpeg's silence detection found
  at most 3 of the 9 real boundaries at any of 18 settings, and always more false cuts than true ones.
- **MusicBrainz's fuzzy TOC lookup finds the release from track durations** even with every duration off by up to
  5 s (5 of 5 albums) or 10 s (4 of 4 tried; at 15 s, 1 of 4), but only with the right number of tracks (one missing: never found), and for a
  less-known album most of what comes back is other albums with similar lengths (Brad Sucks' "Out of It": 5 right
  releases among 13). It ranks candidates; fingerprints decide.

So the pipeline the app needs is: **find where tracks start, then fingerprint each track from its start**, never
random snippets. For a long file: the first track starts at the file's start, so fingerprint 120 s from 0 and try
the lookup with durations in steps of about 10 s (60–600 s: about 55 requests, 20 s at AcoustID's limit) until a
recording is found; its releases give the full track list with lengths; cut there, snap each cut to the quietest
point within ±10 s, and confirm each track by its own fingerprint (the ±10 s tolerance above means a cut found this
way is close enough). The file name's artist and album, when present, and the TOC lookup over the cut lengths, rank
the candidate releases. Tracks already split (single files, batches) go straight to the per-track lookup.

## What was tested

| | |
|---|---|
| Phone | the shared test emulator `hdm-test`: Pixel 8, Android 16 (API 36), arm64, on this Mac |
| Fingerprinter 1 | github.com/cy745/fpcalc at `75daa45` (2025-04-17): Chromaprint with KissFFT, decoding by Android's MediaCodec, in a test-only app (`proof/android/`) |
| Fingerprinter 2 | `proof/rust/`: Symphonia 0.6.1 decodes, rusty-chromaprint 0.3.0 fingerprints, run as a command-line program on the same emulator |
| Test audio (licences as archive.org's item metadata gives them, read 2026-12-06) | Nine Inch Nails, "The Slip" (10 tracks, 43 min; CC BY-NC-SA 3.0 US, the band's own free release, archive.org item `nine_inch_nails_the_slip`) and two tracks of Brad Sucks' "Out Of It" (CC BY-SA 3.0, item `Out_Of_It-3406`), renamed `test-*.mp3`; not committed (`proof/fetch.sh` fetches them) |
| Inputs | `proof/make-inputs.sh`: the 12 tracks whole; 72 windows; The Slip joined into one 320 kb/s MP3 (the "album as one file" case); that album cut by silence; each track cut from the album 2 s early and 2 s late |
| AcoustID | `proof/lookup.py`: the web service's lookup, at most 2.5 requests a second (limit 3), gzip POST, the trial application key from AcoustID's documentation (an app needs its own) |
| MusicBrainz | `proof/toc.py`: the `discid/-?toc=…&media-format=all` fuzzy lookup, at most 1 request a second (the limit), with a User-Agent naming the proof |

A track counts as matched when AcoustID returns a result with a score of at least 0.5 holding a recording with the
track's exact title (a result often holds several recordings, such as an instrumental version beside the song).

## Results

### Fingerprints from the phone

All 109 inputs, fingerprinted three ways, looked up on AcoustID (`proof/results/*-lookup.tsv`):

| input | files | cy745/fpcalc on the phone | Rust leg on the phone | Rust leg on the Mac |
|---|---|---|---|---|
| whole track (MP3 as downloaded) | 12 | 12 (100 %), median score 1.00 | 12 (100 %), 0.99 | 12 (100 %), 0.99 |
| track cut from the album 2 s early or late | 20 | 20 (100 %), 0.97 | 20 (100 %), 0.96 | 20 (100 %), 0.96 |
| piece of the album cut at silences | 4 | 1 (25 %) | 1 | 1 |
| the whole album file (first 120 s) | 1 | 0 | 0 | 0 |
| 60 s window from mid-track | 36 | 0 | 0 | 0 |
| 30 s window from mid-track | 36 | 0 | 0 | 0 |

- The one silence-cut piece that matched is the only one that held a single track ("Head Down"); the other three
  held two to five tracks each and were looked up with their own, wrong, length.
- The Rust leg's fingerprints on the phone are **bit for bit the same** as on the Mac (109 of 109). cy745/fpcalc's
  differ slightly (another MP3 decoder and resampler) but gave the same matches with the same scores.
- Time per file on the emulator (median; the emulator shared the Mac with other work, so only the ratio counts):
  whole MP3 tracks 0.18 s with the Rust leg against 4.0 s with cy745/fpcalc, FLAC windows 0.05 s against 4.4 s. The
  Rust leg decoded the 43-minute album in full in 1.7 s. cy745/fpcalc decodes through Android's shared software codec
  process, which is where its time went.
- A mid-track window got **no result at all** from AcoustID, not a wrong one: the 24 windows at 50 % were tried
  again with the whole track's true duration and still came back empty, for both cy745/fpcalc's and the Rust leg's
  fingerprints (`proof/window-retry.py`, `results/window-retry.tsv`).

### Silence detection on an album that runs track into track

Every boundary between The Slip's 10 tracks (9) against the silences ffmpeg's `silencedetect` finds on the joined album; a boundary counts as found when a silence's middle is within 2 s of it (`proof/silence-scan.py`):

| noise | min. silence | silences | boundaries found (of 9) | false cuts |
|---|---|---|---|---|
| -60 dB | 0.3 s | 6 | 2 | 4 |
| -60 dB | 0.5 s | 5 | 2 | 3 |
| -60 dB | 1.0 s | 4 | 1 | 3 |
| -50 dB | 0.3 s | 6 | 2 | 4 |
| -50 dB | 0.5 s | 6 | 2 | 4 |
| -50 dB | 1.0 s | 4 | 1 | 3 |
| -45 dB | 0.3 s | 9 | 2 | 7 |
| -45 dB | 0.5 s | 6 | 2 | 4 |
| -45 dB | 1.0 s | 4 | 1 | 3 |
| -40 dB | 0.3 s | 9 | 2 | 7 |
| -40 dB | 0.5 s | 7 | 2 | 5 |
| -40 dB | 1.0 s | 6 | 2 | 4 |
| -35 dB | 0.3 s | 13 | 3 | 10 |
| -35 dB | 0.5 s | 8 | 2 | 6 |
| -35 dB | 1.0 s | 6 | 2 | 4 |
| -30 dB | 0.3 s | 18 | 3 | 15 |
| -30 dB | 0.5 s | 9 | 2 | 7 |
| -30 dB | 1.0 s | 6 | 2 | 4 |

### How close to a track's start a fingerprint must begin, and how exact its duration must be

120 s of the joined album from each track's real start moved by the offset, looked up with the track's real
duration and with it off by 10 s and 30 s (`proof/offset-scan.py`, `results/offset-scan.tsv`):

| start off by | duration off by 0 s | duration off by 10 s | duration off by 30 s |
|---|---|---|---|
| -10 s | 8/9 | 3/9 | 1/9 |
| -5 s | 9/9 | 4/9 | 2/9 |
| -2 s | 9/9 | 5/9 | 2/9 |
| -1 s | 9/9 | 5/9 | 2/9 |
| +0 s | 9/9 | 5/9 | 1/9 |
| +1 s | 9/9 | 5/9 | 1/9 |
| +2 s | 9/9 | 4/9 | 1/9 |
| +5 s | 9/9 | 4/9 | 3/9 |
| +10 s | 9/9 | 4/9 | 3/9 |
| +20 s | 5/9 | 1/9 | 1/9 |

From each track's real start, with the duration sent off by the amount shown:

| duration sent, off by | -10 s | -7 s | -5 s | -3 s | -2 s | +0 s | +2 s | +3 s | +5 s | +7 s | +10 s |
|---|---|---|---|---|---|---|---|---|---|---|---|
| matched (of 10) | 5 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 10 | 9 | 5 |

### MusicBrainz fuzzy TOC lookup from durations

Each album's durations sent exact and with every duration moved by a random error up to the amount shown, and with one track left out; "found" means a release of the right release group came back, with the number of releases returned in brackets (`proof/toc.py`):

| album | tracks | exact | ±1 s | ±2 s | ±3 s | ±5 s | one track missing |
|---|---|---|---|---|---|---|---|
| Nine Inch Nails - The Slip (archive.org files) | 10 | found (8) | found (8) | found (8) | found (8) | found (8) | not found (0) |
| Radiohead - OK Computer | 12 | found (25) | found (25) | found (25) | found (25) | found (25) | not found (1) |
| Daft Punk - Discovery | 14 | found (23) | found (23) | found (23) | found (23) | found (23) | not found (0) |
| Brad Sucks - Out of It | 10 | found (13) | found (15) | found (11) | found (10) | found (9) | not found (1) |
| Nine Inch Nails - Ghosts I-IV | 36 | found (1) | found (1) | found (1) | found (1) | found (1) | not found (0) |

What else came back (`proof/results/results-toc-extra.md`):

| album | error | releases back | of the right release group | other groups |
|---|---|---|---|---|
| The Slip (archive.org files) | ±0 s | 8 | 8 | - |
| The Slip (archive.org files) | ±5 s | 8 | 8 | - |
| The Slip (archive.org files) | ±10 s | 7 | 7 | - |
| The Slip (archive.org files) | ±15 s | 0 | 0 | - |
| Radiohead - OK Computer | ±0 s | 25 | 24 | Radiohead Box |
| Radiohead - OK Computer | ±5 s | 25 | 21 | 5 Album Set, Album Box Set, OK Computer but Everything is My Voice, Radiohead Box |
| Radiohead - OK Computer | ±10 s | 25 | 24 | Radiohead Box |
| Radiohead - OK Computer | ±15 s | 0 | 0 | - |
| Daft Punk - Discovery | ±0 s | 23 | 19 | Discovery / Human After All, Homework / Discovery |
| Daft Punk - Discovery | ±5 s | 23 | 19 | Discovery / Human After All, Homework / Discovery |
| Daft Punk - Discovery | ±10 s | 23 | 19 | Discovery / Human After All, Homework / Discovery |
| Daft Punk - Discovery | ±15 s | 3 | 1 | Discovery / Human After All, Homework / Discovery |
| Brad Sucks - Out of It | ±0 s | 13 | 5 | Futuristic Affair, Hot Hits: Adventurous New Music Sampler / Rock Paintings CD+G Sampler, Inguz, Iridescent, Necromancer, These Days |
| Brad Sucks - Out of It | ±5 s | 10 | 5 | Heavy Hearts, Neon Pink, Parte II: El silencio es salud, Taurus, These Days |
| Brad Sucks - Out of It | ±10 s | 14 | 5 | I Am, Joel Nava, Neon Pink, Silencio, These Days, Traumschlager mit Edina Pop, Za Tebe Slobodna |
| Brad Sucks - Out of It | ±15 s | 3 | 0 | Firestarter Vol 2: Everyday, Sometimes…, Necromancer, Za Tebe Slobodna |

## Licences

- **cy745/fpcalc**: its `LICENSE` file (read 2026-12-06) puts the Android code under the **LGPL 2.1** ("fpcalc
  rewrite from chromaprint to fit for Android platform", 2025 Qiu) and repeats Chromaprint's notice: Chromaprint's own
  code is **MIT** (Lukas Lalinsky), but as a whole LGPL 2.1 because it includes FFmpeg code, and the FFT library's
  licence counts too (KissFFT here: BSD). The repository also carries **prebuilt static FFmpeg libraries**
  (`libavutil.a`, `libswresample.a`, LGPL 2.1, for four ABIs) built elsewhere with a fork of ffmpeg-android-maker: we
  can't check what's in them, and linking LGPL code statically into our library brings the LGPL's relinking duty.
- **rusty-chromaprint** 0.3.0: **MIT** as declared in its `Cargo.toml`; the repository has no `LICENSE` file, so our
  `NOTICES` would carry the MIT text with its author's name. A port of Chromaprint (the same fingerprints, as above).
- **Symphonia** 0.6.1: **MPL 2.0** (file-level: our own code stays MIT; changes to Symphonia's files would be shared).
- The services (from acoustid.org/webservice and MusicBrainz's API rules, read 2026-12-06): AcoustID is free for non-commercial use, 3 requests a second; every app needs its own application key,
  and **from 1 January 2027 every lookup needs a user key** (the person's own, pasted or linked through AcoustID's
  "request a user key" flow), so the app needs a sign-in step for that. MusicBrainz: 1 request a second, a real
  User-Agent. No paid service is involved anywhere.

## Recommended stack

**Kotlin and Jetpack Compose for the screens, over a Rust core through UniFFI**, the way Herb's DM's and Herb's
Cash Flow's `android/` are built. The core holds the whole pipeline: decoding (Symphonia), fingerprinting
(rusty-chromaprint), silence and energy analysis, cut points, the AcoustID and MusicBrainz clients with their rate
limits, release scoring and tag writing. Not cy745/fpcalc. Why:

1. **It works as well**: the same matches with the same scores on every input (table above), and its fingerprints are
   the same on the phone and the Mac, so the core's tests run on the Mac with `cargo test` against fingerprints the
   phone will produce.
2. **It's faster**: about 20 times on the same emulator, and it hands the core the decoded audio it needs anyway for
   silence detection, cut snapping and the waveform editor, so each file is decoded once.
3. **Cleaner licences**: MIT and MPL 2.0 instead of LGPL 2.1 with prebuilt FFmpeg static libraries we can't inspect;
   no C++ or JNI of our own.
4. **His principles**: one shared Rust core ("own code over outside tools when as good, proved by tests"), and a
   desktop version later could reuse it whole.

Risks and what to do about them: rusty-chromaprint is a small project (one author; 47 stars and last push 2026-03-13 per GitHub's API on 2026-12-06)
that calls itself an in-progress port, so the core pins it and keeps a test that fingerprints a test track and
compares it with the one stored from this proof; Symphonia needs its `aac`/`isomp4` features for M4A files. The
app also needs its own AcoustID application key (registering it is an outward step for dunkelherzmann to approve) and, from
1 January 2027, a way for the user to connect their own AcoustID user key.

## Reproduce

```sh
sh proof/fetch.sh                  # cy745/fpcalc and the test audio into proof/.cache (not committed)
sh proof/make-inputs.sh            # the 109 test inputs
(cd proof/android && . ../env.sh && ./gradlew assembleDebug assembleDebugAndroidTest)
(cd proof/rust && cargo build --release)
sh proof/run-device.sh             # cy745/fpcalc on the emulator (takes the `emulator` slot)
sh proof/run-device-rust.sh        # the Rust leg on the emulator
for n in device device-rust; do python3 proof/lookup.py proof/results/$n-fingerprints.jsonl > proof/results/$n-lookup.tsv; done
python3 proof/lookup.py --summary proof/results/device-lookup.tsv
python3 proof/silence-scan.py proof/.cache/in/album/test-slip-album.mp3 proof/.cache/in/bounds.tsv
python3 proof/offset-scan.py; python3 proof/duration-scan.py; python3 proof/window-retry.py
python3 proof/toc.py; python3 proof/toc.py --extra
```

The scripts print the tables kept in `proof/results/results-*.md`. AcoustID's and MusicBrainz's answers are cached
in `proof/.cache` on the machine that ran them (not committed), so a rerun there asks the services nothing; a fresh
checkout asks them again.
