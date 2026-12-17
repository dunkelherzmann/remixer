# Herb's Remixer

Remixer splits long recordings and tags tracks on Linux, macOS, Windows and Android.
[Find the downloads](https://github.com/dunkelherzmann/remixer/releases) or
[build the desktop app yourself](desktop/README.md).

## Installing the desktop test builds

Start with copies. Remixer has no Trash. Completed jobs leave the queue. You cannot undo a finished write. The desktop builds
ship without an AcoustID application key. You can use CUE sheets and edit cuts offline.
See the [desktop guide](desktop/README.md) for automatic identification and file access.

* **Linux x86-64**. Download the Flatpak. In your downloads folder run
  `flatpak install --user ./Herbs-Remixer-*-Linux-x86_64.flatpak`, then `flatpak run org.herbsremixer.app`.
  Install the Freedesktop Platform 25.08 runtime from Flathub first if Flatpak cannot find it.
* **Mac with Apple silicon**. The app is ad hoc signed and Apple hasn't notarized it.
  Download the Mac zip, `SHA256SUMS.txt` and `install-macos.sh` into one folder.
  Review the script, then run `sh install-macos.sh` there. It checks the zip and installs in your
  own Applications folder. Alternatively, unzip and drag Remixer to Applications. If blocked,
  use **System Settings > Privacy & Security > Open Anyway** after trying to open it.
  Only for a download you trust, you can remove its quarantine mark with
  `sudo xattr -dr com.apple.quarantine "/Applications/Remixer.app"`.
* **Windows x64**. Close Remixer. Extract the Windows zip. Review `install-windows.ps1`
  and run it from an administrator PowerShell window in the extracted folder.
  The unsigned installer installs for all users. If you run it directly, SmartScreen may show
  **More info > Run anyway**. Proceed only if you trust the download. If Smart App Control
  blocks it, leave that protection on.

Check downloads against `SHA256SUMS.txt` from the same release. The Windows installer checksum
applies to the file inside the zip. For Android, use the APK in the [latest release](https://github.com/dunkelherzmann/remixer/releases/latest).

## Android

The [latest release](https://github.com/dunkelherzmann/remixer/releases/latest) and builds from this source use the
Android app ID `com.dnklhrzmnn.herbsremixer`. Android installs them separately from the 0.1.311 test build, whose
release I [retired](docs/releases-retired.md). Your settings and queue stay with that earlier installation.

The Android app turns a long recording (an album saved as one file, a vinyl side, a DJ mix) into separate,
correctly tagged tracks, and tags single tracks and whole batches the same way. It finds the release by
fingerprinting, track lengths and the hints in file names and tags, using only free tools and databases:
Chromaprint, AcoustID, MusicBrainz and the Cover Art Archive.

What it does and how it looks: [SPECIFICATION.md](SPECIFICATION.md). It is a testing app, provided as is, without
support.

## Status

The Android test build can split a recording from a CUE sheet, edit cut points, identify releases and preview
tags before writing. Optional click removal re-encodes split MP3s. Other formats keep their original audio.

After a split or a tagged copy, you can keep the original or delete it permanently. Keeping it is the default.
To remove a finished job, press and hold its card in Queue and choose **Remove from Queue**. Decide separately
whether to keep the files that job created. There is no Trash or backup in the app.

See [Help](HELP.md) for the controls and [test results](docs/test-results.md) for the checks.

## Building

On a Mac with the Android SDK, the NDK, a JDK 21, Rust with the `aarch64-linux-android` target and `cargo-ndk`
(paths in `scripts/android/env.sh`):

    cd android && ./gradlew :app:assembleDebug

Gradle builds the Rust core first (`scripts/android/build-core.sh`). `scripts/check.sh` runs every check.

## Licence

MIT, see [LICENSE](LICENSE): use it, change it, share it. By dunkelherzmann; contact through my GitHub profile
(github.com/dunkelherzmann).
