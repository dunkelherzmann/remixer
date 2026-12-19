# Lyrics from LRCLIB: where each part comes from

Amber numbers in the pictures point to these rows. Craft findings (`fnd_N`) are in the untracked
`.investigation/design-refs.cany`. fnd_1 is LRCGET's search dialog (`SearchLyrics.vue`), the official LRCLIB desktop
client. fnd_2 is LRCGET's track list (`TrackItem.vue`). fnd_3 is the [lyrics study](../../docs/studies/lyrics.md),
which covers beets, OpenLyrics for foobar2000 and Kid3. I took ideas only: no other app's text, icons, colours or
control shapes.

Apps surveyed, and why each is on the list:

- **LRCGET** is LRCLIB's own client and the only app built around the same service. It shows a lyrics state per
  track and a search with LRCLIB results.
- **beets lyrics**: a tagger that fetches lyrics on import. It keeps existing lyrics and records instrumentals
  separately.
- **OpenLyrics for foobar2000**: automatic lookup with manual selection when a match is uncertain.
- **Kid3**: a tag editor with a Lyrics field. It shows that lyrics are just another tag in the tag list.
- **Remixer itself**: Settings (`desktop/src/settings.rs`, the Android settings-end picture), the Tags step
  (`desktop/src/job.rs`, `mockups.tags_tracks_tab`) and Match to Track (`mockups.match_dialog`). They set the
  places and control shapes.

## Desktop (`desktop.png`, `desktop-dark.png`)

| Row | Element | Evidence and choice |
|---|---|---|
| 1 | Check box in Network and cache | The brief puts it with the other lookup options: Look up music only on Wi-Fi sits in Network and cache (`settings.rs`). The desktop uses check boxes for every on/off setting, so this one is a check box too, where the brief says "switch". Off by default (spec §5.4, §12). |
| 2 | What is sent | The study (fnd_3) and spec §5.4: title, artist, album and length, never audio or paths. Same small type as "Stored in this app's settings." Changed from a dialog-on-enable (like click removal) to a note, because nothing is re-encoded or lost. |
| 3 | Lyrics column | LRCGET gives lyrics their own column in the track list (fnd_2). Taken: Status already holds Matched/Unmatched, and a second line in a table row would break egui's fixed row heights (`CLAUDE.md`, egui rows). The column appears only with the lookup on. |
| 4 | Settled states as words | LRCGET shows the state as a short word per row (fnd_2). Changed: plain words instead of coloured badges, because Remixer has no badge colours (no new colours). Found is in normal text; the rest are grey because they need nothing. Instrumental is kept apart from No lyrics on LRCLIB, as the study asks (fnd_3, beets). |
| 5 | Clickable states as small buttons | OpenLyrics lets you pick by hand when unsure (fnd_3). LRCGET has a per-row button that opens its search (fnd_2). Changed: only the three states that open the chooser are buttons, so the click target is explicit. Choose uses Remixer's amber, as Unmatched does. |
| 6 | Lyrics row in Changes to track N | Kid3 and Picard treat lyrics as one tag among the others. Remixer's Tag / Change / Original / New table (Picard's original-and-new, desktop row 6 of `../linux/references.md`). "Nothing until you choose" states the brief's rule where the write is previewed. |
| 7 | Footer line | Remixer's footer states what is waiting (`../manual-tagging` row 14). The spec: a track still unsettled at Write gets lyrics only when certain, so Write Tags is not blocked. |
| 8 | Dialog title and the track's own length | LRCGET compares each result's length with the track's (fnd_1). Taken further: the track's own length sits once at the top, as the brief asks, so each card shows only its difference. |
| 9 | Candidate cards | LRCGET's result rows show title, album, artist and the length difference (fnd_1). The study asks for a preview (fnd_3). Changed: LRCGET hides the words behind a Preview button; here two lines show in each card, because a studio take and a later take differ mostly in length and words. Radio cards follow Remixer's Match to Track and Search Cover cards. The best song starts selected; that is a judgement call, see the hand-back. |
| 10 | No lyrics, last | Remixer's Match to Track keeps Leave Unmatched as the last choice in the same list. Same here. |
| 11 | Cancel and Use | Remixer's Search Cover ends in Cancel / Use Cover. LRCGET applies with one click per row (fnd_1). Changed to a radio and one Use, so nothing is applied by a stray click. |

## Android (`android.png`, `android-dark.png`)

| Row | Element | Evidence and choice |
|---|---|---|
| 1 | Lookups switch | The app's Settings has a Lookups section with Only on Wi-Fi and Clear Cache… (`settings-end.png`). Material's switch list item, as Only on Wi-Fi uses. The summary wraps instead of being cut (convention 14). |
| 2 | Lyrics line under each track | Desktop rows 3 and 4. A phone has no room for a column, so the state is the row's third line with a small icon, under the file name as `tags_tracks_tab` has it. |
| 3 | Choose lyrics (2 songs) | Desktop row 5. Amber outlined pill like the Unmatched card's colours. 36 dp visible in a 48 dp touch band (convention 17). |
| 4 | Lyrics chosen, No lyrics | Desktop row 5, as tonal pills (Remixer's Choose Picture / Search Cover pills). |
| 5 | Looking up | Desktop row 4. A spinner in place of the icon; the line keeps its place. |
| 6 | Bottom sheet, track length on top | Desktop row 8. A bottom sheet is Material's place for a choice tied to the screen below, and Remixer's other phone pickers are sheets. |
| 7 | Candidate cards | Desktop row 9; each whole card is the target. |
| 8 | No lyrics | Desktop row 10. |
| 9 | Cancel and Use | Remixer's thumb bar (Cancel tonal, the action filled), as Search Cover's Cancel / Use Cover. |
| 10 | Waiting count in the top bar | Desktop row 7. The job bar's subtitle already carries the job's one line (`JOB_SUB`). |

## Breaks of a convention

None on purpose. Row 1 differs from the brief's word "switch". The desktop draws every setting as a check box, so a
switch would be the break (convention 3).

## Contrast

Desktop amber text is theme.rs's warn_fg: #864500 in light (6.2:1 on the #ececec buttons, 5.8:1 on the #d6e6fb
selected row) and #ffbe61 in dark (7.1:1 on buttons, 5.6:1 on the selected row). In the selected chooser card the
"Same length" line uses the secondary ink (7.0:1 light, 5.7:1 dark): the muted grey measured 4.0:1 and 3.3:1 there.
Phone amber is #9a5700, as in manual-tagging's draft (5.6:1 on white, 4.96:1 on #fcefdc).
