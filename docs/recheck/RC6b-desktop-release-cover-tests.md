# RC6b-desktop-release-cover-tests: proof

Checked on the Mac on branch recheck/rc6b (2026-12-17). RC6 left B53 and B231's cover clause without a test.
Each entry now has a test that passes at HEAD and fails when a mutation at HEAD undoes its fix
(`rc6b/mutate.py`; mutants and their reasons are in `rc6b/mutants.json`, raw results in `rc6b/mut1.json`). Only
the macOS sub-boxes are ticked.

Counts: met (macOS) 2, not met 0, not proved 0

| Entry | Tracker line | Verdict | Proof |
|---|---|---|---|
| B53 | The desktop editor can show the wrong release after choosing a reissue, and duplicate track numbers on different discs can assign the wrong track. | met (macOS) | M-B53-version (the editor shows the release the chosen reissue is grouped under): `a_chosen_reissue_shows_its_own_details_and_matches_by_disc` passes at HEAD, fails mutated<br>M-B53-disc (a picked track is found by its number, so disc 2's track 1 becomes disc 1's): the same test passes at HEAD, fails mutated<br>The fake lookups gained a reissue of Album One with a bonus disc whose first track is also numbered 1. |
| B231 | A blocked output folder can send a tracklist or cover image to Documents without asking. | met (macOS) | Tracklist clause: proved in RC6 (M-B231-tracklist, `desktop_retry_keeps_tracklist_in_the_chosen_folder`)<br>M-B231-cover (a desktop cover image the folder refuses goes to Documents): `desktop_refused_cover_stays_out_of_documents` passes at HEAD, fails mutated<br>A test-only hook in `core/src/jobs/write.rs` (`REFUSE_COVERS_IN`) refuses the cover in a folder that takes the songs, as Android's Music folder does. No desktop folder behaves like that, so nothing else reaches the fallback. |
