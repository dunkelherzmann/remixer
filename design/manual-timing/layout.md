# Manual timing in Check cuts

1. Retain the native title bar and desktop toolbar, including Keep on Top and the existing Main Menu. No menu changes.
2. Keep Queue, the recording and the step strip visible. Manual timing… beside Detect Silence… temporarily replaces the waveform with the table. Protect CUE cuts as elsewhere.
3. Start with the current count, points and ends. After changing the count, click Update or press Enter in the count field to refresh the draft rows. Keep Track, Start and Length headings visible while rows scroll; the Length column stays put. The first Start is read-only. Typing a start moves the previous track's end and length. A Set end times check box follows Update (Option B, chosen 2026-12-18): when it is on, every row has an End field ("Track N End"); until I type over it, the field shows the next start (the recording's end for the last track) in grey, and a blank field means no end. An End before the next start adds a gap row, "Gap, left out of every track", with the gap's length; the gap goes into no file. Turning the check box off hides the column and drops typed ends. In a compact window Recording length stacks on two lines at the right of the count row.
4. Cancel returns without changes. Apply returns with one undoable change. Neither writes files. While editing, avoid switching views in a way that drops the draft.

For invalid entries replace the hint at 6 with a specific correction such as "Track 3 must start after 00:05:24.000 and before 00:15:02.500." Mark the field and disable Apply until corrected. If refreshing cuts takes time, show "Updating cuts…" beside Apply and prevent repeat submission. Give every time field its track number and Start or End in its accessible name. Use the same arrangement in both system themes.

## End times (2026-12-18)

dunkelherzmann chose Option B (one Set end times check box for the window) over Option A (one End time check box per row);
item 3 describes it. The drafts of both stay here (`option-a*.svg`, `option-b-*.svg`, `end-time-options.py`).
Invalid end: "Track 2 must end after 00:05:24.000 and no later than 00:09:46.500."
