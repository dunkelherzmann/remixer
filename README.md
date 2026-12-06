# Herb's Remixer

An Android app that turns a long recording (an album saved as one file, a vinyl side, a DJ mix) into separate,
correctly tagged tracks, and tags single tracks and whole batches the same way. It finds the release by
fingerprinting, track lengths and the hints in file names and tags, using only free tools and databases:
Chromaprint, AcoustID, MusicBrainz and the Cover Art Archive.

What it does and how it looks: [SPECIFICATION.md](SPECIFICATION.md). It is a testing app, provided as is, without
support.

## Status

Early work: the app opens with its bottom bar (Import, Queue, History, Menu) and empty screens. The features are
being built.

## Building

On a Mac with the Android SDK, the NDK, a JDK 21, Rust with the `aarch64-linux-android` target and `cargo-ndk`
(paths in `scripts/android/env.sh`):

    cd android && ./gradlew :app:assembleDebug

Gradle builds the Rust core first (`scripts/android/build-core.sh`). `scripts/check.sh` runs every check.

## Licence

MIT, see [LICENSE](LICENSE): use it, change it, share it. By dunkelherzmann; contact through my GitHub profile
(github.com/dunkelherzmann).
