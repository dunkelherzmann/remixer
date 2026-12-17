# Bugs

Bug reports, in order. Ticked once fixed.

- [x] 2026-12-07 (Mac): **A burst could break a host's request limit.** *Found in testing*: R05's `a_burst_keeps_the_host_limit` failed once in check.sh under load, with two requests 84.3 ms apart against a 100 ms limit. The queue booked each request's slot ahead, so a thread that woke late from its wait went closer to the next one than the limit allows; each request now goes at least the interval after the one before it really went, and the test server stamps requests as it accepts them. #15
- [x] **check.sh breaks on a branch name with a single quote** (*found* 2026-12-07 by the Reviewer on #14). The branch name goes to the Linux worker inside single quotes, so a `'` in it (git allows one) breaks the command there. The check then fails loudly; it can't pass falsely. Branches here are `claude/…` and `feat/…`. Fix: refuse names with characters outside `A-Za-z0-9/._-` before building the command, with a case in `scripts/tests/test_check.py`. **Fixed:** check.sh refuses such a name (exit 2) before taking any slot; `test_a_branch_name_the_worker_command_cannot_quote_is_refused`.
- [x] **Agents ran check.sh bare and lost a whole check** (*found* 2026-12-07 by the Sage, R09; seen in 2 sessions). They ran `sh scripts/check.sh` to a file, so pr-land.sh had no check-log record at the head, exited 11, and the check ran again. CLAUDE.md's Build and test line didn't say to go through check-log.py. **Fixed:** that line now says to run it as `python3 ~/.agents/library/owner-preferences/scripts/check-log.py run`.
- [x] **check.sh's security step failed on serde_json 1.0.154** (*found* 2026-12-14 by W1 in RL1's check). Three RustSec advisories of 2026-12-06 (RUSTSEC-2026-0649, 0650 and 0659; one lets untrusted JSON overflow the stack) blocked every landing. **Fixed:** serde_json 1.0.157 in `Cargo.lock`.
- [x] **Tags written over an unsynchronised ID3v2.3 tag can't be read back** (*found* 2026-12-14 by R16 in its end-to-end test). archive.org's MP3s (The Slip's tracks) start with an ID3v2.3 tag whose header has the unsynchronisation flag (0x80). After `tags::write` (in place or `tag_copy`), the file's ID3v2.4 tag keeps the flag and `tags::read` finds no title or any other field. my files are MP3s, so tagging such a file loses its tags as far as other players are concerned. R16's test copies the tracks through ffmpeg first; the fix belongs in `core/src/tags` (a follow-up to R13), with a test on such a file. **Fixed (R40):** lofty kept the tag's unsynchronisation flag but wrote its frames plain; the flag is cleared before writing. `core/tests/tags.rs` `an_unsynchronised_tag_is_written_and_read_back` (archive.org's own file; failed before the fix), R16's six-track test now uses archive.org's files as they are, and on the emulator the six Slip tracks were tagged as copies and read back by Android's own reader.
- [x] **check.sh failed a passing Linux run as "no rust line"** (*found* 2026-12-14 by R22 in its check at 42e88d0). The worker's log came back with a hole of NUL bytes just before `rust: passed` (the file cut while another writer still held it further on), so the Mac's grep took it for a binary file, missed both phase lines and failed a run whose Rust and Android checks had passed. **Fixed:** check.sh strips NUL bytes from the worker's log before reading it; `test_nul_bytes_before_a_phase_line_still_count_it`.
- [x] **History has no Export Cue Sheet… for a finished long file** (*found* 2026-12-14 by R28; the Designer asked for it to be recorded). design/history.png's long-press menu offers Export Cue Sheet… on long files, but the contract's `export_cue(job_id)` needs a live job and a `HistoryEntry` names none, so R28's menu leaves the item out. Fix: a follow-up contract piece adds a History-entry variant (for example `export_cue_for_history(history_id)`, or the job id on `HistoryEntry`); then History's menu gets the item between Change Release… and the divider, for Split and Tracklist only. Fixed by R20: `export_history_cue(history_id)` in the contract; History's long press offers Export Cue Sheet… for Split and Tracklist only entries, in the job screen's export sheet (Designer PASS 2026-12-15).
  superseded by E124 (2026-12-16): no History.
- [x] **Back Up… is not in the Share sheet** (*found* 2026-12-14 by R31). It goes through Files only: the Share sheet needs a FileProvider in the manifest, which the service piece (R21) adds with the Share sheet's files; then Back Up… offers Share… beside Save to Files…. *R40:* still open: it needs a small sheet (Save to Files… / Share…) with its own mockup, which is a design change for its own piece. I retired backup and restore, including sharing backups.
  superseded by E38: backup removed.
- [x] **Restore's safety copy is given to the backend as a file:// address** (*found* 2026-12-14 by the Reviewer on R31). Restore from Backup… first saves the current data with back_up(file://…/backups/before-restore-….hrxbackup); api.rs speaks of a file the Share sheet or Files gave. If the real backend (R20) opens only content:// addresses, every Restore stops at that first save (safely: nothing is restored). R20 or R40 to confirm. Fixed by R20: the real backend takes `file://` addresses (escapes decoded) as well as paths; ffi's back_up_and_restore test backs up to one.
  superseded by E38: backup removed.
- [x] **The menu's notes and its dialogs in dark at 130% unseen** (*found* 2026-12-15 by the Designer on R31). The backup notes (failed, Backup saved, Restored from the backup) are Toasts the JVM pictures can't draw, and Quit, Restore, the crash offer and Help have no dark picture at 130%: R40's emulator run to take them, checking that the failure note says what broke and what to do. *R40:* Quit, About and Help were taken dark at 130% on hdm-test (ScreensTest) and judged by the Designer; the backup Toasts are still unseen (Back Up… goes through Files' picker, which the test doesn't drive). The backup messages and Restore dialog went away with backup and restore.
- [x] **Tracklist only and Save cover.jpg can't write into the Music folder** (*found* 2026-12-15 by R20 on hdm-test, Android 16). Android lets an app create only audio files in the shared Music folder by path: `cover.jpg`, `cover.png`, `.cue`, `.txt` and any temporary name without an audio extension are refused with EPERM (a probe test, without storage permissions). R20 gave the core's temporary files their audio extension, so tracks are written; a tracklist (.txt) and cover.jpg still fail there. Fix: write those through the output folder's tree grant (Settings ▸ Output folder) or MediaStore, or put them beside in Documents. **Fixed (R40):** a tracklist or cover.jpg the shared folder refuses goes to the same place under Documents (`Music/Artist/Album/cover.jpg` → `Documents/Artist/Album/cover.jpg`), History names that folder, and Undo takes it back. Proven on hdm-test (EndToEndTest) and in `core/src/jobs/tests.rs` with a read-only Music folder.
- [x] **Screens call the backend on the main thread** (*found* 2026-12-15 by R20). The fake answered at once; on the real backend Import's Add (which copies a file the app can't read by path), Write Tags, Detect Silence…, the waveform's first read of a long file and Restore run for seconds on the main thread, so a big file can freeze the screen (ANR). Fix: each screen runs these calls off the main thread (R40 sees it on the emulator). **Fixed (R40):** Import's Add, the Share sheet's add, Back Up… and Restore now run on one background worker in order (`ui/OffMain.kt`); Write Tags, Detect Silence…, the waveform and the release search already did.
- [x] **Picked files are copied into the app's storage** (*found* 2026-12-15 by R20). Without a storage permission an app can't read another app's audio by path (Android 11+), so `LocalFiles` copies what the picker gives into `files/imports/` (a 2-hour long file is about 1 GB); a copy leaves once no job or Import row uses it, but a finished job stays in the queue, so its copy stays too. Fix to choose: ask for READ_MEDIA_AUDIO (READ_EXTERNAL_STORAGE before Android 13) so files are read where they are, and drop a finished job's copy. *R40:* left open on purpose: a finished job's copy is what Change Release… splits again, and reading in place means asking for READ_MEDIA_AUDIO and, to tag in place, a MediaStore write request each time; that is a choice for me. Removing a finished job releases its private copies when no other job or Import row needs them. Keeping a job still allows Change Release without broad storage access.
- [x] **After a restart a finished job's cue sheet and tracklist lose their titles** (*found* 2026-12-15 by R20). The runner keeps a job's lookups (its matches) in memory only, so once the app restarts, History's Export Cue Sheet… (and a reopened job's exports) name the parts without their matched titles. Fix: keep the matched titles with the job in the store. **Fixed (R40):** the cue sheet is kept with its History entry when the job is written (`a_written_jobs_cue_sheet_keeps_its_titles_after_a_restart`); History's Export Cue Sheet… and a written job's export read it from there.
- [x] **The fake backend keeps the queue's notification on while the app is open** (*found in testing* 2026-12-15 by R21). Its sample Greatest Hits waits as the next job and no fake job moves by itself, so with the fake the service starts whenever the window opens and stays until Pause All or Quit. It goes once R20's real backend runs the queue; check then that the service stops when the queue empties. *R40:* not checked: the e2e tests run their own backends, not the app's queue service. On the Pixel the service updated its notification after a screen-off write. Both stopped when the queue emptied.
- [x] **Files from the Share sheet may become unreadable before their job runs** (*found* 2026-12-15 by R21). Most apps share a file without a lasting grant: the grant may end when the window's task closes, and at the latest when the app's process ends or the phone restarts, so a queued job made from shared files can lose them; Files' own picks keep theirs. The real backend (R20) should copy or re-ask for such a file before a restart loses it. **Fixed (R40):** R20's `LocalFiles` already copies a file the app can't read by path at the moment it is added, while the Share's grant lasts; R40 moved that add off the main thread, onto the worker that also runs Back Up and Restore, so a copy can now start a moment later; a Share of a file the app can't read by path was not tried on a device.
- [x] **A CUE sheet can't be added to split a long file** (*found* 2026-12-15 by R40). Split One Long File's picker offers .cue files and `core/src/cue` parses them, but neither the core's jobs nor the real backend uses a picked .cue: no job takes its track times and titles. Fix: an added .cue names its audio file and gives the job its split points and titles. The picker pairs a CUE sheet with its audio and the job uses its titles and split points.
- [x] **An undone job's Queue card still says "Done · written to …"** (*found* 2026-12-15 by the Designer on R40's emulator pictures). After Undo, History greys the entry and the Trash holds its files, but the job's card under Done today still says the files were written to `Music/Brad Sucks/Out of It (2008)`. Fix: an undone job's card says it was undone (or leaves Done today). An undone job leaves Done today. Its History entry shows when it was undone.
  superseded by E124 (2026-12-16): no Undo after a write.
- [x] **Track lengths differ by a second between screens** (*found* 2026-12-15 by the Designer on R40). The Slip's track 1 is 1:25 on Import and Split but 1:24 on Tags: two causes, found by the Adversary: Import cuts the seconds off (`ui/importscreen/ImportShell.kt` `ms / 1000u`) while Split and Tags round (`ui/job/split/SplitModel.kt` `(ms + 500) / 1000`), and Tags shows the track's length after Trim Silence (`core/src/jobs/write.rs`, `e - s`) while Split shows the untrimmed part. Fix: one rounding for every screen, and Tags either says the length is trimmed or shows the same span as Split. All three screens round the same span before trimming.
- [x] **Quit's question reads oddly with one job left** (*found* 2026-12-15 by the Designer on R40): "Quit with 1 job left? 1 of them waits for you." Fix: "It waits for you." for a single job (English and Spanish). Quit uses singular wording in English and Spanish.
- [x] **Release shows MusicBrainz's raw country code and breaks before a dot** (*found* 2026-12-15 by the Designer on R40): "XW · The Null Corporation HALO 27 · Digital Media" then "· 10 tracks" on its own line; Other releases rows too ("2008 · Digital Media" then "· 11 tracks" at 130%). Fix: XW as "Worldwide" (country names, not codes) and break lines between items, never before a separator. Release now uses country names and wraps between items.
- [x] **Settings' off switches hardly show** (*found* 2026-12-15 by the Designer on R40): the off knob and edge (#BDC1C6 on #ECEEF0) measure 1.56:1 in light, 2.66:1 in dark; the mockup's off switch has a dark knob. Fix: at least 3:1, as the mockup. The off state now uses a darker outline and knob in light mode and a lighter pair in dark mode.
- [x] **A tall empty band between the status bar and each screen's title** (*found* 2026-12-15 by the Designer on R40's emulator pictures): about 60 dp on Import, Queue, History, Settings, Trash and the job screen, where the mockups put the title right under the status bar. Fix: the top bar as tall as the mockup's. The screens now apply the status bar inset once.
- [x] **Trash's Restore uses History's clock glyph** (*found* 2026-12-14 by the Designer on R30, seen again on R40's emulator pictures). The mockup has a plain circular restore arrow. I removed Trash and its Restore action.
  superseded by E43: no Trash.
- [x] **Split's Undo and Redo glyphs aren't the mockup's** (*found* 2026-12-15 by the Designer on R40): Material's hooked arrows, where design/waveform.png draws circular ones. Fix: the mockup's glyphs, or record Material's as chosen. Split now uses circular arrows.
- [x] **A one-track job's Queue card is titled with its album over the raw file name** (*found* 2026-12-15 by the Designer on R40): "Out of It" over "Brad_Sucks_-_04_-_Bad_Sign.mp3 · 3:52", the same title as the album job above it; the mockup titles it "1 track". Fix: "1 track", or the album with the tagged title instead of the file name. Single tracks now show the track count as the title.
- [x] **Trash's bottom actions crowd at 130%** (*found* 2026-12-15 by the Designer on R40): "Delete Forever…" and "Empty Trash…" about 12 dp apart, the second running to the edge. Fix: two-line labels as Split's toolbar. I removed Trash and its bottom actions.
  superseded by E43: no Trash.

## 2026-12-16

- [ ] With lookups disabled, a CUE tracklist fails because Remixer still asks AcoustID for a match. A build without an application key should use the local recording and sheet.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  - [ ] Android

- [ ] Windows denies access when saving a recovery journal or flushing a staged file through a read-only handle.
  - [ ] Windows
  I still need the Windows check: the Windows worker was unreachable, and this fix has no test yet (RC4b).

- [x] The Pixel test script can miss an existing install when Android returns an empty package path. Require a successful package inventory before installing or cleaning up a test copy.
  - [x] Android

- [ ] The menu button shows a missing character on Windows.
  - [ ] Windows

- [ ] Building a Flatpak against the Linux host can link a newer libc than the runtime provides.
  - [ ] Linux
  I verified rejection of a simulated missing library. I still need a live Flatpak runtime check.

- [ ] The desktop editor can show the wrong release after choosing a reissue, and duplicate track numbers on different discs can assign the wrong track.
  - [ ] Linux
  - [ ] macOS
  - [ ] Windows
  I still need proof on macOS: no test reaches the chosen reissue's details or the disc-aware track match (RC6b).
- [ ] Batch scans can follow linked folders, block opening pipes or confuse two paths that display alike.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md. Paths that display alike can only happen on Linux.
- [ ] Review Tags leads to a dead end when there are no release matches.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Saving settings clears the Wi-Fi restriction. Check the default connection before restricted lookups.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] History labels local times as UTC.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  superseded by E124 (stop keeping History).
- [ ] The first desktop window clipped tag details and lacked the planned tables, artwork, queue progress, pin and action placement. Dark release text was hard to read.
  - [ ] Linux
  - [ ] macOS
  - [ ] Windows
- [ ] The Linux picker test could interrupt the desktop document portal. Give it a private runtime directory.
  - [ ] Linux
  I verified a private runtime with a test double. I still need a live Linux picker run.
- [ ] A slow route check or a large routing table can leave lookups waiting. Check both IP families, drain command output and stop a stalled check.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] The batch filename test tried to create an invalid name on a Mac filesystem that rejects it. Exercise those bytes on Linux.
  - [x] macOS
  - [ ] Linux
  I still need the malformed filename case on Linux.
- [ ] A temporary connection failure can leave the artwork blank until restart. Retry failed downloads after 30 seconds.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Preview and waveform loading can hang if a named pipe replaces a queued recording.
  - [ ] Linux
  - [x] macOS
  I still need the Linux (RC4b) check; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] A named pipe can also block CUE import, tag preview, source checks or a write. Reject it even if the recording changes after import.
  - [ ] Linux
  - [x] macOS
  I still need the Linux (RC4b) check; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [x] The screenshot test leaves its sample Import and Queue entries behind, so the queue service test fails when both run together.
  - [x] Android
- [ ] Replacing a reviewed recording can apply old cuts to new audio and offer to remove the replacement. Verify the input before writing.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [x] Removing an in-place or undone job offers to delete files it did not generate or has already removed.
  - [x] Linux
  - [x] macOS
  - [x] Windows
  Superseded by E124 (2026-12-16): finished jobs leave the queue, and removing one no longer offers to delete files.
- [ ] History offers Change Release after the job has left Queue.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  superseded by E124 (stop keeping History).
- [ ] The last track in a split recording cannot be selected separately from the previous one.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] A recording replaced midway through a batch can receive another file's tags.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] Editing a hard-linked recording changes every linked copy.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] A failed or abandoned import can leave a record of the file on disk.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] Undo can overwrite new tags or change another library through a hard link.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] Choosing a track hides the menu needed to correct or clear the match.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] On Windows, recovery can mistake a replacement for the published file, and generated paths mix slash styles.
  - [ ] Windows
  I still need the Windows check: the Windows worker was unreachable, and no Windows test covers it yet (RC4b).
- [ ] Interrupting an album edit can leave earlier tracks changed and let a retry overwrite the recovery journal.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] After Undo fails midway, Remixer can reject the restored files on the next attempt.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] An interrupted edit can leave a restored recording with an obsolete file identity, blocking retries.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] Undo can lose its place if Remixer closes immediately after restoring a recording.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] Replacing a temporary Undo file can overwrite the recording with unrelated data.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] Change Release can accept a recording swapped while other tracks are being restored.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] Replacing a destination while Remixer checks the temporary file can overwrite the new recording.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] Stopping an edit before its recovery record is saved can leave an original partly written.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] Saving tags can change a replacement file at a temporary path or overwrite a concurrent edit to the same recording.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] Editing tags in place can lose file attributes such as Finder tags.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] Removing an output during the final check can leave the original eligible for deletion.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] Temporary copies of private recordings can be readable by others in a shared folder.
  - [ ] Linux
  - [x] macOS
  I still need the Linux (RC4b) check; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] A same-size edit that preserves the modification time can escape the final deletion check on Unix.
  - [ ] Linux
  - [x] macOS
  I still need the Linux (RC4b) check; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] An unreadable recovery record can be discarded on restart. A stopped edit can also leave a hidden audio copy.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] Change Release can remove outputs after an original disappears during verification. Interrupted Undo can leave a hidden audio copy.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] Undoing two successive edits to one recording can leave the earlier tags inaccessible.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] Recovery can overlook an interrupted repeat of the same edit, blocking retry and earlier Undo.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [x] The emulator test suite includes cases that require desktop recovery or a host audio encoder.
  - [x] Android
- [ ] Copying a private recording can expose it to other users. A long Unicode extension can break the filename preview.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] Windows refuses to replace a recording while Remixer still holds its temporary file open for writing.
  - [ ] Windows
  I still need the Windows check: the Windows worker was unreachable, and no Windows test covers it yet (RC4b).
- [ ] Queued copies can expose private recordings through temporary files or fallback copies in shared folders.
  - [ ] Linux
  - [ ] macOS
  - [ ] Android
  Not proved yet: the private temporary file is, but no test reaches the fallback copy (`copy_new`), so a revert of it goes unnoticed. It needs a test hook.
- [ ] Other local users can read settings and temporary audio if the desktop data folder is accessible to them.
  - [ ] Linux
  - [x] macOS
  I still need the Linux (RC4b) check; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] A release lookup can change the tags or split points between preview and confirmation.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] The Release tab can keep showing the previous selection after I correct the artist or album.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] After a filename conflict, moving the existing file still leaves the job unable to write.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need the Linux and Windows (RC4b) checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [x] The interrupted Undo test skips the identity check that accounts for a file rename on macOS.
  - [x] macOS
- [ ] A blocked output folder can send a tracklist or cover image to Documents without asking.
  - [ ] Linux
  - [ ] macOS
  - [ ] Windows
  I still need proof of the cover clause on macOS: the tracklist clause is proved, the cover image's fallback has no test (RC6b).
- [ ] Changing the cover size after matching can still write artwork from the previous setting.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  - [ ] Android
- [ ] Tags shows a 250 px thumbnail even when the chosen cover is different or unavailable.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Undo and recovery can remove an empty folder that belonged to me before the write.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  - [ ] Android
  I still need the Linux and Windows (RC4b) and the Android checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] A 3000 px original cover can appear to be missing even when Remixer can embed it.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Choosing a different version can make the best score in the group look like that version's own score.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Cancelling a batch as it splits into albums can prevent the remaining albums from writing.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Split numbers overlap warning symbols and ordinary points have no visible grips.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Queue repeats track counts, shows conflicting counts for the sample album Blue and leaves the target of Open Job unclear. The offline example reads awkwardly.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Headings and labels look too similar to body text. Artist and settings details are small and About omits the app icon.
  - [ ] Linux
  - [ ] macOS
  - [ ] Windows
- [ ] Dragging the corner of a wide split warning sets the cursor instead of moving the point.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [x] The Linux window test misses Write and Undo after the font change moves both confirmation buttons.
  - [x] Linux
  superseded by E124 (finished jobs leave the queue and have no post-write Undo).
- [ ] Private test executables include local build paths. Strip those paths from release binaries.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need to scan the Linux and Windows packages for local build paths.
- [ ] Release packaging can pick up an AcoustID key from the build environment. Clear it before compiling.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need to verify key removal in Linux and Windows packages.
- [ ] Spaces in build paths can split the compiler options into separate arguments. Pass each option intact.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I still need to verify paths containing spaces on Linux and Windows.
- [ ] A mixed import can use another album's artist and title when searching for a release. Keep search hints with their recordings.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Tag Tracks rejected folders and overlapping folder selections could queue the same file twice.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Downloads without a bundled AcoustID key could not search MusicBrainz even with artist and album names, blocking tagged audio writes.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Import counts picked rows instead of their contents in sample data. Queue confirmation needs the intended placement and visible Cancel focus on Windows.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  I could not check Cancel focus on Windows because Master Control timed out.
- [ ] A damaged recording can prevent the rest of a music folder from loading. A second scan can include tracks Remixer wrote earlier.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [x] Android refused to load the original-file prompt after adding bulk selection. The generated method name was invalid.
  - [x] Android
- [ ] A finished album with an already removed source can block cleanup for another album.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] An inaccessible descendant can stop importing the rest of a music folder.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [x] A single Android source could be deleted without the second confirmation.
  - [x] Android
- [x] Undo after album grouping can leave extra jobs for tracks it returned to Import.
  - [x] Android
- [x] Android counts picks as files and some selection actions are too small or hard to read.
  - [x] Android
- [ ] On Windows the Keep originals button needs visible focus.
  - [ ] Windows
- [x] Android Help still describes three import choices and counts jobs. The queue selection icon lacks a long-press explanation.
  - [x] Android
- [x] One unreadable document in an Android provider folder can block readable songs.
  - [x] Android
- [x] Switching tabs resets unchecked Android imports.
  - [x] Android
- [x] Undo on a changed folder can cancel a job without restoring its file. Opening a large folder during Undo can freeze Queue.
  - [x] Android
- [x] Double-tapping Review selection on Android can immediately confirm deletion.
  - [x] Android
- [x] Undo after Remove or Clear All can accept changed folder contents or block the Android interface during a slow transfer.
  - [x] Android
- [x] Undo after removing a folder or clearing Import can reselect unchecked Android songs when their file IDs change.
  - [x] Android
- [x] Clearing Import or removing a job during Android Start can discard the staged copy of an unchecked recording.
  - [x] Android
- [x] Android cleanup can miss a newly grouped song when it reads job IDs and their files separately.
  - [x] Android
- [ ] Desktop Help names Tag Folder on the initial Import screen, where the choice is Folders under Tag Tracks.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] At 760 by 520 the Split toolbar wraps and Review Release falls below the visible window.
  - [ ] Linux
  - [ ] macOS
  - [ ] Windows
- [ ] History can lose its headings and clip the first job in the Mac window tour.
  - [ ] Linux
  - [ ] macOS
  - [ ] Windows
- [ ] A single output says Wrote 1 files. History also uses plurals for one track or entry.
  - [ ] Linux
  - [ ] macOS
  - [ ] Windows
- [ ] Disabled selection controls in light mode have 3.14 to 1 contrast on the Mac.
  - [ ] Linux
  - [ ] macOS
  - [ ] Windows
- [ ] Forgotten Gods stays at six tracks after choosing the 11-track release. Restored points and Detect Silence can block the new timing plan.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Opening a saved long recording with search off reports No network despite a cached release. Restore its track list from disk without sending a request.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] The compact Windows Release view clips the first alternative above the footer.
  - [ ] Windows
- [ ] A restored album without a new match score shows Best match and 0/100. Label it as a saved choice.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Undo on a long recording shows track zero while identification starts. Display the completed count.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Keeping cuts for the same album can swap titles when a quiet gap shifts the first track length.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Detect Silence or Set Track Count can reuse album order after replacing every point with the same number of new cuts.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Keeping one track across a restart can bring back automatic silence cuts.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] An incomplete album listing can offer a split that fails when clicked.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] A cached track list with missing or repeated disc numbers can qualify for an album split on its subtotal.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [x] Desktop split instructions in the phone help source break the Android help consistency test.
  - [x] Android
- [ ] A cached track list with repeated or skipped positions within a disc can qualify on duration.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] The Linux window test can exit with Directory not empty during temporary session cleanup after both input checksums pass. The same binary passed on retry.
  - [ ] Linux
  I simulated delayed unmounts. I still need a live Linux session cleanup check.
- [ ] Desktop navigation hides the way back from a job. Its colours, type and window layout differ from my other apps.
  - [ ] Linux
  - [ ] macOS
  - [ ] Windows
- [ ] A recording can jump back to album matching after checking cuts or skip straight to tags when keeping cuts. The next step is unclear.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Ready to write counted as needing review in the sidebar but showed no pending reviews in the status bar.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [x] Android Queue confirmation puts Remove above Cancel, contrary to the safe default.
  - [x] Android
- [ ] Back to album and Next can replace manual track matches for the same album.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Album results block checking detected cuts before choosing a release.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] The open job loses the Queue highlight and the footer omits write status.
  - [ ] Linux
  - [ ] macOS
  - [ ] Windows
- [ ] Selected cut text fades below readable contrast on compact Linux.
  - [ ] Linux
- [x] Android Queue and Next controls under the wizard steps measure less than 48 dp.
  - [x] Android
- [ ] Returning to the same album can switch Tracklist only back to audio output.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] An interrupted cleanup can leave an input path after removing its completed job.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  - [ ] Android
  I still need the Linux and Windows (RC4b) and the Android checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] When there is no album match, two different buttons offer the same cut review.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Keeping the current cuts after Back to album resets the selected track and playback cursor.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] The compact toolbar loses the active Queue colour inside a job.
  - [ ] Linux
  - [ ] macOS
  - [ ] Windows
- [ ] Selected cuts need higher contrast even without a fade in the compact table.
  - [ ] Linux
  - [ ] macOS
- [ ] Back from tag review jumps to the first flagged cut instead of keeping the listening position.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] A tag preview error leaves no way back when the output folder is unavailable.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Cleanup can erase evidence needed to recover a second edit when the recording is unavailable after restart.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  - [ ] Android
  I still need the Linux and Windows (RC4b) and the Android checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] A temporary read error can lose the list of generated files and let Remixer import them again.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
  - [ ] Android
  I still need the Linux and Windows (RC4b) and the Android checks; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [x] Next silently drops a different pressing selected in the album picker and can show tags for the previous release.
  - [x] Android
- [x] Large text reverses the pressing confirmation buttons and the question opens too low.
  - [x] Android
- [x] Clearing a partial selection of jobs or originals requires selecting everything first.
  - [x] Android
- [x] Separate songs can advance to an unusable tag preview without choosing a release.
  - [x] Android
- [x] After skipping a release to check cuts, a recording can still reach Tags without a required match.
  - [x] Android
- [x] The prompt to choose a release touches Back and Next in the Android split editor.
  - [x] Android
- [x] After a paused job reopens with a saved release ID, Tags can show an identification error even after lookup finishes.
  - [x] Android

- [x] At 130% text size, Undo and Redo leave too little room for the number of cuts to check.
  - [x] Android
- [ ] A lookup in progress can replace a manually confirmed single track.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] A damaged recording can accept cut times beyond its decoded end and produce too few tracks.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Tracklist preview and export collapse adjacent manually cut tracks with unknown titles into a single line.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] The cached waveform can still appear after the recording path becomes an unreadable pipe.
  - [ ] Linux
  - [x] macOS
  I still need the Linux (RC4b) check; macOS is proved in docs/recheck/RC4-desktop-file-safety.md.
- [ ] Opening Check cuts before an offline restart can prevent the saved release from loading.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Marking a split checked during lookup can unnecessarily restart identification.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Applying a timing draft can accept stale cuts after another recording replaces the queued file.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [x] Apple's AAC decoder gave a sample mismatch on intermittent Mac test runs. The same test passed on its own. Investigate repeatability.
  - [x] macOS
- [ ] Manual timing loses its mode label, dims Apply too far and can give an upper limit past the next cut.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Export Tracklist can be empty or use old cuts while lookup is paused after a manual edit.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [x] Reading split metadata on a paused job started decoding the recording on the UI thread in the development build.
  - [x] Android
- [ ] After a failed lookup, picking a release or editing hints can bring back the previous track lengths.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] The split API accepts an album of separate files in the development build.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [x] Adding or moving an ordinary split point can start a second decode while the waveform is loading in the development build.
  - [x] Android
- [x] The Mac file picker can add access metadata after import. Apply and writing a tracklist then reject an unchanged recording.
  - [x] macOS
- [ ] Automatic cuts can turn into manual cuts on restart. Undo can leave the tracklist in manual mode after confirming the same times.
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [ ] Undo while a long recording is being identified keeps the previous cuts' total, so one track reads "0 of 3 complete".
  - [ ] Linux
  - [x] macOS
  - [ ] Windows
- [x] 2026-12-17 (Android): **The version list shows MusicBrainz's placeholder labels.** *Found in testing* (RC1 re-check): Out of It's versions read "Worldwide · 2008 · [no label]" and "[no label] [none]". Leave out "[no label]" and "[none]".
  - [x] Android
- [x] The Mac picture tour counted six removals for five visible jobs. I excluded the completed sample job and verified both sizes and themes.
  - [x] macOS
- [x] 2026-12-17 (Android): **Tag a Folder says a folder of songs holds no audio.** *Found in testing* (RC2 re-check): picking Music/rc2/songs (three MP3s another app put there) showed "Couldn't add: reason=No audio files in that folder". Without a media permission Android lists only the app's own files in a shared folder, so the folder looked empty by its path. Use the path only when it shows every song the picker does; otherwise copy them.
  - [x] Android
- [ ] 2026-12-17 (Android): **Tag Tracks shows each song under a number.** *Found in testing* (RC2 re-check): three songs picked with Tag Tracks list as "1797529613371-0/slip-02_1000000.mp3" and so on, the name of the app's own copy folder before the song's, and they sort by that number (02, 03, 01). Show the song's name and sort by it.
  - [ ] Android
- [x] 2026-12-17 (Android): **Error notes show the core's English text, in every language.** *Found in testing* (RC2 re-check): "Couldn't add: reason=No audio files in that folder"; a Spanish phone gets "No se pudo añadir: reason=…" too, and Undo's "The files in this selection changed…" the same way. Say each failure in the phone's language, without "reason=".
  - [x] Android
- [ ] 2026-12-17 (Android): **Next ends 4 dp past the job screen's right margin.** *Found by the Designer* (RC2 re-check): under the steps, the filled Next button ends at x=1047 px where the step switch and waveforms end at 1037 (`job-split-dark-130.png`, `b441.xml`). End it at the same margin.
  - [ ] Android
- [ ] 2026-12-17 (Android): **Spanish error notes start with a capital after the colon.** *Found by the Designer* (RC9): "No se pudo añadir: No hay archivos de audio en esa carpeta"; Spanish writes lower case after a colon here. Lower-case the note inside the Spanish wrappers (strings_import.xml and the other *_failed strings).
  - [ ] Android
- [ ] 2026-12-17 (Android): **Spanish says both "edición" and "lanzamiento" for a release.** *Found by the Designer* (RC9): the Release step and the error notes say "edición", strings_release.xml and the Queue's tip say "lanzamiento". Use one term (check MusicBrainz's Spanish first).
  - [ ] Android
