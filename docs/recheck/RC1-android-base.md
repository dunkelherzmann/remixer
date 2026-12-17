# RC1: Android, the first app and its R-piece bugs

Checked on the Mac's emulator hdm-test (Android 16; my Pixel holds my own copy, so the runs went to the emulator).
Lines are those of commit 4c57baa. Pictures are in `RC1-android-base/`.

Runs behind the proof:

- `HRX_DEVICE=emulator sh scripts/android/test-app.sh` at cfdaf43 (0.1.439): 15 tests, 0 failed, none skipped.
  EndToEndTest's six run against the real AcoustID, MusicBrainz and Cover Art Archive with The Slip and Brad Sucks.
  ScreensTest took the device pictures named below.
- At 78f87a3, after the fixes below: `HRX_DEVICE=emulator sh scripts/android/test-app.sh`: 16 tests, 0 failed
  (LabelTest added); `./gradlew :app:recordRoborazziDebug` ran every Android unit test: 0 failed.
- `cargo test -p hrx-core -p hrx-ffi --no-fail-fast` on the Mac at cfdaf43: 404 passed, 0 failed, 4 ignored.
- By hand on hdm-test with a debug build: the Share sheet, Settings ▸ Apps, a picked file, the original-file
  question and click removal.

| Line | Verdict | Proof |
|---|---|---|
| E7 | met | `EndToEndTest.aLongAlbumIsSplitIdentifiedTaggedAndWritten`: the 43-minute file splits into its ten tracks; `job-split-light.png` |
| E9 | met | the same test and `sixSingleTracksAreTaggedAsCopies`: title, artist, album and track number read back from MusicBrainz |
| E11 | met | `aLongAlbumIsSplitIdentifiedTaggedAndWritten` identifies The Slip from its pieces; `job-release-light.png` (score 92, 6 other releases) |
| E13 | met | `RealBackendTest.aTrackIsIdentifiedAndWrittenAsATaggedCopy` (one track), `sixSingleTracksAreTaggedAsCopies` (a bundle), the long-file test |
| E15 | met | candidates with scores: `job-release-light.png`; preview and Unmatched: `job-tags-light.png`, `tags-ask.png`; snapping and waveform: `job-split-light.png`; sides and discs: `model::tests::tracks_are_numbered_per_side_or_disc`; cover size: `jobs::tests::changing_cover_size_after_lookup_writes_the_reviewed_size`; CUE: `real::tests::cue_cuts_and_titles_survive_identification_and_write`; rate limit: `net::limiter::tests::*`; trim and click removal: `jobs::tests::click_removal_only_reencodes_split_mp3s_when_enabled`; tracklist: `EndToEndTest.aMixGetsATracklist` |
| E17 | met | `import-light.png`: the row reads "Nine Inch Nails · The Slip" from the file name; `jobs::tests::mixed_import_uses_each_albums_own_hints` |
| E19 | met | `EndToEndTest.aMixedFolderIsGroupedByAlbum`: one folder, two albums, two jobs, both written |
| E21 | met (in part superseded) | click removal off and asking when turned on: `rc1-click-ask.png`; copies: `sixSingleTracksAreTaggedAsCopies`; Split Anyway filled: `tags-ask.png`. "Three ways to add" is superseded by E92 (2026-12-16): Import now offers five, `rc1-import-empty.png` |
| E22 | not met, fixed | Settings ▸ Apps and the Share sheet said "Herb's Remixer" (`rc1-settings-app-info.png`, `rc1-share-sheet.png`): the application's label was the long name. Now `app_name_short`; `LabelTest.androidListsShowTheShortName` failed before and passes after; `rc1-settings-app-info-after.png`, `rc1-share-sheet-after.png` |
| E24 | not met, fixed | the Share sheet listed "Herb's Remixer" over "Remixer", so the Import hint didn't match the list. Same fix and test as E22 |
| E30 | met | `core/tests/cut.rs`: `wav_cuts_on_the_exact_sample`, `mp3_cuts_on_the_exact_sample_for_a_gapless_decoder`, `m4a_cuts_on_the_exact_sample_through_its_edit_list`, `ogg_opus_cuts_on_the_exact_sample_after_its_pre_roll`, `flac_cuts_on_the_nearest_frame_boundary`, `ogg_vorbis_starts_on_the_nearest_packet_boundary`, `apples_decoder_plays_the_same_samples` |
| E36 | met | the e2e suite above; CUE input: `cue_siblings_work_from_either_pick_and_invalid_pairs_leave_no_row`; click removal: `rc1-click-ask.png` and `declick` tests |
| E38 | met | `menu-light.png`: Settings, Help, About, Quit; no backup strings left in `res/` |
| E40 | superseded | by E124 (2026-12-16): a finished job leaves the Queue by itself and there is no History. Seen: after Write Tags the Queue read "No jobs" |
| E43 | met (in part superseded) | no Trash anywhere (`menu-light.png`); the Keep/Delete files question went with E124 |
| E45 | met | `rc1-original-prompt.png`: after writing a picked file, "Keep original" is the default and nothing is selected; the original stayed in Music/rc1in |
| E142 | met | the emulator lists `com.dnklhrzmnn.herbsremixer`; a `git grep` for the old app ID finds nothing outside the trackers |
| B11 | superseded | by E124: no History |
| B12 | superseded | by E38: backup removed |
| B13 | superseded | by E38 |
| B14 | met | `quit-dark-130.png`, `help-dark-130.png`, `about-dark-130.png` from ScreensTest; the backup notes went with E38 |
| B15 | met | `jobs::tests::a_tracklist_the_music_folder_refuses_goes_to_documents`; on the device `aMixGetsATracklist` (Documents/…tracklist.txt) and the long-file test (Documents/Nine Inch Nails/The Slip (2008)/cover.jpg) |
| B16 | met | `ImportOffMainTest.addRunsOffTheMainThread` (fails when Add runs on the main thread) |
| B17 | met | a shared file's private copy (files/imports/…/Bad_Sign.mp3) was gone once its job was written |
| B18 | met | `jobs::tests::a_written_jobs_cue_sheet_keeps_its_titles_after_a_restart` |
| B19 | met | `QueueServiceTest.theLastJobLeavingStopsTheService` |
| B20 | met | shared a song, pressed Start, force-stopped the app: after reopening, the job still had its copy and identified it (`rc1-shared-after-kill.png`) |
| B21 | met | `real::tests::cue_siblings_work_from_either_pick_and_invalid_pairs_leave_no_row`, `cue_cuts_and_titles_survive_identification_and_write` |
| B22 | superseded | by E124: no Undo after a write |
| B23 | met | track 1 of The Slip is 1:25 on Import, Split and Tags (`import-light.png`, `job-split-light.png`, `job-tags-light.png`) |
| B24 | met | `quit-light.png`: "It waits for you."; Spanish `menu_quit_one_waiting`: "Te espera." |
| B25 | not met, fixed | country names are right ("Worldwide"), but "Digital Media" broke across lines (`job-release-light.png`). The spaces inside an item now don't break; `ReleaseModelTest` failed before and passes after |
| B26 | met | off knob and edge #5F6368 on #ECEEF0 and white: 5.2:1 and 6.1:1 light; #BDBDBE on #3C4043 and #202124: 5.6:1 and 8.6:1 dark |
| B27 | met | `import-light.png`, `job-release-light.png`: the title sits right under the status bar |
| B28 | superseded | by E43: no Trash |
| B29 | met | `job-split-light.png`: circular Undo and Redo arrows |
| B30 | met | `queue.png`: a one-track job is titled "1 track" |
| B31 | superseded | by E43 |

Found while checking (new bug, in `bugs.d/recheck-rc1-android-base.md`): the version list shows MusicBrainz's
placeholders "[no label]" and "[no label] [none]". Fixed: `ReleaseModelTest.musicBrainzPlaceholderLabelsAreLeftOut` failed before and passes
after.
