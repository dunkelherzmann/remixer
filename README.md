# Herb's Remixer

Remixer splits long recordings and tags tracks on Linux, macOS, Windows and Android.
[Find the downloads](https://github.com/dunkelherzmann/remixer/releases) or
[build the desktop app yourself](desktop/README.md).

## Install

**Windows x64** in PowerShell

```powershell
irm https://github.com/dunkelherzmann/remixer/releases/latest/download/install-windows.ps1 | iex
```

**macOS on Apple silicon** in Terminal

```sh
curl -fsSL https://github.com/dunkelherzmann/remixer/releases/latest/download/install-macos.sh | sh
```

**Linux x86-64** with Flatpak and Freedesktop Platform 25.08

```sh
curl -fsSL https://github.com/dunkelherzmann/remixer/releases/latest/download/install-linux.sh | sh
```

These commands need a release that includes the scripts. Finish any writes first.
Each command runs code from the release. You can download and read the script first.
It checks the package against the release checksums before closing Remixer,
keeps your settings and reopens the app if it was running.
For a specific version, save the script and run it with `-Version X.Y.Z` in PowerShell
or `--version X.Y.Z` with `sh`.

Windows asks for administrator rights and installs for everyone. The script removes
the download mark after verification and stops if Smart App Control is on.
The Mac script removes quarantine from the verified app and updates it in Applications
or in your own Applications folder. Linux installs the Flatpak for your account.

### Manual downloads

Start with copies. Remixer has no Trash. Completed jobs leave the queue. You cannot undo a finished write. The desktop builds
carry Remixer's AcoustID application key and identify songs by fingerprint. You can use CUE sheets and edit cuts offline.
See the [desktop guide](desktop/README.md) for automatic identification and file access.

* **Linux x86-64**. Download the Flatpak. In your downloads folder run
  `flatpak install --user ./Herbs-Remixer-*-Linux-x86_64.flatpak`, then `flatpak run com.dnklhrzmnn.herbsremixer`.
  Use the installer script to update from v0.2.2 or older: it moves your queue and settings from the old
  `org.herbsremixer.app` install and removes it.
  Install the Freedesktop Platform 25.08 runtime from Flathub first if Flatpak cannot find it.
* **Mac with Apple silicon**. The app is ad hoc signed and Apple hasn't notarized it.
  Unzip the Mac download and drag Remixer to Applications. If blocked,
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

To try a desktop build without touching your own queue or Music folder, start it with `HRX_DATA_DIR` (its queue and
settings) and `HRX_MUSIC_DIR` (where it writes) set to absolute paths of scratch folders. Without `HRX_MUSIC_DIR` it
writes to `Music` inside `HRX_DATA_DIR`, and a value that isn't an absolute path stops it from starting. The manual
tagging proof (`docs/proof/manual-tagging.md`) runs this way.

## Licence

MIT, see [LICENSE](LICENSE): use it, change it, share it. By dunkelherzmann; contact through my GitHub profile
(github.com/dunkelherzmann).
