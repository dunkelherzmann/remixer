# RC3 tooling and releases

I used the tracker numbers from 4c57baa and tested cfdaf43. An open row can mean I lack evidence. I kept the platform boxes open wherever I could only simulate that platform. I left GitHub alone.

| Entry | Verdict | What I checked |
| --- | --- | --- |
| E29 | met | `test_runs_on_linux_in_its_slot_and_not_on_the_mac` and `test_linux_down_falls_back_to_the_mac_slot` passed. These exercise routing with a local worker double. I did not compare live Roborazzi output. |
| E32 | met | `test_a_missing_clone_is_made_from_the_whole_history` and `test_a_commit_the_clone_lacks_arrives` passed with real Git repositories and unreachable upstreams. |
| E33 | not met | `HRX_DEVICE=phone sh scripts/android/test-app.sh` exited 3 with "cannot confirm the phone is free of Remixer. Leaving it alone." The installed copy survived. `test_a_locked_phone_sends_the_run_to_the_emulator_which_stops_after` passed. I only ran test-core.sh with simulated Cargo and adb, including the final device cleanup. |
| E47 | not met | `git tag --merged github/main` includes v0.1.311 at f7ac274 in the local snapshot. I could not verify the public APK, signature, checksum or instructions. |
| E56 | superseded | Superseded by E103. The Pixel now reports `versionName=0.1.434` and matches the NAS copy. I cannot compare 0.1.357 again. |
| E58 | met | I checked `docs/studies/desktop-ui.md` for `ceorkm/mobile-app-ui-design`, Rerun, worse/same/better and all three desktop platforms. The companion JSON contains adapt, adopt and transform. `design/linux/proposal/index.html` has the Import and Split views and the switch between them. The file assertions printed `check-log instruction and desktop study passed`. |
| E66 | not met | The same local tag check found v0.1.378 at d3855c4. I could not verify any of the three public packages or their checksums and instructions. |
| E97 | not met | `git grep -il lrclib` found only enhancements.md and the re-check index. The recommendation in E145 does not contain the comparison. |
| E103 | not met | Pixel and NAS passed the comparison below. `defaults read /Applications/Remixer.app/Contents/Info CFBundleShortVersionString` returned 0.1.427 and `codesign --verify --strict` passed. Both are later than the 0.1.378 delivery in 664420a. Master Control returned "Host is down" for Linux and Windows. |
| E144 | met | My tracker check found three references to "you" or "the user" outside quoted text. After I corrected them, the same check found zero. I checked the README byline and LICENSE copyright for `dunkelherzmann`. |
| E149 | not met | The local v0.1.311 Gradle file still has the old ID. The Pixel has `com.dnklhrzmnn.herbsremixer`. I have no public APK with that ID to verify. |
| E152 | not met | `git grep -iE 'check for updates\|releases/latest\|api.github.com/repos'` returned 1 for both desktop/src and android/app/src/main. I could not demonstrate an update on any platform. |
| B6 | met | `test_a_branch_name_the_worker_command_cannot_quote_is_refused` passed. |
| B7 | met | I asserted that CLAUDE.md contains `python3 ~/.agents/library/owner-preferences/scripts/check-log.py run`. The assertion passed. |
| B8 | met | `cargo audit --no-fetch` exited 0 with 1,654 cached advisories, 555 dependencies and nine allowed warnings. Cargo.lock has serde_json 1.0.157. |
| B10 | met | `test_nul_bytes_before_a_phase_line_still_count_it` passed. |
| B50 | not met | The simulated Flatpak run printed `sdk-flags-ok`, then `GLIBC_TEST not found`. The script refused to bundle it (exit 1). I could not check a real runtime link. |
| B77 | not met | The window script printed `private-runtime` in the isolation probe below. I could not exercise the Linux picker. |
| B83 | not met | `real::tests::batch_skips_links_and_rejects_lossy_names` passed on macOS. I could not exercise the invalid bytes on Linux. |
| B229 | met | `jobs::tests::interrupted_undo_resumes_after_rename_without_post_rename_capture` passed on macOS, including restoration of both files. |
| B277 | superseded | Superseded by E124. The workflow in 8252aa0 replaces the Write and Undo sequence with confirmation, an empty queue, a tracklist comparison and input checksums. SPECIFICATION.md excludes post-write Undo. |
| B279 | not met | I scanned the Mac release executable for my home path, `/Users/` and the worktree name. All three counts were zero and `/builder` occurred 1,272 times. Linux and Windows remain unchecked. |
| B283 | not met | I ran `ACOUSTID_CLIENT_KEY=RC3_CANARY sh macos/build.sh`. The Cargo probe saw no key and the signed executable contained zero copies of the marker. I could not verify the other two packages. |
| B287 | not met | I used a home path containing a space. The Mac Cargo probe printed `mac-flags-ok` and the Linux Flatpak probe printed `sdk-flags-ok`. I could not run the Linux or Windows builds. |
| B411 | not met | The simulated mount check printed `delayed unmount passed`. I could not verify a real portal shutdown after the input checks. |
| B529 | met | All 15 cut tests passed, including `only_apple_aac_allows_sub_quantization_noise` and `apples_decoder_plays_the_same_samples`. I decoded the same cached test-cut-aac.m4a 65 times with `afconvert -f WAVE -d LEF32`, varying AACPAD from 0 to 512 characters by eights. Two outputs differed by at most 0.000000774861 across 22,859,980 channel samples, below 0.000001. |

## Local checks

- I ran `python3 -B -m unittest discover -s scripts/tests -v`. All 34 tests passed. These exercise check.sh with stand-ins for the machines and build tools. I did not run a live worker check or refresh the advisory database.
- I compared `adb -d shell sha256sum` on the installed base APK with `shasum -a 256` on the only Remixer APK I found in Software/Android on the NAS, Herbs-Remixer-0.1.434-Android.apk. Both returned `f1e904c57f73baebadb8977e76781bdf652b6e3bd67eae08903b2875ad428e23`.
- I ran the packaging scripts with a dummy key and temporary commands on PATH. The Cargo probe required an absent key and one complete encoded path mapping. The Flatpak probe required the SDK build, an explicit key removal and two mappings separated by byte 31. I injected a missing library in the runtime ldd output.
- I ran linux/test-window.sh with a substitute for xvfb-run that required XDG_RUNTIME_DIR to exist under the temporary working directory. A `mountpoint` substitute reported `gvfs` and `doc` mounted once each. I checked for two polls per mount and removal of the temporary directory.
