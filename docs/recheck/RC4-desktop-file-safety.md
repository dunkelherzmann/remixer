# RC4-desktop-file-safety: proof

Checked on the Mac at `c75a7b3a3` (2026-12-17; the same code as this branch before its rebase, plus a named pipe
added to B57's test and run with its mutant). Every entry here is a race, an interrupted write, a
replaced file or a permission, which the desktop window can't set up, so each is proved by its regression
test: it passes at HEAD and fails without its fix. "Without the fix" is either the fix commit's parent
with only the test files applied (`rc4/prove.py`), or a mutation at HEAD that takes the fix out
(`rc4/mutate.py`, mutants in `rc4/mutants.json` and the script itself). Raw results: `rc4/*.json`.
Master Control on the Mac had no screen or input access, and the Linux and Windows workers were unreachable, so
only the macOS sub-boxes are ticked; the rest is proposed as RC4b-desktop-file-safety-linux-windows.
The Android sub-boxes of B210, B244, B447, B475 and B480 stay open: this piece checked the desktop only.
B514 had no regression test; `cached_waveform_is_refused_after_the_recording_becomes_a_pipe` (ffi) is new here.

Counts: met (macOS) 35, not checked 3, superseded 1

| Entry | Tracker line | Verdict | Proof |
|---|---|---|---|
| B41 | Windows denies access when saving a recovery journal or flushing a staged file through a read-only handle. | not checked | Windows only; the Windows worker was unreachable (no route to host), and the fix 07fe55c has no test. Proposed as RC4b. |
| B57 | Batch scans can follow linked folders, block opening pipes or confuse two paths that display alike. | met (macOS) | `batch_skips_links_and_rejects_lossy_names`: passes at HEAD (ok); fails under M-B57 |
| B90 | Preview and waveform loading can hang if a named pipe replaces a queued recording. | met (macOS) | `preview_rejects_an_unwritten_pipe`: passes at HEAD (ok); fails under M1-pipe-handle |
| B93 | A named pipe can also block CUE import, tag preview, source checks or a write. Reject it even if the recording changes after import. | met (macOS) | `unwritten_pipes_cannot_block_import_waveform_or_write`: passes at HEAD (ok); fails at fe3b11e^ with the test applied; fails under M1-pipe-handle<br>`matched_tag_preview_rejects_replaced_source_without_waiting_for_a_writer`: passes at HEAD (ok); fails under M6-blocking-open<br>`refuses_to_remove_an_original_when_another_input_becomes_a_pipe`: passes at HEAD (ok); fails under M1-pipe-handle |
| B98 | Replacing a reviewed recording can apply old cuts to new audio and offer to remove the replacement. Verify the input before writing. | met (macOS) | `replacing_a_reviewed_recording_blocks_writing_even_after_restart`: passes at HEAD (ok); fails at d1d010b^ with the test applied |
| B102 | Removing an in-place or undone job offers to delete files it did not generate or has already removed. | superseded | superseded by E124 (2026-12-16, 8252aa0): finished jobs leave the queue and no removal offers to delete files any more; the old test went with it. |
| B114 | A recording replaced midway through a batch can receive another file's tags. | met (macOS) | `replacing_a_later_recording_during_a_batch_stops_before_touching_it`: passes at HEAD (ok); fails under M-B114 |
| B118 | Editing a hard-linked recording changes every linked copy. | met (macOS) | `hard_links_require_tagged_copies`: passes at HEAD (ok); fails under M-B118 |
| B122 | A failed or abandoned import can leave a record of the file on disk. | met (macOS) | `failed_and_unstarted_imports_leave_no_input_manifests`: passes at HEAD (ok); fails under M-B122 |
| B126 | Undo can overwrite new tags or change another library through a hard link. | met (macOS) | `undo_rejects_replaced_recordings_even_when_the_audio_matches`: passes at HEAD (ok); fails under M-B126<br>`rollback_leaves_newly_linked_opus_comments_alone`: passes at HEAD (ok); fails under M-B126 |
| B134 | On Windows, recovery can mistake a replacement for the published file, and generated paths mix slash styles. | not checked | Windows only; the Windows worker was unreachable, and no Windows test covers it. Proposed as RC4b. |
| B136 | Interrupting an album edit can leave earlier tracks changed and let a retry overwrite the recovery journal. | met (macOS) | `interrupted_album_recovers_verified_prefix_and_protects_the_remaining_journal`: passes at HEAD (ok); fails under M-B136 |
| B140 | After Undo fails midway, Remixer can reject the restored files on the next attempt. | met (macOS) | `retry_undo_after_second_file_failure_recognizes_the_rolled_forward_first_file`: passes at HEAD (ok); fails under M-B140 |
| B144 | An interrupted edit can leave a restored recording with an obsolete file identity, blocking retries. | met (macOS) | `verified_write_can_retry_after_reopening_a_rolled_back_album`: passes at HEAD (ok); fails under M-B144; fails under M-B186b |
| B148 | Undo can lose its place if Remixer closes immediately after restoring a recording. | met (macOS) | `interrupted_undo_resumes_after_rename_without_post_rename_capture`: passes at HEAD (ok); fails under M-B148 |
| B152 | Replacing a temporary Undo file can overwrite the recording with unrelated data. | met (macOS) | `undo_does_not_publish_or_remove_a_swapped_temporary_file`: passes at HEAD (ok); fails under M-B152 |
| B156 | Change Release can accept a recording swapped while other tracks are being restored. | met (macOS) | `change_release_does_not_bind_a_replacement_during_restore`: passes at HEAD (ok); fails under M-B156 |
| B160 | Replacing a destination while Remixer checks the temporary file can overwrite the new recording. | met (macOS) | `replacing_the_destination_during_the_last_check_preserves_the_new_file`: passes at HEAD (ok); fails under M-B160 |
| B164 | Stopping an edit before its recovery record is saved can leave an original partly written. | met (macOS) | `interrupted_before_publication_leaves_the_original_ready_for_retry`: passes at HEAD (ok); fails under M-B164 |
| B168 | Saving tags can change a replacement file at a temporary path or overwrite a concurrent edit to the same recording. | met (macOS) | `same_inode_edit_during_final_validation_survives`: passes at HEAD (ok); fails at 602734f^ with the test applied<br>`tagging_a_swapped_stage_only_edits_the_held_file`: passes at HEAD (ok); fails under M-B168b |
| B172 | Editing tags in place can lose file attributes such as Finder tags. | met (macOS) | `user_attribute_survives_tagging_and_undo`: passes at HEAD (ok); fails at 602734f^ with the test applied |
| B176 | Removing an output during the final check can leave the original eligible for deletion. | met (macOS) | `losing_an_output_while_verifying_the_input_keeps_the_original`: passes at HEAD (ok); fails under M3-outputs-last |
| B180 | Temporary copies of private recordings can be readable by others in a shared folder. | met (macOS) | `interrupted_edit_leaves_private_audio_private`: passes at HEAD (ok); fails under M-B180 |
| B183 | A same-size edit that preserves the modification time can escape the final deletion check on Unix. | met (macOS) | `restored_modification_time_does_not_hide_an_edit`: passes at HEAD (ok); fails under M4-no-ctime |
| B186 | An unreadable recovery record can be discarded on restart. A stopped edit can also leave a hidden audio copy. | met (macOS) | `abandoned_edit_is_cleaned_only_when_the_sibling_still_matches`: passes at HEAD (ok); fails under M-B186<br>`verified_write_can_retry_after_reopening_a_rolled_back_album`: passes at HEAD (ok); fails under M-B144; fails under M-B186b |
| B190 | Change Release can remove outputs after an original disappears during verification. Interrupted Undo can leave a hidden audio copy. | met (macOS) | `losing_a_verified_source_keeps_every_output`: passes at HEAD (ok); fails under M-B190a<br>`interrupted_undo_keeps_a_replacement_and_removes_only_its_own_stage`: passes at HEAD (ok); fails under M-B190b |
| B194 | Undoing two successive edits to one recording can leave the earlier tags inaccessible. | met (macOS) | `consecutive_verified_edits_undo_in_reverse_across_restarts`: passes at HEAD (ok); fails at a2f35f8^ with the test applied |
| B198 | Recovery can overlook an interrupted repeat of the same edit, blocking retry and earlier Undo. | met (macOS) | `interrupted_identical_edit_can_retry_and_undo_both_jobs`: passes at HEAD (ok); fails at 6326fa5^ with the test applied |
| B204 | Copying a private recording can expose it to other users. A long Unicode extension can break the filename preview. | met (macOS) | `tagged_copy_preserves_private_permissions`: passes at HEAD (ok); fails at 3c09ef2^ with the test applied<br>`preview_refuses_an_expanded_extension`: passes at HEAD (ok); fails at 3c09ef2^ with the test applied |
| B208 | Windows refuses to replace a recording while Remixer still holds its temporary file open for writing. | not checked | Windows only; the Windows worker was unreachable, and no Windows test covers it. Proposed as RC4b. |
| B210 | Queued copies can expose private recordings through temporary files or fallback copies in shared folders. | met (macOS) | `queued_tagged_copy_is_private`: passes at HEAD (ok); fails at 293f5ca^ with the test applied |
| B214 | Other local users can read settings and temporary audio if the desktop data folder is accessible to them. | met (macOS) | `settings_and_intermediate_audio_stay_in_a_private_directory`: passes at HEAD (ok); fails under M5-keep-mode |
| B225 | After a filename conflict, moving the existing file still leaves the job unable to write. | met (macOS) | `retry_after_moving_an_existing_tracklist`: passes at HEAD (ok); fails at c98ee5d^ with the test applied |
| B244 | Undo and recovery can remove an empty folder that belonged to the user before the write. | met (macOS) | `desktop_retry_keeps_tracklist_in_the_chosen_folder`: passes at HEAD (ok); fails under M-B244<br>`a_write_cut_off_by_a_kill_is_put_back_at_the_next_start`: passes at HEAD (ok); fails under M-B244b |
| B447 | An interrupted cleanup can leave an input path after removing its completed job. | met (macOS) | `restart_prunes_only_orphan_inputs_after_queue_save`: passes at HEAD (ok); fails at e1b7253^ with the test applied |
| B475 | Cleanup can erase evidence needed to recover a second edit when the recording is unavailable after restart. | met (macOS) | `interrupted_identical_edit_retries_after_previous_job_forgotten`: passes at HEAD (ok); fails at b797d2b^ with the test applied |
| B480 | A temporary read error can lose the list of generated files and let Remixer import them again. | met (macOS) | `forget_completed_retries_an_unreadable_manifest`: passes at HEAD (ok); fails at b797d2b^ with the test applied |
| B514 | The cached waveform can still appear after the recording path becomes an unreadable pipe. | met (macOS) | `cached_waveform_is_refused_after_the_recording_becomes_a_pipe`: passes at HEAD (ok); fails under M2-waveform-recheck |
| B551 | The Mac file picker can add access metadata after import. Apply and writing a tracklist then reject an unchanged recording. | met (macOS) | `picker_metadata_change_allows_read_only_use_of_the_same_recording`: passes at HEAD (ok); fails at cdfd9ab^ with the test applied |
