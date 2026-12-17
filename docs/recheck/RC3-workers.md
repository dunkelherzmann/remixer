# RC3 live worker checks

I used the tracker numbers from 4c57baa. These checks cover the installed copies and separate local builds. I left the installed apps in place.

| Entry | Verdict | Evidence |
| --- | --- | --- |
| E103 | Met for the installation recorded in 664420a | All three desktops have 0.1.427, newer than the requested 0.1.378. The Pixel and the only Remixer APK in Software/Android on the NAS match at 0.1.434. |

## Installed copies

- On Linux, I ran `strings` on the executable under `flatpak info -l org.herbsremixer.app`. The only matching version was 0.1.427, twice. The deployment starts with `4bbbf16b354e`.
- On Windows, the machine uninstall record reports 0.1.427. I found the same version twice in the installed executable under Program Files.
- On the Mac, `CFBundleShortVersionString` returned 0.1.427 and `codesign --verify --strict` passed.
- On the Pixel, `dumpsys package` returned `versionName=0.1.434`. I used `pm path --user 0` to locate the installed base APK. Its SHA-256 and that of `Herbs-Remixer-0.1.434-Android.apk` on the NAS were both `f1e904c57f73baebadb8977e76781bdf652b6e3bd67eae08903b2875ad428e23`.

## Windows x64

I ran `windows/package.ps1` offline at ee43bce (0.1.460) in a private local clone named `RC3 ee43bce`. My first PowerShell wrapper treated Cargo's progress on stderr as an error. Running the script directly finished packaging. I expanded the ZIP and verified that the installer's SHA-256 matched the original `7f9a952e04d62eefc34d5940c6c43fa3436cc09bfd06e218de219b21e50060bf`. I scanned the app executable supplied to Inno Setup, the installer, the ZIP and its PowerShell helper in ASCII and UTF-16LE. I did not run the installer.

| Entry | Verdict | Evidence |
| --- | --- | --- |
| B279 | Failed | The app executable contained 83 ASCII and 61 UTF-16LE matches for the Windows users directory. AWS-LC paths included the build account's Cargo registry and files such as `crypto/fipsmodule/bn/add.c`. The WGL bindings path retained the checkout name under the remapped builder prefix. Scanning the compressed installer alone missed both. |
| B283 | Met | I set `ACOUSTID_CLIENT_KEY=RC3_CANARY_460` before building. All four files had zero matches for that value in either encoding. |
| B287 | Met | Inno Setup produced the installer and ZIP from the spaced path. The app executable contained 1,545 ASCII matches for `C:\builder`. The native paths reported under B279 still need attention. |

## Linux x86-64

The Linux clone lacked ee43bce. I used a local archive of 56a548f with `VERSION.patch` set to 433. Between those revisions, the only changes under core, ffi and desktop were tests and the picture tour. The packaging scripts, Cargo manifest, `Cargo.lock` and version script matched. I built offline in `RC3 ee43bce`, the same directory name I used on Windows.

| Entry | Verdict | Evidence |
| --- | --- | --- |
| B50 | Met | `linux/build.sh` built in SDK 25.08 and passed `flatpak build --runtime … ldd /app/bin/herbs-remixer`. A separate `ldd` inside Platform 25.08 returned five lines and zero matches for `not found`. |
| B83 | Met | `cargo test --locked -p hrx-ffi batch_skips_links_and_rejects_lossy_names` returned 1 passed, 0 failed. The Linux branch creates a WAV filename containing byte FF and requires batch import to reject it. |
| B279 | Met | The 9,686,896-byte bundle and its 35,594,320-byte executable contained zero copies of `/home/` or the checkout name. I found 6 copies of `/builder` and 1,281 of `/source` in the executable. |
| B283 | Met | I set the same dummy key as on Windows. The trace showed `unset ACOUSTID_CLIENT_KEY`. The bundle and executable each had zero matches for the value. |
| B287 | Met | Both the source and target paths contained a space. The bundle built and installed under a private `FLATPAK_USER_DIR`. Its executable matched the SDK output with `cmp` and contained 0.1.433 twice. The desktop deployment still started with `4bbbf16b354e`. |
| B77 | Met | I ran `sh -x linux/test-window.sh target/sdk/release/herbs-remixer`. The real picker opened the CUE twice under Xvfb with a private runtime. The desktop mount IDs stayed at 362 for `doc` and 1799 for `gvfs`. |
| B411 | Met in one run | The script exited 0 after Write and confirmation. It checked the empty queue, compared the tracklist with `00:00 Opening` and `00:20 Finale`, and printed `Mix.cue: OK` and `Mix.wav: OK` both before and after the write. Cleanup checked both private mounts. The parent directory was empty and I verified its removal. |

The window log included a `wsdd` monitor warning and bus connection warnings at shutdown. I saw no directory removal error. One pass cannot exclude an intermittent cleanup failure.
