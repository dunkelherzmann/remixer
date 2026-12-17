# RC7 desktop workflow

I used tracker lines from 4c57baa. I tested 219fa5f on the Mac and repeated the desktop tests and both tours at 4357c09. Verdicts cover macOS except for the Windows focus requirement in B303. Master Control reported “Host is down” for Linux and timed out on Windows. I left those boxes and Android open. E124 replaces three History requests. I marked the Mac boxes superseded and left the parent boxes open until all platforms have checks.

I ran the desktop, core and FFI tests with `cargo test --locked -p herbs-remixer --features pictures -p hrx-ffi -p hrx-core`. Master Control ran the debug binary with a separate sample library and a fresh HRX_PICTURES directory each time. I saw Save and Close in all four Settings sections in both themes at 1040 × 660 and 760 × 520. The tour stages selections and ignores pointer input. I checked the pictures and used tests for file operations and state changes. Master Control jobs 1003 and 1004 captured the first pair and 1006 and 1007 captured the repeats. To regenerate the named pictures, use a fresh HRX_PICTURES path for each run of the pictures build and set HRX_COMPACT_PICTURES=1 for the smaller window.

| Entry | Verdict | Proof |
| --- | --- | --- |
| E52 | met | `split-light.png`, `tags-light.png` and `queue-light.png` show the recording editor, tag review and queue. `a_long_file_goes_from_added_to_written_and_back` exercised the write. |
| E70 | met | `queue-selected-light.png` showed five. The tour staged six removals by including a hidden completed job. `confirmation_counts_only_visible_jobs` failed with 6 instead of 5 at 3def56a. After the tour fix, it passed and `queue-confirm-light.png` showed five. `select_all_is_a_snapshot_and_writing_jobs_are_protected` and `removing_selected_jobs_keeps_history_and_reports_stale_rows` cover clearing and protection. |
| E74 | met | `desktop_tag_folder_keeps_long_songs_whole_while_batch_splits_them` and `a_mixed_folder_goes_from_added_to_written_and_back` passed. The latter checks ten split tracks and two tagged songs. |
| E78 | met | `a_batch_walks_its_folder_and_sorts_long_files_from_tracks`, `numbered_album_folders_stay_separate_from_loose_or_conflicting_songs` and `redirected_music_always_gets_a_fresh_copy_and_undo_keeps_sources` cover recursion, grouping and the Music destination. |
| E82 | met | `redirected_music_always_gets_a_fresh_copy_and_undo_keeps_sources` preserved Alpha.wav and wrote a numbered copy. `originals_need_an_explicit_selection_and_separate_confirmation` and `losing_an_output_while_verifying_the_input_keeps_the_original` passed. |
| E87 | met | `import-partial-light.png`, `queue-selected-light.png` and `originals-light.png` each show Select all and Deselect all. Two of three originals remain selected for confirmation in `originals-confirm-light.png`. |
| E92 | met | `a_mixed_folder_goes_from_added_to_written_and_back`, `a_batch_splits_into_one_job_per_album_and_a_file_can_move` and the queue and original selection checks in E70 and E82. |
| E98 | superseded | Superseded by E124. `restart_forgets_finished_job_and_keeps_tracklist_and_both_inputs` found an empty history after writing. |
| E124 | met | `forget_completed_after_restart_or_prompt_keeps_audio_and_excludes_only_exact_outputs` and `restart_forgets_finished_job_and_keeps_tracklist_and_both_inputs` passed. `forget_completed_preserves_failed_and_waiting_jobs_but_discards_old_tags` checked unfinished work. |
| E129 | met | `release-light.png`, `split-light.png` and `tags-light.png` show Find album, Check cuts and Review & save, with Back to album and Back to cuts. `back_from_review_preserves_later_cut_even_after_preview_error_and_retry` passed. |
| B69 | superseded | Superseded by E124. `restart_forgets_finished_job_and_keeps_tracklist_and_both_inputs` confirms no History rows remain after restart. |
| B106 | superseded | Superseded by E124. `forget_completed_after_restart_or_prompt_keeps_audio_and_excludes_only_exact_outputs` verifies that History and Queue both empty after completion. |
| B257 | met | `removing_a_batch_after_grouping_keeps_the_other_albums_inputs` cancelled one group and wrote Album Three. |
| B265 | met | `queue-light.png` shows Open Kind of Blue and “No network. Waiting to retry”. The completed Blue album is absent. `queue_labels_keep_artist_year_and_file_without_repeating_the_track_count` passed. |
| B295 | met | `desktop_tag_folder_keeps_long_songs_whole_while_batch_splits_them` picked a folder and one of its songs together and found exactly two tracks including a 16-minute song. |
| B303 | not met | `import-light.png` showed 27 selected across four items (1 + 2 + 23 + 1). In `import-partial-light.png` deselecting Side 1 left 26. The Mac confirmation was top-centred with Cancel outlined. I could not verify Cancel focus on Windows. |
| B307 | met | `desktop_scan_reports_broken_audio_and_explicit_errors_still_abort` and `desktop_scan_skips_verified_outputs_but_keeps_originals_and_explicit_picks` passed. |
| B313 | met | `retaining_a_finished_job_after_cleanup_allows_the_next_album` passed. |
| B317 | met | `desktop_scan_skips_unreadable_descendants_but_explicit_picks_are_strict` passed. |
| B347 | met | `help-light.png` says “Files or Folders under Tag Tracks”. Both appear under Tag Tracks in `import-empty-light.png`. |
| B421 | met | Master Control job 1008, temporary Mac tour, `ready2/queue-confirm-light.png`. I replaced the confirmation with `use_release(1, "kob-gb-1959".into())` on the sample backend. Kind of Blue showed Ready to write and Rumours showed Needs review. Queue showed 2, the list said “2 waiting for review” and the footer said “2 awaiting review”. |
