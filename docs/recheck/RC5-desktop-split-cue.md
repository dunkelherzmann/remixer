# RC5-desktop-split-cue: proof

I checked this on the Mac only (macOS sub-boxes). The test copy was the debug build of `cfdaf43` with the pictures feature,
wrapped as `RemixerTest.app` (bundle `org.herbsremixer.recheck-test`), with `HOME` set to a scratch folder and no
AcoustID key. Search MusicBrainz was off. The test audio was made locally with ffmpeg: `test-long.mp3` plus
`test-long.cue` (six tones with 2 s gaps, 3:55), and `test-nogap.mp3` (three 60 s tones with no gaps).
The pictures and saved tracklists are in `~/.local/share/herbs-remixer-recheck/rc5/` (`live/`, `pics/`, `pics-compact/`).

"Fails without the fix" means this: `mutate.py` (in that folder) checks out the fix commit, reverts its non-test source
hunks, and runs the named test. I count it as proof only when the test fails on an assertion. A compile error proves nothing. Where a fix commit also added the API its test calls, `hand_mutate.py` instead reverts only the behaviour line at that commit (each row names it) and runs the test or the whole package.

All named tests pass at `cfdaf43` (`cargo test --locked -p hrx-core -p hrx-ffi -p herbs-remixer --features
herbs-remixer/pictures`, every suite ok).

| Entry | Verdict | Proof |
|---|---|---|
| E116 | met (macOS) | Pictures tour: Release shows "Split into 11 tracks" beside "Keep current cuts", with the file and album totals and their difference (`pics/release-album-light.png`, `-dark`, compact copy); Detect Silence stays in Check cuts (E138). The album-timing tests (`album_timings_*`) pass at the head; `docs/studies/album-splits.md` holds the comparison |
| E138 | met (macOS) | Live: on `test-nogap.mp3`, Detect Silence found no cut. In Manual timing I set Number of tracks to 3, pressed Update, typed ends 1:00 and 2:00 (starts followed), then Apply gave three 1:00 tracks (`live/e138-manual-timing-typed.png`, `live/e138-manual-applied.png`) |
| B35 | met (macOS) | Live, no key, search off: the CUE job said "Use the cue sheet to review track times", Check cuts showed Tone 1–6 from the sheet, and Export Tracklist wrote six lines (`live/b35-cue-offline-check-cuts.png`, `live/b35-tracklist.txt`). Android not checked here |
| B110 | met (macOS) | Live only (d1d010b's revert run matched no test): selecting row 6 selects Tone 6 alone; split point 5 at 3:30 and "6 Tone 6" are shown (`live/b110-last-track-selected.png`) |
| B261 | met (macOS) | Pictures tour: the warning point's number sits inside its triangle with no collision, and ordinary points carry a round numbered knob (`pics/split-light.png`, `-dark`, compact copies) |
| B273 | met | `two_digit_warning_drags_from_either_corner_but_not_outside_the_triangle` fails with f8eea54's hit test reduced to the line alone |
| B367 | met | `album_timings_replace_manual_points_and_keep_order_after_restart` fails (tests.rs:2505, the new points) when cf7a105's album plan keeps existing points |
| B371 | met | `a_release_is_fetched_once_then_kept` fails when `cache_only` may fetch (cf7a105). New `desktop_search_off_restores_a_saved_release_from_disk_without_a_request` (hrx-ffi) fails with search-off release wired back to No network |
| B381 | met | `identifying_shows_the_completed_count` (desktop) fails with the label set back to "Identifying track {} of {}" (it read "track 0 of 1"). A stale total remained: Undo during identification kept the previous cuts' total ("0 of 3" for one track). Fixed here (new bug at the end of bugs.md); `undo_during_identification_counts_the_restored_tracks` failed before the fix (left 0 of 3, right 0 of 1). Both runs, and the B371 wiring test's, are in `new-tests.log` |
| B385 | met | `album_timings_keep_titles_when_reviewing_the_same_release` fails with e477da3's source reverted |
| B389 | met | `album_timings_reidentify_replacement_cuts_until_undo` fails with e477da3's source reverted |
| B393 | met | `keep_one_track_across_undo_and_offline_restart_despite_quiet_gaps` fails (tests.rs:2722) when 0c4bf94's restart again derives manual cuts from the points |
| B397 | met | `album_timings_reject_a_matching_subtotal_before_offering_to_split` fails (tests.rs:2608) when 0c4bf94's `complete_tracklist` accepts a partial listing |
| B401 | met | `album_timings_reject_missing_or_repeated_numbered_discs` fails with 04693bc's source reverted |
| B407 | met | `album_timings_reject_missing_or_repeated_track_positions` fails with 05823dc's source reverted |
| B456 | met | `unchanged_album_preserves_output_choice_and_manual_matches` (desktop) fails with e581076's source reverted: Keep current cuts resets the view (album.rs:493) |
| B467 | met (macOS) | Live (tracklist path): track 3 selected, cursor 2:00, Next then Back to cuts kept both (`live/b467-back-keeps-track3-cursor.png`). Test: `back_from_review_preserves_later_cut_even_after_preview_error_and_retry` fails with 31076b5's source reverted |
| B506 | met | `manual_cuts_use_decoded_duration_even_before_a_lookup` fails (tests.rs:559) when dfd7166's editor limit uses the container length and the decoded-length check is removed |
| B510 | met (macOS) | Live: three manual cuts with unknown titles give three lines in the review preview and in the export (`live/b510-review-preview-three-unknown.png`, `live/b510-tracklist-manual.txt`). Test: `manual_tracklist_keeps_neighboring_unknown_tracks` fails with 2b05a6b's source reverted |
| B517 | met | `keep_one_track_…` fails at its Check cuts case (tests.rs:2794) with 1a5aac5's `segments.is_empty()` back to `analysis.is_none()` |
| B521 | met | `edits_during_a_running_stage_wait_for_its_end` fails (tests.rs:992, lookup restarted) with 1a5aac5's `draft.is_some()` removed |
| B525 | met | `replacing_a_recording_rejects_an_open_manual_draft` fails with a91b703's source reverted |
| B531 | met (macOS) | Live: typing 2:30 for Track 1's end says "must end after 00:00:00.000 and before 00:02:00.000" (the next cut). The Manual timing toggle stays highlighted and Apply stays legible when dimmed (`live/b531-manual-limit-next-cut.png`) |
| B535 | met | `manual_tracklist_keeps_neighboring_unknown_tracks` fails at its paused export (tests.rs:2988) with 2b05a6b's current-cuts export disabled |
| B541 | met | `manual_cuts_survive_failed_lookup_then_hints_or_release_pick` fails with fbad045's source reverted |
| B545 | met | `add_reads_each_file_and_start_makes_the_jobs` (hrx-ffi) fails with fbad045's source reverted |
| B553 | met | Undo part: `manual_cuts_are_one_edit_and_invalid_lists_leave_history_alone` fails with be87491's source reverted. Restart part: `automatic_and_explicit_tracklists_keep_their_mode_on_restart` fails (tests.rs:3086) when restored points are marked manual again |
