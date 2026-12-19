# Working in Herb's Remixer

Notes for coding agents. The spec is `SPECIFICATION.md`; the stack was chosen in `docs/proof.md`; outside facts are
in `docs/research.md`. `enhancements.md` and `bugs.md` are at the root. Keep all work local (2026-12-14):
commits go on a branch and land with `land.sh` on the Mac's trunk (`origin`, `~/Git/herbs-remixer.git`), and Linux gets
them over the local network. The GitHub repo (remote `github`, dunkelherzmann/remixer) exists and has been public since
2026-12-06; nothing goes there or comes from there until a release I request.

## Layout

- `core/` (`hrx-core`): everything but the screens. `core/src/lib.rs` declares one module per crew piece
  (`model`, `audio`, `fingerprint`, `net`, `acoustid`, `musicbrainz`, `hints`, `split`, `cut`, `declick`, `identify`,
  `tags`, `cue`, `tracklist`, `store`, `jobs`), each in `core/src/<module>/`. Don't edit `lib.rs` or
  `core/Cargo.toml`: every crate the pieces need is listed already; ask the Overlord for a follow-up piece if one is
  missing.
- `ffi/` (`hrx-ffi`): the core's UniFFI API for Kotlin. `api.rs` (the contract) and `fake.rs` (a fake backend for
  screen work) are R02's, `real.rs` (the real backend) is R20's. `tools/uniffi-bindgen` generates the Kotlin.
- `android/`: the app (Kotlin, Jetpack Compose, package `com.dnklhrzmnn.herbsremixer`, minSdk 26).
  - `nav/Nav.kt`: destinations, the navigator and the bottom bar; each destination routes to
    `ui/<screen>/<Screen>Screen.kt` (the job screen's steps under `ui/job/`). Each screen piece replaces its own
    placeholder and touches no other screen's folder.
  - Strings: `res/values/strings.xml` holds only the app name and the bottom bar's labels. Each screen keeps its words
    in its own `res/values/strings_<screen>.xml` and `res/values-es/strings_<screen>.xml`.
  - Colours: `theme/Theme.kt` (the Files-app palette of `design/references.md`; light and dark follow the system).
    Extra colours beyond Material's come from `Remixer.colors`.
  - Launcher icon: `res/drawable/ic_launcher_*.xml` are generated from `icon/adaptive-*.svg` by
    `python3 scripts/android/icon-vectors.py`; edit the SVGs, not the XML.
- `design/`: the approved mockups (`mockups.py`, rendered by `design/render.sh`); build each screen to its mockup.
- `scripts/`: `check.sh` (with `check-here.sh`, `check-worker.sh`, `send-commit.sh`, `stop-check-jobs.py` and their tests in `tests/`), `version.sh` (the version from `VERSION` and git), `keep-failed-log.sh`, and
  `android/` (`env.sh` SDK paths, `build-core.sh` run by Gradle, `emulator.sh` the shared test emulator,
  `test-app.sh` and `test-core.sh` the tests on a device, `slot-lane.sh` its lane).

## Secrets

The AcoustID application key lives in `~/Library/Application Support/herbs-remixer/acoustid.env`
(`ACOUSTID_CLIENT_KEY=...`) and reaches the Android app through `BuildConfig.ACOUSTID_CLIENT_KEY` at build time;
without the file Android still builds, with lookups off. The desktop builds (`scripts/acoustid-key.sh`,
`windows/build.ps1`) read the same file, `~/.config/herbs-remixer/acoustid.env` on Linux and
`%APPDATA%\herbs-remixer\acoustid.env` on Windows, and stop without it unless `HRX_KEYLESS=1`. Never copy it into
the repo, a log or a test.

## Build and test

- `scripts/check.sh`: gitleaks, cargo audit and the scripts' own tests (`scripts/tests/`) on the Mac; then
  `scripts/check-here.sh` (`cargo fmt --check`, tests and clippy; Gradle `testDebugUnitTest`, `verifyRoborazziDebug`
  and `assembleDebug`) on the Linux worker in slot.py's `linux` slot, on the branch's commit, which `scripts/send-commit.sh` sends there over the local network through Master Control.
  Only when linux is marked down (`slot.py down linux`) does that part run on the Mac, in its slot. Commit
  first (no push); before every landing run it as `python3 ~/.agents/library/owner-preferences/scripts/check-log.py run`, never
  bare: land.sh needs check-log's record at the head, and without it the whole check runs again.
- Land with `bash ~/.agents/library/owner-preferences/scripts/land.sh` (not pr-land.sh: there are no PRs).
- Desktop pictures use a debug build with the pictures feature. Set HRX_PICTURES to a fresh directory per run. Repeat with HRX_COMPACT_PICTURES=1 at 760 by 520. Keep tour.ron inside that directory because disabling window persistence alone can leave old scroll positions. Check the newest History row and the save buttons in all four Settings sections in both themes. On Linux, run each tour under `xvfb-run -a -s '-screen 0 1920x1080x24' env -u WAYLAND_DISPLAY GDK_BACKEND=x11 …` (as `linux/test-window.sh` does) and under `timeout`: mc-exec has no display, and without one the app shows an error dialog on my screen and holds the slot. On the Mac too, put `timeout 900` on the tour binary inside the slot command (never around slot.py): a tour can stall on one screen and hold the `mac` slot for hours. The cause: eframe runs no ui pass while its window is covered (the tour keeps its window on top for that). Start the Mac tour through Master Control (`exec` on `master`, detached, slot.py inside the command), not from an agent's shell: started there its window sat covered and the tour stalled on its tenth screen twice, while through Master Control both sizes took 3.5 minutes (2026-12-19). The pictures folder must not exist yet: the tour makes it and stops when it can't.
- Screen pictures: Roborazzi tests in `android/app/src/test/` draw each screen on the Mac (no emulator) into
  `android/app/src/test/screenshots/`. After changing a screen, `./gradlew :app:recordRoborazziDebug`, look at the
  pictures, and commit them; `verifyRoborazziDebug` fails on any picture that differs from the committed one by more
  than the tolerance `AppShotsTest` states (Linux draws a few pixels one colour level apart). Record on the Mac only. Open a menu or sheet for a picture through a start-state
  parameter (`sheetOpen`, `menuOpenFor`), not a touch: Linux keeps a pixel of the press ripple the Mac doesn't. Only
  `verifyRoborazziDebug` compares pictures (`testDebugUnitTest` alone passes). Beside each picture the test
  writes NAME.controls.json (each control's role, text, place and size in dp), from which the Designer judges spacing.
- Large text in pictures: a `LocalDensity` font-scale override doesn't reach a `Dialog`'s window; add `@Config(fontScale = 1.3f)`
  for dialogs. Android 14+ grows large sp sizes less than 1.3, so a 130% picture can look almost like 100%: probe
  `LocalDensity.current.fontScale` before deciding it failed.
- A `Modifier.weight` given to Material's `TooltipBox` doesn't reach the Row: wrap it as `Box(Modifier.weight(..)) { TooltipBox … }`.
  Otherwise one button takes the row and its sibling, squeezed to 0 dp, grows tall over the content, and test taps
  never arrive. When a test's clicks do nothing, read the picture's NAME.controls.json widths first.
- On a device (2026-12-14): everything that runs on Android goes to my Pixel on the Mac's USB first, and to
  the Mac's emulator `hdm-test` when the phone is busy, unplugged, hot or locked. `sh scripts/android/test-app.sh`
  runs the instrumented tests (`android/app/src/androidTest/`, connectedDebugAndroidTest), `sh scripts/android/test-core.sh`
  hrx-core's tests built for arm64, skipping those `core-host-only.txt` lists. Both wait in slot.py's `android-any`
  (`slot-lane.sh`) and say which device ran them; `HRX_DEVICE=emulator` or `phone` asks for one. Linux keeps
  `scripts/check.sh` (the phone can't build or draw the pictures). On the phone: never ask for or enter my PIN (a
  locked phone sends the run to the emulator), touch only Herb's Remixer (with my own copy installed the run goes to
  the emulator), and the test app and copied files leave it when the run ends. Never call plain
  `./gradlew connectedDebugAndroidTest`: without `ANDROID_SERIAL` it installs on every device adb lists.
- Notification tests in the shade (UiAutomator, QueueServiceTest): read the shade before `device.sleep()` (a PIN
  phone locks then, and a test never unlocks it); a channel below IMPORTANCE_DEFAULT sits collapsed under Silent; open
  your own row by its `android:id/expand_button` and scroll to each button (`scrollUntil`); on a miss dump the
  hierarchy to `additionalTestOutputDir`. Pictures of my shade show my other notifications: delete them once seen.
- Gradle and adb need `. scripts/android/env.sh` first.
- `tags::write` removes every field of `FIELDS` its values leave unset: to add one value (lyrics, a cover) to a file, `tags::read` it first and set that field, or the title goes (`Tags(NoTitle)`).
- **egui rows:** a Grid places each row by the previous frame's heights, so a cell whose height changes (a wrapping combo) overlaps the next row and leaves a sliver. Lay variable-height rows out by hand from heights computed in the same frame; a size test that checks only text shapes misses a frame's sliver. Put each cell with `ui.new_child(UiBuilder::new().max_rect(cell))`: `scope_builder` and `put` move the parent's cursor to the cell's bottom, which shifts the next row.
