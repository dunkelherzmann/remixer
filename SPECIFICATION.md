# Herb's Remixer: specification

I approved this on 2026-12-06 (with the mockups in `design/` and the four defaults in §13). Herb's Remixer is an Android app that turns a long recording (an album saved as one file, a vinyl
side, a DJ mix) into separate, correctly tagged tracks, and tags single tracks and whole batches the same way. It
finds the release by fingerprinting, track lengths and the hints in file names and tags, using only free tools
and databases: Chromaprint, AcoustID, MusicBrainz and the Cover Art Archive. It uses no paid recognition service.

This file describes what the app does and how it looks. The code stack is not decided here: W1's proof
(`docs/proof.md`) decides it. Facts about outside services rest on `docs/research.md` (researcher, 2026-12-06) and are
marked [R]; anything still unproved is marked **unproved** and listed in §13.

**Two names** (2026-12-06): **Herb's Remixer** is the long name, used wherever the full name shows (the app's
own screens: About, the ☰ menu's About and Quit, its messages; this spec and the docs). **Remixer** is the short
name: Android's app label, so it is what Android shows on the home screen, in the app drawer, in the app's
notifications, in Recents, in the Share sheet and in Settings ▸ Apps. Wherever the app's text points at one of these Android lists, it
uses "Remixer", the name the user will see there (the Import hint: "Or share files to Remixer from any app."). The repository is
github.com/dunkelherzmann/remixer.

The Android application ID and Kotlin namespace, the Mac bundle identifier and the Linux Flatpak ID are all
`com.dnklhrzmnn.herbsremixer`. Releases up to v0.2.2 used `org.herbsremixer.app` on Mac and Linux; the installers
replace that copy, and on Linux they move its queue and settings over (`~/.var/app/<id>/data/herbs-remixer`).

Every request in `enhancements.md` maps to a section here; the map is in §14.

## 1. What it works on

- **Three ways to add files**, all from one Import screen (§10.1):
  1. **One long file** that needs splitting, then identifying and tagging.
  2. **Tracks**: one or several files that are already single tracks and only need identifying and tagging.
  3. **A batch**: a folder or many files mixing both kinds. The app sorts them (§6) and works through them in the
     queue (§8).
- Files are picked with Android's file picker or a whole folder (the system's folder picker), or shared into the app
  from another app (Android's Share sheet). A file on the phone's storage that the app may read there is read in
  place; any other (another app's, a cloud drive's) is copied into the app's storage first, and the copy goes once
  no job uses it. Picked files are listed, and become jobs, in the order of their names, each shown by its own
  folder and name, never the copy's.
- **Formats:** MP3 first (my files are MP3). FLAC, M4A/AAC, Ogg Vorbis/Opus and WAV are read, cut and tagged in
  their own format. **Never transcoded:** a track is whole frames or packets copied from the source, so it keeps
  the source's quality (measured in `docs/cut-proof.md`). WAV, MP3, M4A and Opus play from and to the exact sample;
  FLAC is cut at the nearest frame (within about 50 ms at the usual 4096 samples a frame), and Vorbis starts at the nearest packet (about 12 ms). Opus decodes through opus-pure, a pure-Rust
  decoder (R03b-opus: Symphonia has none), in mono, stereo and surround. The one exception is optional
  click removal (§4.5), which must re-encode and says so before it runs.
- Splitting writes new files. Tagging writes copies unless the user enables in-place edits. Keep backups.

## 2. Tags from the file name (my addition)

A long file's name, its folder's name or its own tags often hold the artist, the album, or both, in part or in full
("Pink Floyd - The Wall (1979) [Full Album].mp3", "01 Side A.mp3" in a folder named after the album).

- The app reads these clues before any lookup: existing tags (artist, album artist, album, title, year, track
  number, disc), the file name and the folder names above it.
- Names are split on the common separators (" - ", "–", "_", brackets) and cleaned of noise words ("full album",
  "320kbps", "HQ", "remastered"). Years in brackets become the year hint, and "vinyl rip", "LP" or "Side A"
  become a media hint (§5.3, point 5). What is left becomes artist and album guesses, each with a confidence.
- These clues are used to **search** MusicBrainz for candidate releases (§5) and to **rank** candidates, never as the
  answer on their own: the fingerprints and the track lengths decide (§5.3).
- What was found is shown as "Tags from the file name" on the Import screen's row for the file and on the Candidates screen, where they can be
  corrected by hand ("Artist", "Album" fields), which re-runs the search.

## 3. Splitting a long file

### 3.1 Finding the split points

W1's proof (`docs/proof.md`) settles the order: silence alone finds at most 3 of 9 boundaries on an album that runs
track into track, and a fingerprint only matches when it starts near a track's real start. So the release's track
lengths lead, and silence refines.

1. **First track:** the first track starts at the file's start. The app fingerprints 120 s from 0 and looks it up
   with durations in steps of about 10 s (60–600 s, about 55 requests, some 20 s at AcoustID's limit) until a
   recording is found (§5.2). Its releases give the full track list with lengths.
2. **Track lengths:** the chosen release's track lengths give where each split point should be. The app
   **re-snaps** each split point to the quietest point within ±10 s of the release's offset; a split point with no
   quiet point nearby keeps the offset and is marked "Check split point". The quietest point is the middle of the
   longest stretch below the silence threshold (at least 20 ms; each 10 ms of distance from the offset counts
   against it as 1 ms of length). Each offset is counted from where the track before it starts: the end of the gap
   its split point snapped to, or its kept offset, so a lead-in or a record turned over doesn't shift the tracks
   after it. Each track is then confirmed by its own fingerprint, taken from its split point (a start up to 10 s
   off still matches). On the proof's album this puts all 9 split points within 2.5 s of the real boundaries.
3. **Detect Silence** (when no release is found, or by hand on the Split step): gaps quieter than a threshold
   (default −50 dBFS) for longer than a minimum (default 1.5 s); each gap's middle is a split point. Silence at the
   file's start or end isn't a gap. Silence
   threshold and minimum silence duration are adjustable (Detect Silence…). The segments it gives are fingerprinted
   from their starts and their lengths go to MusicBrainz's TOC lookup (§5.3).
4. **Known count:** when the user types the number of tracks, or the release is matched, the app keeps the right
   number of split points (the longest gaps); with fewer gaps than that, it says how many are missing, to be added
   by hand.
5. **Continuous recordings** (DJ mixes, live albums, gapless albums): split points come from the matched release's
   lengths or by hand.

Desktop offers a separate album split on the Find album page for a single recording without a cue sheet. Require at least two positive track lengths and allow a total difference of at most one second per track, capped at ten seconds and 1% of the file. The listener chooses between keeping the current cuts and replacing them with cumulative album timings. Check nearby silence independently at each cut. Keep the chosen order for tags and review the boundaries before writing. Undo restores the previous cuts.

### 3.2 Vinyl sides and multi-disc sets

- A recording can be one side, both sides, or several discs. The Split step marks where Side B (or the next disc)
  starts (a silence of 8 s or more, or the lead-out click pattern, or by hand: long press a split point ▸ Side B
  Starts Here) and
  numbers tracks per side (A1, A2, B1…) or per disc (1-1, 2-1…), following the matched release's media.
- Several files that are the sides or discs of one release (Side A.mp3, Side B.mp3) are joined into one job (§6).

### 3.3 Trim silence

- Option, on by default: trims leading and trailing silence from each track down to a short padding (default 0.3 s),
  on frame boundaries for MP3. Off keeps every second of the source.

### 3.4 Cue sheets

- **Import:** a `.cue` file beside the long file (or picked by hand) gives the split points and titles at once; the
  app still identifies the release to fill the rest of the tags. For files readable by path, the app checks for
  a same-named sibling sheet. Android may grant access to only one document at a time. Pick the sheet and audio
  together, or pick the sheet first and choose its recording when asked. Imported titles follow their cut points
  through edits and take precedence over matched titles in the preview, written tags and exports.
- **Export Cue Sheet…:** any job can write a `.cue` for the long file, with the split points and the matched tags, so other
  players and editors can use it without the split files.

## 4. The waveform editor

The Split step (§10.2) shows the long file's waveform with its split points and lets every split point be checked
and moved before anything is written.

- An overview of the whole file on top; below it a zoomed strip around the selected split point.
- Split points are handles on the waveform, numbered, each between two named tracks (the matched titles, or
  "Track 1, Track 2" before a match). A split point marked "Check split point" stands out.
- Touch: tap a split point to select it; drag its handle to move it; pinch to zoom; ‹ › step to the previous or next split point;
  Preview plays a few seconds across the selected split point (2 s before, 2 s after) so the user hears where it falls.
- Add Split Point (at the playhead), Remove Split Point, −0.1 s / +0.1 s, and Snap to Silence (moves the selected
  split point to the quietest point nearby).
- Every change can be undone (Undo, Redo).
- Desktop **Manual timing…** lets you enter a track count without detecting silence. Type each track's start as
  minutes:seconds or hours:minutes:seconds, optionally with milliseconds; a track ends where the next one starts.
  The first start stays at zero. **Set end times** (a check box beside Update, off by default) adds an End field
  to every track: a blank End follows the next start (shown in grey), and an earlier End leaves a gap row before
  the next start. The audio in a gap, and after the last track's End, goes into no file. Turning the check box
  off drops the typed ends. Reject empty, reversed and out-of-range times, and an End outside its track.
  Apply updates the cuts and ends as one undoable edit. Cancel leaves them alone. Neither action writes music.
  Existing CUE protections still apply. Detect Silence, Set Track Count and the album's timings replace every cut,
  and the typed ends go with them: the last track runs to the recording's end again.
- Track rows under the strip show each track's number, title and length, so a length that's far from the release's
  stands out (shown in the row's warning colour; the figure is in its long-press tooltip).

### 4.5 Click removal (optional)

- Off by default. When enabled in Settings, it removes vinyl clicks from split MP3 tracks and re-encodes them
  at the original bitrate. Settings asks before enabling it. Tag-only jobs and other formats keep the original audio.
- Import, Split and Tags show the source duration rounded to the nearest second. Trim Silence affects the output
  boundaries without changing the source duration in the preview.

## 5. Identifying the release and the tracks

### 5.1 Why not one Shazam-like lookup

Shazam has no free public API, and AudD and ACRCloud are paid [R], so they are out. W1's proof (`docs/proof.md`)
measured the free route: a whole track matches on AcoustID (12 of 12, scores about 0.99, fingerprinted on the
phone), but a window from the middle of a track never does (0 of 72), even with the track's true length. So the app
**fingerprints each track from its start**, never snippets from the middle, then votes on the release.

### 5.2 Fingerprinting each track from its start

- **Long file:** the first track is found from the file's start (§3.1, point 1); after the split, each track is
  fingerprinted from its split point and looked up on AcoustID with its length. Each answer gives recordings and the
  releases they appear on. The lookup's duration must be within about 7 s of the track's real length (proof: 10 of
  10 from −7 s to +5 s, 5 of 10 at ±10 s).
- **Single tracks:** each file is fingerprinted whole and goes straight to the per-track lookup.
- Fingerprints are made on the phone; only the fingerprint and the length go to AcoustID, never the audio.
- A fingerprint covers at most the first 120 s of its track, as fpcalc does (Chromaprint's algorithm 2, from the
  file's own samples with every channel). One decode of a long file fingerprints all its tracks.

### 5.3 Choosing the release

One song can be on many releases (the album, a single, compilations, reissues). The app scores every release that
any segment's recordings appear on, from:

1. **Fingerprint votes:** how many segments match recordings on that release, and how strongly (AcoustID's score).
2. **Track lengths:** how close the segments' lengths are to the release's track lengths, in order; the strongest
   signal after the votes (beets gives length a weight of 2.0 [R]). Track count counts too.
3. **Tags from the file name** (§2): artist and album names close to the release's.
4. **TOC lookup:** MusicBrainz's fuzzy TOC lookup over the split lengths finds the release with every length off by up
   to 5 s (proof: 5 of 5 albums), but only with the right track count, and returns similar-length albums too: it ranks,
   fingerprints decide.
5. **Media:** vinyl sides found in the file favour vinyl releases; `media-format=all` widens the search beyond CDs [R].

- The result is a list of **candidate releases with a score out of 100**, best first (§10.3). The best is picked
  automatically only when it scores above the best-match level (default 85; "Use the best match
  automatically" in Settings) and leads the next by at least 10;
  otherwise the user picks. Releases with the same recordings (reissues, regional versions) can't be told apart by
  sound: they are grouped under the best, and the user picks the version (country, year, label, barcode shown).
- **Then each track:** with the release chosen, each segment is matched to one of its tracks by fingerprint and
  length. A track whose match is weak (below the match threshold, 60 by default) is marked **Unmatched**: it is not tagged from the
  release unless the user matches it by hand on the Tags step (Match to Track…).

### 5.4 Lookups and limits

- AcoustID: at most 3 requests a second, with the app's key [R]. From 2027-01-01 AcoustID asks for a user key for
  lookups [R]; what that means for an app is **unproved** (§13). Settings has a field for the user's own AcoustID
  API key (AcoustID Settings ▸ API key, Picard's wording).
- Every build carries the app's AcoustID application key, on the phone and on the desktop, my own installs and public
  releases alike: AcoustID app keys are meant to ship inside apps, as Picard's does (my decision of 2026-12-18). It comes
  from a key file outside the repo at build time (a repository secret on GitHub) and never enters the repo, a log or
  a test. No other private key goes into a build.
- MusicBrainz: at most 1 request a second, with a proper User-Agent naming the app and its version [R].
- Cover Art Archive: no rate limit [R]; images at 250, 500 or 1200 px, or the original.
- LRCLIB (lyrics, E145): asked only while Settings ▸ Look up lyrics on LRCLIB is on (off by default), at most one
  request every 300 ms, no key. Only a track's title, artist, album and finished length leave the device, never audio
  or paths. The exact song is asked first (`/api/get`, LRCLIB allows two seconds either way), then a search by title
  and artist. One plausible song of the right length, or several holding the same words, is found; a different
  length, a live take beside a studio one, or several texts leave the choice to the user. Answers are untrusted text:
  control characters are stripped, timed lyrics become plain lines and anything over 64 KiB is dropped
  (docs/studies/lyrics.md).
- All requests go through one queue that keeps these limits (§8), retries on a timeout, a dropped connection or a busy server (503, 502, 504, 429) with growing waits,
  and copes with no network: the job waits in the queue and says so.
- Answers are cached on the phone (releases, recordings, cover art) so the same release isn't fetched twice.

## 6. Single tracks and batches grouped by album (my addition)

Single tracks and a bunch of tracks may belong to one album or to several.

- After fingerprinting, the app **groups** the files by the release their recordings share, helped by the tags
  (same album tag, same folder) and the track numbers. Each group is identified as one release (§5.3), so a full
  album's tracks agree on one version instead of each picking a different compilation.
- A file whose recording is on no shared release stands on its own (a single).
- Groups are shown on the Queue screen (§10.5): one card per group, with its release, cover and track count. A file
  can be moved to another album, or to its own, by long press ▸ Move to Album….
- Long files in a batch become their own split jobs; the tracks they produce join the grouping like any other track.
  A file of 15 minutes or more in a batch counts as a long file (an LP side runs 15–25 minutes; a single track rarely
  passes 15).

On Android and desktop, **Tag Folder** includes subfolders and always keeps songs whole. **Batch Files** and
**Batch Folders** apply the 15-minute rule. Use **+ Add** to combine picks before Start. On desktop without an
AcoustID application key, users may enable MusicBrainz searches by artist, album and track lengths for
this session. This does not enable fingerprint matching.

Import starts checked files and keeps the others for later. Select all and Deselect all affect the current list.
Folder scans skip unreadable recordings with a warning and omit unchanged outputs verified by their output fingerprints.
Explicit file picks remain available. When tags and shared matches are missing, consecutive numbers starting
at one in a named album folder suggest a group. Generic folders such as Music and Canciones sueltas do not.

## 7. Tags written

Use the system Music folder by default. Keep a custom destination when configured. If a job includes a source
already under Music or the destination, write fresh files even when in-place tagging is enabled. Reserve a
numbered name for a collision and never overwrite an existing file. Android also writes copies for staged imports.
On Windows, a direct tagged copy keeps the same access rules as the recording, even in a shared folder.
If Windows cannot preserve them on the temporary file, stop before writing audio.

- Title, artist, album, album artist, track number and total, disc number and total, date (release date) and
  original date, genre (MusicBrainz tags, when present), label, catalogue number, barcode, media, release country,
  ISRC. A field the release doesn't have is removed from the file, so nothing of an earlier tagging disagrees; other
  tags (comments, ratings) stay.
- **MusicBrainz IDs:** recording, track, release, release group, artist and album artist IDs, and the AcoustID, in
  the tag fields Picard uses, so Picard and other players recognise them.
- **Cover art:** the release's front cover embedded, at a size chosen in Settings (250, 500, 1200 px or original;
  default 500). Optionally also saved as `cover.jpg` in the album folder (`cover.png` when the original is a PNG,
  never converted; a cover already there is kept). Android lets an app put only audio files in its Music folder, so
  there cover.jpg goes to the same place under Documents (`Documents/Artist/Album (Year)/cover.jpg`).
- **Lyrics** (only with Look up lyrics on LRCLIB on, §5.4): plain, untimed lyrics in ID3 USLT (MP3 and WAV's ID3
  chunk), Vorbis LYRICS (FLAC, Ogg, Opus) and MP4 ©lyr. A file that already has lyrics keeps them and isn't asked
  about. Each output track is looked up on its own with its own length while the job waits at Ready to Write, so a
  split part never gets the whole recording's words; a change to its title, artist, album or length asks again. Found
  and chosen lyrics go in the same single write as the other tags. A track still unsettled at Write gets lyrics only
  for a certain match, and an unsure one gets none until the user chooses.
- MP3 tags are ID3v2.4 (ID3v2.3 as a Setting for older players, which keeps only the original year, as Picard
  does); other formats use their own tag kind: Vorbis comments in FLAC and Ogg, MP4 atoms in M4A, and in WAV an ID3v2
  chunk plus RIFF INFO for players that read only that. An old ID3v1 tag in an MP3 is updated to match; none is
  added.
- **File names and folders:** the split and tagged files are named from a pattern (default
  `Artist/Album (Year)/NN Title.mp3`; with discs `D-NN Title`) in the output folder chosen in Settings. Characters
  a file system refuses are replaced with "_" (`\ / : * ? " < > |`), as Picard does; a word without a value leaves
  nothing (empty brackets and folders go), and names are cut to 255 bytes. An existing file is never replaced.
- **Tags entered by hand:** any job can be tagged by hand, with or without a release, offline too. Its draft holds the
  album fields entered once, a row per file (or per part of a long file) and the cover. It is saved with the job and
  survives a restart, and while it exists the job isn't looked up. Each file starts from its own tags, or the
  release's when the job has one. A field left at Keep stays as it is and Remove takes it out. Files left out of the
  selection aren't touched. IDs are never made up. When a file keeps its MusicBrainz IDs but gets a new title, artist
  or album, the preview flags it, and the draft can remove them. The cover stays, is replaced by a picked JPEG or PNG
  (up to 20 MB) or is removed. The preview, the file names and the written tags come from the same values. The editor
  shows what each row starts from (its values, the file's cover with its format and size, and for an empty title the
  CUE title or the file's name). Songs checked on Import can be kept together as one album and tagged by hand at
  once; a long file is started on its own. Clear Selection on that bar unchecks them; with nothing checked, Next:
  analyze takes every file and groups them automatically.

## 8. The queue

- Every job (a split, a tag of one file, a batch group) runs in one queue that keeps the services' limits (§5.4).
- It runs in the background, with Android's progress notification showing the current job and how many are left,
  and goes on with the screen off (a foreground service, so Android doesn't stop it).
- Jobs wait for the user where a choice is needed (a release pick, a split point to check, unmatched tracks); the rest go
  on. The Queue screen and the notification say how many are waiting for the user.
- Pause, resume, cancel per job and for the whole queue. Jobs survive the app being closed and the phone restarting.
  After a restart the queue goes on by itself up to Android 14; Android 15 and later don't allow that, so a
  notification says the queue waits and Open Queue starts it. Paused, the notification offers Resume All; when only
  jobs that wait for the user are left, it says how many.
- A job's state reads: Waiting, Fingerprinting, Looking up, Needs your pick, Ready to write, Writing, Done, Failed
  (with the cause and the next step, e.g. "No network: waiting to retry").

## 9. Timestamped tracklist (DJ mixes)

- For any long file, Export Tracklist writes a text file of `MM:SS Artist – Title` lines (or `H:MM:SS` past an hour),
  from the split points and matched tracks, with unmatched parts written as "Unknown". The same sheet has Copy and
  Share.
- A mix doesn't have to be split to get a tracklist: "Tracklist only" in a long file's job skips writing tracks.
  Its text file goes into the output folder or Documents if Android refuses the first location.
- Consecutive windows that flip between two tracks are merged into one entry (as Tracklistify and mix-id do [R]). Keep one line per manually cut track even when adjacent titles match or are unknown.

## 10. Screens (phone, portrait)

Laid out from the best-rated phone apps in this niche and the nearest ones (audio cutters, tag editors, song
finders, stem splitters: `design/references.md` names them with their store ratings), adjusted to my
rules, not ported from the desktop. A bottom navigation bar on the two main screens: **Import**, **Queue** (with
the count of jobs that wait for the user), then **☰ Menu** as its last item, glyph the size of the
others. A job opens as its own full screen from its Queue card, with ← back and its own ⋮ menu; Settings
opens from ☰ the same way. Each screen's main action sits at the thumb, full width; a whole-screen action (+ Add,
Pause All) in the top bar. No Keep on Top on a phone. Short tasks open as bottom sheets; questions as dialogs near
the top, Cancel first. Light and dark follow the phone's setting, in Android's own colours, measured from its Files app (`design/references.md`, Colours). The mockups are in `design/`; `design/layout.md`
lists each screen's parts in order, the ☰ menu, and the way back for each action.

1. **Import**: while nothing is added, three ways to add fill it: Split One Long File
   (one file, or its CUE sheet), Tag Tracks (one or many files) and Batch (a folder). Once files are added, the list
   takes the room: each file with its kind (long file or track), its length and the tags from its file name (§2), then Clear All and Start at the thumb; + Add in the top bar opens a sheet with the same three
   choices. Each file's kind is still read from the file itself.
   Each job has numbered steps on one screen. Review Release, Split and Tags in order. CUE and tracklist-only jobs open on Split.
   Single tracks use Release and Tags. Show Back and Next for the available steps.
2. **Waveform** (the Split step): §4.
3. **Candidates** (the Release step): when one release is the best match, it shows as one big answer with its
   score in words and the others in short rows under it; otherwise the releases with their scores, cover, artist,
   title, year, country, media and track count. The tags from the file name are shown and editable. Tapping a release opens
   its versions to pick from; Compare Lengths shows its tracklist beside the file's segments with the lengths compared;
   Use This Release.
4. **Tag Preview** (the Tags step): every track's tags before writing: old value → new value per changed field,
   unmatched tracks marked, with Match to Track… to match them by hand, the cover at the chosen size, the file names that will be
   written; **Split and Write Tags** for a long file (nothing is written before it), **Write Tags** for tracks. While a
   split point is still flagged, Split and Write Tags asks first ("1 split point not checked. Split anyway?", Cancel
   first, Check Split Point beside it). With Look up lyrics on LRCLIB on, each track shows its lyrics state (a
   Lyrics column on the desktop, a third line on the phone): Looking up lyrics…, Lyrics found, Keeps its own lyrics,
   Instrumental, No lyrics on LRCLIB, LRCLIB not reached (on the phone: LRCLIB not reached, tries again; it tries again by itself, and an outage
   never reads as no lyrics), and for an unsure match Choose lyrics (2 songs) ›, counting LRCLIB's songs, Lyrics chosen › or No lyrics (your choice) ›, which
   open a chooser of LRCLIB's songs, best first and preselected (artist, title, album, length against the track's
   own, the first two lines of words) with No lyrics last, Cancel and Use: a dialog on the desktop, a bottom sheet
   on the phone. The choice can be changed until written. The changes list gains a Lyrics row: Add, or Waits until chosen. One line beside the
   buttons (the job's top bar on the phone, in place of its usual line) counts tracks still
   waiting for a choice or a lookup; Write Tags is never blocked and writes them without new lyrics
   (design/lyrics/).
   **Edit Tags** (§7, tags entered by hand) is a full screen with ←. It opens from Import (a long press checks a song,
   taps check more, and the bar offers Edit Tags; ✕ brings Start back), from the Release step when no release is
   found, and from the job's ⋮. The album fields come first, each at Keep, typed or Removed, with ▾ listing the songs'
   values. Then the tracks, one row open at a time; the keyboard's Next goes to the next title. Every change is kept
   as it is made. Apply and ← keep it; Cancel puts back the draft as it was when the screen opened.
   **Search MusicBrainz** opens from the same places (and Import's bar beside Edit Tags) over Edit Tags: Artist,
   Album, Song title and Barcode or link come filled from the draft; only what I submit is sent (Wi-Fi only holds for
   it too), and a release link opens that edition. The results take the full height, one card per edition, ten to a
   page with Previous and Next page; once the list scrolls the terms fold into one line with ✎. A tapped edition shows
   its facts and every release track in order over the song paired with it; a track with no song (Pair Song…) and a
   song with no track (Pair Track…) stay in place, amber, and a tap on a pair picks another track or none. Import chips
   choose the fields (Genre and Cover start off), counting the typed values they would replace (Show lists them).
   Apply fills the draft and returns to Edit Tags; Cancel returns with the draft as it was. **Search Cover** (beside
   Choose Picture) shows the current cover first, then each result's front cover; an edition without one has its
   radio disabled, a failed thumbnail says "Download failed" with Try Again, and Embed at is Settings' cover size.
   Use Cover downloads the picture once; if that fails, the current cover stays ("Download failed. Cover kept.").
5. **Queue** (named so it isn't confused with Batch, the third way to add): groups (§6) as cards with their state (§8), what
   waits for the user first; a tap opens the job; Pause All and Resume All in its top bar.
   On desktop, select individual rows or use **Select all** and **Deselect all** across the whole queue.
   **Remove selected** confirms the number of jobs, stops unfinished work and keeps files.
   Cancelling keeps the selection. Jobs writing files cannot be removed.
   Keep unfinished and failed jobs. After any original-file prompt, forget successful jobs and remove them from the queue.
   Apply the same rule to prior writes at startup, preserving music. Retain crash evidence until safe to remove
   and anonymous output fingerprints to avoid reimporting unchanged generated files. No History page or post-write Undo.
6. **Settings** and **About** open from the menu.

**☰ Menu:** Settings, Help, About Herb's Remixer, Quit Herb's Remixer.
**A job's ⋮:** Export Tracklist…, Export Cue Sheet…, Pause This Job, Cancel Job…, Help.

Every control has a long-press tooltip (what it is, what it does) and a TalkBack label.

Queue selection spans groups. Confirming removal keeps audio and skips writing jobs.
Import, queue removal and original cleanup support individual choices, Select all and Deselect all.

## 11. Ways back

After writing copies or splitting, keep originals by default. Require a second confirmation for the selected
originals. Leave files alone when their identity or the new output cannot be verified or permission is missing.

- **Originals:** after writing split tracks or tagged copies, ask separately for each picked source document.
  Keep original is the default. Delete original permanently checks the source, other jobs and generated files
  before asking the document provider to delete that file. Missing grants, altered files or failed checks leave
  the original in place. In-place tagging and tracklist-only jobs skip this question.
- **Outputs and in-place edits:** Keep originals or backups. There is no Undo after a successful write.
- **Waveform edits:** Undo and Redo while the job is open; nothing is written until Split and Write Tags.

## 12. Settings and data

- Output folder (picked with Android's folder picker; on the phone's storage or a memory card, written there by
  path), file naming (the pattern), tag in place or copies, ID3 version,
  cover art size and cover.jpg, trim silence and its padding, silence threshold and minimum silence duration, use the
  best match automatically (and its level), match threshold, click removal (§4.5), the AcoustID API key (AcoustID Settings ▸ API key), Wi-Fi only for
  lookups, and Look up lyrics on LRCLIB (off by default; its note says song titles, artists, albums and lengths go to
  lrclib.net).
- The cache can be cleared in Settings.
- An unreadable data file is an error that says what failed, never an empty app. Crash reports are kept on the
  phone and offered at the next start.
- English and Spanish.

## 13. Open questions and my decisions

- **Proof (W1, `docs/proof.md`):** identification is proved; cutting without re-encoding is proved for every
  format (`docs/cut-proof.md`); still open: the fingerprinter's licence.
- **AcoustID user key from 2027-01-01:** whether every user must register for their own key, or the app key is
  enough for an open-source non-commercial app; until checked, Settings has the field.
- **My decision** ("Approve recommendations", 2026-12-06):
  1. Click removal stays, off by default, and asks before it is turned on, since it re-encodes (§4.5).
  2. Single tracks are tagged as copies by default; "Tag files in place" is a setting (§1, §12).
  3. In the "Split anyway?" question, **Split Anyway** is the filled button, after Cancel and Check Split Point
     (§10.4).
  4. Three ways to add: Split One Long File, Tag Tracks and Batch (§1, §10.1).
- **Discogs:** left out (its limits are unconfirmed [R], and MusicBrainz covers vinyl).

## 14. Requests → sections

| enhancements.md (2026-12-06) | Sections |
|---|---|
| Android app that splits a long track by track lengths and silence | 1, 3, 4 |
| Tags from free online databases | 5.4, 7 |
| Shazam-like detection at several points, album first, then tracks; one song on several albums | 5.1–5.3 |
| Single track, bundle of tracks, or one long file | 1, 6, 10.1 |
| Candidates with scores | 5.3, 10.3 |
| Preview before writing; low-confidence tracks unmatched | 5.3, 10.4 |
| Cut points re-snapped to silence near the release's offsets | 3.1 |
| Waveform editor for cuts | 4, 10.2 |
| Vinyl sides and multi-disc sets | 3.2 |
| MusicBrainz IDs in the tags | 7 |
| Cover art at a chosen size | 7, 12 |
| CUE import/export | 3.4 |
| Rate-limited background queue for large batches | 5.4, 8 |
| Gap trimming; optional click removal | 3.3, 4.5 |
| Timestamped tracklist export for DJ mixes | 9 |
| No paid recognition services | 5.1 |
| Artist and album hints from file names and tags | 2 |
| Single tracks and batches grouped by album, one or several | 6, 10.5 |
| Lyrics from LRCLIB, opt-in (E145, 2026-12-16) | 5.4, 7, 10.4, 12 |

### Desktop presentation

Follow design/layout.md for desktop navigation, empty Import and Split. Group the five input choices by task and keep the online search setting visible. Show the current destination with an icon, label and tinted background. Keep the queue count separate. In Split, mark the selected row across the track table and show times around the cut. In Tags, show additions and removals in words so color alone never signals a change. Follow the system theme throughout.

#### Desktop navigation

Use the main window for both the work list and the selected recording. Keep Add Files and Add Folder on the toolbar, with the input modes and staged list available before analysis. Keep the pin and main menu on the right. Show Queue in a sidebar with the current item highlighted. Separate opening an item from checking several for bulk actions. Provide an explicit return to the list even when the sidebar collapses at compact sizes. Keep Settings and Help reversible.

After Next: analyze, open a single job directly or let the user pick from a batch. For a recording, show numbered steps Find album, Check cuts and Review & save with the album title always visible. Both timing choices lead to Check cuts. Back names the preceding step. Let the listener start with silence or the album and revisit either without applying changes just by navigating. Show current and proposed counts and the duration difference before replacing cuts. Review the resulting splits, preview the tags and destination, then confirm the write. Keep tracklist output distinct from navigation. Skip splitting for separate songs. Keep cue sheets protected. Do not write, discard edits or change the selection merely because the view changes.

Edit Tags… (§7, tags entered by hand) takes the job's main area, as Manual timing… does. It opens from Import's bar under the list ("12 checked songs, kept together as one album:", with Clear Selection beside it), from Find album for songs and from Check cuts for a recording; a job tagged by hand opens in it, and Find album automatically in the Job menu drops the draft and looks the album up again. The album details come first, each at Keep with the ticked songs' common value or Varies, set by typing or from ▾ (each value with its song count, then Remove); a line under each says what it does. The front cover beside them (above them in a narrow window) keeps, takes a picked JPEG or PNG (Choose Picture…) or is removed. Clicking Album details folds them to their heading, to see more songs; they show down to the last whole row of fields that leaves three whole song rows below them and scroll in that, and where not even one row of fields fits they open folded; opened by hand there, they stay open and scroll, showing the cover square whole where room allows, while two song rows and Apply stay in view. A cover button or a row of fields is never cut: the details end below it when a few points from the space above the song list allow, else above it. Title, Artist and File share the row by what their longest text needs, so titles and file names show whole wherever the window allows. Then one row per song, scrolling under a fixed header: drag handle, tick, No., Title, Artist and Disc (a song's own artist and disc in grey until typed over), file name and length. Tab moves across the boxes, Enter goes to the next title, pasting several lines fills the titles from that row down when there are rows enough, Move Up and Move Down (Alt+↑/↓, ⌥ on the Mac) or a drag move a row without renumbering it, and Number from… numbers the ticked songs in the order shown, again from the start on each disc. Warnings name doubled numbers, missing titles and a track count below a number, and frame the boxes they name in amber; they don't block Apply, but a number that can't be written does. Every change is kept with the job as it is typed; Cancel puts back the draft as it was when the editor opened, Apply (⌘Return or Ctrl+Enter) keeps it and goes on to Review & save. Nothing is written before Write Tags.

With Look up lyrics on LRCLIB on (a check box under Look up music only on Wi-Fi, with a note on what goes to lrclib.net), Review & save's track table gains a Lyrics column after Status (design/lyrics/layout.md). Settled states are words, grey where nothing changes; LRCLIB not reached has a static cloud-off icon and says the rest in its hover. The three choosable states are small buttons with ›, Choose lyrics in amber; clicking one opens the chooser without changing the selected row. The chooser is a dialog near the top of the window: the track's own length, artist and album first, then a radio card per LRCLIB song (title, length, artist · album, the length against the track, two lines of words), best first and selected, No lyrics last; a click anywhere on a card selects it, Esc cancels and Return uses. The changes list shows its Lyrics row first. One line beside the buttons counts the tracks waiting for a choice or still looking up ("1 waits for lyrics · 2 still looking up", as on Android); its hover text names the write button.

Match the desktop family toolbar, side pane, status bar, type scale and platform palettes. Use SF on Mac and Inter elsewhere with glyph fallback. See design/layout.md and docs/studies/desktop-navigation.md for the design and evidence.

## Desktop installation

Each release includes install-windows.ps1, install-macos.sh and install-linux.sh.
The commands in the README install the latest release or a requested version.
They verify the package against SHA256SUMS.txt before requesting shutdown, replace
the application without changing user data and reopen a previously running copy.
Windows uses the all-users installer, macOS the Apple silicon bundle and Linux
the per-user Flatpak. On the Mac, run `sh release.sh X.Y.Z packages new-directory`
to stage the APK, Windows and Mac zips, Flatpak, scripts and checksums.
Only for an approved release, append `--attach` to add them to its existing draft.
