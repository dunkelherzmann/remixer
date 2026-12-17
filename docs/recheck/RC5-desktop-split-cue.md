# RC5-desktop-split-cue: proof (draft, in progress)

I checked this on the Mac only (macOS sub-boxes). The test copy was the debug build of `cfdaf43` with the pictures feature,
wrapped as `RemixerTest.app` (bundle `org.herbsremixer.recheck-test`), with `HOME` set to a scratch folder and no
AcoustID key. Search MusicBrainz was off. The test audio was made locally with ffmpeg: `test-long.mp3` plus
`test-long.cue` (six tones with 2 s gaps, 3:55), and `test-nogap.mp3` (three 60 s tones with no gaps).
The pictures and saved tracklists are in `~/.local/share/herbs-remixer-recheck/rc5/` (`live/`, `pics/`, `pics-compact/`).

"Fails without the fix" means this: `mutate.py` (in that folder) checks out the fix commit, reverts its non-test source
hunks, and runs the named test. I count it as proof only when the test fails on an assertion. A compile error proves nothing.

All named tests pass at `cfdaf43` (`cargo test --locked -p hrx-core -p hrx-ffi -p herbs-remixer --features
herbs-remixer/pictures`, every suite ok).

| Entry | Verdict | Proof |
|---|---|---|
| E116 | pending | |
| E138 | met (macOS) | Live: on `test-nogap.mp3`, Detect Silence found no cut. In Manual timing I set Number of tracks to 3, pressed Update, typed ends 1:00 and 2:00 (starts followed), then Apply gave three 1:00 tracks (`live/e138-manual-timing-typed.png`, `live/e138-manual-applied.png`) |
| B35 | met (macOS) | Live, no key, search off: the CUE job said "Use the cue sheet to review track times", Check cuts showed Tone 1–6 from the sheet, and Export Tracklist wrote six lines (`live/b35-cue-offline-check-cuts.png`, `live/b35-tracklist.txt`). Android not checked here |
| B110 | met (macOS) | Live only (d1d010b's revert run matched no test): selecting row 6 selects Tone 6 alone; split point 5 at 3:30 and "6 Tone 6" are shown (`live/b110-last-track-selected.png`) |
| B261 | pending | |
| B273 | pending | |
| B367 | pending | |
| B371 | pending | |
| B381 | pending | Live: just after Undo (3 manual cuts back to 1 track) the window briefly read "Identifying tracks · 0 of 3 complete": the completed count, not track zero, but with a total of 3 for one track. Seen in a computer-use capture only; `live/b381-after-undo.png` was taken after it settled and doesn't show it. Retake it before judging or filing the stale total |
| B385 | met | `album_timings_keep_titles_when_reviewing_the_same_release` fails with e477da3's source reverted |
| B389 | met | `album_timings_reidentify_replacement_cuts_until_undo` fails with e477da3's source reverted |
| B393 | pending | 0c4bf94's revert doesn't compile with its test; needs a behaviour-only revert |
| B397 | pending | same as B393 |
| B401 | met | `album_timings_reject_missing_or_repeated_numbered_discs` fails with 04693bc's source reverted |
| B407 | met | `album_timings_reject_missing_or_repeated_track_positions` fails with 05823dc's source reverted |
| B456 | pending | no test in e581076; needs an album (offline can't show it) |
| B467 | met (macOS) | Live (tracklist path): track 3 selected, cursor 2:00, Next then Back to cuts kept both (`live/b467-back-keeps-track3-cursor.png`). Test: `back_from_review_preserves_later_cut_even_after_preview_error_and_retry` fails with 31076b5's source reverted |
| B506 | pending | dfd7166's revert doesn't compile with its test |
| B510 | met (macOS) | Live: three manual cuts with unknown titles give three lines in the review preview and in the export (`live/b510-review-preview-three-unknown.png`, `live/b510-tracklist-manual.txt`). Test: `manual_tracklist_keeps_neighboring_unknown_tracks` fails with 2b05a6b's source reverted |
| B517 | pending | `keep_one_track_across_undo_and_offline_restart_despite_quiet_gaps` fails with 1a5aac5's source reverted; still need to check which part covers B517 and which B521 |
| B521 | pending | as B517 |
| B525 | met | `replacing_a_recording_rejects_an_open_manual_draft` fails with a91b703's source reverted |
| B531 | met (macOS) | Live: typing 2:30 for Track 1's end says "must end after 00:00:00.000 and before 00:02:00.000" (the next cut). The Manual timing toggle stays highlighted and Apply stays legible when dimmed (`live/b531-manual-limit-next-cut.png`) |
| B535 | pending | 2b05a6b's paused-export part still to confirm |
| B541 | met | `manual_cuts_survive_failed_lookup_then_hints_or_release_pick` fails with fbad045's source reverted |
| B545 | met | `add_reads_each_file_and_start_makes_the_jobs` (hrx-ffi) fails with fbad045's source reverted |
| B553 | pending | Undo part: `manual_cuts_are_one_edit_and_invalid_lists_leave_history_alone` fails with be87491's source reverted. Restart part: the revert doesn't compile with its test |
