# Manual tagging: one album finished by hand on every platform (MT9, 2026-12-19)

Step 4 of `docs/studies/manual-tagging.md` asks for one album to be finished by hand on the Mac, Linux, Windows and
Android: with no service, with MusicBrainz throttled, with a source moved away between the preview and the write, and
with the network lost between them. Every run passed. Windows' network-lost run passed on a rerun, after a first
run failed at the same time as Linux's (see below). The album is two discs by two artists, built from real songs on
archive.org (Nine Inch Nails' "The Slip" and Brad Sucks' "Out of It"). Disc 2 is missing its track 2. Every title
starts with "TEST". ffprobe reads back what was written, not the app's own tag reader.

## Results

| Run | Mac | Linux | Windows | Android (emulator) |
|---|---|---|---|---|
| No service: album finished by hand | pass | pass | pass | pass |
| MusicBrainz throttled: search refused, album still finished | pass | pass | pass | pass |
| Source moved away after the preview: write refused, nothing written, draft kept; put back: written | pass | pass | pass | pass |
| Network lost between the preview and the write: written | pass (2.8 s) | pass (1.5 s) | pass (2.3 s) | pass (0.1 s) |
| Live pass on a test copy: Import, Edit Tags…, typed by hand, Write | pass | pass | pass | (instrumented test above) |
| AcoustID identification by a test copy built with the app key | pass | (AK1, 2026-12-18) | pass | not run |

Each desktop wrote the same five files on every run: `Various Artists/TEST Two Discs (2008)/1-01 TEST 999,999.mp3`,
`1-02 TEST 1,000,000.mp3`, `1-03 TEST Bad Sign.mp3`, `2-01 TEST Letting You.mp3` and `2-03 TEST Total Breakdown.mp3`,
with the album, album artist, disc 1/2 or 2/2, track and title as typed.

## How it ran

- **Desktop proofs:** `desktop/src/manual/proof.rs` drives the whole app (eframe's test frame) on the real backend in
  a scratch folder, with a switchable connection and a wrapper that answers MusicBrainz calls as the real backend
  does after repeated 503s. Run on each computer at b39537f with
  `cargo test -p herbs-remixer proof_ -- --ignored --nocapture --test-threads 1`. 4 passed on each.
- **Android:** `ManualProofTest.kt` runs the same four scenarios through the UniFFI backend, on the Mac's emulator
  (the phone was locked). 4 passed.
- **Live passes:** a release build of this branch on each desktop, started as a test copy with `HRX_DATA_DIR` and
  `HRX_MUSIC_DIR` in a scratch folder. None of my own data or my installed copy was touched: the Mac copy's
  scratch data folder held `running.lock`, `window.ron`, `data/queue.json`, `data/ids.json` and its answer cache, and on
  Windows the window's process was `%USERPROFILE%\.cache\hrx-mt9-target\release\herbs-remixer.exe` with its lock in
  the scratch folder. A set value that isn't an absolute path now stops the app from starting (the Reviewer's
  finding), so a typo can't fall back to my own queue. Master Control pressed
  Tag Folder…, picked the album folder in the system's own folder dialog, opened Edit Tags…, typed the album,
  album artist, year, disc count and each song's number, title, artist and disc, then pressed Apply, Write Tags and
  Write. ffprobe read the written files. Tracks on disc was left alone, so it kept each song's own value (1/10 on
  The Slip's songs, none on Brad Sucks'), as the editor says.
- **AcoustID:** the same test copies imported an untagged copy of "999,999" (renamed `TEST identify 999999.mp3`) with
  Tag Folder… and Next: analyze. Both identified it by fingerprint as Nine Inch Nails' "The Slip" and wrote it to
  `Nine Inch Nails/The Slip (2008)/01 999,999.mp3`. The written AcoustID ID is
  `a9b004fe-e161-417c-9f9e-443e4525334d` on both the Mac and Windows, with MusicBrainz release
  `12b57d46-a192-499e-a91f-7da66790a1c1`. The installed 0.1.x apps can't run with a scratch data folder (the
  `HRX_DATA_DIR` override is new in this branch), so the test copies are this branch's builds with the same key.

## What the proof found and fixed

- **A song dated with a time couldn't be tagged** (bugs.md, fixed in 738e41f). Brad Sucks' "Bad Sign" carries
  `2009-08-05T17:32:17`, an ID3v2.4 timestamp. Edit Tags refused to open. The core now accepts a day with a time.
- **A song moved away and put back couldn't be written on Linux** (bugs.md, fixed in b39537f). The source check
  ignored the file's status-change time only on the Mac, and a move changes it. Every unix now ignores it for tagged
  copies; the checksum still refuses changed audio, even with the size and modification time put back, and an
  in-place write still refuses a new status time (`only_read_only_use_tolerates_a_new_status_time`). The core test
  that covers it runs on every platform: it fails on Linux at 10f2a9e (quoted below) and passes at b39537f.
- **Linux's write took 61 s offline.** The cause was not the network: after a write of copies the app offers to
  delete the originals and waits 60 s for an answer. The proof never answered it. The Mac had skipped the offer
  because its temp folder sits behind the `/var` symlink, and the app never offers originals reached through a
  symlink. The proof uses the real temp path, presses Keep originals, and records the offer on every platform.
- **Windows' first network-loss run failed** at a refused search. It passes alone, twice, so the cause is likely
  MusicBrainz's rate limit when the Linux and Windows proofs ran at the same time. Run them one after the other.

Still open and logged in bugs.md: the message for a moved song points the wrong way, and Windows shows its path
with a `\\?\` prefix.

## Proof lines

The tests' own output, with scratch folders shortened to `<temp>`. Android's refused write quotes only the reason.

### Mac (desktop proofs)

```
PROOF lost file access (macos aarch64)
PROOF   moved away, Write: <temp>/in/CD2/Brad_Sucks_-_07_-_Total_Breakdown.mp3 changed or was replaced. Keep the files to remove this job.
PROOF   files written then: 0
PROOF   put back, Write: Wrote 5 files to Music/Various Artists/TEST Two Discs (2008).
PROOF   Various Artists/TEST Two Discs (2008)/1-01 TEST 999,999.mp3 · Nine Inch Nails · disc 1/2 · track 1/3 · TEST 999,999
PROOF   Various Artists/TEST Two Discs (2008)/1-02 TEST 1,000,000.mp3 · Nine Inch Nails · disc 1/2 · track 2/3 · TEST 1,000,000
PROOF   Various Artists/TEST Two Discs (2008)/1-03 TEST Bad Sign.mp3 · Brad Sucks · disc 1/2 · track 3/3 · TEST Bad Sign
PROOF   Various Artists/TEST Two Discs (2008)/2-01 TEST Letting You.mp3 · Nine Inch Nails · disc 2/2 · track 1/3 · TEST Letting You
PROOF   Various Artists/TEST Two Discs (2008)/2-03 TEST Total Breakdown.mp3 · Brad Sucks · disc 2/2 · track 3/3 · TEST Total Breakdown
PROOF   originals: offered for deletion 1 time(s), kept
PROOF no service (macos aarch64)
PROOF   search: No network. Search again when connected. Your draft is kept.
PROOF   write: Wrote 5 files to Music/Various Artists/TEST Two Discs (2008).
PROOF   Various Artists/TEST Two Discs (2008)/1-01 TEST 999,999.mp3 · Nine Inch Nails · disc 1/2 · track 1/3 · TEST 999,999
PROOF   Various Artists/TEST Two Discs (2008)/1-02 TEST 1,000,000.mp3 · Nine Inch Nails · disc 1/2 · track 2/3 · TEST 1,000,000
PROOF   Various Artists/TEST Two Discs (2008)/1-03 TEST Bad Sign.mp3 · Brad Sucks · disc 1/2 · track 3/3 · TEST Bad Sign
PROOF   Various Artists/TEST Two Discs (2008)/2-01 TEST Letting You.mp3 · Nine Inch Nails · disc 2/2 · track 1/3 · TEST Letting You
PROOF   Various Artists/TEST Two Discs (2008)/2-03 TEST Total Breakdown.mp3 · Brad Sucks · disc 2/2 · track 3/3 · TEST Total Breakdown
PROOF   originals: offered for deletion 1 time(s), kept
PROOF network lost (macos aarch64)
PROOF   online search: MusicBrainz answered · 5 releases
PROOF   network lost, Write: Wrote 5 files to Music/Various Artists/TEST Two Discs (2008).  (2.8 s)
PROOF   Various Artists/TEST Two Discs (2008)/1-01 TEST 999,999.mp3 · Nine Inch Nails · disc 1/2 · track 1/3 · TEST 999,999
PROOF   Various Artists/TEST Two Discs (2008)/1-02 TEST 1,000,000.mp3 · Nine Inch Nails · disc 1/2 · track 2/3 · TEST 1,000,000
PROOF   Various Artists/TEST Two Discs (2008)/1-03 TEST Bad Sign.mp3 · Brad Sucks · disc 1/2 · track 3/3 · TEST Bad Sign
PROOF   Various Artists/TEST Two Discs (2008)/2-01 TEST Letting You.mp3 · Nine Inch Nails · disc 2/2 · track 1/3 · TEST Letting You
PROOF   Various Artists/TEST Two Discs (2008)/2-03 TEST Total Breakdown.mp3 · Brad Sucks · disc 2/2 · track 3/3 · TEST Total Breakdown
PROOF   originals: offered for deletion 1 time(s), kept
PROOF throttled (macos aarch64)
PROOF   search: musicbrainz.org isn't answering. Try again in a minute. Your draft is kept.
PROOF   cover search: musicbrainz.org isn't answering. Try again in a minute. The cover is kept as it was.
PROOF   write: Wrote 5 files to Music/Various Artists/TEST Two Discs (2008).
PROOF   Various Artists/TEST Two Discs (2008)/1-01 TEST 999,999.mp3 · Nine Inch Nails · disc 1/2 · track 1/3 · TEST 999,999
PROOF   Various Artists/TEST Two Discs (2008)/1-02 TEST 1,000,000.mp3 · Nine Inch Nails · disc 1/2 · track 2/3 · TEST 1,000,000
PROOF   Various Artists/TEST Two Discs (2008)/1-03 TEST Bad Sign.mp3 · Brad Sucks · disc 1/2 · track 3/3 · TEST Bad Sign
PROOF   Various Artists/TEST Two Discs (2008)/2-01 TEST Letting You.mp3 · Nine Inch Nails · disc 2/2 · track 1/3 · TEST Letting You
PROOF   Various Artists/TEST Two Discs (2008)/2-03 TEST Total Breakdown.mp3 · Brad Sucks · disc 2/2 · track 3/3 · TEST Total Breakdown
PROOF   originals: offered for deletion 1 time(s), kept
test result: ok. 4 passed
```

### Linux (desktop proofs)

```
PROOF lost file access (linux x86_64)
PROOF   moved away, Write: <temp>/in/CD2/Brad_Sucks_-_07_-_Total_Breakdown.mp3 changed or was replaced. Keep the files to remove this job.
PROOF   files written then: 0
PROOF   put back, Write: Wrote 5 files to Music/Various Artists/TEST Two Discs (2008).
PROOF   Various Artists/TEST Two Discs (2008)/1-01 TEST 999,999.mp3 · Nine Inch Nails · disc 1/2 · track 1/3 · TEST 999,999
PROOF   Various Artists/TEST Two Discs (2008)/1-02 TEST 1,000,000.mp3 · Nine Inch Nails · disc 1/2 · track 2/3 · TEST 1,000,000
PROOF   Various Artists/TEST Two Discs (2008)/1-03 TEST Bad Sign.mp3 · Brad Sucks · disc 1/2 · track 3/3 · TEST Bad Sign
PROOF   Various Artists/TEST Two Discs (2008)/2-01 TEST Letting You.mp3 · Nine Inch Nails · disc 2/2 · track 1/3 · TEST Letting You
PROOF   Various Artists/TEST Two Discs (2008)/2-03 TEST Total Breakdown.mp3 · Brad Sucks · disc 2/2 · track 3/3 · TEST Total Breakdown
PROOF   originals: offered for deletion 1 time(s), kept
PROOF no service (linux x86_64)
PROOF   search: No network. Search again when connected. Your draft is kept.
PROOF   write: Wrote 5 files to Music/Various Artists/TEST Two Discs (2008).
PROOF   Various Artists/TEST Two Discs (2008)/1-01 TEST 999,999.mp3 · Nine Inch Nails · disc 1/2 · track 1/3 · TEST 999,999
PROOF   Various Artists/TEST Two Discs (2008)/1-02 TEST 1,000,000.mp3 · Nine Inch Nails · disc 1/2 · track 2/3 · TEST 1,000,000
PROOF   Various Artists/TEST Two Discs (2008)/1-03 TEST Bad Sign.mp3 · Brad Sucks · disc 1/2 · track 3/3 · TEST Bad Sign
PROOF   Various Artists/TEST Two Discs (2008)/2-01 TEST Letting You.mp3 · Nine Inch Nails · disc 2/2 · track 1/3 · TEST Letting You
PROOF   Various Artists/TEST Two Discs (2008)/2-03 TEST Total Breakdown.mp3 · Brad Sucks · disc 2/2 · track 3/3 · TEST Total Breakdown
PROOF   originals: offered for deletion 1 time(s), kept
PROOF network lost (linux x86_64)
PROOF   online search: MusicBrainz answered · 5 releases
PROOF   network lost, Write: Wrote 5 files to Music/Various Artists/TEST Two Discs (2008).  (1.5 s)
PROOF   Various Artists/TEST Two Discs (2008)/1-01 TEST 999,999.mp3 · Nine Inch Nails · disc 1/2 · track 1/3 · TEST 999,999
PROOF   Various Artists/TEST Two Discs (2008)/1-02 TEST 1,000,000.mp3 · Nine Inch Nails · disc 1/2 · track 2/3 · TEST 1,000,000
PROOF   Various Artists/TEST Two Discs (2008)/1-03 TEST Bad Sign.mp3 · Brad Sucks · disc 1/2 · track 3/3 · TEST Bad Sign
PROOF   Various Artists/TEST Two Discs (2008)/2-01 TEST Letting You.mp3 · Nine Inch Nails · disc 2/2 · track 1/3 · TEST Letting You
PROOF   Various Artists/TEST Two Discs (2008)/2-03 TEST Total Breakdown.mp3 · Brad Sucks · disc 2/2 · track 3/3 · TEST Total Breakdown
PROOF   originals: offered for deletion 1 time(s), kept
PROOF throttled (linux x86_64)
PROOF   search: musicbrainz.org isn't answering. Try again in a minute. Your draft is kept.
PROOF   cover search: musicbrainz.org isn't answering. Try again in a minute. The cover is kept as it was.
PROOF   write: Wrote 5 files to Music/Various Artists/TEST Two Discs (2008).
PROOF   Various Artists/TEST Two Discs (2008)/1-01 TEST 999,999.mp3 · Nine Inch Nails · disc 1/2 · track 1/3 · TEST 999,999
PROOF   Various Artists/TEST Two Discs (2008)/1-02 TEST 1,000,000.mp3 · Nine Inch Nails · disc 1/2 · track 2/3 · TEST 1,000,000
PROOF   Various Artists/TEST Two Discs (2008)/1-03 TEST Bad Sign.mp3 · Brad Sucks · disc 1/2 · track 3/3 · TEST Bad Sign
PROOF   Various Artists/TEST Two Discs (2008)/2-01 TEST Letting You.mp3 · Nine Inch Nails · disc 2/2 · track 1/3 · TEST Letting You
PROOF   Various Artists/TEST Two Discs (2008)/2-03 TEST Total Breakdown.mp3 · Brad Sucks · disc 2/2 · track 3/3 · TEST Total Breakdown
PROOF   originals: offered for deletion 1 time(s), kept
test result: ok. 4 passed
```

### Windows (desktop proofs)

```
PROOF lost file access (windows x86_64)
PROOF   moved away, Write: \\?\<temp>\in\CD2\Brad_Sucks_-_07_-_Total_Breakdown.mp3 changed or was replaced. Keep the files to remove this job.
PROOF   files written then: 0
PROOF   put back, Write: Wrote 5 files to Music\Various Artists\TEST Two Discs (2008).
PROOF   Various Artists\TEST Two Discs (2008)\1-01 TEST 999,999.mp3 · Nine Inch Nails · disc 1/2 · track 1/3 · TEST 999,999
PROOF   Various Artists\TEST Two Discs (2008)\1-02 TEST 1,000,000.mp3 · Nine Inch Nails · disc 1/2 · track 2/3 · TEST 1,000,000
PROOF   Various Artists\TEST Two Discs (2008)\1-03 TEST Bad Sign.mp3 · Brad Sucks · disc 1/2 · track 3/3 · TEST Bad Sign
PROOF   Various Artists\TEST Two Discs (2008)\2-01 TEST Letting You.mp3 · Nine Inch Nails · disc 2/2 · track 1/3 · TEST Letting You
PROOF   Various Artists\TEST Two Discs (2008)\2-03 TEST Total Breakdown.mp3 · Brad Sucks · disc 2/2 · track 3/3 · TEST Total Breakdown
PROOF   originals: offered for deletion 1 time(s), kept
PROOF no service (windows x86_64)
PROOF   search: No network. Search again when connected. Your draft is kept.
PROOF   write: Wrote 5 files to Music\Various Artists\TEST Two Discs (2008).
PROOF   Various Artists\TEST Two Discs (2008)\1-01 TEST 999,999.mp3 · Nine Inch Nails · disc 1/2 · track 1/3 · TEST 999,999
PROOF   Various Artists\TEST Two Discs (2008)\1-02 TEST 1,000,000.mp3 · Nine Inch Nails · disc 1/2 · track 2/3 · TEST 1,000,000
PROOF   Various Artists\TEST Two Discs (2008)\1-03 TEST Bad Sign.mp3 · Brad Sucks · disc 1/2 · track 3/3 · TEST Bad Sign
PROOF   Various Artists\TEST Two Discs (2008)\2-01 TEST Letting You.mp3 · Nine Inch Nails · disc 2/2 · track 1/3 · TEST Letting You
PROOF   Various Artists\TEST Two Discs (2008)\2-03 TEST Total Breakdown.mp3 · Brad Sucks · disc 2/2 · track 3/3 · TEST Total Breakdown
PROOF   originals: offered for deletion 1 time(s), kept
PROOF network lost (windows x86_64)
PROOF   online search: MusicBrainz answered · 5 releases
PROOF   network lost, Write: Wrote 5 files to Music\Various Artists\TEST Two Discs (2008).  (2.3 s)
PROOF   Various Artists\TEST Two Discs (2008)\1-01 TEST 999,999.mp3 · Nine Inch Nails · disc 1/2 · track 1/3 · TEST 999,999
PROOF   Various Artists\TEST Two Discs (2008)\1-02 TEST 1,000,000.mp3 · Nine Inch Nails · disc 1/2 · track 2/3 · TEST 1,000,000
PROOF   Various Artists\TEST Two Discs (2008)\1-03 TEST Bad Sign.mp3 · Brad Sucks · disc 1/2 · track 3/3 · TEST Bad Sign
PROOF   Various Artists\TEST Two Discs (2008)\2-01 TEST Letting You.mp3 · Nine Inch Nails · disc 2/2 · track 1/3 · TEST Letting You
PROOF   Various Artists\TEST Two Discs (2008)\2-03 TEST Total Breakdown.mp3 · Brad Sucks · disc 2/2 · track 3/3 · TEST Total Breakdown
PROOF   originals: offered for deletion 1 time(s), kept
PROOF throttled (windows x86_64)
PROOF   search: musicbrainz.org isn't answering. Try again in a minute. Your draft is kept.
PROOF   cover search: musicbrainz.org isn't answering. Try again in a minute. The cover is kept as it was.
PROOF   write: Wrote 5 files to Music\Various Artists\TEST Two Discs (2008).
PROOF   Various Artists\TEST Two Discs (2008)\1-01 TEST 999,999.mp3 · Nine Inch Nails · disc 1/2 · track 1/3 · TEST 999,999
PROOF   Various Artists\TEST Two Discs (2008)\1-02 TEST 1,000,000.mp3 · Nine Inch Nails · disc 1/2 · track 2/3 · TEST 1,000,000
PROOF   Various Artists\TEST Two Discs (2008)\1-03 TEST Bad Sign.mp3 · Brad Sucks · disc 1/2 · track 3/3 · TEST Bad Sign
PROOF   Various Artists\TEST Two Discs (2008)\2-01 TEST Letting You.mp3 · Nine Inch Nails · disc 2/2 · track 1/3 · TEST Letting You
PROOF   Various Artists\TEST Two Discs (2008)\2-03 TEST Total Breakdown.mp3 · Brad Sucks · disc 2/2 · track 3/3 · TEST Total Breakdown
PROOF   originals: offered for deletion 1 time(s), kept
test result: ok. 4 passed
```

### Android (ManualProofTest, emulator)

```
PROOF no service (android sdk_gphone64_arm64)
PROOF   search: Offline. Your draft is kept; search again when connected.
PROOF   write: Wrote 5 files to Music/Various Artists/TEST Two Discs (2008)
PROOF   Music/Various Artists/TEST Two Discs (2008)/1-01 TEST 999,999.mp3 · Nine Inch Nails · disc 1/2 · track 1/3 · TEST 999,999 · cover
PROOF   Music/Various Artists/TEST Two Discs (2008)/1-02 TEST 1,000,000.mp3 · Nine Inch Nails · disc 1/2 · track 2/3 · TEST 1,000,000 · cover
PROOF   Music/Various Artists/TEST Two Discs (2008)/1-03 TEST Bad Sign.mp3 · Brad Sucks · disc 1/2 · track 3/3 · TEST Bad Sign · cover
PROOF   Music/Various Artists/TEST Two Discs (2008)/2-01 TEST Letting You.mp3 · Nine Inch Nails · disc 2/2 · track 1/3 · TEST Letting You · cover
PROOF   Music/Various Artists/TEST Two Discs (2008)/2-03 TEST Total Breakdown.mp3 · Brad Sucks · disc 2/2 · track 3/3 · TEST Total Breakdown · cover
PROOF throttled (android sdk_gphone64_arm64)
PROOF   search: MusicBrainz is busy. Trying again in 10 s.
PROOF   write: Wrote 5 files to Music/Various Artists/TEST Two Discs (2008)
PROOF   Music/Various Artists/TEST Two Discs (2008)/1-01 TEST 999,999.mp3 · Nine Inch Nails · disc 1/2 · track 1/3 · TEST 999,999 · cover
PROOF   Music/Various Artists/TEST Two Discs (2008)/1-02 TEST 1,000,000.mp3 · Nine Inch Nails · disc 1/2 · track 2/3 · TEST 1,000,000 · cover
PROOF   Music/Various Artists/TEST Two Discs (2008)/1-03 TEST Bad Sign.mp3 · Brad Sucks · disc 1/2 · track 3/3 · TEST Bad Sign · cover
PROOF   Music/Various Artists/TEST Two Discs (2008)/2-01 TEST Letting You.mp3 · Nine Inch Nails · disc 2/2 · track 1/3 · TEST Letting You · cover
PROOF   Music/Various Artists/TEST Two Discs (2008)/2-03 TEST Total Breakdown.mp3 · Brad Sucks · disc 2/2 · track 3/3 · TEST Total Breakdown · cover
PROOF lost file access (android sdk_gphone64_arm64)
PROOF   moved away, write: <temp>/in/CD2/brad-Brad_Sucks_-_07_-_Total_Breakdown.mp3 changed or was replaced. Keep the files to remove this job.
PROOF   put back, write: Wrote 5 files to Music/Various Artists/TEST Two Discs (2008)
PROOF   Music/Various Artists/TEST Two Discs (2008)/1-01 TEST 999,999.mp3 · Nine Inch Nails · disc 1/2 · track 1/3 · TEST 999,999 · cover
PROOF   Music/Various Artists/TEST Two Discs (2008)/1-02 TEST 1,000,000.mp3 · Nine Inch Nails · disc 1/2 · track 2/3 · TEST 1,000,000 · cover
PROOF   Music/Various Artists/TEST Two Discs (2008)/1-03 TEST Bad Sign.mp3 · Brad Sucks · disc 1/2 · track 3/3 · TEST Bad Sign · cover
PROOF   Music/Various Artists/TEST Two Discs (2008)/2-01 TEST Letting You.mp3 · Nine Inch Nails · disc 2/2 · track 1/3 · TEST Letting You · cover
PROOF   Music/Various Artists/TEST Two Discs (2008)/2-03 TEST Total Breakdown.mp3 · Brad Sucks · disc 2/2 · track 3/3 · TEST Total Breakdown · cover
PROOF network lost (android sdk_gphone64_arm64)
PROOF   online search: 5 editions
PROOF   network lost, write: Wrote 5 files to Music/Various Artists/TEST Two Discs (2008) (0.1 s)
PROOF   Music/Various Artists/TEST Two Discs (2008)/1-01 TEST 999,999.mp3 · Nine Inch Nails · disc 1/2 · track 1/3 · TEST 999,999 · cover
PROOF   Music/Various Artists/TEST Two Discs (2008)/1-02 TEST 1,000,000.mp3 · Nine Inch Nails · disc 1/2 · track 2/3 · TEST 1,000,000 · cover
PROOF   Music/Various Artists/TEST Two Discs (2008)/1-03 TEST Bad Sign.mp3 · Brad Sucks · disc 1/2 · track 3/3 · TEST Bad Sign · cover
PROOF   Music/Various Artists/TEST Two Discs (2008)/2-01 TEST Letting You.mp3 · Nine Inch Nails · disc 2/2 · track 1/3 · TEST Letting You · cover
PROOF   Music/Various Artists/TEST Two Discs (2008)/2-03 TEST Total Breakdown.mp3 · Brad Sucks · disc 2/2 · track 3/3 · TEST Total Breakdown · cover
```

### Live pass, Mac (ffprobe of `Various Artists/`)

```
TEST Two Discs (2008)/1-01 TEST 999,999.mp3 · title=TEST 999,999 artist=Nine Inch Nails album=TEST Two Discs album_artist=Various Artists date=2008 track=1/10 disc=1/2
TEST Two Discs (2008)/1-02 TEST 1,000,000.mp3 · title=TEST 1,000,000 artist=Nine Inch Nails album=TEST Two Discs album_artist=Various Artists date=2008 track=2/10 disc=1/2
TEST Two Discs (2008)/1-03 TEST Bad Sign.mp3 · title=TEST Bad Sign artist=Brad Sucks album=TEST Two Discs album_artist=Various Artists date=2008 track=3 disc=1/2
TEST Two Discs (2008)/2-01 TEST Letting You.mp3 · title=TEST Letting You artist=Nine Inch Nails album=TEST Two Discs album_artist=Various Artists date=2008 track=1/10 disc=2/2
TEST Two Discs (2008)/2-03 TEST Total Breakdown.mp3 · title=TEST Total Breakdown artist=Brad Sucks album=TEST Two Discs album_artist=Various Artists date=2008 track=3 disc=2/2
```

### Live pass, Linux (ffprobe of `Various Artists/`)

```
TEST Two Discs (2008)/1-01 TEST 999,999.mp3 · title=TEST 999,999 artist=Nine Inch Nails album=TEST Two Discs album_artist=Various Artists date=2008 track=1/10 disc=1/2
TEST Two Discs (2008)/1-02 TEST 1,000,000.mp3 · title=TEST 1,000,000 artist=Nine Inch Nails album=TEST Two Discs album_artist=Various Artists date=2008 track=2/10 disc=1/2
TEST Two Discs (2008)/1-03 TEST Bad Sign.mp3 · title=TEST Bad Sign artist=Brad Sucks album=TEST Two Discs album_artist=Various Artists date=2008 track=3 disc=1/2
TEST Two Discs (2008)/2-01 TEST Letting You.mp3 · title=TEST Letting You artist=Nine Inch Nails album=TEST Two Discs album_artist=Various Artists date=2008 track=1/10 disc=2/2
TEST Two Discs (2008)/2-03 TEST Total Breakdown.mp3 · title=TEST Total Breakdown artist=Brad Sucks album=TEST Two Discs album_artist=Various Artists date=2008 track=3 disc=2/2
```

### Live pass, Windows (ffprobe of `Various Artists/`)

```
TEST Two Discs (2008)/1-01 TEST 999,999.mp3 · title=TEST 999,999 artist=Nine Inch Nails album=TEST Two Discs album_artist=Various Artists date=2008 track=1/10 disc=1/2
TEST Two Discs (2008)/1-02 TEST 1,000,000.mp3 · title=TEST 1,000,000 artist=Nine Inch Nails album=TEST Two Discs album_artist=Various Artists date=2008 track=2/10 disc=1/2
TEST Two Discs (2008)/1-03 TEST Bad Sign.mp3 · title=TEST Bad Sign artist=Brad Sucks album=TEST Two Discs album_artist=Various Artists date=2008 track=3 disc=1/2
TEST Two Discs (2008)/2-01 TEST Letting You.mp3 · title=TEST Letting You artist=Nine Inch Nails album=TEST Two Discs album_artist=Various Artists date=2008 track=1/10 disc=2/2
TEST Two Discs (2008)/2-03 TEST Total Breakdown.mp3 · title=TEST Total Breakdown artist=Brad Sucks album=TEST Two Discs album_artist=Various Artists date=2008 track=3 disc=2/2
```

### AcoustID identification, Mac (ffprobe of `01 999,999.mp3`)

```
TAG:title=999,999
TAG:artist=Nine Inch Nails
TAG:album=The Slip
TAG:MusicBrainz Release Track Id=311f950d-9954-35ff-904c-636a2a06c276
TAG:MusicBrainz Album Id=12b57d46-a192-499e-a91f-7da66790a1c1
TAG:Acoustid Id=a9b004fe-e161-417c-9f9e-443e4525334d
```

### AcoustID identification, Windows (ffprobe of `01 999,999.mp3`)

```
TAG:title=999,999
TAG:artist=Nine Inch Nails
TAG:album=The Slip
TAG:MusicBrainz Release Track Id=311f950d-9954-35ff-904c-636a2a06c276
TAG:MusicBrainz Album Id=12b57d46-a192-499e-a91f-7da66790a1c1
TAG:Acoustid Id=a9b004fe-e161-417c-9f9e-443e4525334d
```

### SV1 red on Linux at 10f2a9e (core test before the fix)

```
10f2a9e test(core): a source put back unchanged is written on every platform
test jobs::tests::a_source_put_back_unchanged_is_written_and_a_changed_one_refused ... FAILED
thread 'jobs::tests::a_source_put_back_unchanged_is_written_and_a_changed_one_refused' panicked at core/src/jobs/tests.rs:3827:33:
called `Result::unwrap()` on an `Err` value: Invalid("<temp>/in/a.wav changed or cannot be verified. Import it again before writing.")
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 194 filtered out; finished in 0.23s
```
