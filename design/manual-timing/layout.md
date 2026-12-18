# Manual timing in Check cuts

1. Retain the native title bar and desktop toolbar, including Keep on Top and the existing Main Menu. No menu changes.
2. Keep Queue, the recording and the step strip visible. Manual timing… beside Detect Silence… temporarily replaces the waveform with the table. Protect CUE cuts as elsewhere.
3. Start with the current count and points. After changing the count, click Update or press Enter in the count field to refresh the draft rows. Keep Track, Start, End and Length headings visible while rows scroll. The first Start and final End are read-only. Either field at a shared cut changes both displayed times and both lengths.
4. Cancel returns without changes. Apply returns with one undoable change. Neither writes files. While editing, avoid switching views in a way that drops the draft.

For invalid entries replace the hint at 6 with a specific correction such as "Track 2 must end after 00:05:24.000 and before 00:15:02.500." Mark the field and disable Apply until corrected. If refreshing cuts takes time, show "Updating cuts…" beside Apply and prevent repeat submission. Give every time field its track number and Start or End in its accessible name. Use the same arrangement in both system themes.

## End times (two options, 2026-12-18)

Once I approve one option, this replaces item 3.

Start times are the norm. Each row shows Track, Start and Length. A track ends where the next one starts, so typing a start moves the previous track's end and length. The last track ends at the recording's end unless I set its end.

- **Option A:** an End time check box on every row (accessible name "Track N End time"). Ticking it shows that row's End field ("Track N End"); unticking drops the end.
- **Compact window, both options:** Recording length stacks on two lines at the right of the count row.
- **Option B:** a Set end times check box after Update. When it is on, every row has an End field. Until I type over it, the field shows the next start in grey. Turning it off hides the column and drops typed ends.
- Either way, an end before the next start leaves a gap row between the two tracks with the gap's length. The gap is left out of every track.
- Invalid end: "Track 2 must end after 00:05:24.000 and no later than 00:09:46.500."
