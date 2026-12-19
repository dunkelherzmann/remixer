# Lyrics from LRCLIB (E145)

Rough drafts of the optional lookup: [desktop](desktop.png) ([dark](desktop-dark.png)), Mac colours, four views of
one window, and [Android](android.png) ([dark](android-dark.png)), four phone frames. Amber numbers are the rows of
[references.md](references.md). The tracks are Abbey Road's. Which track gets which state, LRCLIB's answers and
the preview words are made up, because real lyrics are under copyright. `python3 desktop.py` and `python3 android.py`
redraw the SVGs. Render each to a PNG beside it with headless Edge, as `../render.sh` does.

## Desktop, Settings ▸ Network and cache

1. Below Look up music only on Wi-Fi comes a new check box, Look up lyrics on LRCLIB, off by default. It uses the
   same control as the other on/off settings on the desktop, which are all check boxes.
2. Under it, in the section's small type, a note says what is sent and what is kept: "Sends each track's title,
   artist, album and length to lrclib.net, never the audio. Lyrics a file already has are kept. Off until you turn it
   on." It takes effect when you click Save and Close, as the other settings do.

## Desktop, Tags step (2 Review & save)

3. With the lookup on, the tracks table gains a Lyrics column after Status. With it off, the column isn't there.
4. A settled state is plain words: Lyrics found in normal text, and in grey Keeps its own lyrics, Instrumental and No
   lyrics on LRCLIB. Looking up lyrics… has a small spinner and keeps its width. On the selected row the grey is the
   secondary ink, for contrast.
5. Three states open the chooser, so each is a small button with ›: Choose lyrics (2 songs) in amber, Lyrics chosen,
   and No lyrics (your choice). Clicking the button opens the chooser without changing the selected row.
6. The selected track's changes list gains a Lyrics row, first under its header, so it shows without scrolling in a
   small window. Found or chosen lyrics show as Add, with their first line
   under New. An unsure track shows Waits and "Nothing until you choose (2 songs)" in amber. A track LRCLIB didn't
   answer for shows Waits and "Not reached yet, tries again" in grey (row 12), since there is nothing to do.
7. While any track is unsettled, one line beside ‹ Back counts them, as Android's top bar does: "1 waits for lyrics ·
   2 still looking up". Its hover text says "Write Tags writes them without new lyrics." Still looking up counts the
   tracks with a spinner and those LRCLIB didn't answer for, because the core is still trying both. A part with no
   tracks is left out ("2 still looking up"). Write Tags is never blocked. One line, not two, keeps the buttons and
   the changes list's Lyrics row on screen in a small window (decided with the Overlord after the built screens'
   review).

12\. When lrclib.net doesn't answer, the cell reads LRCLIB not reached, in grey, after a small static cloud-off
icon: no spinner, not a button, never cut. The rest is its hover text. The core waits and tries again by itself, so
the cell changes on its own once LRCLIB answers.

## Desktop, the chooser

A dialog over the dimmed window, near the top, ending at its last line. It isn't a multi-step task, so it isn't a
main-area view (convention 13).

8. The title names the track ("Choose lyrics for 7 Here Comes the Sun"). Under it, the track's own length, artist and
   album come first, as the reference to compare with. A line says how many LRCLIB songs there are, that the best is
   first, and that nothing is written until you choose.
9. There is one radio card per LRCLIB song, best first. Each shows the title, its length on the right, artist ·
   album, and the length against the track: "Same length as your track" or "14 s longer than your track" in amber.
   The first two lines of the words follow, set off by a thin bar. The best song starts selected, and a click
   anywhere on the card selects it.
10. No lyrics comes last: "Write this track without lyrics."
11. Cancel leaves the track as it was. Use sets Lyrics chosen or No lyrics (your choice). Esc cancels and Return uses.

## Android

1. Settings ▸ Lookups: Look up lyrics on LRCLIB, between Only on Wi-Fi and Clear Cache…, with a switch, off by
   default. Its summary wraps over three lines and says what goes to lrclib.net.
2. Tags: each track row gains a third line with a small lyrics icon and the state in words. Lyrics found is in normal
   text; Keeps its own lyrics, No lyrics on LRCLIB and Instrumental are grey.
3. Choose lyrics (2 songs) is an amber outlined pill with ›. The pill is 36 dp tall, and its 48 dp touch band takes
   the row's width.
4. Lyrics chosen and No lyrics (your choice) are tonal pills of the same size. A tap opens the chooser.
5. Looking up lyrics… has a small spinner in place of the icon.
6. The chooser is a bottom sheet: "Choose lyrics", then the track and its own length ("Here Comes the Sun · your
   track 3:05").
7. One radio card per LRCLIB song, best first, has the same content as the desktop cards (row 9). The whole card is
   the touch target.
8. No lyrics, last.
9. Cancel and Use in the bar at the thumb, as on the other phone screens. On the sheet the tonal Cancel takes a fill
   of its own (#4a4e52 in dark), because the dark sheet and the screens' tonal buttons share #3c4043.
10. While any track is unsettled, the job's top bar counts them as the desktop count beside the buttons does, in place of its usual
    line: "1 waits for lyrics · 2 still looking up". Write Tags is not blocked.
11. LRCLIB not reached, tries again: grey, with a static cloud-off icon in place of the lyrics icon, like the
    other settled lines. Not a pill. A phone has no hover, so the line says the retry itself.

## Hover texts (desktop)

- Look up lyrics on LRCLIB: "Find missing plain lyrics for each track on the Tags step. Unsure matches wait for your
  choice."
- Choose lyrics (2 songs): "LRCLIB has more than one song that may fit. Choose one, or No lyrics."
- Lyrics chosen: "Change the lyrics chosen for this track."
- No lyrics (your choice) (the button): "You chose no lyrics for this track. Click to change."
- Keeps its own lyrics: "This file already has lyrics; they stay."
- No lyrics on LRCLIB: "LRCLIB has no lyrics for this title, artist and length."
- LRCLIB not reached: "lrclib.net didn't answer. Remixer tries again by itself; Write Tags writes this track without
  new lyrics."
- Instrumental: "LRCLIB marks this song as instrumental."
- Use: "Write these lyrics with the other tags." Cancel: "Leave this track as it was."

On Android these are the long-press tooltips of the pills. Its settled lines have no tooltip, so LRCLIB not reached
says "tries again" on the line itself.

## States and words

- Busy: Looking up lyrics… with a spinner, per track, keeping the line's width. Lookups take turns (at least 300 ms
  apart), so on a long album several tracks show it at once.
- Errors: when lrclib.net doesn't answer, the track shows LRCLIB not reached (row 12, Android row 11) and the core
  waits and tries again by itself. An outage never ends as No lyrics on LRCLIB: that state is only for an answer
  from LRCLIB that has no lyrics. A track still not reached at Write Tags is written without new lyrics, as the
  footer says, and keeps its state.
- Ways back: Cancel in the chooser. A chosen song or No lyrics can be changed until Write Tags. Turning the setting
  off hides the column and the lines and writes no new lyrics. Nothing reaches the files before Write Tags.
- Remembered: each track's state and choice, per job (the core's `lyrics/<job>.json`). The dialog's size is not
  remembered.
- The desktop wording is the same on every system. Return and Esc in the dialog are the same everywhere.
- Closing the window follows Quit. Choices made so far are kept with the job.
- No CLI or MCP commands are specified, so none are placed.

## Terms

| Term | Source |
|---|---|
| Lyrics (the column, the tag row) | Picard's tag name Lyrics; LRCGET's lyrics column; the study |
| Look up … on LRCLIB | Remixer's own "Look up music only on Wi-Fi"; LRCLIB is the service's name |
| Instrumental | LRCGET's and LRCLIB's own word; beets records instrumentals by that name |
| Lyrics found / No lyrics on LRCLIB | the study ("keep a failed search distinct from a confirmed instrumental") |
| No lyrics (your choice) | the brief's No lyrics, marked as the user's own, so it can't be read as No lyrics on LRCLIB |
| LRCLIB not reached | Chrome's and Edge's "This site can't be reached" for a server that doesn't answer |
| Still looking up | Remixer's own Looking up lyrics… |
| Keeps its own lyrics | Remixer's "keep", as in Keep original and the Edit Tags "Keep" |
| Choose lyrics, No lyrics, Use | the brief's states; Use as in Remixer's Use Cover and Use This Release |
| Same length / 14 s longer | Remixer's Compare Lengths; LRCGET shows the same difference as +m:ss |
