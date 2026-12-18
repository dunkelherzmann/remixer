# Remixer on desktop

The three builds share the queue, editor and Rust audio engine. The [desktop layout](../design/layout.md)
adapts the [phone specification](../SPECIFICATION.md) to one resizable window.

Use **Add Files** or **Add Folder** from any view. Choose the recording in the sidebar to return to it. In a narrow window use **Queue** and **Open**. Opening another recording preserves your place during the session.

For a local test, run `cargo run --locked -p herbs-remixer`. Select **Split One Long File** and
choose a recording or its CUE sheet. Outside the Flatpak's Music folder, select both files so the
file picker grants access to both. Choose **Next: analyze**. A single job opens directly. For a batch, choose one in **Queue**.
Use **Find album**, then **Check cuts** for long recordings, then **Review & save**. **Tracklist only** writes a timestamped text file and leaves the audio
in one piece. To write tracks, review the release and the proposed names and tags first.
Completed jobs leave the queue. Remixer forgets earlier writes on startup. Keep your originals because you can't undo a finished write.

Choose **Check cuts first** to inspect detected cuts without applying an album. **Back to album** lets you compare releases. Keeping the same album and cuts preserves manual track matches.

For a recording without a CUE sheet, choose **Check cuts → Manual timing…**. Enter the number of tracks and press **Update** or Enter. Adding rows divides the longest tracks. Reducing the count merges tracks at the end.
Type a start or end such as `13:53.375` or `1:02:30`. Adjacent tracks share a boundary. The first starts at zero and the last ends with the recording. **Cancel** discards the draft. **Apply** updates the waveform in one undoable edit. Turn off **Trim silence** to keep pauses at the edges of exported tracks.

If **Detect Silence** misses transitions, open **Find album** and select the album. When the complete
track list fits the recording, choose **Split into … tracks** to follow the album order. **Keep current cuts**
leaves the existing boundaries in place. Listen around each cut, especially orange estimates.
**Undo** restores the previous cuts. Turn off **Trim silence** in Audio settings to preserve pauses.

Under **Tag Tracks**, choose **Files** or **Folders** to keep every song intact, even a 20-minute track. Folders include subfolders.
You can choose songs from several albums together. Check the groups in Queue and use **Move to Album** to correct them.

Under **Batch**, both **Files** and **Folders** send recordings of 15 minutes or more to Split and group shorter songs by album.
Use **+ Add** to combine picks before pressing **Next: analyze**. For a shorter recording that needs cuts or a recording with
a CUE sheet, choose **Split One Long File** explicitly.

To clear Queue, choose **Select all**, then **Remove selected** and confirm. To keep some jobs,
uncheck those rows first. **Deselect all** clears the checkmarks. Removing jobs stops unfinished work
and keeps your files. Jobs writing files stay in the queue until you can remove them safely.

Under **Batch**, point **Folders** at your whole collection. Expand a folder to choose individual files.
**Next: analyze** processes the checked files and leaves the rest in Import. Check album assignments before writing.

The default location is your system Music folder. Sources already there or in the selected destination
get new copies, even with in-place tagging enabled. A name already in use gets a suffix such as (2).
Keep the originals until you have checked your new files. Removing originals requires a separate confirmation.
The Flatpak also needs permission for any custom location. Queue data and settings are in the local application data folder under
`herbs-remixer`. One process at a time can open that queue.

Every build carries Remixer's AcoustID application key, so identification by fingerprint works from the start.
The build scripts read it from `ACOUSTID_CLIENT_KEY` in the environment or from a key file outside the repo:
`~/Library/Application Support/herbs-remixer/acoustid.env` on macOS, `~/.config/herbs-remixer/acoustid.env` on Linux
and `%APPDATA%\herbs-remixer\acoustid.env` on Windows (`HRX_ACOUSTID_ENV` names another), with one line
`ACOUSTID_CLIENT_KEY=...`. Without a key the build stops; `HRX_KEYLESS=1` builds without one. Setting
`ACOUSTID_CLIENT_KEY` when starting the program overrides the built-in key. The optional personal key in Settings is
separate. Without an application key, check **Search MusicBrainz** before adding to the queue to send artist, album and track lengths
and fetch cover art for this session. Use **Edit Hints** to enter missing names. A matching release is required to write tagged audio.
Offline, you can review cuts and export a tracklist. Never commit either key.

## Local builds

* On Linux, run `sh linux/build.sh` with the Freedesktop SDK and Platform 25.08 installed.
  Set `HRX_RUNTIME` to select another matching pair. The script compiles inside the SDK and checks
  the linked libraries against the runtime before producing `target/release/Remixer.flatpak`.
* On macOS, run `sh macos/build.sh` to make and verify an ad hoc signed `target/release/Remixer.app`.
* On Windows, run `.\windows\build.ps1` from PowerShell with Rust MSVC and Git for Windows installed.
  The executable is `target\release\herbs-remixer.exe`.

Run `cargo test --locked -p herbs-remixer` for the offline round trip. On Ubuntu, build the debug
binary and run `sh linux/test-window.sh` with Xvfb, xdotool, GTK portals and Python 3 installed.
It uses a temporary home, an isolated display and a synthetic recording. It exercises the native
picker, queue, editor, tracklist write and automatic cleanup, then compares both inputs to their original hashes.
