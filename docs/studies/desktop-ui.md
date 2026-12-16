# Making Remixer feel finished on a desktop

Keep the native egui window. Give the user a clear first choice on Import, a precise place to work on Split and a way to scan changes quickly in Tags. The two-screen proposal in design/linux/proposal shows the first two ideas. It uses sample audio shapes. It is separate from build 359.

## What we compared

Our baseline is 95f846d, build 357. We checked nine client views in both themes on Linux, macOS and Windows. File references below refer to that revision unless marked otherwise. Judgments about visual quality are inferences from the files and captures.

We read two shallow checkouts without installing or running their code. [Mobile App UI/UX Design](https://github.com/ceorkm/mobile-app-ui-design/tree/0ad61f025fc647417d4b8fb0ca786cb493c5156a) at 0ad61f0 ends with a store screenshot recommendation. Its tracked tree has a skill, an industry reference, a README, an index and a `.gitignore` file. README.md:5 points to MIT, but that checkout contains no LICENSE file. We copied no content. [Rerun](https://github.com/rerun-io/rerun/tree/129c749c78300a8dbbcaad0f900272ab087bc493/crates/ui_tools/re_ui) at 129c749 ends with an ID type change. We inspected its re_ui crate. These snapshots tell us little about longer-term maintenance.

## Worse, same, better

| Assessment of Remixer | Evidence on both sides | What it means |
|---|---|---|
| Worse at explaining the first choice | Mobile SKILL.md:29–36 recommends guidance in empty views. Remixer desktop/src/views.rs:524–536,569–574 puts each explanation in a tooltip and one collective sentence below the buttons. | Show the file type under each choice so people can distinguish one album from a batch before opening a picker. |
| Worse at separating visual roles | Mobile SKILL.md:41–60 separates weights and groups related items. Rerun src/lib.rs:10–18,196–201 and src/design_tokens.rs:10–18 give icons, themes and alerts explicit roles. Remixer desktop/src/main.rs:390–401 sets body and buttons to 15 and desktop/src/views.rs:30–43 uses strong text for headers. The 357 Queue headings look much like the data. | Keep the 359 font fix. Extend the same hierarchy to group labels, selected rows, warnings and primary actions. |
| Worse at checking hover appearance | Rerun tests/integration/checkbox_test.rs:6–25 takes snapshots after hovering in each theme. Remixer desktop/src/pictures.rs:65–81 requests screenshots without staging a hover. | Preserve clean baseline images and capture interaction states separately. |
| Same basic tag comparison | [Picard's metadata pane](https://picard-docs.musicbrainz.org/en/latest/getting_started/metadata_pane.html) compares original and proposed values. Remixer desktop/src/job.rs:1147–1165 already lists both by field. | Keep the columns. Emphasize the changed value and spell out a removal so a dash cannot be mistaken for missing data. |
| Better equipped for precision edits than the mobile recipe | Mobile SKILL.md:32,61,139–146 assumes thumb placement, large padding and a 375-pixel baseline. Remixer desktop/src/job.rs:641–684 supports wheel zoom and dragging, and linux/test-window.sh:43–63 checks a CUE workflow through Undo. | Preserve the two waveforms and visible action bar. Two 80-pixel gaps would consume nearly a quarter of a 660-pixel window. |

## Adopt, adapt, transform

Ranked by impact. Effort is an estimate of engineering work. All options use local tools. No third-party code or assets are needed.

1. **Adapt the desktop theme approach. Take now for the existing layout.** Small. Use installed regular and bold faces in desktop/src/main.rs, readable secondary text, and the existing icon in About. Build 359 addresses the weak headings. Rerun's [egui helpers](https://docs.rs/re_ui/latest/re_ui/) are a reference for separating roles.
2. **Transform the split markers. Take now for the existing layout.** Small. [Audacity's point handles](https://manual.audacityteam.org/man/label_tracks.html) distinguish moving a point from extending a region. Remixer needs one move target. In desktop/src/job.rs:698–729 the old triangle crowded punctuation and a number together. Build 359 uses one number and expands the hit area to the corners.
3. **Transform Import and Split. Park for design approval.** Medium. In desktop/src/views.rs give each input type a short explanation. In desktop/src/job.rs label the adjacent tracks, mark time beneath the detail strip and highlight the entire selected row, including duration. The concept shows how to reduce the search for controls without changing the order of work.
4. **Adapt Picard's change cues. Park for design approval.** Small. Make additions and removals explicit in the Tags comparison. Keep old and new values readable without color. [Mp3tag](https://docs.mp3tag.de/getting-started/main-window/) is useful if editing several files at once ever becomes part of this view. Mixed values would need their own state.
5. **Adapt Rerun's hover checks. Park for a focused test pass.** Medium. Add a separate capture path in desktop/src/pictures.rs. Compare warning grips, buttons, focus, confirmations and long names on all three platforms. The current resting images cannot settle these questions.
6. **Reject adopting the mobile implementation recipe.** High. Tailwind, React and the suggested phone proportions would introduce a second UI stack and compete with the track list for space. The mobile skill is useful as a critique checklist.

## What remains open

The prototype illustrates the empty Import page and a populated Split page. It does not process files. The real queue, release, tag and history views need the same visual review before we call the app finished. We did not measure task completion speed, test the outside apps or verify their cross-platform parity. Native frame behavior and every secondary state cannot be judged from client-area captures.
