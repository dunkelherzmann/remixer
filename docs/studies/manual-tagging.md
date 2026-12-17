# Tagging an album by hand

**Recommendation, 17 December 2026.** Let me select twelve songs, enter the album details once, pick a picture and type twelve titles, even offline. Start with that path. Then let a MusicBrainz search fill the same form. A poor match should cost me a search, never the work I have already typed.

This is a proposal. [The current specification](../../SPECIFICATION.md) §§5–8 and 10 describe the release, preview and write steps. The enhancement request stays open until those steps change on each platform.

## Where the current job stops

Source baseline `d90ac0f`. These gaps apply to both interfaces unless specified.

1. **Choosing files works. Keeping a selection together needs a decision.** Desktop offers Files and Folders under Tag Tracks. Android has Tag Tracks and Tag a Folder. Both keep long songs intact. Batch can treat long files as recordings to split. [Job grouping](../../core/src/jobs/pipeline.rs) can divide a selection by recording evidence, album tags and folders. Move to Album can correct groups. A button that edits only the current job could miss half an untagged album.
2. **There is already a second chance at identification.** Desktop has Edit Hints and Apply Hints, then Other Releases. On Android the artist and album fields in the release list search after a pause. Both offer versions and length comparison. [Changing hints](../../core/src/jobs/mod.rs) clears the release choice and reruns identification. The [identifier](../../core/src/identify/mod.rs) only calls text search with an album hint. The [client](../../core/src/musicbrainz/mod.rs) asks for up to 25 releases, then scoring and grouping shape the choices. Artist alone can influence scores. There is no independent artist, song or barcode results browser. A barcode on an edition is useful for checking it, but cannot start a search.
3. **Choosing a track works. Typing one does not.** [Desktop review](../../desktop/src/job.rs) and [Android Tags](../../android/app/src/main/java/com/dnklhrzmnn/herbsremixer/ui/job/tags/TagsSource.kt) show changes and let me assign a release track. They offer cover size, with no local image picker or independent cover search. I cannot set shared values or type titles and numbers. The [writer](../../core/src/jobs/write.rs) already applies release fields across tracks. An unmatched separate file keeps its artist and number and uses its title or filename stem. An unmatched split gets a generated title and number. A CUE title can override the title.
4. **No match blocks audio tagging.** [Desktop](../../desktop/src/job/album.rs) points back to hints and online identification. [Android navigation](../../android/app/src/main/java/com/dnklhrzmnn/herbsremixer/ui/job/shell/JobShell.kt) requires a pick before Tags for songs. A long recording can continue to cuts and a text tracklist. The shared job checks identification and rejects an absent release except for tracklist output. A network wait is another way to get stuck before review.

### Reproduction

**Android 16, debug build on the test emulator.** I imported a five-second generated MP3 through Tag Tracks, took the emulator offline, tapped Start and opened the queued song. I repeated the import through Tag a Folder with the same song in Music. Both jobs waited for AcoustID to retry. Release offered Artist and Album and reported no release found. Tapping Next: Tags left me there with "Pick a release on the Release step first". The folder job had empty hints. The file job suggested the staging directory name and a number. Never promote those suggestions to saved artist and album values without review.

**Mac desktop test copy, headless.** I ran `cargo test --offline -p herbs-remixer --bin herbs-remixer job::` on 18 December. All 21 selected tests passed. In `no_album_match_offers_one_way_on_and_no_dead_end`, the rendered song and long-file jobs both offered Edit Hints and neither offered Review Tags. Only the recording offered Next: check cuts. The hints test clicked Apply Hints and cleared the previous selection. The match menu test assigned the sixth sample track to A1, corrected it to A6 and cleared it, rendering Tags after each change. These tests use sample backends. I checked the desktop import routes and real writer in source. I did not run native desktop file pickers, a live database lookup or a tag write on either platform.

## What to borrow

These are documented workflows. The Android rows use the publishers' store descriptions. I did not run the competitors or compare match accuracy.

| Tagger | What the user can do | What fits Remixer |
|---|---|---|
| MusicBrainz Picard · [manual lookup](https://picard-docs.musicbrainz.org/en/latest/usage/retrieve_manual.html), [matching](https://picard-docs.musicbrainz.org/en/latest/usage/match.html) | Load a known MusicBrainz URL, drag a misplaced file to the right track, compare and edit values before saving. | Accept an edition link and show each assignment beside its source. |
| Mp3tag · [panel](https://docs.mp3tag.de/getting-started/main-window/), [import](https://docs.mp3tag.de/tag-sources/import/) | A selection shows common values and keeps differing ones until edited. Search by artist or album, preview, move files up or down and choose fields and artwork. | Adopt the selection rules. Make replacing a field explicit even during import. |
| [Kid3](https://docs.kde.org/trunk_kf6/en/kid3/kid3/file-menu.html) | Search artist and album, align by duration, number or title, see length discrepancies, correct order and drop a picture on selected files. | Reuse Compare Lengths and flag questionable pairs. |
| foobar2000 · [optional Windows component](https://www.foobar2000.org/components/view/foo_musicbrainz), [Properties](https://www.foobar2000.org/changelog-old) | The component looks up existing artist and album, album ID or disc ID. Properties manages embedded pictures. | Prefill a search from tags and let artwork change separately. |
| [beets](https://beets.readthedocs.io/en/stable/guides/tagger.html) | Retry with names or an ID, try separate tracks, skip or import unchanged. | Offer per-song recovery for a mixed folder. Distinguish keeping tags from skipping files. |
| [`puddletag`](https://docs.puddletag.net/source/tagsources.html) | Search with typed text, preview the selected album and clear the preview or write. | Dismiss a bad result without losing edits. |
| Android [Automatic Tag Editor](https://play.google.com/store/apps/details?id=com.fillobotto.mp3tagger) | Pick among close matches for a song, edit fields and tap artwork. The listing puts batch confirmation and fingerprinting among paid features. | Keep one-song choices short. The listing does not establish a free album workflow. |
| Android [Music Tag Editor](https://play.google.com/store/apps/details?id=kr.co.swkim.tageditor) | Search for artwork by keyword or choose from the gallery and apply one picture to an album. | Show the affected song count before applying art. |

## Which searches can feed saved tags?

Checked 17 December 2026 for a free, noncommercial local app. Access, permission to retain text and permission to embed a picture are separate questions. The links are provider documentation unless marked otherwise. Rates are ceilings, not targets.

| Source | Search, cost and credentials | Limits and decision |
|---|---|---|
| [MusicBrainz](https://musicbrainz.org/doc/MusicBrainz_API) | Free noncommercial public reads with a meaningful application User-Agent and no key. Search [releases](https://musicbrainz.org/doc/MusicBrainz_API/Search/ReleaseSearch) by artist, album or barcode and [recordings](https://musicbrainz.org/doc/MusicBrainz_API/Search/RecordingSearch) by title with optional artist. | **Use first.** At most one request per second across automatic and manual calls. [Core facts are CC0](https://musicbrainz.org/doc/About/Data_License). Treat [user tags and derived genre assignments](https://musicbrainz.org/doc/MusicBrainz_Database/Download) separately under BY-NC-SA 3.0. Keep genre editable by hand. |
| [Cover Art Archive](https://musicbrainz.org/doc/Cover_Art_Archive/API) | Free public reads, no key. Find a MusicBrainz edition first, then list its images by release ID. No independent keyword index. | **Use for cover choices.** No active rate rules listed. Load thumbnails on demand, follow redirects, treat 404 as no art and back off on 503. [Image owners retain copyright](https://coverartarchive.org/). Offer embedding for art the user has rights to use. |
| [Discogs](https://support.discogs.com/hc/en-us/articles/360009334593-API-Terms-of-Use) | Free API access for catalogue data. Database search needs authentication per the [client guide](https://python3-discogs-client.readthedocs.io/en/latest/quickstart.html). Use account authorization as [Mp3tag](https://docs.mp3tag.de/tag-sources/discogs-auth/) does or a personal token. Never ship a shared secret. | **Defer.** A [developer reports](https://www.spokenlikeageek.com/2025/08/01/discogs-collection-clean-up/) about 60 calls/min authenticated and 25/min anonymous. Current official numbers unverified. Listed release facts are CC0, images restricted. API terms require linked credit and a disclaimer, display freshness within six hours and storage only as long as needed. Resolve permanent export and credential handling before adding search. |
| [Apple iTunes Search](https://performance-partners.apple.com/search-api) | Public artist, album and song queries show no key or fee. | **Leave out.** About 20 calls/min, subject to change. Store promotion conditions on artwork do not cover embedding album art in personal files. No clear grant found for permanent text export. |
| [Deezer](https://developers.deezer.com/termsofuse) | Artist, album and track catalogue. Public responses do not establish free reuse. Developer access requires approval and application credentials. | **Leave out.** Terms include metadata in content and restrict local copies. [Historical community figure](https://stackoverflow.com/questions/28264392/does-the-deezer-api-request-quota-applies-by-url-or-oauth-token) of 50 calls per five seconds per IP is unverified today. |

The old [research note](../research.md) left Discogs limits open. Keep them provisional. No API account or paid fallback is needed for the proposed first version.

## Recommended workflow on both platforms

**Start anywhere.** Offer **Edit tags** and **Search MusicBrainz** alongside automatic identification, on a waiting or unmatched job and after a successful match. Starting by hand on Import keeps the checked songs together as one draft before automatic grouping. Show the song count and filenames. Let me narrow the selection or return to automatic grouping. For a recording, edit the tracks after checking the cuts. Keep the existing tracklist route.

**Enter shared values once.** Show the common value or "Varies" for album, album artist, track artist, year, genre, front cover, disc number, disc count and tracks on the disc. Each field starts at Keep. Setting a value applies it to the selection. Clearing requires an explicit Remove. Show the count before changing existing values. A compilation can have Various Artists as album artist while every song keeps its own artist. Let me set disc 2 of 2 on just the second disc and enter its full track count even when I have only three songs.

**Fill the rows.** Start with existing values, CUE titles where available and filename suggestions for gaps. Type each title and track number, with optional artist and disc overrides. Offer numbering from a chosen start in the displayed order, restarting per disc. Sorting alone must never renumber. Warn about duplicate disc/track pairs, invalid totals and missing titles. Preserve deliberate row edits when a shared value changes. Bind edits to the source file or segment. If a cut changes, ask about affected rows before reusing titles.

**Search explicitly.** Prefill editable terms and send only the submitted query. Artist alone lists releases by that artist. Album narrows the edition list. A song title finds recordings and then the releases carrying the chosen recording. Barcode searches exact releases and preserves leading zeroes. A pasted MusicBrainz release link or ID can go straight to details. Share the existing [network queue and cache](../../core/src/net/mod.rs), respect network settings and cancel obsolete work. Manual search needs no fingerprint or AcoustID key.

Show a page of matches with artist, title, year, country, format, label, catalogue number, barcode, disc and track counts where known. Load tracklists on selection. Show local and proposed tracks side by side or paired on a phone, including durations, gaps and extra tracks. Suggest assignments using existing matches, numbers and lengths. Allow reassignment, clearing and leaving tracks unmatched. A song search can fill just that row. An album search can fill selected fields across rows. Preview replacements of typed values separately. Cancel restores the draft. Choosing metadata must never move cuts without agreement.

**Pick a cover separately.** Keep the existing picture, choose a local JPEG or PNG, remove it or search by artist and album for another edition with art. Show front thumbnails, edition, source, dimensions when known and selected output size. Fetch the chosen image once. Limit file and decoded image size, check that it decodes and show any replacement. A missing image or failed download leaves the existing cover alone and the text ready to save.

**Recover without losing work.** Distinguish no hits, several plausible editions, offline, service busy and a failed fingerprint. Allow retry, revised search, hand entry or skipping. Stop retries for a job switched to manual and discard late replies. Save drafts across navigation and restart. Keep Write separate from Apply. Show the old and new fields, removals, artwork, filenames, destination and whether originals change. Refresh the preview after any edit. Default to copies and keep existing collision and source checks.

## Desktop

Use the existing resizable job view. Put common fields above editable rows, keep the filename visible, support Tab across fields, Enter to the next title and pasting one title per line with a count check. Pair drag reorder with keyboard moves. Keep actions reachable in the compact window. Use the same editor on all three builds.

- **Mac.** Use Command shortcuts and the native image picker. Test a cover outside Music and a moved source before saving.
- **Linux.** Use the Flatpak portal for pictures outside the granted folders. Test reopening a draft after access expires. Offer to pick the file again.
- **Windows.** Support Control shortcuts. Preview the actual safe output names, including reserved names and collisions after punctuation is replaced. Keep the draft if a player holds the destination open.

## Android

Use one album form with an explicit selection count, then a scrolling track list. Open one row for title, number, artist and disc, with Next on the keyboard advancing the title. Keep the current row visible above the keyboard. Use a full-height results list and a separate edition detail view. Provide move buttons and a track chooser for corrections. Test large text, rotation and process restart.

Use the system photo or document picker. Keep a durable grant where possible or stage the chosen image privately with the draft. Discard staged art when the draft is discarded. Show original display names even when audio is staged. Respect Wi-Fi-only lookup, write copies for staged imports and explain the separate Documents destination for an optional cover file when Music accepts only audio.

## Build order and proof

1. **Shared draft and writer.** First test a job with no identification and no release. Add a manual path through preview and write. The [current tag writer](../../core/src/tags/mod.rs) removes missing managed fields. Merge edits with each file's existing values before writing so untouched fields survive. Never invent IDs. Flag stale release or recording IDs for review when changing identity. Use the same resolved values for filenames, preview and output.
2. **Offline editing on desktop and Android.** Add selection, shared fields, individual rows and local artwork. Test a mixed-artist two-disc set with one missing song, a single file, a folder and a split with CUE titles. Reopen a draft offline. Read the resulting tags and artwork with an independent reader across supported formats, check original checksums and verify that unselected files stay untouched.
3. **Manual MusicBrainz search and mapping.** Add each query route, edition details and selective import. Test mistaken automatic choices, a leading-zero barcode, duplicate titles, unequal track counts and a response arriving after a hand edit. Verify that cancelling preserves the draft and cuts.
4. **Cover search and failure checks.** Exercise missing art, throttling, lost file access and network loss between preview and write. On each platform prove a user can finish the same album with no service available. Keep the enhancement boxes open until those checks pass.
