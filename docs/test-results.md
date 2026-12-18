# Test results

What was run on a device, on what, and what it showed. Newest first.

## 2026-12-18: Back on About and Help after the Edit Tags tests (AF1)

On hdm-test (Android 16), `ScreensTest` pressed Back on About after `ManualEditorDeviceTest`, and About stayed
open. `mCurrentFocus` showed MainActivity, but that was About's own dialog window, which has the activity's name.
The dialog held focus in failing and passing runs alike, and the window and input dumps matched.

The fault needed `anAlbumFieldStaysInViewWhileARowIsOpen`, which ends with the keyboard up, plus any test before it
in the same process: either test alone passed. When that test hides the keyboard before its activity ends, the
failing order passes. No usual path in the app ends its window that way, and `AboutFocusTest` found no fault on the
nearest paths a person can take. Three times in one run, it brought up the keyboard in a Settings sheet, went Home
and back, turned the phone, cancelled the sheet, left Settings by its ←, then pressed Back on About and on Help. So
this came from the test (its own ComponentActivity ending), not the app.

## 2026-12-15: job and source removal

The Pixel 10 ran the Android core suite and seven app tests. In the queue service test a CUE-based tracklist
finished while the screen was off. The notification changed, removing the job kept the tracklist and History,
and draining the queue stopped the service and removed its notification.

The Rust interface tests used WAV recordings to check both removal choices. Keep files left the copy available
for History Undo. Delete files removed the copy and preserved the original bytes. A separate Android JVM test
used a test document provider to check the source prompt. A shared source, changed recording or missing output
blocked deletion. Reimporting a replacement at the same path did not transfer consent to it. The positive
case removed only the test document. No personal recordings were used.

The emulator passed the six live audio scenarios below and the screen tour. The host tests interrupted a copy,
replaced an output and retried a failed write. The replacement survived. Repeated failures left no private audio
behind. With an old write journal still on disk, restarting the app preserved the finished tracks even when the
test had already deleted the original and removed the job with Keep files. Change Release refused a different
playable recording at the same path and kept all the earlier tracks.

The R40 notes below describe an earlier build with Trash and backup controls.

## 2026-12-15: end to end on hdm-test (R40)

The app's work from added files to written, tagged files and back, on the real backend (hrx-core through hrx-ffi),
with live AcoustID and MusicBrainz lookups and the proof's free test audio (docs/proof.md): Nine Inch Nails' "The
Slip" as archive.org's MP3s and as one long 320 kb/s MP3 made from them by ffmpeg (`test-slip-album.mp3`, as
`core/tests/split.rs` makes it), and two tracks of Brad Sucks' "Out Of It". Tags were checked with Android's own
reader (MediaMetadataRetriever), not the core's.

Device: hdm-test, the Mac's emulator (Android 16, arm64, `sdk_gphone64_arm64`). The brief named it, and the tests
write into the shared Music and Documents folders, which my Pixel should not get.

| Test (`android/app/src/androidTest/…/EndToEndTest.kt`) | What it proves | Result |
|---|---|---|
| aLongAlbumIsSplitIdentifiedTaggedAndWritten | The Slip as one 43:51 file: 9 split points, release "The Slip", 10 tracks `Music/Nine Inch Nails/The Slip (2008)/01 999,999.mp3` … each with its title, artist, album and number; cover.jpg under Documents; source unchanged; Undo sends all 11 files to the Trash | passed |
| sixSingleTracksAreTaggedAsCopies | archive.org's six MP3s (unsynchronised ID3v2.3 tags) tagged as copies and read back; sources unchanged; Undo | passed |
| aMixedFolderIsGroupedByAlbum | a folder with the long file and two Brad Sucks tracks becomes two jobs (split; Out of It), both written, both undone | passed |
| aMixGetsATracklist | the long file with Tracklist only: 10 lines `00:00 Nine Inch Nails – 999,999` …, the .txt under Documents, History says so, its cue sheet has the titles; Undo | passed |
| theQueueSurvivesAnAppKill | the data folder as a kill leaves it right after Start, opened by a new backend: the job is there and runs to Ready to write | passed |
| aJobWaitsOfflineAndGoesOnOnline | Wi-Fi and mobile data off: the job waits to retry (not failed for good); back on, it goes on by itself to Ready to write | passed |

`ScreensTest` opened the installed debug app on the same emulator, filled its own queue the same way, and took every
screen light and dark (Import, Queue, History, Menu, Settings, Trash, About, Help, Quit, the job's Split, Release and
Tags steps) plus About, Help and Quit dark at 130% font; it passed, and the Designer judged the pictures beside the
mockups.

Not tested: the app killed by the system for real (the test runs inside the app's process, so the kill is the data
folder as a kill leaves it); the backup Toasts and Back Up…/Restore through Files' picker; the phone (Pixel 10).

### Running them again

```sh
. scripts/android/env.sh
sh scripts/android/emulator.sh          # hdm-test, if it isn't running
c=~/Library/Caches/herbs-remixer/test-audio   # made by the core's tests (cargo test --test jobs)
adb -s emulator-5554 shell mkdir -p /data/local/tmp/hrx-e2e
adb -s emulator-5554 push $c/test-slip-album.mp3 /data/local/tmp/hrx-e2e/album.mp3
for t in 01_999999 02_1000000 03_letting_you 04_discipline 05_echoplex 06_head_down; do
  adb -s emulator-5554 push $c/test-slip-$t.mp3 /data/local/tmp/hrx-e2e/slip-$t.mp3; done
for t in Brad_Sucks_-_04_-_Bad_Sign Brad_Sucks_-_07_-_Total_Breakdown; do
  adb -s emulator-5554 push $c/test-bradsucks-$t.mp3 /data/local/tmp/hrx-e2e/brad-$t.mp3; done
adb -s emulator-5554 shell pm clear com.dnklhrzmnn.herbsremixer   # ScreensTest fills the app's own queue
HRX_DEVICE=emulator sh scripts/android/test-app.sh \
  -Pandroid.testInstrumentationRunnerArguments.class=com.dnklhrzmnn.herbsremixer.EndToEndTest,com.dnklhrzmnn.herbsremixer.ScreensTest
```

Without the pushed files both classes are skipped. ScreensTest's pictures land in
`android/app/build/outputs/connected_android_test_additional_output/`.
