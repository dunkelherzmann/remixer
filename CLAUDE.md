# Working in Herb's Remixer

Notes for coding agents. The spec is `SPECIFICATION.md`; the stack was chosen in `docs/proof.md`; outside facts are
in `docs/research.md`. `enhancements.md` and `bugs.md` are at the root. The project stays local (no GitHub repo)
until Herbert approves it; changes still go on a branch and reach `main` by fast-forward after review.

## Layout

- `core/` (`hrx-core`): everything but the screens. `core/src/lib.rs` declares one module per crew piece
  (`model`, `audio`, `fingerprint`, `net`, `acoustid`, `musicbrainz`, `hints`, `split`, `cut`, `declick`, `identify`,
  `tags`, `cue`, `tracklist`, `store`, `jobs`), each in `core/src/<module>/`. Don't edit `lib.rs` or
  `core/Cargo.toml`: every crate the pieces need is listed already; ask the Commander for a follow-up piece if one is
  missing.
- `ffi/` (`hrx-ffi`): the core's UniFFI API for Kotlin. `api.rs` (the contract) and `fake.rs` (a fake backend for
  screen work) are R02's, `real.rs` (the real backend) is R20's. `tools/uniffi-bindgen` generates the Kotlin.
- `android/`: the app (Kotlin, Jetpack Compose, package `com.herbertcisneros.herbsremixer`, minSdk 26).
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
- `scripts/`: `check.sh`, `version.sh` (the version from `VERSION` and git), `keep-failed-log.sh`, and
  `android/` (`env.sh` SDK paths, `build-core.sh` run by Gradle, `emulator.sh` the shared test emulator).

## Secrets

The AcoustID application key lives in `~/Library/Application Support/herbs-remixer/acoustid.env`
(`ACOUSTID_CLIENT_KEY=...`) and reaches the app through `BuildConfig.ACOUSTID_CLIENT_KEY` at build time. Never copy
it into the repo, a log or a test; without the file the app still builds, with lookups off.

## Build and test

- `scripts/check.sh`: gitleaks and cargo audit; `cargo fmt --check`, tests and clippy; then Gradle
  `testDebugUnitTest`, `verifyRoborazziDebug` and `assembleDebug`. It takes the Mac's slot (slot.py). Run it before
  every merge.
- Screen pictures: Roborazzi tests in `android/app/src/test/` draw each screen on the Mac (no emulator) into
  `android/app/src/test/screenshots/`. After changing a screen, `./gradlew :app:recordRoborazziDebug`, look at the
  pictures, and commit them; `verifyRoborazziDebug` fails on any picture that differs from the committed one. Beside each picture the test
  writes NAME.controls.json (each control's role, text, place and size in dp), from which the Designer judges spacing.
- On the emulator: take the `emulator` slot, `sh scripts/android/emulator.sh`, then
  `./gradlew :app:connectedDebugAndroidTest` (instrumented tests in `android/app/src/androidTest/`).
- Gradle and adb need `. scripts/android/env.sh` first.
