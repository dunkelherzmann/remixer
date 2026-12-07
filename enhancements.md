# Enhancements

Herbert's requests, in order. Ticked once shipped.

## 2026-12-06: the app, Herb's Remixer

- [ ] Android app, local, that takes a long audio track (e.g. an album exported as one file) and splits it into individual tracks, by single-track length and automatic detection of track end / pause / next track start.
- [ ] Queries free online databases to add the right tags to the MP3 files.
- [ ] Shazam-like automatic detection at various parts of the long track to identify the whole album, then the single tracks of that album (one song can exist on different albums).
- [ ] Works with a single track, a bundle of tracks, or one long album track that needs splitting and then tagging.
- [ ] All the suggested features (Herbert, "Yes, all of them", 2026-12-06): candidate releases with scores to pick from; preview before writing tags, low-confidence tracks marked unmatched; cut points re-snapped to silence near the matched release's track offsets; waveform editor for cuts; vinyl sides and multi-disc sets; MusicBrainz IDs in the tags; cover art embedded at a chosen size; CUE sheet import/export; rate-limited request queue running large batches in the background; gap/silence trimming and optional vinyl click removal; timestamped tracklist export for DJ mixes. No paid recognition services (cost).
- [ ] A long track's file name (or tags) may hold the artist and album name in part or in full: use it when useful to find the release.
- [ ] Single tracks and a bunch of tracks may belong to the same album or to several: group them by album and identify each group.
- [x] Approve the recommended defaults (Herbert, "Approve recommendations", 2026-12-06): click removal kept, off by default, asking when turned on; single tracks tagged as copies; "Split Anyway" as the filled button; three ways to add (Split One Long File, Tag Tracks, Batch). Spec and mockups approved.
- [ ] Two names (Herbert, "Herb's Remixer for long name and Remixer for short name", 2026-12-06): "Herb's Remixer" wherever the full name shows (About, spec, docs), "Remixer" as the short name Android shows (home-screen label and the app's other Android labels). Repo: github.com/dunkelherzmann/remixer.
- [ ] Wherever text points at an Android list (Share sheet, launcher, Settings ▸ Apps), it says "Remixer", as the list does: the Import hint becomes "Or share files to Remixer from any app." (the Commander settling the Designer's weigh for Herbert's two names, 2026-12-06).

## 2026-12-07: checks

- [x] Check runs use every worker (Herbert, through the Overlord, 2026-12-07): `scripts/check.sh` runs the Rust and Android checks on the Linux worker in its own slot, so the Mac's slot stays free; the Mac only when Linux is marked down. Roborazzi's pictures stay recorded on the Mac and are compared on Linux within a stated tolerance.
- [ ] **Core: cutting without re-encoding (crew piece R10)** (branch feat/r10-cut, 2026-12-07). Done: `core/src/cut` cuts WAV on the exact sample, FLAC on the nearest frame, MP3 (Xing/LAME delay and padding) and M4A (edit list) on the exact sample, all matching ffmpeg's decode of the source exactly (`core/tests/cut.rs`). Left: Vorbis (ffmpeg ignores the first page's start trim: start at the nearest packet boundary), Opus (a 0.077 difference after the 80 ms pre-roll to measure), `docs/cut-proof.md`, review, check and landing.
  - [ ] Android
