# RC3 live worker checks

I used the tracker numbers from 4c57baa. These checks cover the installed copies and separate local builds. I left the installed apps in place.

| Entry | Verdict | Evidence |
| --- | --- | --- |
| E103 | Met for the installation recorded in 664420a | All three desktops have 0.1.427, newer than the requested 0.1.378. The Pixel and the only Remixer APK in Software/Android on the NAS match at 0.1.434. |

## Installed copies

- Linux — I ran `strings` on the executable under `flatpak info -l org.herbsremixer.app`. The only matching version was 0.1.427, twice. The deployment starts with `4bbbf16b354e`.
- Windows — The machine uninstall record reports 0.1.427. I found the same version twice in the installed executable under Program Files.
- Mac — `CFBundleShortVersionString` returned 0.1.427 and `codesign --verify --strict` passed.
- Pixel — `dumpsys package` returned `versionName=0.1.434`. I used `pm path --user 0` to locate the installed base APK. Its SHA-256 and that of `Herbs-Remixer-0.1.434-Android.apk` on the NAS were both `f1e904c57f73baebadb8977e76781bdf652b6e3bd67eae08903b2875ad428e23`.
