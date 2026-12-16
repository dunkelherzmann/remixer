# Why Forgotten Gods stopped at six tracks

Five quiet gaps gave Remixer six sections. [Cryo Chamber](https://cryochamber.bandcamp.com/album/forgotten-gods) lists 11 tracks totalling 50:01. The local recording lasts 50:05.219. Its saved queue entry and the selected MusicBrainz edition (bebdeebf-7e18-4c8c-83db-83be88a779b3) agree on the album name. That makes the release a useful starting point for ten cuts.

## Compare

References below use Remixer before the fix at ae3e25b and a read-only shallow checkout of [Picard at 49d7226](https://github.com/metabrainz/picard/tree/49d72263e2d245f0e81423a5798e9bb9f8af27d1). The comparisons concern this workflow alone.

- **Worse at switching methods.** [mp3splt](https://manpages.debian.org/bookworm/mp3splt/mp3splt.1.en.html) accepts a timing list and optionally searches nearby for silence. Remixer already calculates release points, but the desktop button offers one action. Restoring any nonempty set of cuts marks them as manual. Detect Silence also goes through the manual edit path when it changes the cuts. Picking a release then retains the old points. Read in desktop/src/job.rs:1088, core/src/jobs/mod.rs:775 and 1345, ffi/src/real.rs:684 and 1248, core/src/jobs/pipeline.rs:175–185. This explains why a successful search could leave six sections.
- **Same basic silence test.** [Audacity](https://www.audacityteam.org/manual/analyzers/label-sounds/) looks for sound separated by sufficient quiet. Remixer places a cut at each qualifying gap's midpoint (core/src/split/mod.rs:89–98). A continuous transition can escape this test in both tools. That is an inference about the method.
- **Same distinction between identity and timing.** [Picard scans files](https://picard-docs.musicbrainz.org/en/latest/config/options_fingerprinting.html) and its matching code prioritizes IDs, compares durations and falls back to metadata similarity (picard/album.py:1044–1087). Remixer can fingerprint segments after choosing cuts and score candidates with lengths and fingerprint votes (core/src/jobs/pipeline.rs:222, core/src/identify/mod.rs:10). Neither comparison establishes an exact transition inside a continuous mix.
- **Better suited to one continuous file than Picard's file matcher.** Picard's loop chooses a target for each existing file (picard/album.py:1051–1087). Remixer can derive several boundaries from one file, marking estimates where no quiet gap exists (core/src/split/mod.rs:179–205). Picard tests release similarity (test/test_matching.py:92–122), while Remixer tests end limits and nine boundaries on a known album (core/tests/split.rs:404 and 597). The advantage here is inferred from those specific paths.

## Decide

1. **Adapt the timing-list approach now.** Small desktop change. Offer a separate action naming the resulting track count and preserve the choice to keep existing cuts. This directly addresses the six-section job. Keep silence detection available.
2. **Transform the selected release into an ordered split now.** Moderate work in the shared engine. For complete positive durations, allow a total difference up to the smallest of ten seconds, one second per track and one percent of the recording. This local policy admits the observed 4.219 seconds. Anchor cuts to cumulative times so one adjustment cannot move every later cut. Review estimates and use the explicitly chosen order for tags. Protect cue sheets.
3. **Reject adopting Picard's individual-file tolerance for whole albums.** Picard's [default two-second tolerance](https://picard-docs.musicbrainz.org/en/latest/config/options_matching.html) applies to individual files and still permits weaker matches. A hard two-second limit on the album total would reject this recording. No code or services need to be added.

## What remains uncertain

The indexed [video description](https://www.youtube.com/watch?v=3TnGiZLxb5U) places the second track at 4:32. The label durations give 4:42. Both give 45:21 for the last track. The player and the exact audible transitions could not be verified. Listen around the proposed cuts before writing, especially at fades. No outside code was run or copied.
