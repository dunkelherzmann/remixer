# Manual timing

Amber numbers identify the rows below. The recording is fictional. Finding IDs refer to the [existing desktop investigation](../linux/references.md) reused for this addition, alongside the [navigation study](../../docs/studies/desktop-navigation.md).

| Row | Element | Evidence and choice |
|---|---|---|
| 1 | Toolbar | Keep the [desktop draft](../navigation/references.md) and my Keep on Top and Main Menu controls. |
| 2 | Queue and album | Picard selection context (fnd_3) and Remixer navigation (fnd_4). Keep the recording visible throughout. |
| 3 | Check cuts | Reuse the three steps in design/layout.md. Put Manual timing… alongside Detect Silence… so either can start from the same cuts. |
| 4 | Number of tracks | I requested this. Reuse the term from Detect Silence in design/layout.md. Add Update beside the count so the action is visible. Enter in the count field does the same. Keep recording length in this row. |
| 5 | Track, Start, End, Length | I requested this. Use GNOME Files columns (fnd_1), Remixer §4 track names and lengths (fnd_4) and Audacity point labels (fnd_2). Show time from the recording start in both editable columns. |
| 6 | Shared cuts | Our adaptation of a single point between tracks in §4. Highlight both occurrences. Plain text marks fixed recording boundaries. |
| 7 | Cancel and Apply | Use the desktop study's separation of editing from writing. Return to the waveform with the previous or revised cuts. |

## End-time options (2026-12-18 drafts)

I asked for start times as the norm and end times only when I want them: option A (`option-a*.png`) and option B (`option-b-off*.png`, `option-b-on*.png`), drawn by `end-time-options.py`. Rows 1 to 4 and 7 stay as above; rows 5 and 6 change. Survey notes (untracked): `.investigation/design-refs/manual-timing-end-times.md` (et1 to et3).

| Row | Element | Evidence and choice |
|---|---|---|
| 5 | Track, Start, Length; End only when used (A: a check box column; B: hidden until Set end times) | I asked for this. A CUE sheet gives each track only its start, INDEX 01, and a track runs to the next one's (et1); Audacity splits a recording at point labels, one per song start (et2). Change: Length keeps its place at the right in every state, and the End column sits between Start and Length only when used. The time format stays as built. |
| 6 | The note | Changed to say a track ends where the next starts, and how to end one sooner. The recording's first start and last end stay fixed. |
| 8 | Previous track follows a typed start | Typing Track 4's start moves Track 3's end, and its Length updates in the link colour until the next edit. No second value per row (convention 8): the Length is the figure that shows it. |
| 9 | Option A: End time check box per row | I asked for a tiny button or check box. mp3splt-gtk's split-point table has a check box on every row (Keep, et3); Audacity turns a point into a region by giving it an end (et2). Take: the check box sits left of the End column; ticking shows that row's End field, as wide as Start and where Option B's End is, and unticking drops the end. Accessible names "Track N End time" (check box) and "Track N End" (field). |
| 10 | Gap row | A CUE sheet has gaps between tracks (INDEX 00, PREGAP, et1); mp3splt leaves out an unkept segment (et3). Ours: when an end comes before the next start, a muted row between them shows the gap's length, left out of every track. No app shows it in a timing table, so this part is ours. |
| 11 | Option B: Set end times check box by the count | I asked for this as the other option. Audacity's label editor lists start and end for every label (et2). Take: on, every row gets an End field showing, in grey, the next start it follows until I type over it; off hides the column and drops typed ends (Cancel brings them back). |
| 12 | Last track | It ends at the recording's end, fixed, unless I set its end (A: its check box; B: its End field). |
