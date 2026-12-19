# Enhancements

My requests in order. Ticked once shipped.

## 2026-12-06: the app, Herb's Remixer

- [x] Android app, local, that takes a long audio track (e.g. an album exported as one file) and splits it into individual tracks, by single-track length and automatic detection of track end / pause / next track start.
  - [x] Android
- [x] Queries free online databases to add the right tags to the MP3 files.
  - [x] Android
- [x] Shazam-like automatic detection at various parts of the long track to identify the whole album, then the single tracks of that album (one song can exist on different albums).
  - [x] Android
- [x] Works with a single track, a bundle of tracks, or one long album track that needs splitting and then tagging.
  - [x] Android
- [x] All the suggested features ("Yes, all of them", 2026-12-06): candidate releases with scores to pick from; preview before writing tags, low-confidence tracks marked unmatched; cut points re-snapped to silence near the matched release's track offsets; waveform editor for cuts; vinyl sides and multi-disc sets; MusicBrainz IDs in the tags; cover art embedded at a chosen size; CUE sheet import/export; rate-limited request queue running large batches in the background; gap/silence trimming and optional vinyl click removal; timestamped tracklist export for DJ mixes. No paid recognition services (cost). Shipped and proven on the emulator (R40, docs/test-results.md). The December 15 update adds CUE input and optional click removal for MP3 splits.
  - [x] Android
- [x] A long track's file name (or tags) may hold the artist and album name in part or in full: use it when useful to find the release.
  - [x] Android
- [x] Single tracks and a bunch of tracks may belong to the same album or to several: group them by album and identify each group.
  - [x] Android
- [x] Approve the recommended defaults ("Approve recommendations", 2026-12-06): click removal kept, off by default, asking when turned on; single tracks tagged as copies; "Split Anyway" as the filled button; three ways to add (Split One Long File, Tag Tracks, Batch). Spec and mockups approved.
  in part superseded by E92 (2026-12-16): Import offers five ways to add, not three.
- [x] Two names ("Herb's Remixer for long name and Remixer for short name", 2026-12-06): "Herb's Remixer" wherever the full name shows (About, spec, docs), "Remixer" as the short name Android shows (home-screen label and the app's other Android labels). Repo: github.com/dunkelherzmann/remixer.
  - [x] Android
- [x] Wherever text points at an Android list (Share sheet, launcher, Settings ▸ Apps), it says "Remixer", as the list does: the Import hint becomes "Or share files to Remixer from any app." (the Commander settling the Designer's weigh for my two names, 2026-12-06).
  - [x] Android

## 2026-12-07: checks

- [x] Check runs use every worker (through the Overlord, 2026-12-07): `scripts/check.sh` runs the Rust and Android checks on the Linux worker in its own slot, so the Mac's slot stays free; the Mac only when Linux is marked down. Roborazzi's pictures stay recorded on the Mac and are compared on Linux within a stated tolerance.
- [x] **Core: cutting without re-encoding (crew piece R10)** (branch feat/r10-cut, 2026-12-14). `core/src/cut` writes a track from the source between two points in its own format, its packets copied: WAV, MP3, M4A and Opus on the exact sample, FLAC at the nearest frame, Vorbis from the nearest packet. Proved against ffmpeg's and Apple's decoders (`docs/cut-proof.md`, `core/tests/cut.rs`).
  - [x] Android
- [x] The work is local only (2026-12-14: "begin local-only - no github work of mixer"): `scripts/check.sh` sends the commit under test to the Linux clone over the local network (`scripts/send-commit.sh`) instead of having Linux fetch it from GitHub, and makes the clone the same way when it's missing. Branches are committed, not pushed, and land on the Mac's trunk with land.sh.
- [ ] Tests on the Pixel (2026-12-14: "why not run tests on my pixel instead of the linux worker?"): `scripts/android/test-app.sh` (instrumented tests) and `test-core.sh` (hrx-core's tests built for arm64) run on my Pixel on the Mac's USB, and on the Mac's emulator when the phone is busy, unplugged, hot or locked (slot.py's `android-any`, `slot-lane.sh`). They never enter my PIN, touch only Herb's Remixer, and remove the test app and copied files afterwards. Linux keeps `scripts/check.sh`.
  - [ ] Android
  I verified the Pixel safeguard and simulated routing. I still need both device suites on a live target.

- [x] Finish Herb's Remixer (2026-12-15), including CUE import and click removal.
  - [x] Android
- [x] Remove Back Up and Restore from Backup (2026-12-15). The later request below also retires Trash.
  - [x] Android
- [x] Remove from Queue for finished jobs (2026-12-15). Keep History and offer the file choice below.
  - [x] Android
  superseded by E124 (2026-12-16): a finished job leaves the Queue and there is no History.

- [x] Remove the Trash bin (2026-12-15). When removing a finished job, ask whether to Keep files or Delete files permanently. Cancel leaves everything in place. Only files generated by that job can be deleted here.
  - [x] Android
  in part superseded by E124 (2026-12-16): the Keep/Delete files question went with it.
- [x] After a successful job, ask whether to remove the original source file (2026-12-15). Keep the original unless I explicitly choose removal. Protect in-place edits and originals still needed by another job.
  - [x] Android
- [x] 2026-12-16 (Android): **Push Remixer to GitHub and publish the latest APK.** Version 0.1.311 ([retired](docs/releases-retired.md)) includes a signed APK, its checksum and instructions for installing and updating, including the warning about private test builds.
  - [x] Android
  Published in [v0.2.2](https://github.com/dunkelherzmann/remixer/releases/tag/v0.2.2) (release 488224923), 2026-12-18: the APK, its checksum and install notes. I downloaded every file from releases/latest and all checksums matched. The APK is versionCode 200002 and is signed with the same certificate as the Pixel's 0.1.434, so it updates that copy.

## 2026-12-16

- [ ] Bring Remixer's recording, tagging and queue tools to the desktop. Start on Linux, scaffold macOS and Windows and build all three together if the extra work is small. Otherwise wait for approval before porting beyond Linux.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [x] Verified the private Android build on the Pixel 10. The installed 0.1.357 APK matches the local build byte for byte.
  - [x] Android
  superseded by E103 (install the new version everywhere).
- [x] Compare ceorkm/mobile-app-ui-design with desktop alternatives using both sets of Codigus lenses. Show a proposed direction for Import and Split.
  - [x] Linux
  - [x] macOS
  - [x] Windows
- [ ] Give the desktop app a finished appearance across all views. Review the proposed design before applying it.
  - [ ] Linux
  - [ ] macOS
  - [ ] Windows
  Not met in RC8f (docs/recheck/RC8-desktop-look.md): Review & save centres its columns and compact Find album ends on half a row (RC8g).
- [x] Push Remixer to GitHub and add the desktop packages to Releases with installation instructions and checksums.
  - [x] Linux
  - [x] macOS
  - [x] Windows
  Published in [v0.2.2](https://github.com/dunkelherzmann/remixer/releases/tag/v0.2.2), 2026-12-18. Each package was built on its own computer. The public install scripts verified the checksums and installed 0.2.2 on the Mac, on Linux (Flatpak) and on Windows (Program Files, all users).
- [ ] Clear the desktop queue in one operation. Select all, deselect all or choose individual jobs.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Match the phone's desktop-relevant workflows. Split and tag one long recording, tag a folder of songs from one or several albums, and process recordings and songs together in a batch.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Organize a music collection from a single folder. Find long recordings, untagged albums and loose songs in subfolders and write reviewed tracks under the system Music folder using the phone's naming scheme.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Use a fresh organized copy for sources already under Music, then let me choose which originals to delete after verifying the output.
  - [ ] Android
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Offer Select all and Deselect all wherever several files are listed.
  - [ ] Android
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Bring mixed library imports, album and loose track tagging, queue clearing and original selection to mobile and desktop.
  - [ ] Android
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Study apps that fetch and embed lyrics and assess which features Remixer can adopt at no cost.
  I found the LRCLIB recommendation but could not find the comparison of lyrics tools.
- [ ] Select all, deselect all and clear History on every platform. Keep music and queued jobs.
  - [ ] Android
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  superseded by E124 (stop keeping History).
- [ ] Install the new version on every machine and the Pixel. Save a verified APK on the NAS and remove superseded builds.
  - [x] Android
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I verified the Mac and Pixel installs and the NAS copy. Linux and Windows did not answer.
- [ ] Start the desktop visual redesign with the proposed Import and Split views, navigation and clearer tag comparisons.
  - [ ] Linux
  - [ ] macOS
  - [ ] Windows
  Not met in RC8f (docs/recheck/RC8-desktop-look.md): Import, Split and the navigation are as proposed on all three, but Review & save centres every column of its tables, against the mockups (RC8g).
- [x] Refine the secondary desktop screens and exercise the workflows on macOS and Windows.
  - [x] Linux
  - [x] macOS
  - [x] Windows
  Met in RC8f (docs/recheck/RC8-desktop-look.md): Settings, Help, About, Queue and the confirmations pass on all three, and the tour drives every step on each.
- [ ] Compare track splitting and identification with three lenses. Offer release timings when a long recording matches the album total, alongside Detect Silence.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [x] Make desktop navigation easier to follow using conventions from overlapping music apps and match the appearance of my other desktop apps.
  - [x] Linux
  - [x] macOS
  - [x] Windows
- [ ] Stop keeping History and remove successfully finished jobs from the queue. Keep generated files and unfinished work.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  - [ ] Android
- [ ] Guide each job through distinct steps with a clear next action and a way back. Follow the workflow conventions of similar music apps.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  - [ ] Android
- [ ] Follow the conventions of music matching and tagging apps for Next and Back. Keep manual corrections when returning to the same album.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Enter a track count and type track start and end times directly in Check cuts, even when silence detection misses transitions.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [x] Use `com.dnklhrzmnn.herbsremixer` as the Android ID and update source paths, documentation and any pictures that show it.
  - [x] Android
- [x] 2026-12-17: **Write in my voice.** Use first person in trackers and other text I write. Use `dunkelherzmann` wherever I need to identify myself.
- [x] 2026-12-16 **Look up lyrics through LRCLIB, opt-in.** The lyrics study found LRCLIB costs nothing: look up only when I turn it on, keep lyrics a track already has, and let me review uncertain matches. Waits on my approval to build.
  - [x] Android
  - [x] Linux
  - [x] Windows
  - [x] macOS
  Settings ▸ Look up lyrics on LRCLIB (off by default) finds plain lyrics at Review & save; unsure matches wait in a chooser, an outage reads LRCLIB not reached and tries again, and found or chosen words go in the one tag write. The live checklist passes on the Mac, Linux, Windows and the Pixel ([proof](docs/proof/lyrics.md)).
- [x] 2026-12-17 **Republish the GitHub release with the new app ID.** v0.1.311, the Latest release, still carried the old app ID. "Retire the old releases carrying my name; publish the latest version under the new naming convention."
  - [x] Android
  The latest release ships every platform with `com.dnklhrzmnn.herbsremixer` on Android. I retired v0.1.311 ([retired releases](docs/releases-retired.md)).

- [ ] 2026-12-17 **Update itself from GitHub.** "make immich2 capable of checking for updates on my github profile and to update itself using the latest newest release available on my github", then "in fact, this request applies to all of our apps". Immich² first, then this app, with the wording and steps of Herb's Download Manager's Check for Updates.
  - [ ] Mac
  - [ ] Linux
  - [ ] Windows
  - [ ] Android
  I could not verify an update flow on any platform. Immich² comes first.
- [x] 2026-12-17 **Flatpak ID to `com.dnklhrzmnn.herbsremixer` with a `~/.var/app` data move.** The Mac bundle and the Flatpak now use `com.dnklhrzmnn.herbsremixer`, like Android. The installers close and replace a copy with the old `org.herbsremixer.app` ID; on Linux they first move my queue and settings into the new app's `~/.var/app` folder, and keep them if the new folder already exists.
  - [x] Linux
- [x] 2026-12-17 (Mac, Linux, Windows, Android): **Tag by hand and choose online matches.** Compare taggers and let me search free databases myself when automatic tagging fails. Apply shared album, artist, cover and year once, then type each track name.
  - [x] Mac
  - [x] Linux
  - [x] Windows
  - [x] Android
  The same two-disc album was finished by hand on all four with no service, with MusicBrainz throttled, with a song moved away before the write and with the network lost, plus a live pass on a test copy of each desktop (`docs/proof/manual-tagging.md`).
- [x] 2026-12-18 (Mac, Linux, Windows): **AcoustID app key in every desktop build.** "ensure we are using any and all id services we can use from the get go", then "Yes, include it": my own installs and public releases carry the app key, as on Android, so fingerprint lookups work out of the box. The personal user key in Settings stays an optional field.
  - [x] Mac
  - [x] Linux
  - [x] Windows
  Installed 0.1.602 with the key on the Mac and Windows and as the Linux Flatpak; on Linux a test copy identified an untagged, renamed copy of Brad Sucks' "Bad Sign" by fingerprint.
- [x] 2026-12-17 (Mac, Linux, Windows): **One-line installers.** "Along with providing the installation files themselves as releases, can you add the following approach for all windows apps? irm https://github.com/dunkelherzmann/herbs-download-manager/releases/latest/download/install-windows.ps1 | iex. Also, can you create a macos and linux equivalent single-liner installer that gets the binary from our github repo and installs a local copy just like the irm / iex windows approach does?"
  - [x] Mac
  - [x] Linux
  - [x] Windows
- [ ] 2026-12-18 (Mac, Linux, Windows, Android): **Start times by default, end times optional, in manual timing.** "remixer has 00:00:00:0000 for manual track splitting which I understand as hh:mm:ss:miliseconds but, do songs in real world actually get split at the milisecond? isn't having miliseconds redundant? If we are setting the number of tracks manually we only need each track's start time since the previous track would normally end where the new one starts, right? make defining track start time the norm and track end time as an optional setting that's enabled only when the user wants to use it, could be via a tiny button or check box. Show me some drafts of both options for approval", then "ok, then leave time fractioning as it is but work on the end time settings like you said". I type only each track's start, and the track before it ends there. An end time is an opt-in setting that leaves a gap before the next start. The time field keeps its current format. Drafts of two options wait for my approval: A, an End time check box on each row; B, one Set end times toggle for the whole window. <!-- humanize: ok -->
  - [x] Mac
  - [x] Linux
  - [x] Windows
  - [ ] Android
