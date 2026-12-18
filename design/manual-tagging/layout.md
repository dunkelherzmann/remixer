# Tagging by hand and searching MusicBrainz

Rough drafts of the [study's](../../docs/studies/manual-tagging.md) recommended workflow. [Desktop](desktop.png) (Mac dark, five views of one window) and [Android](android.png) (light, ten phone frames). Amber numbers are the rows of [references.md](references.md). The music is made up. `python3 desktop.py` and `python3 android.py` redraw the SVGs; render them as `design/render.sh` does.

## Desktop, Import

26. Files to process keeps its list, with a tick box per file and a header box that ticks them all. The checked songs show their file names, type, the tags read from the name and length.
27. With songs checked, a bar under the list counts them and offers Edit Tags…, Search MusicBrainz… and Clear Selection. Either button keeps the checked songs together as one draft and opens that view; nothing is looked up first.
28. Start still groups everything automatically, and Clear Selection goes back to that. A job started by hand keeps Find album automatically in its Job menu.

## Desktop, Edit Tags…

1. Keep the native title bar and toolbar: Add Files…, Add Folder…, Keep on Top, Main Menu. No menu changes.
2. Keep the Queue sidebar and the job heading. Before a match the heading shows the hints ("Mara Lind / tidewater") and "12 songs · no release found".
3. Songs have two steps: 1 Find album, 2 Review & save. Edit Tags… and Search MusicBrainz… sit beside Edit Hints… and Other Releases…, on a waiting, unmatched or matched job. The open one is highlighted. Like Manual timing…, the editor takes the job's main area.
4. The album details apply to the ticked songs. The line says how many ("12 of 12 songs"). Untick a song to leave it out, for example to set disc 2 on the second disc only.
5. Each field starts at Keep and shows the songs' common value. A typed value turns blue and says how many songs it sets.
6. Where songs differ, the field says Varies in grey italics and keeps each song's value. ▾ lists Keep (Varies), each value with its song count, and Remove from 12 songs. Typing in the field sets one value for all ticked songs.
7. Clearing a field never removes the tag. Remove has to be chosen; the field then shows the old value struck through and "Removes Genre from 12 songs". Keep in the same list undoes it.
8. Disc number, Disc count and Tracks on disc. I can enter 12 tracks on disc 2 even when I have only three of its songs.
9. Front cover: the current picture, how many songs have it, its size and format, then Choose Picture… (the system picker, JPEG or PNG), Search Cover… (rows 22 to 25) and Remove. A failed download leaves the old cover alone.
10. One row per song: drag handle, tick, No., Title, Artist, Disc, File, Length. The file name always shows. Artist and Disc show the song's own value in grey; typing one makes it an override that survives later album changes. Tab moves across fields, Enter goes to the next title, and pasting several lines fills titles from the current row after checking the count. Sorting never renumbers.
11. Move Up and Move Down move the selected row (⌥↑ and ⌥↓ on the Mac, Alt+↑ and Alt+↓ on Linux and Windows); dragging a row by its handle does the same. Moving a row doesn't renumber it. Number from… asks for a start number and numbers the rows in the order shown, starting again on each disc.
12. Warnings name the problem: a number used twice, a missing title, a track count lower than the highest number. They don't block Apply; Review & save shows them again.
13. A line counts what Apply changes. Cancel drops the draft's changes since the editor opened. Apply keeps them in the job, undoable, and returns to the job view. Neither writes files: Write Tags stays in Review & save.
14. The footer says the draft is kept and nothing is written. The draft survives switching jobs and restarting.

## Desktop, Search MusicBrainz…

View A, terms and results:

15. Artist, Album, Song title and Barcode come filled from the draft and stay editable. Only what I submit with Search (or Enter) is sent. Artist alone lists that artist's releases; a song title finds recordings and then their releases; a barcode keeps its leading zeroes. A pasted MusicBrainz release link or ID opens that edition directly, in view B.
16. One page of 10 results with Artist, Title, Year, Country, Format, Label, Catalogue no., Barcode and Discs · tracks. Missing values say "No barcode" or "No number". Previous and Next page through them. Double-click, Enter or Open Edition opens the selected one in view B.

View B, the chosen edition:

21. The submitted terms fold into one line. Edit Terms… goes back to view A with the same terms and results.
17. The edition's facts, then every release track in release order, each with its length, my song (▾ to pair another or none), its length and the difference. A track with no song and a song with no track stay in place, amber. Here track 9 has no song and track09.flac, 22 s shorter, has no track; its ▾ picks a track. A search started from one song row (Search MusicBrainz… in the row's context menu) fills just that row. The list scrolls when the release is longer than the view.
18. Import: tick the fields to take. Genre and Front cover start unticked; the cover is chosen with Search Cover…. Values I typed by hand are counted separately ("Replaces 3 titles you typed"); Show lists them before I apply.
19. Apply fills the draft and returns to Edit Tags…. Cancel, in either view, returns with the draft exactly as it was. Choosing an edition never moves cuts.
20. The footer shows only the state: "MusicBrainz answered · 23 releases", "Tracklist loaded · 12 tracks", "Thumbnails · 4 of 5 loaded, 1 failed".

## Desktop, Search Cover…

Opened from Edit Tags…; it shows Edit Tags… as the open button.

22. One card per edition, its front cover's thumbnail, edition, source and size where Cover Art Archive gives it. The terms line counts the editions and those with a front cover, matching the cards. The current cover comes first and is picked until I pick another. Clicking a card or its radio picks it.
23. Embed at: Remixer's cover art size (250, 500, 1200 px or Original), with what it does to the picked picture.
24. An edition without a front cover says so; its radio is disabled. A thumbnail that fails to load says "Download failed" with Try Again. If the full picture fails after Use Cover, the current cover stays and the editor says so.
25. Use Cover downloads the picture once, checks it decodes and sets it in the draft. Cancel keeps the current cover.

## Android

1. On Release, under "No release found", two rows: Edit Tags and Search MusicBrainz. After a release is picked both stay in ⋮, the job's menu. The bar keeps the existing Continue without a release.
2. Edit Tags is a full screen with ←. "Applies to" opens a list of the job's songs with tick boxes.
3. Album: a typed value turns blue with "Sets 12 songs".
4. Varies works as on the desktop. Its menu lists Keep, each value with its count, then Remove.
5. Front cover with Choose Picture (the system photo picker), Search Cover and Remove.
6. Remove: struck value and "Removes from 12". Disc number, Disc count and Tracks on disc have the same ▾ as Year.
7. The track list scrolls below the form, in order. Tapping a row opens it: Title, No., Disc, Artist, and Move Up / Move Down (48 dp). The keyboard's Next goes to the next title, and the open row stays above the keyboard.
8. Cancel and Apply in the bar at the thumb.
9. Number from… at the top of the track list.
10. One warning line above the rows; the affected numbers turn amber.
11. Search MusicBrainz: Artist, Album, Song title, Barcode or link, then Search. Once the list scrolls the terms fold into one line; ✎ opens them again.
12. The results take the full height, one card per edition with the same facts as the desktop columns ("No barcode" where there is none). Pages of 10, as on the desktop; the phone scrolls within the page.
13. A tapped edition opens its own screen. The bar shows the edition (country, year, format, label and catalogue number), the header the artist, discs, tracks and barcode. Then every release track in order over the song paired with it; a track with no song (Pair Song…) and a song with no track (Pair Track…) stay in place, amber.
14. Import chips, after the tracks, choose the fields; the typed values they would replace are counted.
15. Cancel and Apply, as on the desktop.
16. Search Cover: the terms in one line with ✎, then a grid of front covers, the current one first. A tap picks one.
17. Embed at, Remixer's cover art size.
18. An edition with no front cover says so; its radio is disabled. A failed download leaves the current cover and says "Download failed. Cover kept." with Try Again.
19. Cancel and Use Cover.
20. Import: a long press checks a song and taps check more. The top bar counts them ("12 selected of 13 added"); each row keeps its file name, length and the tags read from the name.
21. With songs checked, the bar offers Edit Tags and Search MusicBrainz for them as one album, in place of Clear All and Start.
22. ✕ clears the checks and brings back Start, which groups automatically. A job started by hand keeps Find album automatically in ⋮.

## Hover texts

They carry the explanations, so the views show only states:

- Edit Tags… and Search MusicBrainz… on Import: "keep the checked songs together as one album and tag them yourself" / "…and search for their album".
- Clear Selection: "uncheck them; Start then groups every file automatically".
- Open Edition: "show this edition's tracks beside your songs".
- Edit Terms…: "change the search; your draft stays as it is".
- Cancel in Search MusicBrainz…: "go back to the draft unchanged".
- Apply in Search MusicBrainz…: "fill the draft with the ticked fields; nothing is written until Review & save".
- Use Cover: "download this picture once and use it on the ticked songs; if the download fails, the current cover stays".
- Cancel in Search Cover…: "keep the current cover".
- Apply in Edit Tags…: "keep these changes in the job; nothing is written until Review & save".

## States and words

- Busy: "Searching MusicBrainz…" replaces the result count, and Search is disabled until the reply or Cancel. "Loading tracklist…" fills the paired list. Thumbnails load with a count in the footer.
- Errors name the cause and the next step: "No releases for Mara Lind · Tidewater Songs. Try fewer words or a barcode."; "Offline. Your draft is kept; search again when connected."; "MusicBrainz is busy. Trying again in 10 s."; "That link isn't a MusicBrainz release."; "Cover Art Archive has no front cover for this edition." Late replies are dropped.
- Desktop shortcuts: ⌘F focuses the search terms on the Mac, Ctrl+F on Linux and Windows. ⌘Return / Ctrl+Enter applies. ⌥↑ / ⌥↓ (Alt+↑ / Alt+↓) move a song row.
- Ways back: Cancel in every view; Undo after Apply; Keep in a field's list; nothing reaches the files before Write Tags.
- Remembered: the draft, ticked songs, the last search terms and the selected edition per job; the editor's column widths.
- Closing the window follows Quit. The draft is kept.
- No CLI or MCP commands are specified, so none are placed.
