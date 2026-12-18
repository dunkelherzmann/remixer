# RC10: Android picked song names and Next's margin

Checked on the Mac's emulator hdm-test (Android 16) with a debug build of e84e0d0; my Pixel holds my own copy, so
the run went to the emulator. Screen dumps (uiautomator, sizes in px) are in `RC10-android-tag-rows-next-margin/`.

By hand: three MP3s in Downloads/rc10 (another provider, so the app copies them) picked with Tag Tracks in the
order slip-02, slip-03, slip-01.

| Line | Verdict | Proof |
|---|---|---|
| Tag Tracks shows each song under a number | met | `import.xml`: Show files lists "slip-01_999999.mp3", "slip-02_1000000.mp3", "slip-03_letting_you.mp3", while the copies sit in `files/imports/1797541213032-0` (02), `…044-0` (03) and `…051-0` (01); `queue.xml`: the jobs follow the names, 01 and 02 waiting, 03 running. `LocalFilesTest.aCopiedSongShowsItsOwnName` and `songsSortByTheirName` |
| Next ends 4 dp past the job screen's right margin | met | `job.xml`: Next ends at x=1038, the Tags step at 1038; `job-130.xml` (130% text): both at 1038. `JobShellTest.nextEndsOnTheStepSwitchMargin` failed before the fix (399 dp against 395) |
