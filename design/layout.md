**Current behavior on all platforms.** Completed jobs leave the queue. There is no History or post-write Undo. Earlier illustrations of those features are obsolete. Keep Undo for edits made before saving.

# Android layout (phone, portrait)

I approved this on 2026-12-06 (rough mockups; the built app is judged again). The layout comes from the best-rated phone apps in the niche, and every word is the one those
apps or the audio industry use (`references.md`, Terms).
Arrangement and proportions only: the colours are Android's own, from its Files app (`references.md`, Colours), and the glyphs
stand in for Material Symbols. Numbers in brackets are rows of `references.md` and the orange badges in the pictures. `sh design/render.sh`
writes the SVGs from `mockups.py` and renders the PNGs (headless Edge, twice the size); `sh design/render.sh waveform
tag-preview` does only those. Every picture comes light (`NAME.png`) and dark (`NAME-dark.png`). The sample album
is real-looking; every file, length and score is made up.

| Picture | What it shows |
|---|---|
| `import.png` | Import with four files added: the list takes the room, + Add at the top, Start at the thumb; Add's sheet |
| `empty.png` | Empty states: Import with nothing added (the three ways to add as large rows); Queue with no jobs; History with no finished jobs |
| `waveform.png` | A long file's job, Split: split point 3 flagged; after Snap to Silence with Undo, the rows at the start of Side B and A6's tooltip |
| `candidates.png` | Release, the best match used automatically (one big answer); every release best first with the version pick; Compare Lengths |
| `tag-preview.png` | Tags of the long file's job (A6 Unmatched); Tags of 6 single tracks (old → new); Match to Track… (the list scrolling); Split and Write Tags with a split point flagged |
| `batch.png` | Queue: groups as cards; paused with Undo; Android's notification |
| `menu.png` | ☰ Menu; ⋮ on a job's screen; Quit with jobs left |
| `sheets.png` | Detect Silence…; long press on a track; Move to Album…; ⋮ ▸ Export Tracklist… |
| `history.png` | History: finished jobs with where their files went and Undo…; long press on a job; Undo…'s question |
| `settings.png` | Settings, top and scrolled to the end; Click removal's re-encode question |
| `about.png` | About Herb's Remixer (one Close) |
| `bar-tooltips.png` | Long-press tooltips: + Add, Queue in the bar (what its number counts), ☰ Menu, Snap to Silence |
| `top-tooltips.png` | Long-press tooltips in the top bars: ← and ⋮ on a job's screen, Undo on the Split step, Pause All on Queue |

## How you get around

- **Two main screens in the bottom navigation bar** [1]: **Import** and **Queue** (with Android's count badge, in its
  error colour, of the jobs that wait for you [2]), then **☰ Menu** [3] as the bar's last item. The app opens on Import while
  no job is open, otherwise on Queue.
- **A job is its own full screen** [10], opened from its Queue card (or Open / Pick… on it); ← (or Android's back)
  returns to the Queue. Its bar shows the album ("Rumours"; before a match, the file's name) and holds the spec's
  Waveform, Candidates and Tag Preview as steps [11]: **Release · Split · Tags** for a long file (CUE and tracklist-only jobs start on Split), **Release · Tags**
  for a group of tracks. Once its files are written the job goes to History and its screen closes.
- **Settings** opens from ☰ as full screens with ← [45, 47]; the navigation bar is hidden there and on
  a job's screen, so the work gets the room.
- **Bottom sheets** (one short task): ☰ Menu [3], Add (the three ways to add) [5, 6], Detect Silence… [21], Compare
  Lengths [26], Move to Album… [37], Export Tracklist… and Export Cue Sheet… [38], Cover art size, Settings' pickers.
- **Menus by the control**: ⋮ on a job's screen [18]; long press on a row (a track, a finished job, a card).
- **Dialogs** (near the top, Cancel first, ending at their last line) [41]: Match to Track…, Quit with jobs left, Remove
  from Job…, Cancel Job…, History's Undo… [44], click
  removal's re-encode question [46], Clear Cache…, Change Release on a finished job, Split and Write Tags with a
  split point still flagged [14]; About (one Close) [48]; at the start after a crash, its kept report offered
  ("Herb's Remixer closed unexpectedly", Not Now first, which keeps it for the next start, then Share…).
- **Android's own screens**: Files' pickers (files, folder, CUE sheet, output folder), the Sharesheet, the
  notification [36].

## Sizes (dp; for the build)

- Phone 360 × 780. Status bar 28. Top app bar 56: ← (pushed screens), the title with one line under it, the
  screen's actions at the right (icons 24, unframed; a labelled tonal button for + Add and Pause All).
- Bottom navigation bar 64 (icon 24 over a 12 sp word; the item in sight on a 56 × 30 pill), then the gesture bar 20.
- A screen's main action sits in a 64 high bar at the thumb (a 44 high button, full width; with two, the second is
  filled and takes the rest): over the navigation bar on Import, over the gesture bar on a job's screen.
- The step switch [11] is 38 high under the top bar and stays when the screen scrolls.
- Split step: the waveform block (overview 44 with the split point numbers over it, zoomed strip 96, split point line
  46, the nudge and Play row 50) stays put; the track rows scroll under it; the split tools [16] are the 64 high bar
  at the foot, each an icon over a two-line word.
- Queue's count badge [2]: Android's large badge, 16 high, in the error colour (white on red light, dark red on pink
  dark), at the icon's top right; a different colour and size from the mockups' orange numbered notes.
- Notes (with Undo) sit just above the foot's bar for about five seconds [39].

## Import (`import.png`, `empty.png`) [5–9, 49]

**Empty** (`empty.png`): the three ways to add take the room, as large full-width rows [6], each with its glyph, name,
one line and ›:

- **Split One Long File** ("An album, a vinyl side or a mix, or its CUE"): Files' picker for one audio file or a
  `.cue` sheet (the long file it names comes with it).
- **Tag Tracks** ("One or many single tracks that need their tags"): Files' picker, many files.
- **Batch** ("A folder of both kinds, sorted into albums"): the system's folder picker.

Under them [49]: "Or share files to Remixer from any app. What you add shows here, with what it is and the
tags read from its name." Top bar "Import", "Nothing added yet", no + Add (the ways are on the screen) and no
action bar. The kind of each file is still read from the file itself (length, a CUE beside it), so a long file
picked through Tag Tracks becomes a split job.

**With files** (`import.png`): the ways to add leave the screen and the list takes the room.

1. Top bar: **Import**, "4 added · 2 h 5 min in all"; **+ Add** at its right [5] opens a sheet titled Add with the
   same three ways to add, the same rows and words [6].
2. One row per file or folder [7]: kind glyph (waveform, note, layers), name wrapping onto a second line,
   "Long file · 39:54" / "2 sides of one album · 45:44" / "Batch · 23 tracks in 3 folders" / "Track · 3:58", and
   the tags-from-file-name line [8] ("Fleetwood Mac · Rumours · 1977"; "No tags: identified by fingerprint" in grey). Long press: Treat
   as Track / Treat as Long File, Join as Sides of One Album (two or more selected), Remove.
3. Action bar at the thumb [9]: **Clear All**, **Start 4 Jobs** (filled). Start sends the jobs to the queue, shows
   Queue and says "4 jobs started" with Undo (which takes them back out before anything is looked up). Clear All
   says "4 files cleared" with Undo.
4. The navigation bar [1–3].

## A long file's job, Split step (`waveform.png`) [10–21]

1. Top bar: ←, the album ("Rumours") with one line that is the same on every step of the job: "1 split point to
   check" ("all split points checked" once none is flagged); at its right **Undo** and **Redo** [17] and **⋮** [18]
   (Export Tracklist…, Export Cue Sheet…, Pause This Job, Cancel Job…, Help). Undo and Redo are on the Split step
   only: Release and Tags write nothing, and a pick there is changed by picking again.
2. Step switch **Release · Split · Tags** [11]; an amber dot on Split while a split point is flagged, on every step.
3. **Whole file** [12]: "Whole file" and its length; the waveform with every split point numbered over it (the selected one
   filled, a flagged one amber); the start of Side B [19] as a heavier line with "Side A | Side B" under it; the zoomed
   stretch bracketed. Tap a split point or a place to select it.
4. **Zoomed strip** [13]: ±6 s around the selected split point, its time every 3 s; the handle with its number (drag to move,
   pinch to zoom); the ±10 s it searched shaded; **Check Split Point** on a flagged handle [14].
5. **Split point line** [15]: ‹ previous split point · "Split point 3 · 9:03.0" over its reason ("no silence within
   5 s") or "between A3 and A4" · › next split point; under it **− 0.1 s**, a big round **Play** (2 s before the split point, 2 s after), **+ 0.1 s**.
6. **Track rows** [20], scrolling under the block: A1… B5 with their titles (the matched release's; "Track 1, Track
   2" before a match) and lengths; "Side B" starts the second side [19]; a length far from the release's in amber
   with ⚠, its two figures in the long-press tooltip ("A6 Songbird: 3:44 in the file / the release says 3:20 (24 s
   longer)"). Long press on a split point (handle or number): Preview (2 s each side), Snap to Silence, Side B Starts Here (a
   tick), Remove Split Point.
7. **Split tools at the foot** [16]: Add Split Point (at the playhead), Remove Split Point, Snap to Silence, Detect
   Silence… [21] (Threshold −50 dB, Minimum duration 1.5 s, Number of tracks from the release or typed; Cancel,
   **Detect Again**).

Nothing is written on this step; the split points are written with the tags (Split and Write Tags).

## Release step (`candidates.png`) [22–27]

**The best match, used automatically** (the usual case): under the step switch, the release as one big answer [24]: its cover,
title, "Fleetwood Mac · 1977", the version ("GB · Warner Bros. K 56344 · 12″ Vinyl · 11 tracks") and "Best match ·
score 96, ahead by 25". Under it **Other releases · 3** [23], one short row each (cover, title, year ·
media, score); a tap opens the full list below. Action bar: **Compare Lengths** [26].

**None far enough ahead, or a tap on another release**:

1. **Tags from the file name** [22]: Artist and Album fields (editable; a change searches again), the year and
   media read from it at the right ("1977 · vinyl").
2. "4 releases, best first · tap one to pick it" (or "Pick one: no release is far enough ahead").
3. **Releases**, best first [23]: cover, title, artist · year, media · track count, the score out of 100 at the
   right (tinted when it clears the auto-pick level). The one tapped is outlined and open with **Pick the version**
   [25]: every version of the same album (MusicBrainz's release group), as radio rows (country · year · label catalogue number, media).
4. Action bar: **Compare Lengths** [26], **Use This Release** (filled) [27].

Compare Lengths opens a sheet [26]: the release and version, the score's reasons in one line ("fingerprints 10 of
11 · lengths · file name"), then Track · Release · This file · Off for every track (Side B as a header; what is off
in amber); Close, **Use This Release**. Use This Release re-snaps the split points to the release's offsets (spec §3.1),
shows the Split step if one is now flagged, otherwise Tags.

**Tag by hand** (draft, [`manual-tagging/android.png`](manual-tagging/android.png)): with no match the Release step shows
**Edit Tags** and **Search MusicBrainz**; after a pick they move to ⋮. Edit Tags sets the shared album fields once
(Keep, Varies, Remove, with the songs each change affects), then one open track row at a time. Search MusicBrainz lists
editions at full height and pairs the chosen one's tracks with my songs. See [the sketch](manual-tagging/layout.md).

## Tags step (`tag-preview.png`) [28–32]

1. Top bar and step switch (Tags selected).
2. **Release header** [28]: cover, title, artist · year · country · media, "11 tracks · 1 unmatched" (amber when
   any), **Cover 500 px ▾** (cover art size: 250, 500, 1200, Original; this job only).
3. **Where the files go** [31]: one folder line ("Music/Fleetwood Mac/Rumours (1977)/").
4. **One row per track**: number, title, length; under it the file name it gets [31]. A tap opens the row: one line
   per field that changes, **old struck through → new** in bold [29] (a field with no old value says *none*); the
   MusicBrainz IDs, label, ISRC and the rest counted in one line ("and 11 more…"), which opens them all.
5. **Unmatched** rows [30]: amber card, "Not tagged from the release", the file name it gets ("06 Track 6.mp3"),
   **Match to Track…**: "Which track is A6 (3:44)?", "Its sound matched no track well enough.", then all the release's
   tracks (11) in a list that scrolls between dividers (opened at the row's own place, A6, picked), each with the
   file already matched to it; **Leave Unmatched** under the list, always in sight, last; Cancel, Match.
6. Action bar at the thumb [32]: **Split and Write Tags** for a long file (it splits and tags in one go), **Write
   Tags** for tracks; the job then goes to History and its screen closes, with "11 tracks written to
   Music/Fleetwood Mac/Rumours (1977)" and Undo. While a split point is still flagged, Split and Write Tags asks
   first [41, 14]: "1 split point not checked. Split anyway?" "Split point 3 found no silence within 10 s, so a track
   may start or end in the wrong place." Its three buttons don't fit one row, so they stack at the right in reading
   order: Cancel, **Check Split Point** (opens Split at that point), **Split Anyway** (filled).

Single tracks of one album (Tag Tracks or a batch's album) have **Release · Tags**; the bar says "The Beatles · 6
tracks", the header "tagged as copies" or "tagged in place" (Settings). Long press on a track: Play, Match to
Track…, **Move to Album…** [37] (the other albums of the batch, or On its own: a job of its own), Remove from Job… (asks first).

## Queue (`batch.png`) [33–36]

1. Top bar: **Queue**, "6 jobs · 2 wait for you" ("· paused" while paused); at its right **Pause All** /
   **Resume All** [35].
2. Sections, in this order [33]: **Waiting for you** (amber), **Running** (**Paused** while the queue is paused),
   **Next**, **Done today**. One card per job (one album): cover (the release's, or a note before one is known),
   title, artist and what it is ("2 sides", "long file", "6 tracks"; a lone track "1 track", its file name under it), and **one** state [34]: Needs
   your pick: 3 versions · 1 split point to check (until none is flagged; then Ready to write) · Fingerprinting 4 of 6
   (with a bar) · Waiting · No network: waits to retry · Done · written to …. A card that needs input has one
   button: **Pick…** or **Open**. A tap opens the job's screen; long press: Open, Pause / Resume, Cancel Job…, Move
   to Album… (single tracks).
3. The navigation bar, Queue's item with Android's count badge of the jobs that wait [2].
4. While the queue runs, Android's notification [36]: "Fingerprinting Abbey Road: 4 of 6", "5 jobs left · 2 wait
   for you" (every unfinished job, the running one included), a bar, **Pause All** and **Open Queue**. It goes on
   with the screen off.

Empty (`empty.png`) [49]: the top bar says only "Queue"; the Queue glyph, **No jobs** (the one place it is said),
"Add files on Import, then Start: each album becomes a job here." No Pause All and no count.

## ☰ Menu (`menu.png`) [3]

The navigation bar's last item opens one sheet over the bar (the bar stays; Menu is the only item selected while
it is open, Queue's count badge stays):

- Settings
- Help
- About Herb's Remixer
- **Quit Herb's Remixer** (last)

Android has no Quit of its own and one word for every system: Quit Herb's Remixer stops the queue and closes the
app; with jobs left it asks first, counting every unfinished job as the notification does ("Quit with 5 jobs
left?", "2 of them wait for you. …"; Cancel, Quit). The jobs keep their state and the queue resumes at the next
start.

**⋮ on a job's screen** [18] holds what acts on that job only: Export Tracklist…, Export Cue Sheet… (long files), Pause
This Job / Resume This Job, Cancel Job…, Help.

## History (`history.png`) [43, 44]

In the navigation bar. Top bar **History**, "5 finished jobs". One row per finished job, newest first: "Blue · Joni
Mitchell" (bold), what was done and when ("10 tracks tagged as copies · today 09:15", "A long file split into 9
tracks · yesterday", "Tracklist only: 24 lines · 1 Dec"), and where its files went with a folder glyph
("Music/Joni Mitchell/Blue (1971)/"); **Undo…** at the right [44] (it asks first). An undone job stays, greyed, its folder struck
through: "Undone 28 Nov: 9 tracks deleted". A line under the list says what Undo does.

- Tap: opens the folder in Files. Long press: Open in Files, Change Release…, Export Cue Sheet… (long files), Undo….
- Undo and Change Release confirm permanent removal of generated files or restoration of in-place tags.
- On the Queue, long press a finished job for Remove from Queue. Keep files is the primary action, with Delete files permanently and Cancel below.
- After writing audio copies, the separate original-file dialog names the source and offers Keep original first.

- History is kept until the phone's data is cleared (no Clear History in this round).
- Empty (`empty.png`) [49]: the top bar says only "History"; the History glyph, **No finished jobs**, "Each job
  shows here once its files are written, with where they went and Undo."

## Settings (`settings.png`) [45, 46]

From ☰, a full screen with ←. One scrolling page: section names in the accent colour, each setting's name with its
value under it, switches at the right; a tap on a setting that isn't a switch opens its sheet (a picker, a field or
Android's folder picker).

1. **Language**: Follow the phone (English); English, Spanish.
2. **Files**: Output folder (Music) · File naming (Artist/Album (Year)/NN Title) · Single tracks (Tagged as copies; or
   in place) · ID3 version (ID3v2.4; or ID3v2.3).
3. **Cover Art**: Cover art size (250, 500, 1200 px, Original; 500) · Save cover.jpg (switch, off).
4. **Splitting**: Trim silence (at the start and end of each track; switch, on) · Padding (0.3 s) · Silence threshold
   (−50 dB) · Minimum silence duration (1.5 s).
5. **Matching**: Use the best match automatically (switch, on; a tap on its words opens the level's picker: score
   above 85, and 10 ahead of the next) · Match threshold (60:
   below it a track stays Unmatched).
6. **Vinyl**: Click removal defaults to off. The confirmation explains that split MP3 tracks are re-encoded at the original bitrate.
7. **Lookups**: Only on Wi-Fi (switch) · Clear Cache… (its size; asks first, "Releases and covers are fetched again
   when needed.").
8. **AcoustID**: API key (None: the app's own key).

## About (`about.png`) [48]

A dialog near the top over the screen in sight: the app icon (`icon/`), **Herb's
Remixer**, "Version X (X)" (from `scripts/version.sh` at build time), "Long recordings into tagged tracks.", "By
dunkelherzmann", the link **github.com/dunkelherzmann/remixer** (opens the browser), and one **Close**.

## Tooltips and TalkBack labels (`bar-tooltips.png`, `top-tooltips.png`) [40]

Every control has a long-press tooltip next to it (under a control at the top, over one at the foot): its name in
bold, then what it does in lower case. Its TalkBack label is the same words, the name first, then what it does;
a control with a state adds it after the name (TalkBack reads "selected", "on/off" and "button" itself).

Drawn: + Add, Queue in the bar, ☰ Menu, Snap to Silence (`bar-tooltips.png`); ←, ⋮, Undo, Pause All (`top-tooltips.png`).

| Where | Control | TalkBack label (= tooltip) |
|---|---|---|
| Navigation bar | Import | "Import: add files to split or tag" |
| Navigation bar | Queue | "Queue, 2 wait for you: 6 jobs; 2 wait for you to pick a release or check a split point" |
| Navigation bar | History | "History: finished jobs, where their files went, and Undo" |
| Navigation bar | ☰ | "Menu: Settings, Help, About, then Quit Herb's Remixer" |
| Import | + Add | "Add: pick a long file, tracks or a folder: the three ways to add" |
| Import (empty), Add's sheet | Split One Long File / Tag Tracks / Batch | the row's name, then its line ("an album, a vinyl side or a mix, or its CUE sheet") |
| Import | a file's row | its name, kind and length, then its tags from the file name ("Long file, 39:54, Fleetwood Mac, Rumours, 1977") |
| Import | Clear All | "Clear All: remove the 4 files from Import; Undo puts them back" |
| Import | Start 4 Jobs | "Start 4 Jobs: send them to the Queue" |
| A job's top bar | ← | "Back: to the Queue; the job keeps its place" |
| A job's top bar | Undo | "Undo: put split point 3 back where it was before Snap to Silence moved it" (names the last change) |
| A job's top bar | Redo | "Redo: nothing to redo" (dim) or names the change |
| A job's top bar | ⋮ | "This job: export it, pause it, cancel it; help" |
| Step switch | Release / Split / Tags | "Split step, a split point to check" / "Release step" / "Tags step" |
| Split | the whole file | "Whole file, 39:54, 10 split points; split point 3 selected" |
| Split | a split point's handle | "Split point 3, 9:03.0, no silence within 10 s: drag to move" |
| Split | Check Split Point | "Check split point 3: no silence within 10 s; play it and move it if needed" |
| Split | ‹ / › | "Previous split point" / "Next split point" |
| Split | − 0.1 s / + 0.1 s | "Earlier: move split point 3 a tenth of a second earlier" / "Later: … later" |
| Split | Play | "Play: 2 s before split point 3 and 2 s after" |
| Split | a track row | "A6 Songbird, 3:44, the release says 3:20, 24 s longer" |
| Split tools | Add Split Point | "Add Split Point: at the playhead" |
| Split tools | Remove Split Point | "Remove Split Point: split point 3; Undo puts it back" |
| Split tools | Snap to Silence | "Snap to Silence: move split point 3 to the quietest point within 10 s; Undo puts it back" |
| Split tools | Detect Silence… | "Detect Silence: find the split points again from the silences" |
| Detect Silence sheet | Threshold / Minimum duration / Number of tracks | "Threshold, −50 dB" / "Minimum duration, 1.5 s" / "Number of tracks, 11, from the release" |
| Release | Artist / Album fields | "Artist, from the file name: Fleetwood Mac; a change searches again" |
| Release | a release's card | "Rumours, Fleetwood Mac, 1977, 12-inch vinyl, 11 tracks, score 96 of 100" |
| Release | a version's radio | "GB, 1977, Warner Bros. K 56344, 12-inch vinyl" |
| Release | Compare Lengths | "Compare Lengths: the release's tracks beside the file's" |
| Release | Use This Release | "Use This Release: tag with it and move the split points to its lengths" |
| Tags | Cover 500 px ▾ | "Cover art size, 500 px: this job only" |
| Tags | a track row | "A1 Second Hand News, 2:43, file 01 Second Hand News.mp3: tap for its tags" |
| Tags | Match to Track… | "Match to Track: say which of the release's tracks A6 is" |
| Tags | Split and Write Tags / Write Tags | "Split and Write Tags: write 11 tracks to Music/Fleetwood Mac/Rumours (1977)" |
| Queue | Pause All / Resume All | "Pause All: every job waits; the running one stops where it is; Resume All goes on" |
| Queue | a card | "Rumours, Fleetwood Mac, long file: 1 split point to check" |
| Queue | Pick… / Open | "Pick a version: Kind of Blue" / "Open Rumours" |
| History | a row | "Blue, Joni Mitchell, 10 tracks tagged as copies, today 09:15, in Music/Joni Mitchell/Blue (1971)" |
| History | Undo… | "Undo Blue: permanently deletes its copies; asks first" |
| Settings | a row | its name and value ("Silence threshold, −50 dB"); a switch adds on or off |
| Notes | Undo | "Undo: Snap to Silence on split point 3" (names what it undoes) |
| Dialogs and sheets | each button | its word ("Cancel", "Match") |
| Menus | each item | its word ("Export Tracklist…", "Move to Album…") |

## Ways back for each action that changes data

| Action | Way back |
|---|---|
| Start 4 Jobs | "4 jobs started" with Undo (before any lookup); later Cancel Job… on its card |
| Add, move, nudge, remove, snap a split point; Side B Starts Here; Detect Again | Undo / Redo in the job's top bar on the Split step (also the note's Undo); nothing written until Split and Write Tags |
| Use This Release, version pick, Match to Track… | Pick again on Release, or Match to Track… again; nothing written until Write Tags |
| Move to Album… | "Moved to Greatest Hits" with Undo; or Move to Album… back |
| Split and Write Tags (long file) | Ask whether to keep the original after a successful write. |
| Write Tags (tags in place) | History ▸ the job ▸ Undo puts the kept old tags back |
| Change Release (History, a finished job) | Re-tags, keeping the old tags again; Undo as above |
| Remove from Job…, Cancel Job… | The question first; then a note with Undo |
| Pause All | "Queue paused" with Undo; Resume All |
| Clear All (Import) | "4 files cleared" with Undo |
| History ▸ Undo… (a split or copies) | Confirm permanent deletion first. |
| History ▸ Undo… (tags in place) | The question first; the tags it takes off are kept with the job, so Change Release… or tagging again restores them |
| Click removal on | The question first; switching it off again |
| Clear Cache… | The question first; the cache refills from the services as jobs need it |

## What is remembered

- Which main screen is in sight and which job's screen was open; each job's step, selected split point and zoom.
- The queue, every job's state and its unsaved split points and picks (they survive closing the app and a restart: spec §8).
- Settings (spec §12), including the cover art size, file naming and silence detection defaults; Detect Silence…'s
  last values per job.
- History (every finished job, its files' folder and whether it was undone), the cache of releases and covers, and the old tags kept for Undo.
- Settings' scroll place is not kept: it opens at the top.
- Light and dark follow the phone; the language follows the phone (English, Spanish).

## Words particular to the phone

- Two names: **Herb's Remixer** (long) in the app's own words (About, the ☰ menu, Quit, messages); **Remixer**
  (short, Android's app label) wherever Android draws the name: the home screen (`icon/preview/launcher-*.png`), the
  app drawer, the notification's header, Recents, the Sharesheet, Settings ▸ Apps; and in the app's own words that point
  at one of those lists (the Import hint "Or share files to Remixer from any app.").
- "Quit Herb's Remixer", not Exit; "Share…" and "Save to Files…" for the Sharesheet and Files.
- "long press" where the desktop would say right-click; tooltips are long-press tooltips.

## Commands with no place yet (gaps)

- The spec has no command-line or MCP commands for this app, so none are placed.
- Click removal (§4.5): I kept it as the Settings switch with its question, applying to every MP3 split
  while it is on, so it has no switch on a job (a per-job switch would be a new feature, not drawn).
- No Clear History: History keeps every job (and its kept old tags) until the phone's data is cleared. If it grows,
  Clear History… belongs in History's top bar, asking first, since it ends Undo for those jobs.

## Desktop navigation

[Mac dark draft](navigation/album.png) · [SVG](navigation/album.svg) · [Numbered sources](navigation/references.md). The draft predates the numbered steps and removal of History. Keep the existing [desktop controls and dialogs](linux/layout.md) unless specified here.

1. Native title bar with Herb's Remixer. Toolbar from left to right with Add Files…, Add Folder…, flexible space, Keep on Top and Main Menu. Each Add command offers its relevant import modes. Import shows all five choices, online search and the file list before Next: analyze. Cancel returns to the previous view.
2. Queue with a separate count and the jobs needing review. Highlight both the destination and current job. Clicking a name opens its details. Checkboxes in the full list only select jobs for bulk actions. At compact widths collapse the sidebar, retaining the Queue return button and both destinations in the toolbar.
3. Queue returns to the list beside the persistent album heading. Export Tracklist… opens a save dialog. Show numbered steps Find album, Check cuts and Review & save. Omit Check cuts for separate songs. Detect Silence… in Check cuts asks for confirmation. Adjust points manually there or return to Find album without applying. Protect CUE points from replacement. Manual timing… opens an inline table of linked starts and ends with a count field, Update, Cancel and Apply. Keep the recording endpoints fixed. See [the sketch](manual-timing/layout.md).
4. Artist and edition precede Edit Hints… and Other Releases…. Compare current and album counts, durations and difference above the ordered album tracks. Scroll the table independently, keeping headings and actions in sight. Edit Tags… and Search MusicBrainz… sit beside them and open in the same area: shared album fields once, then a title and number per song, and a search with its pick list. See [the sketch](manual-tagging/layout.md).
5. Keep current cuts and Split into 11 tracks both open Check cuts. Only the latter replaces the points. Review & save previews original and proposed values, art and destination before Write Tags or Split and Write Tags. Back returns to the preceding step. Forget the job after a successful write.
6. Footer shows job state and write status. Show the current lookup or write state and report failures with the next step from the queue. Wrap messages as needed.
7. Keep job commands (including Export Cue Sheet…, Pause This Job and Cancel Job) in Job. Main Menu groups Settings, Help, About Herb's Remixer and Quit Herb's Remixer (⌘Q). Use Quit (Ctrl+Q) on Linux and Exit on Windows. Help and Settings return to the prior selection. Close follows Quit and offers cancellation for unfinished work. Restore queue, window, pane sizes and column widths. No CLI or MCP commands are specified.

Use the same geometry across desktops, with platform window controls and light and dark palettes. Use SF on Mac and Inter elsewhere with glyph fallback. Every command has a tooltip and accessible name.
