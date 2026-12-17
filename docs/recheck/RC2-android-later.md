# RC2: Android selection, Undo, cleanup and wizard bugs

Checked on the Mac's emulator hdm-test (Android 16; my Pixel holds my own copy, so the runs went to the emulator).
Lines are those of commit 4c57baa. Screen dumps (uiautomator, sizes in px) and pictures are in `RC2-android-later/`.

Runs behind the proof:

- `HRX_DEVICE=emulator sh scripts/android/test-app.sh` at 48c1ba2: 16 tests, 0 failed. ScreensTest and
  QueueServiceTest passed in the same run.
- `HRX_DEVICE=emulator sh scripts/android/test-core.sh` at 48c1ba2: 16 test programs passed on sdk_gphone64_arm64,
  the host-only list skipped.
- Mutation run (`rc2-work/mutate.py`, not committed): for each entry, the fix was undone and the named tests had to
  fail with failing tests (a build that broke before the tests ran doesn't count), then all of them had to pass with
  the fix back. At a168f0e plus this branch's
  test changes: 29 mutations (25 entries and the folder fix below), every one failing its tests and passing with the
  fix. The first run found four tests that passed without their fix (B323, B329, B495, B500) and one that failed
  with it (B339); those were rewritten as the rows say.
- By hand on hdm-test with a debug build: Tag Tracks and Tag a Folder with three MP3s of The Slip, unchecking, tab
  switches, Clear All and Undo, Queue selection and removal, the release step at 100% and 130% text.

| Line | Verdict | Proof |
|---|---|---|
| B44 | met | `test_android_lane.py` `test_install_requires_a_complete_package_list_without_either_app` fails with the inventory check undone |
| B96 | met | ScreensTest and QueueServiceTest passed in one device run (above) |
| B202 | met | the core's device run passed with the host-only list skipped (above) |
| B311 | met | RC1's `rc1-original-prompt.png` shows the original-file prompt loading; `Originals.kt` is unchanged since |
| B321 | met | `MenuShellTest.originalRequiresExplicitAction` and `originalConfirmedAfterReview` fail with the second confirmation undone |
| B323 | met, test added | the guard that follows an album split landing after the queue was read had no test. New `ImportWorkTest.undoFollowsAnAlbumSplitThatLandsAfterTheQueueWasRead` fails without it |
| B325 | met | `imp2.xml`: "3 added", "Start 3 Files", Select all, Deselect all and Show files each 48 dp tall; `ImportShellTest.clearAllSaysSoAndUndoPutsThemBack`, `longPressRemovesARowWithUndo` |
| B329 | met, test strengthened | `b329-tooltip.png`: a long press on the selection icon shows its tip and opens no sheet; Help lists five import choices and "the button counts files" (`help-light.png` and `help-dark-130.png`, ScreensTest on hdm-test). `QueueShellTest.theSelectionIconExplainsItselfOnLongPress` passed without the tip, because the sheet repeats its sentence; it now also requires the sheet to stay closed |
| B331 | met | `OriginalsTest.unreadableTreeChildDoesNotHideItsReadableSibling` fails with the skip undone |
| B333 | met | `b333.xml`: one song unchecked, Queue tab, back to Import: "2 / 3", "Start 2 Files" |
| B335 | met | `ImportWorkTest.changedFolderCannotReplaceAStartedTrackEvenWhenTheCountMatches`; `QueueOffMainTest.undoStartRunsOffTheMainThread` fails with Undo moved onto the main thread |
| B337 | met | `b337.xml`: two taps 120 ms apart on Review selection leave "Remove these jobs?" open; `MenuShellTest.originalsOnlyDeletesReviewedFiles` |
| B339 | met, test fixed | `ImportWorkTest.undoRemoveAndClearRejectMissingOrReplacedTracksAndAllowRetry`; `ImportOffMainTest.addAndUndoRunOffTheMainThread` failed even with the fix (it pressed Undo before Clear All's note appeared); it now waits for the note and fails only with Undo on the main thread |
| B341 | met | `b341-before.xml`, `b341-after.xml`: a folder with one song unchecked, Clear All, Undo: "2 of 3 selected" again; `ImportShellTest.removeUndoStartsOnlyCheckedSongs`, `clearUndoStartsOnlyCheckedSongs` and two `ImportWorkTest` cases |
| B343 | met | `ImportWorkTest.staleClearAndRemoveCannotDiscardTheUncheckedCopyDuringPartialStart`, `OriginalsTest.cleanupCannotDiscardAnUncheckedRecordingWhileStartOwnsBothRows` |
| B345 | met | `OriginalsTest.cleanupUsesOneSnapshotWhenIdentificationSplitsAnAlbum` |
| B405 | met | `MenuShellTest.helpIsHelpMd` fails with desktop split text put back; `help-light.png` has none |
| B425 | met | `b425.xml`: Cancel at 347 dp above Remove from Queue at 403 dp; `QueueShellTest` |
| B441 | met | `b441.xml`: Queue and Next: Tags under the steps are 48 dp tall; `JobShellTest` |
| B485 | met | `b485.xml`: another pressing chosen, Next asks "Use this version?"; `ReleasePickerTest.changingVersionSurvivesNextAndBack` |
| B487 | met | `b487.xml` at 130%: "Keep current version" above "Use and continue", the question at 194 dp as at 100%; `ReleasePickerTest.largeTextKeepsTheCurrentVersionFirstAndTheQuestionHigh` |
| B489 | met | `QueueShellTest.bulkSelectionRechecksTheReviewedSnapshot` |
| B491 | met | `ReleasePickerTest.songsRequireAnAcceptedReleaseBeforeTags`, `missingCandidatesKeepSongsOnRelease` |
| B493 | met | `TagPreviewTest` fails with the match check undone |
| B495 | met, test added | the picture test passed without the fix. New `JobShellTest.theReleasePromptKeepsClearOfBackAndNext` (8 dp or more between Next and the prompt) fails without it. The emulator's album always had a release, so the prompt couldn't be reached there |
| B497 | met | `TagPreviewTest.savedEditionNeedsItsLookupAfterRestart`, `previewRecoversWhenIdentificationFinishes` |
| B500 | met, test added | the 130% picture's line ("1 split point to check") fits on one line either way. New `JobShellTest.aLongStateLineWrapsWholeAtLargeText` fails when the line is held to one; `job-split-dark-130.png` from ScreensTest shows "2 split points to check" on two lines |
| B539 | met | `real::tests::manual_cuts_use_decoded_duration_even_before_a_lookup` fails with the fix undone |
| B549 | met | the same test, with the second decode put back |

Found here (bugs.d/recheck-rc2-android-later.md): Tag a Folder rejected a folder of songs another app had put in
Music ("Couldn't add: reason=No audio files in that folder"), fixed: `LocalFilesTest.aSharedFolderWhoseSongsThePathHidesIsCopied` failed
before and passes after, and `folder-import-fixed.xml` shows the same folder adding 3 songs. Still open: Tag Tracks
shows each song under its copy folder's number, and error notes show the core's English text.
