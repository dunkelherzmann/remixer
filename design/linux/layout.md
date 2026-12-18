# Remixer on Linux

One resizable window. The title bar carries Herb's Remixer and native window buttons. Below it sit Import, Queue and History, then Keep on Top and Main Menu at the right. Queue counts the jobs waiting for a decision, including missing files. Every control gets a tooltip and accessible name. Remember window geometry, column widths and pane sizes. Wrap long names, allow scrolling and keep the bottom action in view.

Main Menu lists settings, commands for the current view with shortcuts, Help, About Herb's Remixer and Quit (Ctrl+Q), in that order. On macOS use Command and Quit Herb's Remixer. On Windows use Exit. Close follows Quit, reporting unfinished work and allowing cancellation. Save queued work for reopening. No command line or MCP actions appear in the approved phone specification. About is the phone's About centred in the window with one Close. On every system a centred "Licences" link under the credits opens, in a centred box sized so Close stays in view, the app's licence, the Inter font's where the app ships Inter (Linux and Windows) and each built-in open-source part's notices, in body-size text.

| View | Order and interaction |
|---|---|
| Import | Add offers [split, tag and batch choices](import-modes.md) for files and folders. Offer these directly when empty. Accept a CUE sheet with its recording. The file list precedes Clear All and Start. Removing an input leaves the file untouched. |
| Queue | Pause All switches to Resume All. [Select all and Deselect all](queue-selection.md) work across the list. Confirm Remove selected to stop unfinished work and keep files and History. Jobs writing files stay in Queue. Open a row to review it. Finished rows offer Change Release and Remove from Queue. Keep files preserves outputs and History. Delete files permanently removes only verified generated files. Cancel leaves everything intact. |
| Job | The job heading stays above Split, Release and Tags. Skip Split for separate tracks. Job offers Export Tracklist, Export Cue Sheet, Pause This Job, Cancel Job and Help. Queue returns to the list. |
| Split | Overview, zoomed strip, preview and nudges, Snap to Silence, Edit for adding or removing points, Undo and Redo, previous and next point, track list and review action. Both strips mark unchecked points with warning triangles and ordinary points with circles. Drag a handle or zoom with the wheel. |
| Release | Edit Hints, best match with artwork, Compare Lengths, other releases with a Match score out of 100, Use This Release. Open a release to choose a version. |
| Tags | Select a track to compare fields and art. Offer Match to Track for unmatched tracks. Write Tags for separate files. Split and Write Tags for recordings. Unchecked points prompt with Cancel, Check Split Point and Split Anyway. After copies or splits default to Keep original. Separately confirm permanent removal of each eligible original. |
| History | Select a finished job to see its folder and files. Undo restores old in-place tags if the audio is unchanged. Undo and Change Release must confirm permanent deletion of generated files and protect replacements. There is no Trash or backup. |
| Settings | Files covers location, names, copies, ID3 and covers. Audio covers silence, padding, threshold, minimum duration and optional click removal with a re-encoding warning. Matching covers thresholds and automatic choice. Network and cache covers the AcoustID key, Wi-Fi preference and clearing cache. Close returns to the prior view. |

Confirm irreversible actions in short dialogs near the top. Keep multi-step work in the main pane. Show actionable errors and readable progress as in Queue. Empty Queue and History link back to Import.

Keep the column headings visible as the Import, Queue and History lists scroll. The History detail shows the active job independently of the checkboxes. Keep Settings categories on the left and the save actions below the form. Help follows the work from import through review to undo.

On Release, a matching long file shows both durations beside Keep current cuts and Split into N tracks. Split returns to the waveform for review. Separate files retain Use This Release.
