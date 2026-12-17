# Tagging an album by hand

**Recommendation, 17 December 2026.** Let me select twelve songs, enter the album details once, pick a picture and type twelve titles, even offline. Start with that path. Then let a MusicBrainz search fill the same form. A poor match should cost me a search, never the work I have already typed.

This is a proposal. [The current specification](../../SPECIFICATION.md) §§5–8 and 10 describe the release, preview and write steps. The [request](../../enhancements.d/mt1-manual-tagging-study.md) stays open until those steps change on each platform.

## Where the current job stops

Source baseline `d90ac0f`. These gaps apply to both interfaces unless specified.

1. **Choosing files works. Keeping a selection together needs a decision.** Desktop offers Files and Folders under Tag Tracks. Android has Tag Tracks and Tag a Folder. Both keep long songs intact. Batch can treat long files as recordings to split. [Job grouping](../../core/src/jobs/pipeline.rs) can divide a selection by recording evidence, album tags and folders. A button that edits only the current job could miss half an untagged album.
2. **There is already a second chance at identification.** Desktop has Edit Hints and Apply Hints, then Other Releases. On Android the artist and album fields in the release list search after a pause. Both offer versions and length comparison. [Changing hints](../../core/src/jobs/mod.rs) clears the release choice and reruns identification. The [identifier](../../core/src/identify/mod.rs) only calls text search with an album hint. The [client](../../core/src/musicbrainz/mod.rs) asks for up to 25 releases, then scoring and grouping shape the choices. Artist alone can influence scores. There is no independent artist, song or barcode results browser. A barcode on an edition is useful for checking it, but cannot start a search.
3. **Choosing a track works. Typing one does not.** [Desktop review](../../desktop/src/job.rs) and [Android Tags](../../android/app/src/main/java/com/dnklhrzmnn/herbsremixer/ui/job/tags/TagsSource.kt) show changes and let me assign a release track. They offer cover size, with no local image picker or independent cover search. I cannot set shared values or type titles and numbers. The [writer](../../core/src/jobs/write.rs) already applies release fields across tracks. An unmatched separate file keeps its artist and number and uses its title or filename stem. An unmatched split gets a generated title and number. A CUE title can override the title.
4. **No match blocks audio tagging.** [Desktop](../../desktop/src/job/album.rs) points back to hints and online identification. [Android navigation](../../android/app/src/main/java/com/dnklhrzmnn/herbsremixer/ui/job/shell/JobShell.kt) requires a pick before Tags for songs. A long recording can continue to cuts and a text tracklist. The shared job checks identification and rejects an absent release except for tracklist output. A network wait is another way to get stuck before review.

## What to borrow

These are documented workflows. The Android rows use the publishers' store descriptions. I did not run the competitors or compare match accuracy.

| Tagger | What the user can do | What fits Remixer |
|---|---|---|
| MusicBrainz Picard · [manual lookup](https://picard-docs.musicbrainz.org/en/latest/usage/retrieve_manual.html), [matching](https://picard-docs.musicbrainz.org/en/latest/usage/match.html) | Load a known MusicBrainz URL, drag a misplaced file to the right track, compare and edit values before saving. | Accept an edition link and show each assignment beside its source. |
| Mp3tag · [panel](https://docs.mp3tag.de/getting-started/main-window/), [import](https://docs.mp3tag.de/tag-sources/import/) | A selection shows common values and keeps differing ones until edited. Search by artist or album, preview, move files up or down and choose fields and artwork. | Adopt the selection rules. Make replacing a field explicit even during import. |
| [Kid3](https://docs.kde.org/trunk_kf6/en/kid3/kid3/file-menu.html) | Search artist and album, align by duration, number or title, see length discrepancies, correct order and drop a picture on selected files. | Reuse Compare Lengths and flag questionable pairs. |
| foobar2000 · [optional Windows component](https://www.foobar2000.org/components/view/foo_musicbrainz), [Properties](https://www.foobar2000.org/changelog-old) | The component looks up existing artist and album, album ID or disc ID. Properties manages embedded pictures. | Prefill a search from tags and let artwork change separately. |
| [beets](https://beets.readthedocs.io/en/stable/guides/tagger.html) | Retry with names or an ID, try separate tracks, skip or import unchanged. | Offer per-song recovery for a mixed folder. Distinguish keeping tags from skipping files. |
| [puddletag](https://docs.puddletag.net/source/tagsources.html) | Search with typed text, preview the selected album and clear the preview or write. | Dismiss a bad result without losing edits. |
| Android [Automatic Tag Editor](https://play.google.com/store/apps/details?id=com.fillobotto.mp3tagger) | Pick among close matches for a song, edit fields and tap artwork. The listing puts batch confirmation and fingerprinting among paid features. | Keep one-song choices short. The listing does not establish a free album workflow. |
| Android [Music Tag Editor](https://play.google.com/store/apps/details?id=kr.co.swkim.tageditor) | Search for artwork by keyword or choose from the gallery and apply one picture to an album. | Show the affected song count before applying art. |
