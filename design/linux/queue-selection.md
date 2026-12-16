# Desktop Queue selection

Detail of [Queue](queue.png), [reference 3](references.md). dunkelherzmann asked to clear the queue with Select all and Deselect all. Keep the existing header, row actions, progress, error strip and footer.

```text
Queue                                                          [Pause All]

[Select all]  [Deselect all]  [Remove selected (2)]

    Job                    Tracks      Status
[x] Night trains           3           Check split point 1         Open ›
[ ] Coastline              3           Writing track 2 of 3        Open ›
[x] Meadow                 7           Finished                    More ▾
```

Checkboxes toggle selection independently of Open and More. Give each a name such as "Select Meadow". Select all includes eligible jobs off screen. Deselect all clears the selection. Disable and uncheck jobs while writing. Disable removal at zero. The Queue tab still counts jobs needing attention.

Show a short confirmation near the top with Cancel focused.

```text
Remove 2 jobs from Queue?
Unfinished jobs will stop. Files and History will be kept.

                                           [Cancel]  [Remove]
```

Cancel keeps the selection. Recheck before removal and skip any job that started writing. Explain skipped jobs inline, for example "Coastline is writing files. Try again when it finishes." The existing single-job file choices stay in More.
