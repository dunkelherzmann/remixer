# Finding your way around Remixer

In Remixer 0.1.395, opening Forgotten Gods replaces the queue with a recording editor. Queue stays highlighted. To return to the list you must click what looks like the current page. Inside the editor, applying an album can take you back to Split or forward to Tags. The direction depends on whether the cuts changed.

Keep the queue visible beside the editor. Put the result on each action. Selecting an album should let you compare six detected sections with eleven proposed songs before you choose which cuts to keep.

## Three comparisons

These are observations from Remixer at 1e2545a, the listed source revisions and published manuals. The conclusions about ease of use are design judgments.

- **Worse at keeping the selection in view.** The header highlights Queue inside a job and Open replaces the list (desktop/src/views.rs lines 227–241, 301 and 458). [Mp3tag](https://docs.mp3tag.de/getting-started/main-window/) keeps the file list and selected tags in the same window. [Picard](https://picard-docs.musicbrainz.org/en/latest/getting_started/screen_main.html) puts files, album matches and tag comparison in panes. Its [main window](https://github.com/metabrainz/picard/blob/49d72263e2d245f0e81423a5798e9bb9f8af27d1/picard/ui/mainwindow/__init__.py#L345-L374) uses splitters. Its [actions](https://github.com/metabrainz/picard/blob/49d72263e2d245f0e81423a5798e9bb9f8af27d1/picard/ui/mainwindow/actions.py#L153-L191) connect file and folder commands separately and reserve Save for an explicit action.
- **Same separation of preparation and execution.** [Shutter Encoder](https://www.shutterencoder.com/documentation/) distinguishes queueing from starting a conversion. Remixer stages inputs, then Start queues them (desktop/src/views.rs lines 988–996). Its final write already has separate labels for tags, splits and tracklists (desktop/src/job.rs lines 1374–1378). The word Start alone leaves the result unclear.
- **Better fit for one long album.** [Audacity](https://manual.audacityteam.org/man/export_multiple.html) uses tracks or labels for multiple exports. Picard's [release workflow](https://picard-docs.musicbrainz.org/en/latest/workflows/workflow_cd.html) associates existing files with album tracks. Remixer can also replace silence cuts with album timings and return to check the cuts (desktop/src/job.rs lines 1132–1167). Keep both choices. Neither reference workflow by itself covers this decision.

## What to take

1. **Adapt the selection panel.** Keep Queue on the left. Selecting an item opens its details. Checkboxes select items for bulk actions only. At compact widths keep a visible way back. This is the largest layout change and addresses the lost list.
2. **Adopt the family's desktop conventions.** Use a compact toolbar, resizable sidebar, content and status bar. Download Manager 3842d8d5 uses those regions in app/src/main_window.rs lines 568–585. Its app/src/theme.rs lines 39–77 and 197–226 and Contacts Optimizer 244c5d3 app/src/theme.rs lines 157–164 set the reference for platform colours and scale. Cash Flow 976245d also uses SF on Mac and Inter elsewhere. Remixer uses one light and dark pair, six-point control corners, a system font search, 15-point body text, 22-point headings and 32-point controls (desktop/src/theme.rs lines 5–43 and desktop/src/main.rs lines 506–559). Match 13.5, 19 and 26 respectively. Verify fallback characters and compact layouts on each system. This is a styling change with no new service.
3. **Transform the album decision.** Show the source and proposed counts together. An album choice previews timings. Both choices open Check cuts. Show the output folder before writing. Skip Split for individual songs. This reuses the engine and changes only the presentation.
4. **Reject automatic writes.** Switching items must be safe. Someone with an existing cue sheet or separate songs should never need to step through irrelevant splitting choices.

## Guided review

[Mp3tag](https://docs.mp3tag.de/tag-sources/import/) moves from the search result to a preview. [Yate](https://2manyrobots.com/YateResources/InAppHelp/MusicBrainzMapping.html) names the release as the destination of Back. Use a numbered sequence with named Back buttons. For a long file, put cut review between matching and the final tag preview. Show a tracklist path if matching fails. For separate songs omit cut review.

[fre:ac](https://www.freac.org/manual/en/beginner.html) removes finished songs from its job list. Follow that convention and dunkelherzmann's request to retain no History. A single job opens directly. Keep the queue available to switch jobs during a batch. Finishing a write leaves the files in place. Undo applies only to edits before saving.

## Checks before shipping

Use a private copy of Forgotten Gods, a cue sheet, a folder of unrelated songs and a mixed queue. Verify navigation preserves pending edits, checkboxes and playback context. Check visible return paths with the sidebar folded. Confirm that browsing writes nothing and that the existing confirmations still protect originals. Compare light and dark windows with the other apps on each desktop. No outside code or artwork was copied. The references establish conventions. Only a user trial can establish that this arrangement is easier to use.
