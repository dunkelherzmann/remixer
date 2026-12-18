# Where each idea comes from (Android phone, portrait)

I approved this on 2026-12-06 (rough mockups; the built app is judged again), drawn from phone apps as `design.md` says ("Phone design comes from phone apps, not from
the desktop app"); the Terms were checked at their primary sources. Each row is an element of the mockups (every picture is drawn light and dark); the
orange number in a picture is the row's number (rows 42 and 50–56 have no badge: they are rules or things left
out). "Proven" says why the idea is safe to borrow. Ratings are the stores' own figures, read on 2026-12-06 (Google
Play, US listing: stars · reviews · installs; App Store: stars · ratings). The notes on what each app shows are in
`.investigation/rea/phone-apps-notes.md` (ids ph1–ph12) and, for the apps of rounds 1–2, `android-notes.md` and the
other `*-notes.md`; the publishers' pictures are in `.investigation/design-refs/phone/` (untracked). Ideas only: no
other app's icons, text or control shapes are used. The colours are Android's own, taken from its Files app
(Colours, at the end), as my rule asks. No third-party app was installed or run; the Files app is part of
Android and was run on the test emulator.

## Apps looked at, and why

| App | Rating | Why it is on the list | Looked at |
|---|---|---|---|
| MP3 Cutter and Ringtone Maker | Play 4.7 · 731K · 50M+ | The most-installed, best-rated phone cutter: a waveform with two handles and ± steppers for fine moves (ph1) | Play listing, publisher's pictures |
| AudioLab Audio Cutter & Editor | Play 4.7 · 339K · 10M+ | The best-rated full audio editor; has a split mode By Silence, a step size for nudges and a bottom bar of tools (ph2) | Play listing, publisher's pictures |
| Music Audio Editor, MP3 Cutter | Play 4.5 · 1.41M · 50M+ | Cut screen with "Set to: Start point / End point" from the playhead and one big Play (ph3) | Play listing, publisher's pictures |
| Automatic Tag Editor (AutomaTag) | Play 4.1 · 100K · 1M+ | The phone auto-tagger: best match, album confidence chip, release length beside the file's (ph5) | Play listing, publisher's pictures (round 1) |
| Evertag: Music Tag Editor | App Store 4.74 · 5.7K | The best-rated phone tag editor found: a release picker as plain rows, the screen's own commands in a top-right menu, a labelled bottom bar (ph6) | App Store pictures |
| Shazam | Play 4.8 · 12.4M · 500M+; App Store 4.89 · 8.9M | How the best-rated song finder shows a match: one big answer, no confidence figure (ph7) | Play and App Store pictures |
| Moises | Play 4.5 · 443K · 50M+; App Store 4.70 · 28.6K | Best-rated stem splitter: a long track's sections as chips over the scrubber; one song opens as its own full screen; Add on the home screen (ph9) | Play and App Store pictures, help centre |
| djay | App Store 4.70 · 78K (Play 3.8 · 223K) | How a running job and what comes next are shown on a phone: the playing track on top, then Up Next (ph10) | App Store pictures |
| Facebook, Microsoft Edge, Files by Google | Play 4.6 · 189M · 10B+; 4.7 · 1.65M · 100M+; 4.5 · 9.15M · 5B+ | ☰ as the last item of the bottom bar (Facebook's Menu, Edge's ☰, the one I already chose); a Trash with Restore and Delete at the foot (Files) (ph12) | Their listings; my earlier approvals |

Looked at and left out: Lexis Audio Editor (Play 4.6 · 153K · 10M+; its pictures are landscape only, ph4), SoundHound
(Play 3.5, ph8), edjing Mix (Play 4.6 · 1.68M · 100M+, landscape decks only, ph10), Fadr's Stems (5K+ installs,
too few to count as proven, ph11). The apps of rounds 1–2 (MixSplitR, Picard, mp3DirectCut, VinylStudio, Audio
Splitter) stay as the source of what the screens hold; none of them is a phone app, so none of them sets a phone
layout any more.

No app does the whole job: none reads tags from a file name, flags the one split point it couldn't place, shows where
Side B starts, compares a file's pieces with a release before splitting, or queues albums. Those parts are ours.

## The elements

| # | Element | From, and why it is proven | Take, change or leave |
|---|---|---|---|
| 1 | **Bottom navigation bar on the three main screens: Import · Queue · History · ☰ Menu**, each an icon over its word, the one in sight on a tinted pill; hidden on a job's screen and on Settings and Trash | Evertag (5 labelled items), Shazam and Moises (one screen per destination), Facebook's Menu as the bar's last item; Edge's ☰ last, which I chose for my phone apps | **Change** Herb's DM's row (‹ › middle slot, tab button, ☰): three places I visit often plus ☰, labelled because a phone has no hover text. ☰ stays last and the size of the other icons (my rule) |
| 2 | Queue's count of the jobs that need input, as Android's badge (16 dp, the error colour, at the icon's corner) | Android's (Material 3) badge on a navigation item; Facebook's counts; spec §8 ("say how many are waiting") | **Take** Android's own badge (round 4: the amber circle looked like the mockups' numbered notes) |
| 3 | ☰ Menu as a sheet over the bar: Settings, Trash, Back Up…, Restore from Backup… (the backup holds settings, queue, History, cache and kept old tags), Help, About, **Quit Herb's Remixer** last; Quit with jobs left asks first, counting every unfinished job | Facebook's Menu tab; `design.md` rule 2 (Quit last); round 2's question | **Change:** Import, Queue and History left the menu for the bar; the exports moved to the job's ⋮ (row 18), where the job is in sight |
| 4 | **Top app bar:** the title with one line under it, the screen's own actions at its right; ← on a job's, Settings' and Trash's screens | Every app looked at (MP3 Cutter, AudioLab, Evertag, Moises); Android's back gesture does the same as ← | **Take** |
| 5 | **+ Add** in Import's top bar once files are added, opening the Add sheet | Moises's Add on its home screen (ph9); round 2's sheet | **Change** from the bottom bar's middle slot: no floating button (nothing drawn over the list) |
| 6 | Three ways to add: Split One Long File, Tag Tracks, Batch, each with one line; large rows on the empty Import, the same rows in Add's sheet | Rounds 1–2 (my request); AudioLab's split modes chosen up front (ph2) | **Take** |
| 7 | Added files: kind glyph, name (wrapping), kind and length | Audio Splitter's Files card (round 1); Moises's library rows | **Take** |
| 8 | Tags from the file name, a line under each file | My request; Picard's and Mp3tag's tags from file names; no phone app shows them | **Ours** |
| 9 | **Start 4 Jobs** (filled) and Clear All in a bar at the thumb, above the navigation bar | AudioLab's "Add to split list" and Save, MP3 Cutter's bottom actions (ph1, ph2) | **Change:** the pill row becomes a full-width bar, the main action taking most of it |
| 10 | **A job opens as its own full screen** (from its Queue card, or after Start), ← back; no tab per job | Moises opens one song as a full-screen player, Shazam a match (ph7, ph9) | **Change** from round 2's job tabs: several open albums are cards in the Queue, one tap each; the bars go so the waveform gets the room |
| 11 | A job's steps as one switch under its bar: **Release · Split · Tags** (Release · Tags for tracks); a dot on a step that needs a look | AudioLab's segmented split mode (ph2); Moises's section chips (ph9); round 2 | **Take** |
| 12 | Whole-file waveform with numbered split points over it | Moises's sections over the scrubber, MP3 Cutter's ruler (ph1, ph9) | **Take** with round 2's numbers |
| 13 | Zoomed strip ±6 s around the selected split point, the ±5 s it searched shaded | MP3 Cutter's zoom (ph1); spec §3.1 | **Take** |
| 14 | **Check Split Point** on a flagged handle (its number in the amber ring, unlike the orange notes); Split and Write Tags with one still flagged asks first: "1 split point not checked. Split anyway?", Cancel · Check Split Point · Split Anyway, stacked as they don't fit one row | Spec §3.1, §10.4; no app flags one split point | **Ours** |
| 15 | ‹ Split point 3 · 9:03.0 › with its reason, then **− 0.1 s · Play · + 0.1 s** | MP3 Cutter's ± steppers, AudioLab's step size (ph1, ph2); Music Editor's one big Play (ph3) | **Change:** nudges are new (a fingertip can't place a split point to a tenth on a 360 dp strip); Play plays across it (2 s each side) |
| 16 | **Split tools at the foot:** Add Split Point (at the playhead), Remove Split Point, Snap to Silence, Detect Silence…, an icon over a two-line word | AudioLab's edit bar at the foot (ph2); Music Editor's Set to playhead (ph3) | **Change:** moved from under the strip to the thumb's reach |
| 17 | Undo and Redo in the job's top bar, on the Split step only; the job's line under its title the same on every step | My rule: a way back for every change; Release and Tags write nothing and are changed by picking again | **Ours** |
| 18 | **⋮ on a job's screen:** Export Tracklist…, Export Cue Sheet…, Pause This Job, Cancel Job…, Help | Evertag's ⋯ menu of the file's own commands; Moises's ⋯ on a song (ph6, ph9) | **Change:** the job's commands live with the job, not in ☰ |
| 19 | Where Side B starts, on the waveform (Side A \| Side B), tracks A1…B5 | Discogs' side positions (Database Guidelines 12); VinylStudio (round 1) | **Ours** on the waveform |
| 20 | Track rows: number, title, length; a length that is off in amber, its figures in the long-press tooltip | AutomaTag's release vs file length (ph5) | **Take** (one figure per row) |
| 21 | Detect Silence…: Threshold, Minimum duration, Number of tracks, Detect Again | AudioLab's By Silence (ph2); Audio Splitter (round 1) | **Take** |
| 22 | Tags from the file name as two editable fields on the Release step | my addition; VinylStudio (round 1) | **Take** |
| 23 | Releases best first as rows: cover, title, artist · year, media · tracks, score | Evertag's release picker rows (ph6); Picard's score (round 1) | **Take** |
| 24 | **The best match, used automatically: the release as one big answer** (cover, title, version) and "Best match · score 96, ahead by 25"; the other releases in short rows under it | Shazam's one big result (ph7); AutomaTag's "Sure" chip (ph5) | **Change:** Shazam shows no confidence; we keep the score in words because a wrong album is costly and I can't hear it on this screen |
| 25 | Versions under the release tapped: country · year · label catalogue number, media | Picard's Other versions (round 1) | **Take** |
| 26 | **Compare Lengths** (bottom bar, or a tap on any release): the release's tracks beside the file's pieces | VinylStudio, AutomaTag (round 1) | **Ours** as a sheet |
| 27 | **Use This Release** at the thumb, filled | AudioLab's Save at the foot; Evertag's ✓ (ph2, ph6) | **Change:** in the bottom bar, not inside the card |
| 28 | Release header on Tags: cover, release, counts, Cover 500 px ▾ | AutomaTag's album screen (ph5) | **Take** |
| 29 | Old → new per changed field (old struck through, new bold) | Picard's compare (round 1) | **Take** |
| 30 | Unmatched track: amber card, Match to Track…: "Which track is A6 (3:44)?", all the release's tracks scrolling between dividers, Leave Unmatched fixed under them, last | MixSplitR (round 1); spec §5.3 | **Take** |
| 31 | Where the files go and each file's name | Audio Splitter's naming preview (round 1) | **Take** |
| 32 | **Split and Write Tags** (long file) / **Write Tags** (tracks), full width at the thumb | AudioLab's and MP3 Cutter's save at the foot (ph1, ph2) | **Take** |
| 33 | Queue: one card per album, sections Waiting for you · Running (Paused) · Next · Done today | djay shows the current track, then Up Next (ph10); Moises's library list | **Change** the order so jobs that need input come first (spec §8) |
| 34 | One state per card, a bar while running | Audio Splitter's progress card (round 1) | **Take** |
| 35 | **Pause All / Resume All** in the Queue's top bar | Evertag's and Moises's screen actions top right (ph6, ph9) | **Change** from the pill row: it acts on the whole screen, so it sits in its bar |
| 36 | Android's notification: current job, jobs left, how many wait, Pause All, Open Queue; drawn on Android's own shade (dark: its near-black shade and lighter cards) | Android's foreground service; HDM | **Take** |
| 37 | Long press on a track ▸ Move to Album… | Picard (round 1); spec §6 | **Ours** as a sheet |
| 38 | ⋮ ▸ Export Tracklist…: the lines, Tracklist only, Copy, Share…, Save to Files… | MixSplitR (round 1); spec §9 | **Take** |
| 39 | Notes with Undo after an action | Android's snackbar, in every app looked at | **Take** |
| 40 | Long-press tooltips (name in bold, what it does) and TalkBack labels on every control, the same words (every label listed in `layout.md`) | Android's tooltips and TalkBack; my rule | **Take** |
| 41 | Questions near the top, Cancel first | `design.md` rule 13; my phone apps | **Take** |
| 42 | Light and dark follow the phone; greys for Android's Files app, one accent, one amber | `design.md` rule 4 | **Take** |
| 43 | History in the navigation bar: one row per finished job, where its files went, Undo; long press for Open in Files, Change Release…, Export Cue Sheet…, Undo… | Shazam's and Moises's library one tap away (ph7, ph9); spec §10.6 | **Change:** a bar item, not a ☰ tab: it is where every Undo lives |
| 44 | Undo… (the row's button too, with its ellipsis) asks first and says what happens | Spec §11; rule 13 | **Take** |
| 45 | Settings: one scrolling page, ← back, from ☰ | Evertag's and Android's Settings | **Take** |
| 46 | Click removal asks first (re-encodes) | Spec §4.5 | **Ours** |
| 47 | Trash from ☰, ← back: tap to pick, Restore · Delete Forever… · Empty Trash… at the foot; both ask first | Files by Google's Trash (ph12); spec §11 | **Take** |
| 48 | About: icon, name, version, one line, author, link, Close | My phone apps | **Take** |
| 49 | Empty states: Import's ways to add and a line on sharing; Queue's "No jobs", History's "No finished jobs", the Trash's "The Trash is empty", each with how something gets there; the heading said once (not again in the top bar); no action bar while empty | Android's empty states; rule 7 | **Take** |
| 50 | No 📌 Keep on Top | My decision of 2026-12-02 | **Leave** |
| 51 | ‹ Back and › Forward slots | Edge's browser row (round 2) | **Leave:** Android's back gesture and ← do Back; no phone app looked at has Forward |
| 52 | Every full screen a tab, the tab button with its count | Edge, Cash Flow, HDM (round 2) | **Leave:** a browser idea; no app here keeps screens as tabs. A job is a Queue card away |
| 53 | The pill row over the button row | Cash Flow (round 2) | **Leave:** a screen's main action is the full-width bar at the thumb (rows 9, 27, 32); a whole-screen action sits in the top bar (rows 5, 35) |
| 54 | A home grid of tool tiles | AudioLab, MP3 Cutter (ph1, ph2) | **Leave:** this app has one workflow; the three ways to add are enough |
| 55 | Shazam's listening button, Moises's stems and chords, djay's decks | They ship there | **Leave:** not asked |
| 56 | MixSplitR's recorder, AutomaTag's lyrics, Audio Splitter's other split modes, Picard's desktop panes | Rounds 1–2 | **Leave** (as before) |

## Terms

My rule of 2026-12-06 (`product.md`): every label uses the name the apps that do the same job use, or the industry's
where they differ; never a coined word. Sources: the notes in `.investigation/rea/` (round 1–3 pictures, READMEs and
docs: MixSplitR, mp3DirectCut, Picard, VinylStudio, Audio Splitter, AutomaTag, AudioLab, Evertag) and the Researcher's
check of 2026-12-06 at the primary sources: Picard's source and Options pages, Audacity's manual, Mp3tag's
documentation, Discogs' Database Guidelines. Nothing is left marked *.

| Term now | Used by | Replaced |
|---|---|---|
| **Split** (the step), **split point** | MixSplitR ("split point", "Waveform Split Editor"); mp3DirectCut ("Save split"); Audio Splitter and AudioLab ("Split", "Splitting mode") | Cuts, cut, cut point |
| **Add Split Point**, **Remove Split Point** | MixSplitR ("add a split point", "delete it") | Add Cut, Remove Cut |
| **Check Split Point**; "1 split point to check" | the noun above (the check itself is ours) | Check this cut; 1 cut to check |
| **Detect Silence…**, **Detect Again** | Audio Splitter ("Re-detect Silence", split By Silence); mp3DirectCut ("Pause detection"); Audacity's Silence Finder (manual.audacityteam.org) | Silence…, Find Cuts Again |
| **Threshold**, **Minimum duration**; Settings: **Silence threshold**, **Minimum silence duration** | Audio Splitter ("Noise threshold", "Min silence duration"); mp3DirectCut (level in dB, pause duration); Audacity's Truncate Silence ("Threshold", "Duration": "the minimum duration that will be treated as silence") and Silence Finder ("Minimum duration of silence") | Quieter than, For at least; Silence is quieter than |
| **Snap to Silence** (kept) | No app moves one split point into the nearest silence; "snap" is the editors' verb (Audacity's Snapping Toolbar, its "Snap" checkbox: manual.audacityteam.org/man/snapping_toolbar.html) | (unchanged; ours) |
| **Trim silence** ("at the start and end of each track"), **Padding** | Audacity's Truncate Silence, the cutters' Trim (AudioLab) | Trim the gaps, Pad |
| **Click removal** | Audacity's Click Removal; VinylStudio ("click and scratch removal") | Remove clicks |
| **Release** (kept), **Use This Release**, **Change Release…** | MusicBrainz and Picard (release); AutomaTag ("Change release") | (unchanged) |
| **Version**, "Pick the version · 4 versions" | Picard ("Other versions"); Discogs ("versions of the release", Database Guidelines) | edition, Pick the edition |
| **Best match**, "Best match · score 96"; Settings: **Use the best match automatically** | AutomaTag ("AutomaTag best match"); Picard (Score, 0–100) | Picked by itself; Pick a release by itself |
| **Match threshold** | Picard's "Minimal similarity for matching files to tracks" (Matching options) | Unmatched below |
| **Unmatched** (kept), **Leave Unmatched** | Picard ("Unmatched Files"); MixSplitR's Unidentified is the same idea | (unchanged) |
| **Match to Track…**, **Match** | Picard (files matched to tracks); MixSplitR ("MusicBrainz Match") | Assign…, Assign |
| **Tags from the file name** | Mp3tag's Convert → Filename - Tag ("Import Tags from File and Folder Names"); Picard's tags from file names | Hints from the file name, hints |
| "No tags: identified by fingerprint"; **Fingerprinting** | AutomaTag (fingerprinting); Picard ("Scan" = AcoustID fingerprint) | No hints: found by its sound |
| **6 tracks**, **single tracks**, "1 track" (never "single": a release type in MusicBrainz, Discogs and Picard) | Every tag editor (Evertag, AutomaTag: tracks, songs) | loose tracks |
| **Move to Album…**, "On its own" ("a job of its own") | Picard groups files into albums (clusters, its expert word); AutomaTag's batch by album | Move to Group…, A group of its own |
| **Side B Starts Here**, "the start of Side B" | Discogs' Database Guidelines 12, Tracklisting: side positions A1, A2…, B1… (support.discogs.com/hc/en-us/articles/360005055373, read 2026-12-06). MusicBrainz's own A1/B1 convention is not verified at an official page (its track "number" is free text) | Make Side Break / Remove Side Break, side break |
| **Preview** | MixSplitR ("Preview Segment") | Play Across |
| **Export Cue Sheet…** | mp3DirectCut ("Cue sheet"); CUE tools | Export CUE… |
| **Export Tracklist…**, Tracklist only (kept) | MixSplitR ("Export Tracklist", Timestamping mode) | (unchanged) |
| **Cover Art**, **Cover art size** | Picard ("Cover Art Options") | Cover, Cover size |
| **File naming** | Audio Splitter ("File Naming"); Picard ("File Naming Options") | File names |
| **ID3 version** | Picard ("ID3v2 version") | MP3 tags |
| Section **AcoustID**, row **API key** | Picard: the field "API key" inside the "AcoustID Settings" group (picard/ui/forms/ui_options_fingerprinting.py) | Own AcoustID key; AcoustID API key |
| **Lookups** (kept) | Picard ("Lookup", verified); VinylStudio ("Lookup Track Listings") | (unchanged) |
| **Queue**, **History**, **Trash**, **Restore**, **Delete Forever…**, **Pause All** (kept); **Back Up…**, **Restore from Backup…** | djay's queue, MixSplitR's Session History, Files by Google's Trash | (unchanged) |
| "three ways to add" (captions and docs only) | plain words; no app names its import choices | three ways in |

Kept though no app has the exact thing, because they are plain descriptions, not terms: "long file", "Compare
Lengths", "Waiting for you", "Tracklist only".

## Notes to change

- None in `design.md`: rule 2's phone sentence now defers to "Phone design comes from phone apps" (☰ stays the
  last item of the bottom bar; full screens needn't be tabs).
- `SPECIFICATION.md` §10 (navigation paragraph, the ☰ list, §10.1, §10.5) now says what is drawn here.
- `SPECIFICATION.md` uses the Terms table's words.

## Colours

My rule: light and dark in the platform's own colours, taken from pictures of its file manager on the
device, never from memory. On Android that is the Files app (DocumentsUI 16, the system's own, which every phone
has), photographed light and dark on the test emulator `hdm-test` (Pixel 8, Android 16) by `sh design/files-app.sh`
on 2026-12-06: its main list, drawer and ⋮ menu. The pictures stay out of git (`.investigation/files-app/`, Google's).
Each value was read from the pictures' pixels (the most common colour of the area; for text, its darkest or
lightest pixel). **Measured** is a colour the Files app shows; **derived** fills a part it doesn't have, from
the measured ones (a step of the same grey ramp, or the other theme's value).

| Part (mockups.py key) | Light | Dark | Where in the Files app |
|---|---|---|---|
| Background, top bar, bottom bar (`bg`, `hdr`) | `#ffffff` | `#202124` | Measured: the list, its app bar and status bar are one colour |
| Text (`text`) | `#1a1b21` | `#e3e2e9` | Measured: title, file names, drawer items |
| Secondary text (`dim`) | `#5f6368` | `#bdbdbe` | Measured: a file's size and date |
| Accent (`acc`) | `#1e88e5` | `#8ab4f8` | Measured: the path ("Downloads") and the drawer's selected item |
| Filled buttons, discs, switches (`accfill`) | `#1a73e8` | `#8ab4f8` | Derived: one step darker than the light accent, so white labels reach 4.5:1; dark uses the accent |
| On a fill (`onacc`) | `#ffffff` | `#202124` | Derived: the background of the other theme, so a filled dark button reads |
| Selected row, pressed, chosen chip (`chipsel`, `pressed`, `band`) | `#e3f2fd` | `#394456` | Measured: the drawer's selected item |
| Lines and outlines (`line`) | `#e0e0e0` | `#5e6267` | Measured: the outline of a file's card |
| Cards (`card`) | `#ffffff` | `#202124` | Measured: outlined cards on the background |
| Sheets and menus (`sheet`) | `#ffffff` | `#3c4043` | Measured: the ⋮ menu |
| Done (`ok`) | `#34a853` | `#81c995` | Measured: the green of video files' icons |
| Dimming behind a sheet (`scrim`) | 40 % black | 60 % black | Measured: behind the drawer (`#666666` over white, `#0d0d0e` over dark) |
| Buttons, raised areas, a switch's off track (`btn`, `surf`) | `#eceef0`, `#f1f3f4` | `#3c4043`, `#303134` | Derived: one and two steps of the dark menu's grey ramp; light from the same ramp |
| Faint and off (`faint`, `off`, `frame`) | `#9aa0a6`, `#bdc1c6` | `#80868b`, `#5f6368` | Derived: between secondary text and lines on the same ramp |
| Snackbar action | `#8ab4f8` | `#0b57d0` | Derived: Material's inverse primary (dark: 4.5:1 on the light snackbar) |

Desktop text fields: in light mode a 1 pt outline in the separator colour (`#e6e6e6` Mac, `#dbdbdc` Linux,
`#e5e5e5` Windows), as Herb's Download Manager already draws its fields (`widgets::field_in`), so the two apps match.
An empty bezeled NSTextField on macOS 27.2 (Aqua, drawn offscreen, 2026-12-17) measured `#e0e0e0`, 6 levels from the
Mac's separator. The corner follows the buttons' 6 pt. Dark fields have no outline: their fill sets them apart, the
manual timing table's included (its own grey outline, both themes, was removed on 2026-12-17). That fill sits a step
from both the buttons and the content (contrast at least 1.1:1 to each); Windows' dark field is WinUI's text box fill
over the content (`#0B` white, `#232323`), where it had been the buttons' `#2d2d2d`. A field with the keyboard is
outlined 2 pt in the accent, as Herb's Download Manager draws one; in dark mode in the system's lighter accent (the
link colour: WinUI's `#99ebff`, GNOME's `#78aeed`, the Mac's `#419cff`), so the ring keeps 3:1 against field and
content. Hover changes nothing, as on the Mac and GNOME. WinUI lightens a text box on hover, but its dark hover
fill (`#2c2c2c`) would be the buttons' grey again, so Windows keeps the field still too.
Number values (Settings Audio and Matching, Detect Silence's count) are drawn as fields, not buttons: they turn into
one when clicked. A field's text is centred in its height.

Not from the Files app: the warning amber, the error red of Queue's badge (Material 3's error colours) and the
mockups' orange note numbers, which are not part of the app.
