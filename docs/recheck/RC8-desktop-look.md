# RC8-desktop-look: proof

Checked on branch recheck/rc8 (2026-12-17). I used the tracker lines of 4c57baa. The desktop app's own picture tour
(`HRX_PICTURES`, a debug build with the `pictures` feature, the sample library, pointer input ignored) drew its 20
screens in both themes at 1040 × 660 and at 760 × 520 (`HRX_COMPACT_PICTURES=1`). Each run had a fresh pictures
folder and its own data folder. On the Mac, Master Control jobs 1011 and 1012 ran it. On Windows it ran through
Master Control, with `APPDATA` pointed at a scratch folder, at 6349509. On Linux it ran under `xvfb-run` at 1×, through Master Control, also at 6349509. The Designer judged the pictures in
two rounds and measured contrast with a pixel script. Where a picture can't show an entry, a test proves it: each
passes at HEAD and fails when its fix is undone by a mutation (`rc8/mutate.py`, mutants in `rc8/mutants.json`,
results in `rc8/mut1.json` and `rc8/mut2.json`).

Three faults found here are fixed on this branch: "Wrote 1 files" and other singular counts (93f8ad6), the selected
Settings section's contrast (4.15:1 on Mac light, 3.25:1 on Mac dark, 4.04:1 on Linux dark) and the first table row
starting inside the heading band (6349509). One isn't fixed here. In light mode a text field has no visible
boundary, so the empty AcoustID key field in Settings can't be seen. Its fix changes the shared widget look, so I
proposed it as RC8b-desktop-light-fields. On Linux, compact Split cuts the selected cut row at the list's bottom edge,
proposed as RC8c-desktop-split-whole-rows. Linux's results for each entry are in the section below the table.

Counts: 13 met on every platform checked; E108 met on macOS and Windows, not met on Linux; 2 not met (E62, E112); 2 superseded (B355, B375).

| Entry | Tracker line | Verdict | Proof |
|---|---|---|---|
| E62 | Give the desktop app a finished appearance across all views. Review the proposed design before applying it. | not met | The design was reviewed and applied (design/reviews.md, 2026-12-16), and every view in the tour has the shared palette, toolbar, footer and step bar. But in light mode a text field can't be seen against the page: `mac/settings-network-light.png` and `windows/settings-network-light.png` show only a blank gap under "Personal AcoustID API key (optional)" (#ffffff field on #ffffff). Proposed as RC8b-desktop-light-fields. |
| E108 | Start the desktop visual redesign with the proposed Import and Split views, navigation and clearer tag comparisons. | met (macOS, Windows); not met (Linux) | `import-*`, `split-*` and `tags-*` (both sizes, themes, platforms) have the proposed step bar, waveform, track table and the tag table with original and new values beside the artwork. |
| E112 | Refine the secondary desktop screens and exercise the workflows on macOS and Windows. | not met | Settings, Help, About, Queue and the originals dialog are finished, apart from the light-mode text fields (see E62, RC8b-desktop-light-fields). The selected Settings section was below 4.5:1 on the Mac. It is fixed here and proved by M-tab: `a_selected_settings_section_is_readable_in_both_themes` passes at HEAD and fails mutated. It now measures 11.94:1 Mac light, 6.77:1 Mac dark, 13.95:1 Windows light and 11.21:1 Windows dark on all four sections. |
| E120 | Make desktop navigation easier to follow using conventions from overlapping music apps and match the appearance of my other desktop apps. | met (macOS, Windows, Linux) | The approved navigation (design/layout.md, Desktop navigation, rules 1–7) is in the pictures. The toolbar has Add Files, Add Folder (menus of import modes), Keep on Top and Main Menu. The Queue count and its jobs needing review are shown. "‹ Queue" sits beside the album heading. There are numbered steps (Find album, Check cuts, Review & save) and a footer with job and write state. The palette and type come from theme.rs, shared with Herb's Download Manager. |
| B47 | The menu button shows a missing character on Windows. | met (Windows) | Every `windows/` and `windows-compact/` picture draws the Main Menu button as three bars, with no missing-glyph box. |
| B73 | The first desktop window clipped tag details and lacked the planned tables, artwork, queue progress, pin and action placement. Dark release text was hard to read. | met (macOS, Windows, Linux) | `tags-*` shows tag tables and artwork unclipped. Keep on Top, queue state and actions are where the plan puts them. Dark release text measures 12.27:1 (`mac/release-dark.png`) and 17.58:1 (`windows/release-dark.png`). The tables' first row started inside the heading band (Windows `import-light.png`: text at y 219, band to 221). It is fixed here and proved by M-band: `the_first_row_starts_below_the_heading_band` passes at HEAD and fails mutated. After the fix the first row sits 17 px below the band, as the later rows sit below their lines. |
| B269 | Headings and labels look too similar to body text. Artist and settings details are small and About omits the app icon. | met (macOS, Windows, Linux) | Headings are bold or larger, and the sidebar group headings measure 4.60:1 (Mac light) and 6.48:1 (Windows dark). Artist and settings text use the body size. `about-*` shows the app icon on both platforms. |
| B327 | On Windows the Keep originals button needs visible focus. | met (Windows) | `windows/originals-light.png`, `originals-dark.png` and `originals-confirm-*.png` draw a heavy outline on the focused Keep originals. |
| B351 | At 760 by 520 the Split toolbar wraps and Review Release falls below the visible window. | met (macOS, Windows, Linux) | `mac-compact/split-*.png` and `windows-compact/split-*.png`: the toolbar is one line and the step's Next action is inside the window. `switching_views_keeps_job_and_compact_actions_visible` passed in the run. |
| B355 | History can lose its headings and clip the first job in the Mac window tour. | superseded by E124 | E124 ended History. The tour has no History screen, and `restart_forgets_finished_job_and_keeps_tracklist_and_both_inputs` (RC7) finds no History rows after a write. |
| B359 | A single output says Wrote 1 files. History also uses plurals for one track or entry. | met (macOS, Linux) | Fixed here (93f8ad6). M-B359-wrote: `one_output_and_one_song_read_in_the_singular` passes at HEAD and fails mutated (the footer reports one output as "Wrote 1 files"). M-B359-batch: the same test fails mutated (the Import table says "1 songs"). The History clause is superseded by E124 (no History). The album summary and the Split into button use the same `quantity()`. |
| B363 | Disabled selection controls in light mode have 3.14 to 1 contrast on the Mac. | met (macOS, Windows, Linux) | Disabled labels measure 5.12:1 on Mac light (#626262 on #f1f1f1, `mac/queue-light.png`), 6.33:1 on Windows light and 5.72:1 on Windows dark. |
| B375 | The compact Windows Release view clips the first alternative above the footer. | superseded by E120 (2026-12-16, 0adb43a) | The approved navigation moved the alternatives into the Other Releases… menu, so the Release view has no list of alternatives left to clip. `windows-compact/release-*.png` and `release-album-*.png` show the track table ending above the footer. |
| B413 | Desktop navigation hides the way back from a job. Its colours, type and window layout differ from my other apps. | met (macOS, Windows, Linux) | `split-*`, `release-*` and `tags-*` show "‹ Queue" beside the album heading. The palette and type come from theme.rs, shared with Herb's Download Manager (see E120). |
| B435 | The open job loses the Queue highlight and the footer omits write status. | met (macOS, Windows, Linux) | With a job open, Queue stays highlighted in the sidebar and the job is highlighted under Needs review. The footer says "Needs review · No files written" (`mac/split-light.png`, `windows/split-light.png`, `windows/release-dark.png`). |
| B439 | Selected cut text fades below readable contrast on compact Linux. | met (Linux) | `linux-compact/split-*.png`: the selected cut has no fade and measures 10.12:1 (light, #2f2f34 on #cde3fa) and 9.36:1 (dark, #ffffff on #304866). The same row is cut by the list's bottom edge, a separate fault proposed as RC8c-desktop-split-whole-rows. |
| B460 | The compact toolbar loses the active Queue colour inside a job. | met (macOS, Windows, Linux) | The toolbar's Queue keeps its accent fill inside a job (`mac-compact/split-dark.png`, `windows-compact/split-light.png`, `windows-compact/manual-dark.png`). |
| B464 | Selected cuts need higher contrast even without a fade in the compact table. | met (macOS, Linux) | Selected row text in compact Split measures 6.77:1 (Mac dark) and 11.94:1 (Mac light), and on Windows 13.95:1 (light) and 11.21:1 (dark). |

Linux (the Designer's pass on `linux/` and `linux-compact/`, 6349509):

- E108 not met. In light mode the Output folder, File naming and API key fields measure 1.01:1 against the pane
  (`settings-light.png`, `settings-network-light.png`; RC8b). Compact Split cuts the selected row (RC8c).
- E120, B413, B435, B460: "‹ Queue" is in split, tags, manual and release; Queue stays highlighted with a job open;
  the footer reads "Needs review · No files written"; the compact toolbar's Queue keeps its fill (10.12:1).
- B73: in `queue-*.png` the first row starts 17 px below the band, and later rows start 16 px below their separator.
- B269: headings are bold and larger; `about-*.png` shows the app icon. B351: the compact Split toolbar is one line
  and "Next: review tags" is inside the window.
- B359: no picture shows a count of one. `one_output_and_one_song_read_in_the_singular` passed in the check's Linux run.
- B363: the weakest text is the light sidebar group heading at 4.52:1. Disabled labels measure 4.84:1 (light) and
  5.48:1 (dark).
- B439, B464: the selected cut measures 10.12:1 (light) and 9.36:1 (dark), with no fade.
- The selected Settings section measures 9.36:1 dark (was 4.04:1) and 10.12:1 light.
- Low: the full-size Split table ends on a half-cut row with no fade, and Manual timing's Track numbers zigzag
  (both in RC8c). Xvfb draws no window frame, so the Linux title bar isn't judged.

Not counted against an entry. The Designer's low findings: the compact Split table shows its last row half
scrolled, the Windows About licence line is left-aligned, the manual timing inputs set their text high, the
originals dialog has tight inner padding (about 7 pt), and an import's "N files in…" expander sits under its row's
separator. Two round-2 findings are not faults. The Inter font licence shows only on Windows and Linux by design,
since the Mac uses the system font. Windows says "Version 0.1.0" because this test build had no `scripts/version.sh`
there (`HRX_VERSION` falls back to Cargo's number), so it says nothing about a packaged build.

## RC8f re-check (2026-12-18)

Checked on branch feat/rc8f-desktop-licences-tour-controls; the final pictures are of its landing commit. The tour ran on the Mac, on Linux under
`xvfb-run` and on Windows through Master Control (`APPDATA` in a scratch folder), full and compact, light and dark,
and now writes NAME.controls.json beside each picture. Window frames were captured on the Mac and Windows with the
window in front; Xvfb draws none, so the Linux frame isn't judged, and Windows was in light mode, so its dark frame
isn't either. The Designer judged nine rounds and passed the last (see design/reviews.md). Round 1 found the licence box three rows short in small text, the
compact Split heading scrolling away, and Manual's last-row sliver and centred headings; round 2 found Split's actions
higher than the other steps and controls lists naming hidden rows; round 3, notice lines too wide for the box and the box ending on half a line; the Reviewer, that a character count can't keep upper-case lines inside the box, so rows are now broken by measured width; round 4, each '=' rule breaking into a row and a stub, the box still ending on part of a line, and the dark top picture keeping the light pass's scroll. The box had used the font's line height, but egui draws a line a whole number of pixels tall and keeps layout to 1/32 of a point, so rows crept off the box's edge (most at Windows' 1.5 with Inter). Rows are now a whole number of pixels tall, each placed at its own position, so the box ends on a whole line at any scale (`the_licence_box_fills_with_body_text`, at 1 to 2 times in the system font and in Inter, at the top and scrolled). Round 5 found the licences' 80-column lines breaking into a full row and a one-word stub in a narrower box, so running text is now joined into paragraphs and wrapped to the box; titles, rules, list items and the "Used by:" lines keep their own lines (`licence_paragraphs_keep_items_frames_and_titles`). Its last rounds found wrapped rows losing their paragraph's indent, the light edge fade at 4.06:1 and the notices' Cargo.lock stamp showing as a raw hash; wrapped rows now keep the indent, the box's fade is 0.35 (4.66:1 or better; app-wide proposed as RC8h) and About leaves the stamp out. All are fixed here, each with a test that fails
without its fix. Round 2 also found two faults that predate this branch, proposed as RC8g, which moved to MT4 (it shares MT4's files): Review & save centres
every column of its tables (the mockups left-align them), and compact Find album ends on half a row.

| Entry | Verdict | Proof |
|---|---|---|
| E62 | not met (Linux, macOS, Windows) | `tags-*` on every system centres its columns, against design/linux/tags.png; `release-*` compact ends on half of row B2 (RC8g, now MT4). Every other view is finished. |
| E108 | not met (Linux, macOS, Windows) | Import, Split and the navigation are as proposed (`import-*`, `split-*`); Linux's earlier faults are gone (whole compact Split rows, outlined light fields). The tag comparison in `tags-*` centres its columns (RC8g, now MT4). macOS and Windows were ticked at RC8; this re-check unticks them. |
| E112 | met (Linux, macOS, Windows) | `settings-*`, `help-*`, `about-*`, `about-licence-*`, `queue-confirm-*`, `originals-confirm-*` pass on all three; the tour drives every step on each. The licence box breaks its lines at spaces to the box's measured width, so none needs sideways scrolling (`licence_rows_fit_the_width_and_keep_every_word`). |
| B (compact Split cuts the selected row, Linux) | met | `linux-compact/split-*`: A2 and A3 whole, the selected A3 fully in view. |
