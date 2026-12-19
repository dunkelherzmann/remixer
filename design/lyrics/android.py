#!/usr/bin/env python3
"""Rough phone mockup of the optional LRCLIB lyrics lookup in Herb's Remixer (E145), drawn with design/mockups.py's
helpers so it looks like the other phone drafts: Settings ▸ Lookups with the new switch, the Tags step with a lyrics
line under each track (top and scrolled), and the chooser as a bottom sheet. Light and dark. Orange badges are the
rows of references.md. The tracks are Abbey Road's; which track gets which state, the LRCLIB answers and the words
in the previews are made up (real lyrics are under copyright).
Usage: python3 android.py   (writes android.svg and android-dark.svg beside it; render as layout.md says)
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.argv = [sys.argv[0], HERE]
sys.path.insert(0, os.path.dirname(HERE))
import mockups as m  # noqa: E402
from mockups import PW, PH, TOP, tw  # noqa: E402

m.LIGHT.update(warn="#9a5700")   # amber text at 4.5:1 or more on white and on #fcefdc, as manual-tagging's draft

TRACKS = [  # no., title, length, file, state, label
    ("1", "Come Together", "4:20", "01 Come Together.mp3", "kept", "Keeps its own lyrics"),
    ("2", "Something", "3:03", "02 Something.mp3", "found", "Lyrics found"),
    ("3", "Maxwell's Silver Hammer", "3:27", "03 Maxwell's Silver Hammer.mp3", "chosen", "Lyrics chosen"),
    ("7", "Here Comes the Sun", "3:05", "07 Here Comes the Sun.mp3", "choose", "Choose lyrics (2 songs)"),
    ("8", "Because", "2:45", "08 Because.mp3", "nolyrics", "No lyrics (your choice)"),
    ("10", "Sun King", "2:26", "10 Sun King.mp3", "looking", "Looking up lyrics…"),
    ("11", "Mean Mr. Mustard", "1:06", "11 Mean Mr. Mustard.mp3", "unreached", "LRCLIB not reached, tries again"),
    ("15", "Her Majesty", "0:23", "15 Her Majesty.mp3", "notfound", "No lyrics on LRCLIB"),
    ("16", "The End", "2:20", "16 The End.mp3", "instrumental", "Instrumental"),
]
TAPPABLE = ("choose", "chosen", "nolyrics")


def lyrics_glyph(p, cx, cy, col):
    """Three short lines of words: a stand-in for Material Symbols' lyrics icon."""
    for dy, w in ((-4, 10), (0, 12), (4, 7)):
        p.l(cx - 6, cy + dy, cx - 6 + w, cy + dy, col, 1.6, "round")


def cloud_off(p, cx, cy, col):
    """A cloud struck through: a stand-in for Material Symbols' cloud_off, static and grey."""
    x, y = cx - 7, cy - 6
    p.path(f"M{x + 4} {y + 11}h7.5a2.8 2.8 0 0 0 .3-5.6A4 4 0 0 0 {x + 4.3} {y + 4.6} 3.2 3.2 0 0 0 {x + 4} {y + 11}Z",
           stroke=col, sw=1.3)
    p.path(f"M{x + 1} {y + 1}l13 12", stroke=col, sw=1.4)


def spinner(p, cx, cy):
    c = p.c
    p.circ(cx, cy, 6, stroke=c["line"], sw=2)
    p.path(f"M{cx} {cy - 6} A6 6 0 0 1 {cx + 6} {cy}", stroke=c["dim"], sw=2)


def lyr_row(p, X, y, n, title, length, fname, kind, label):
    """A Tags row (mockups.tag_row) with one lyrics line under the file name: words for a settled state, a 48 dp
    button for the three that open the chooser."""
    c = p.c
    p.r(X + 22, y + 9, 32, 22, c["btn"], rx=6)
    p.t(X + 38, y + 24, n, 12, c["text"], "middle", bold=True)
    p.t(X + 64, y + 25, title, 14.5, maxw=PW - 130)
    p.t(X + PW - 26, y + 25, length, 13.5, c["dim"], "end")
    p.t(X + 64, y + 43, fname, 12, c["dim"], maxw=PW - 100)
    ly = y + 52
    if kind in TAPPABLE:
        warn = kind == "choose"
        w = tw(label, 13.5) * 1.1 + 58
        # the visible pill is 36 dp; its touch target is the 48 dp band it sits in
        p.r(X + 58, ly + 6, w, 36, c["warnbg"] if warn else c["btn"], c["warn"] if warn else None, rx=18, sw=1)
        lyrics_glyph(p, X + 78, ly + 24, c["warn"] if warn else c["text"])
        p.t(X + 92, ly + 29, label, 13.5, c["warn"] if warn else c["text"], bold=True)
        p.g("chev", X + 58 + w - 16, ly + 24, c["warn"] if warn else c["text"], 0.6)
        h = 52 + 48 + 4
    else:
        if kind == "looking":
            spinner(p, X + 70, ly + 9)
        elif kind == "unreached":
            cloud_off(p, X + 70, ly + 9, c["dim"])
        else:
            lyrics_glyph(p, X + 70, ly + 9, c["text"] if kind == "found" else c["dim"])
        p.t(X + 84, ly + 14, label, 12.5, c["text"] if kind == "found" else c["dim"])
        h = 52 + 26
    p.l(X + 64, y + h - 1, X + PW - 20, y + h - 1, c["line"], 0.6)
    return y + h


def tags_tab(p, X, Y, scrolled=False):
    c = p.c
    o = dict(rows={})
    p.r(X, Y + TOP, PW, PH - TOP, c["bg"])
    y = Y + TOP + 8
    rows = TRACKS
    if not scrolled:
        m.steps(p, X, y, 1, items=("Release", "Tags"))
        y += 38 + 14
        y = m.tags_head(p, X, y, "Abbey Road", "The Beatles · 1969 · GB · 12″ Vinyl",
                        "8 of 17 tracks · tagged as copies", "Music/The Beatles/Abbey Road (1969)/")
        rows = TRACKS[:5]
    else:
        y -= 40                      # scrolled: track 7's lyrics line runs under the top bar
        rows = TRACKS[3:]
    for r in rows:
        o["rows"][r[4]] = y
        y = lyr_row(p, X, y, *r)
    m.status_bar(p, X, Y)
    m.job_bar(p, X, Y, "1 waits for lyrics · 2 still looking up", title="Abbey Road")
    o["b"] = m.screen_bottom(p, X, Y, bar=("buttons", [("tag", "Write Tags", "filled")]))
    return o


SETTINGS = [  # section, name, value, switch; the screen scrolled to its end, as the app's settings-end picture
    ("Matching", "Use the best match automatically", "Score above 85, and 10 ahead of the next", "split"),
    (None, "Match threshold", "60: below it a track stays Unmatched", None),
    ("Vinyl", "Click removal", "Re-encodes split MP3s only", False),
    ("Lookups", "Only on Wi-Fi", "Lookups wait while on mobile data", False),
    (None, "Look up lyrics on LRCLIB", "Sends song titles, artists, albums and lengths to lrclib.net, never the "
                                       "audio. Lyrics a file already has are kept.", False),
    (None, "Clear Cache…", "214 MB of releases and covers", None),
    ("AcoustID", "API key", "None: the app's own key", None),
]


def settings_tab(p, X, Y):
    """mockups.settings_tab's rows, with the summary wrapped instead of cut (the lyrics note takes three lines)."""
    c = p.c
    o = {}
    p.r(X, Y + TOP, PW, PH - TOP, c["bg"])
    y = Y + TOP + 10
    for head, lab, val, sw in SETTINGS:
        if head:
            p.t(X + 20, y + 22, head, 13, c["acc"], bold=True)
            y += 32
        o[lab] = y
        p.t(X + 20, y + 22, lab, 15, maxw=PW - 100)
        lines = m.wrap(val, 12.5, PW - (120 if sw is not None else 40))
        for i, ln in enumerate(lines):
            p.t(X + 20, y + 41 + 18 * i, ln, 12.5, c["dim"])
        if sw == "split":
            p.l(X + PW - 80, y + 10, X + PW - 80, y + 42, c["line"], 1)
            m.switch(p, X + PW - 64, y + 13, True)
        elif sw is not None:
            m.switch(p, X + PW - 64, y + 13, sw)
        y += 52 + 18 * (len(lines) - 1) + (6 if len(lines) > 1 else 0)
    m.status_bar(p, X, Y)
    m.app_bar(p, X, Y, "Settings", back=True)
    m.screen_bottom(p, X, Y)
    return o


SONGS = [  # title, artist · album, length, against the track, warn, made-up first two lines, chosen
    ("Here Comes the Sun", "The Beatles · Abbey Road", "3:05", "Same length as your track", False,
     ("Morning light across the yard,", "the coldest days are through"), True),
    ("Here Comes the Sun", "The Beatles · Anthology 3", "3:19", "14 s longer than your track", True,
     ("Morning light across the yard,", "the coldest days are through (take 9)"), False),
]


def chooser_sheet(p, X, Y):
    """The chooser as a bottom sheet over Tags: the track's own length at the top, LRCLIB's songs best first, each a
    radio row with its length and two lines of words, then No lyrics; Cancel and Use at the thumb."""
    c = p.c
    o = {}
    h = 84 + 2 * 140 + 64 + 64 + m.INSET
    top = Y + PH - h
    y = m.sheet_top(p, X, top, "Choose lyrics", "Here Comes the Sun · your track 3:05")
    o["head"] = top
    for title, sub, ln, diff, warn, words, on in SONGS:
        o.setdefault("cards", []).append(y)
        p.r(X + 12, y, PW - 24, 132, c["chipsel"] if on else c["sheet"], c["acc"] if on else c["line"], rx=14,
            sw=1.6 if on else 0.8)
        m.radio(p, X + 36, y + 26, on)
        p.t(X + 60, y + 30, title, 15, bold=True, maxw=PW - 140)
        p.t(X + PW - 26, y + 30, ln, 15, c["warn"] if warn else c["text"], "end", bold=True)
        p.t(X + 60, y + 50, sub, 12.5, c["dim"] if not on else c["text"], maxw=PW - 90)
        p.t(X + 60, y + 69, diff, 12.5, c["warn"] if warn else (c["text"] if on else c["dim"]), bold=warn)
        p.r(X + 60, y + 80, 2, 38, c["acc"] if on else c["line"], rx=1)
        p.t(X + 70, y + 95, words[0], 13, c["text"], italic=True, maxw=PW - 100)
        p.t(X + 70, y + 113, words[1], 13, c["text"], italic=True, maxw=PW - 100)
        y += 140
    o["none"] = y
    p.r(X + 12, y, PW - 24, 56, c["sheet"], c["line"], rx=14, sw=0.8)
    m.radio(p, X + 36, y + 28, False)
    p.t(X + 60, y + 25, "No lyrics", 15, bold=True)
    p.t(X + 60, y + 44, "Write this track without lyrics", 12.5, c["dim"])
    y += 64
    o["bar"] = y
    m.bar_buttons(p, X, y - 6, [(None, "Cancel", "tonal"), ("check", "Use", "filled")], on_sheet=True)
    return o


def draw(c):
    p = m.new_pic(c, 4, extra_h=30)
    Y = m.PY
    # 1 Settings
    X = m.px(0)
    m.phone(p, X, Y, m.cap(c, "☰ ▸ Settings, scrolled to Lookups: Look up lyrics on LRCLIB, off by default"))
    p._foot = Y + PH - m.NAV - 4
    o = settings_tab(p, X, Y)
    m.vb(p, X + 240, o["Look up lyrics on LRCLIB"] + 17, 1)
    m.gesture_bar(p, X, Y)
    # 2 Tags, top
    X = m.px(1)
    m.phone(p, X, Y, m.cap(c, "Tags with lookup on: a lyrics line under each track; Choose waits for you"))
    o = tags_tab(p, X, Y)
    r = o["rows"]
    m.vb(p, X + PW - 30, r["kept"] + 66, 2)
    m.vb(p, X + PW - 30, r["chosen"] + 76, 4)
    m.vb(p, X + PW - 30, r["choose"] + 76, 3)
    m.gesture_bar(p, X, Y)
    # 3 Tags, scrolled
    X = m.px(2)
    m.phone(p, X, Y, m.cap(c, "Scrolled: No lyrics (your choice), Looking up, LRCLIB not reached, No lyrics on LRCLIB"))
    o = tags_tab(p, X, Y, scrolled=True)
    r = o["rows"]
    m.vb(p, X + PW - 30, r["nolyrics"] + 76, 4)
    m.vb(p, X + PW - 30, r["looking"] + 66, 5)
    m.vb(p, X + PW - 30, r["unreached"] + 66, 11)
    m.vb(p, X + PW - 30, r["notfound"] + 66, 2)
    p.badge(X + PW - 62, Y + m.SB + 40, 10)
    m.gesture_bar(p, X, Y)
    # 4 the chooser
    X = m.px(3)
    m.phone(p, X, Y, m.cap(c, "Choose lyrics (2 songs) tapped: LRCLIB's songs, best first, then No lyrics"))
    tags_tab(p, X, Y)
    m.scrim(p, X, Y)
    p._foot = Y + PH
    o = chooser_sheet(p, X, Y)
    p.badge(X + PW - 30, o["head"] + 30, 6)
    p.badge(X + PW - 30, o["cards"][1] + 92, 7)
    p.badge(X + PW - 30, o["none"] + 16, 8)
    p.badge(X + PW - 28, o["bar"] + 6, 9)
    m.gesture_bar(p, X, Y)
    m.close_clip(p)
    m.frames(p)
    p.o.extend(p.late)
    name = "android.svg" if c["name"] == "light" else "android-dark.svg"
    with open(os.path.join(HERE, name), "w") as f:
        f.write(p.svg())
    for t in m.TRUNCATED:
        print("cut short:", t, file=sys.stderr)
    m.TRUNCATED.clear()


if __name__ == "__main__":
    draw(m.LIGHT)
    draw(m.DARK)
