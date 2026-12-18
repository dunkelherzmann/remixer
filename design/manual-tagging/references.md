# Tagging by hand: where each part comes from

Amber numbers in the pictures point to these rows. The [manual tagging study](../../docs/studies/manual-tagging.md) compared the taggers and sources; its links are the evidence unless a row names another. The music is made up. I took ideas only: no other app's text, icons, colours or control shapes.

## Desktop (`desktop.png`)

| Row | Element | Evidence and choice |
|---|---|---|
| 1 | Toolbar | My conventions and the approved [desktop draft](../navigation/references.md). Unchanged. |
| 2 | Queue and job heading | [Desktop navigation](../layout.md#desktop-navigation), approved. Before a match the heading shows the hints. |
| 3 | Steps and the four buttons | Remixer's numbered steps, with Check cuts left out for songs. Edit Tags… and Search MusicBrainz… go beside Edit Hints… and Other Releases…, as I asked. The editor takes the main area as [Manual timing…](../manual-timing/references.md) does (convention 13). Title case matches the neighbouring buttons. |
| 4 | Applies to the ticked songs | Mp3tag's panel edits the selection ([main window](https://docs.mp3tag.de/getting-started/main-window/)). I keep the selection in tick boxes on the rows, because the rows also have to stay editable, and show the count as the study asks. |
| 5 | Keep and the common value | Mp3tag shows the value when all selected files share it and applies an edit to all of them. Picard edits every selected item at once ([metadata pane](https://picard-docs.musicbrainz.org/en/latest/getting_started/metadata_pane.html)). I added the count of songs a change sets. |
| 6 | Varies and its pick list | Mp3tag shows `< keep >` where values differ. "Varies" is easier to read, and Keep is still the list's first, ticked item. Each value with its song count, as the study asks. The helper says "Keeps each song's value" on both platforms: the first Designer review asked for that wording and it stays. |
| 7 | Explicit Remove | Our own rule from the study: clearing a box never deletes a tag. Picard puts Remove Tag and Use Original Values in a menu; I put Remove in the field's own list, with the count. |
| 8 | Disc fields | The study's field list. A full track count on a partial disc is my request in the study. |
| 9 | Front cover | The cover area in Mp3tag and Properties in foobar2000 show the embedded picture and how it varies; Music Tag Editor searches by keyword or picks from the gallery. Cover Art Archive is the search source; the study leaves Discogs out for now. Size and format under the picture, as the study asks. |
| 10 | Song rows | A drag handle per row (row 11). I asked to "type each track name". Kid3 and Mp3tag keep the file name beside the tags. Picard shows original and new values side by side, which is why inherited values are grey and overrides white. |
| 11 | Move Up, Move Down, Number from… | Mp3tag's Move up and Move down, and Picard's dragging. The study pairs drag reorder with keyboard moves. Number from… numbers in the order shown, restarting on each disc. Sorting and moving never renumber. |
| 12 | Warnings | The study's checks: duplicate disc/track pairs, invalid totals, missing titles. Amber matches Remixer's warnings. |
| 13 | Cancel and Apply | Manual timing's Cancel and Apply, already approved. Write stays in Review & save, as the study says. |
| 14 | Footer | Desktop navigation's footer: what is waiting, and that no files are written. |
| 15 | Search terms | I asked to search free databases myself. The study: prefilled, editable, only submitted queries sent. Mp3tag searches artist and album; puddletag searches with typed text ([tag sources](https://docs.puddletag.net/source/tagsources.html)); Picard loads a pasted MusicBrainz URL; foobar2000 looks up by album ID. MusicBrainz release search covers barcode. |
| 16 | Results list (view A) | The study's column list. Missing values say "No barcode" (and "No number"), as the first Designer review asked; that stays. Pages of 10 on both platforms. Mp3tag and puddletag show a results list first and the release afterwards, so the edition opens in its own view B, as on Android. Paging follows MusicBrainz's search pages. |
| 17 | Edition paired with my songs (view B) | Every track in release order, unpaired rows in place, as the study asks ("gaps and extra tracks"). Kid3 compares lengths and aligns by duration, number or title; Mp3tag moves files up and down against the tracklist; Picard drags a file onto a track. One ▾ per song replaces dragging. Remixer's Compare Lengths colours are reused. |
| 18 | Fields to import | Mp3tag ticks the fields (and the art) to import ([import](https://docs.mp3tag.de/tag-sources/import/)). Puddletag limits the fields written. The separate count of typed values replaced is ours, from the study, since none of them warns. Genre starts unticked because MusicBrainz genres are under another licence. |
| 19 | Cancel restores the draft | Puddletag's Clear preview drops a preview without writing. Mine goes back to the draft as it was. |
| 20 | Busy state | Desktop navigation's footer shows the current lookup. |
| 21 | Folded terms and Edit Terms… | The Android results screen's folded line, so the edition gets the room. |
| 22 | Cover results | The study: front thumbnails, edition, source and dimensions. Cover Art Archive lists images per release, so each card is an edition. Music Tag Editor shows art results to pick from. The current cover comes first so Keep is a visible choice. |
| 23 | Embed at | Remixer's existing cover art size (Tags step, Settings). |
| 24 | No front cover, failed download | The study: treat 404 as no art (its radio disabled); a missing image or failed download leaves the existing cover alone. Try Again for a failed thumbnail. |
| 25 | Cancel and Use Cover | The study: fetch the chosen image once and check it decodes. Cancel keeps the current cover. |

| 26 | Import with checked songs | The study: "Starting by hand on Import keeps the checked songs together as one draft before automatic grouping. Show the song count and filenames." The list is the existing [desktop Import](../linux/import.png). |
| 27 | Edit Tags… and Search MusicBrainz… for the checked songs | Mp3tag and Picard act on the selected files. The bar appears only with songs checked, so Import stays as it was otherwise. |
| 28 | Start and Clear Selection | The study: "let me return to automatic grouping". Start is unchanged. |

The explanations that were sentences in the views are hover texts now ([layout.md](layout.md), Hover texts), as the second Designer review asked.

## Android (`android.png`)

| Row | Element | Evidence and choice |
|---|---|---|
| 1 | Entry on Release | The existing Release step, its "No release found" text and Continue without a release. Two rows open the new screens. After a pick they stay in ⋮, the job's menu. |
| 2 | Applies to | The study: "one album form with an explicit selection count". The chip opens the song list with tick boxes. |
| 3 | Changed field | Material outlined text field with helper text; the count comes from desktop row 5. |
| 4 | Varies and its menu | Desktop row 6 as a Material exposed dropdown menu: rows 48 dp high, Keep ticked first. |
| 5 | Front cover | Music Tag Editor picks art from the gallery or a keyword search and applies one picture to the album. Android's photo picker. |
| 6 | Remove; disc fields | Desktop rows 7 and 8: every shared field has the same ▾. |
| 7 | One open row (Move Up and Move Down 48 dp) | The study: open one row for title, number, artist and disc, Next on the keyboard advances, the row stays above the keyboard, move buttons for corrections. Automatic Tag Editor edits one song's fields at a time. |
| 8 | Cancel and Apply | The thumb bar of [the phone layout](../layout.md) (Sizes), safe action first. |
| 9 | Number from… | Desktop row 11. |
| 10 | Warnings | Desktop row 12, as one line. |
| 11 | Search terms | Desktop row 15. The terms fold into one line so the results get the height, as the study asks. |
| 12 | Results, full height | The study: "a full-height results list". Cards like the existing release cards. |
| 13 | Edition and paired tracks | The study: "a separate edition detail" with tracks paired on a phone. Edition facts in the bar and header. Each release track sits over its song, as Tags shows old over new; unpaired rows stay in release order with Pair Song… or Pair Track…. |
| 14 | Import chips | Desktop row 18 as Material filter chips. |
| 15 | Cancel and Apply | Desktop row 19. |
| 16 | Search Cover | Desktop row 22 as a two-column grid, as Android's photo picker shows pictures. |
| 17 | Embed at | Desktop row 23; the Tags step's cover size chip. |
| 18 | No front cover, failed download | Desktop row 24; the radio is disabled. The failure is a snackbar with Try Again, as the phone draft's notes with Undo are. |
| 19 | Cancel and Use Cover | Desktop row 25. |
| 20 | Import, songs checked | Desktop row 26. Android's selection mode: long press, then taps; the count in the top bar, as Files and Photos show it. |
| 21 | Edit Tags and Search MusicBrainz | Desktop row 27, in the thumb bar that holds Start. |
| 22 | ✕ back to automatic grouping | Desktop row 28. ✕ ends selection mode as in Android's own apps. |

Contrast on the phone: amber text is #9A5700 (5.6:1 on white, 5.0:1 on the amber card #FCEFDC); placeholders and disabled labels are #6B7075 and #5F6368 (at least 5.0:1). The desktop's disabled Previous is #A8A8A8 on #2B2B2B (6.0:1).

## Terms

Album, Album artist, Track artist, Year, Genre, Disc number, Disc count, Tracks on disc and Front cover are the study's names (Picard: Album Artist, Total Discs, Total Tracks; Mp3tag: Album Artist, Discnumber). Edit Hints…, Other Releases…, Review & save, Write Tags, Queue, Find album, Compare Lengths and Use This Release are Remixer's. "Varies" replaces Mp3tag's `< keep >` (row 6). Catalogue no., Barcode, Country, Format and Label are MusicBrainz's release fields.
