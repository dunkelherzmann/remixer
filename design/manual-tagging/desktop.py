#!/usr/bin/env python3
"""Rough desktop mockup of manual tagging in Herb's Remixer: Edit Tags… and Search MusicBrainz… in the job view,
Mac dark, in the style of design/manual-timing/manual.svg. Amber numbers are the rows of references.md.
Arrangement and proportions only. Fictional music only. Writes desktop.svg beside it.
"""
import os
from xml.sax.saxutils import escape

HERE = os.path.dirname(os.path.abspath(__file__))
W, H = 1200, 980
GAP = 70
BADGE = "#edbc83"
WARN = "#f0a43c"
ACC = "#88baff"
o = []


def r(x, y, w, h, fill, stroke=None, rx=5, sw=1):
    s = f' stroke="{stroke}" stroke-width="{sw}"' if stroke else ""
    o.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" fill="{fill}"{s}/>')


def t(x, y, s, size=13, col="#eee", anchor="start", weight=400, italic=False, strike=False):
    i = ' font-style="italic"' if italic else ""
    d = ' text-decoration="line-through"' if strike else ""
    o.append(f'<text x="{x}" y="{y}" font-size="{size}" font-weight="{weight}" fill="{col}" '
             f'text-anchor="{anchor}"{i}{d}>{escape(s)}</text>')


def path(tx, ty, d, col="#eee", sw=1.6):
    o.append(f'<path transform="translate({tx} {ty})" d="{d}" stroke="{col}" stroke-width="{sw}" '
             f'stroke-linecap="round" stroke-linejoin="round" fill="none"/>')


def badge(x, y, n):
    t(x, y, str(n), 12, BADGE, weight=600)


def btn(x, y, w, label, kind="plain", h=28):
    fill = {"plain": "#383838", "on": "#344966", "primary": "#145cae", "step": "#323232"}[kind]
    r(x, y, w, h, fill, rx=6)
    t(x + w / 2, y + h / 2 + 5, label, 13, "#fff", "middle", 500)


def box(x, y, w, value, state="keep", drop=True, h=30, placeholder=False):
    """A field: keep (common value), changed (accent), varies (italic grey), remove (struck, amber),
    focus (accent, caret), warn (amber border), inherited (grey value)."""
    stroke = {"changed": ACC, "focus": ACC, "remove": WARN, "warn": WARN}.get(state, "#6a6a6a")
    sw = 1.6 if state in ("changed", "focus", "remove", "warn") else 1
    r(x, y, w, h, "#171717", stroke, sw=sw)
    col = "#aaa" if state in ("varies", "inherited", "remove") or placeholder else "#eee"
    t(x + 10, y + h / 2 + 5, value, 13.5, col, weight=600 if state == "changed" else 400,
      italic=state == "varies" or placeholder, strike=state == "remove")
    if state == "focus":
        cx = x + 10 + len(value) * 7.4
        o.append(f'<line x1="{cx}" y1="{y+7}" x2="{cx}" y2="{y+h-7}" stroke="{ACC}" stroke-width="1.5"/>')
    if drop:
        path(x + w - 20, y + h / 2 - 3, "M0 0l5 5 5-5", "#bbb", 1.5)


def checkbox(x, y, on=True):
    if on == "some":
        r(x, y, 16, 16, "#145cae", rx=4)
        r(x + 4, y + 7, 8, 2, "#fff", rx=1)
    elif on:
        r(x, y, 16, 16, "#145cae", rx=4)
        path(x + 3, y + 4, "M0 4l3.5 3.5L10 1", "#fff", 1.8)
    else:
        r(x, y, 16, 16, "none", "#8a8a8a", rx=4)


def chrome(Y, active):
    """Title bar, toolbar, Queue sidebar, job heading, steps and the job's buttons."""
    r(0, Y, W, H, "#1e1e1e", rx=10)
    r(0, Y, W, 30, "#303030", rx=10)
    r(0, Y + 20, W, 10, "#303030", rx=0)
    for i, col in enumerate(("#ff6059", "#ffbd44", "#28ca41")):
        o.append(f'<circle cx="{16 + 20 * i}" cy="{Y + 15}" r="6" fill="{col}"/>')
    t(W / 2, Y + 20, "Herb’s Remixer", 13, "#ddd", "middle", 600)
    r(0, Y + 30, W, 46, "#262626", rx=0)
    r(12, Y + 39, 111, 28, "#383838", rx=7)
    t(44, Y + 58, "Add Files…", 13, "#eee", weight=500)
    path(23, Y + 46, "M7 1v12 M1 7h12")
    r(130, Y + 39, 124, 28, "#383838", rx=7)
    t(164, Y + 58, "Add Folder…", 13, "#eee", weight=500)
    path(141, Y + 46, "M0 2h6l2 2h8v9H0Z")
    badge(266, Y + 57, 1)
    r(W - 86, Y + 39, 34, 28, "#383838", rx=7)
    path(W - 77, Y + 45, "M6 2h8M7 3v5l-3 3h12l-3-3V3M10 11v5")
    r(W - 46, Y + 39, 34, 28, "#383838", rx=7)
    path(W - 37, Y + 45, "M1 3h14M1 8h14M1 13h14")
    # Queue sidebar
    r(0, Y + 76, 216, H - 106, "#1b1b1b", rx=0)
    r(215, Y + 76, 1, H - 106, "#393939", rx=0)
    r(9, Y + 88, 197, 32, "#344966", rx=6)
    path(20, Y + 96, "M1 3h2m4 0h9M1 8h2m4 0h9M1 13h2m4 0h9")
    t(46, Y + 109, "Queue", 14, "#fff", weight=600)
    t(186, Y + 109, "1", 13, "#fff", weight=500)
    r(15, Y + 135, 185, 1, "#383838", rx=0)
    t(19, Y + 162, "Needs review", 12, "#aaa", weight=600)
    r(9, Y + 173, 197, 32, "#3a3a3a", rx=6)
    path(20, Y + 180, "M5 13V4l10-2v9M5 13a2 2 0 1 1-4 0a2 2 0 1 1 4 0M15 11a2 2 0 1 1-4 0a2 2 0 1 1 4 0")
    t(46, Y + 194, "tidewater", 14, "#ddd", weight=500)
    t(19, Y + 232, "Waiting", 12, "#aaa", weight=600)
    path(20, Y + 244, "M5 13V4l10-2v9M5 13a2 2 0 1 1-4 0a2 2 0 1 1 4 0M15 11a2 2 0 1 1-4 0a2 2 0 1 1 4 0", "#aaa")
    t(46, Y + 258, "Harbour Demos", 14, "#bbb")
    badge(190, Y + 196, 2)
    # job heading and steps
    btn(236, Y + 90, 84, "‹  Queue", h=30)
    t(336, Y + 111, "Mara Lind  /  tidewater", 17, "#eee", weight=600)
    t(336, Y + 129, "12 songs · no release found", 12.5, "#bbb")
    btn(1017, Y + 90, 163, "Export Tracklist…")
    btn(236, Y + 140, 168, "1   Find album", "on", h=30)
    btn(411, Y + 140, 168, "2   Review & save", "step", h=30)
    x = 640
    for lab, w in ([] if active is None else (("Edit Hints…", 106), ("Other Releases…", 136), ("Edit Tags…", 104), ("Search MusicBrainz…", 162))):
        btn(x, Y + 140, w, lab, "on" if lab == active else "plain", h=30)
        x += w + 8
    badge(612, Y + 160, 3)
    # footer
    r(0, Y + H - 30, W, 30, "#232323", rx=0)
    r(0, Y + H - 31, W, 1, "#393939", rx=0)
    r(0, Y + H - 12, W, 12, "#232323", rx=10)
    r(236, Y + 184, 944, H - 230, "#262626", "#484848")


def footer(Y, left, right, n):
    t(16, Y + H - 10, left, 13, "#ccc")
    t(W - 16, Y + H - 10, right, 13, "#ccc", "end")
    badge(16 + len(left) * 6.6 + 12, Y + H - 10, n)


# ------------------------------------------------------------------------------------------------ the editor
SONGS = [  # tick, no., title, artist, artist override, disc, file, length, title state, no. state
    (True, "1", "Salt Road", "Mara Lind", False, "1", "01 salt road.flac", "3:42", "keep", "keep"),
    (True, "2", "Harbour Lights", "Mara Lind", False, "1", "02 harbour lights.flac", "4:05", "keep", "keep"),
    (True, "3", "The Long Shoal", "Mara Lind", False, "1", "track03.flac", "5:11", "focus", "changed"),
    (True, "4", "Kestrel", "Mara Lind & Oskar Vey", False, "1", "04 kestrel.flac", "3:28", "keep", "keep"),
    (True, "5", "Low Water", "Mara Lind", False, "1", "05 low water.flac", "4:47", "keep", "warn"),
    (True, "5", "Paper Boats", "Mara Lind", False, "1", "06 paper boats.flac", "3:56", "changed", "warn"),
    (True, "7", "Northern Shelf", "Mara Lind & Oskar Vey", False, "1", "07 northern shelf.flac", "4:20", "keep", "keep"),
    (True, "8", "Fogbound", "Oskar Vey", True, "1", "08 fogbound.flac", "6:02", "changed", "keep"),
    (True, "9", "", "Mara Lind", False, "1", "track09.flac", "2:58", "warn", "changed"),
]


def field(x, y, w, label, value, state="keep", note=None, drop=True):
    t(x, y + 12, label, 12.5, "#ccc", weight=600)
    box(x, y + 18, w, value, state, drop)
    if note:
        col = ACC if state == "changed" else WARN if state == "remove" else "#aaa"
        t(x, y + 64, note, 12, col)


def editor(Y):
    chrome(Y, "Edit Tags…")
    y = Y + 184
    t(256, y + 30, "Album details", 15, "#eee", weight=600)
    t(366, y + 30, "Applies to 12 of 12 songs: untick a song below to leave it out", 13, "#bbb")
    badge(754, y + 30, 4)
    # cover column
    cy = y + 56
    r(256, cy, 120, 120, "#3a4656", rx=6)
    o.append(f'<circle cx="316" cy="{cy+60}" r="30" fill="none" stroke="#8fa3bd" stroke-width="2"/>')
    o.append(f'<circle cx="316" cy="{cy+60}" r="6" fill="none" stroke="#8fa3bd" stroke-width="2"/>')
    t(256, cy + 138, "Front cover", 12.5, "#ccc", weight=600)
    t(256, cy + 155, "Keep · on 10 of 12", 12, "#bbb")
    t(256, cy + 171, "600 × 600 · JPEG", 12, "#bbb")
    for i, lab in enumerate(("Choose Picture…", "Search Cover…", "Remove")):
        btn(256, cy + 180 + 33 * i, 140, lab)
    badge(386, cy + 14, 9)
    # the fields
    gx, cw = 430, 236
    rows = [
        [("Album", "Tidewater Songs", "changed", "Sets 12 songs"),
         ("Album artist", "Varies", "varies", "Keeps each song’s value"),
         ("Track artist", "Varies", "varies", None)],
        [("Year", "2019", "keep", "Same on all 12"),
         ("Genre", "Folk", "remove", "Removes Genre from 12 songs"),
         None],
        [("Disc number", "1", "keep", None), ("Disc count", "1", "keep", None),
         ("Tracks on disc", "12", "changed", "Sets 12 songs")],
    ]
    for ri, row in enumerate(rows):
        for ci, f in enumerate(row):
            if f:
                field(gx + ci * (cw + 12), cy + (0, 84, 200)[ri], cw, *f)
    badge(gx + cw - 14, cy + 12, 5)
    badge(gx + 2 * cw - 2, cy + 12, 6)
    badge(gx + 2 * cw - 2, cy + 96, 7)
    badge(gx + cw - 14, cy + 212, 8)
    # Track artist's pick list, open
    mx, my, mw = gx + 2 * (cw + 12), cy + 50, cw
    items = [("Keep  (Varies)", "", "on"), ("Mara Lind", "9 songs", ""), ("Mara Lind & Oskar Vey", "2 songs", ""),
             ("Oskar Vey", "1 song", ""), None, ("Remove from 12 songs", "", "warn")]
    mh = 8 + sum(9 if i is None else 25 for i in items)
    r(mx + 3, my + 4, mw, mh, "#00000066", rx=7)
    r(mx, my, mw, mh, "#2f2f2f", "#555", rx=7)
    yy = my + 4
    for it in items:
        if it is None:
            r(mx + 8, yy + 4, mw - 16, 1, "#4a4a4a", rx=0)
            yy += 9
            continue
        lab, cnt, k = it
        if k == "on":
            r(mx + 4, yy, mw - 8, 25, "#2f5aa8", rx=4)
            path(mx + 11, yy + 8, "M0 4l3.5 3.5L10 1", "#fff", 1.8)
        t(mx + 30, yy + 17, lab, 13, WARN if k == "warn" else "#fff" if k == "on" else "#eee")
        if cnt:
            t(mx + mw - 12, yy + 17, cnt, 12.5, "#fff" if k == "on" else "#bbb", "end")
        yy += 25
    # the songs
    sy = cy + 300
    r(256, sy - 14, 904, 1, "#3e3e3e", rx=0)
    t(256, sy + 12, "Songs", 15, "#eee", weight=600)
    t(306, sy + 12, "12", 13, "#bbb")
    btn(836, sy - 6, 86, "Move Up")
    btn(930, sy - 6, 98, "Move Down")
    btn(1036, sy - 6, 124, "Number from…")
    badge(816, sy + 12, 11)
    hy = sy + 40
    cols = [(302, "No."), (352, "Title"), (616, "Artist"), (830, "Disc"), (884, "File"), (1150, "Length")]
    for x, lab in cols:
        t(x, hy, lab, 12.5, "#ccc", "end" if lab == "Length" else "start", 600)
    badge(1000, hy, 10)
    r(256, hy + 7, 904, 1, "#494949", rx=0)
    ry = hy + 12
    for tick, no, title, artist, own, disc, fname, ln, ts, ns in SONGS:
        if ts == "focus":
            r(254, ry, 908, 30, "#2c3442", rx=4)
        for dx in (0, 5):          # the drag handle
            for dy in (0, 5, 10):
                o.append(f'<circle cx="{260 + dx}" cy="{ry + 10 + dy}" r="1.4" fill="#9a9a9a"/>')
        checkbox(276, ry + 7, tick)
        box(302, ry + 2, 42, no, ns, drop=False, h=26)
        box(352, ry + 2, 254, title or "track09", ts, drop=False, h=26, placeholder=not title)
        box(616, ry + 2, 204, artist, "changed" if own else "inherited", drop=False, h=26)
        box(830, ry + 2, 44, disc, "inherited", drop=False, h=26)
        t(884, ry + 20, fname, 13, "#bbb")
        t(1150, ry + 20, ln, 13, "#ccc", "end")
        ry += 30
    r(1164, hy + 14, 4, 262, "#5a5a5a", rx=2)
    r(1164, hy + 14, 4, 196, "#8a8a8a", rx=2)
    # warnings
    wy = ry + 14
    path(256, wy - 12, "M7 1l7 13H0Z M7 6v4 M7 12v0.5", WARN, 1.5)
    t(278, wy, "Number 5 is used twice: Low Water and Paper Boats.  Track 9 has no title.", 13.5, WARN, weight=600)
    badge(820, wy, 12)
    # actions
    ay = Y + H - 84
    t(256, ay + 20, "Changes 3 fields on 12 songs and 4 song rows.", 13, "#ccc")
    btn(966, ay, 92, "Cancel", h=30)
    btn(1068, ay, 92, "Apply", "primary", h=30)
    badge(946, ay + 20, 13)
    footer(Y, "Draft kept · 12 songs waiting for review", "No files written", 14)


# ------------------------------------------------------------------------------------------------ the search
RESULTS = [  # artist, title, year, country, format, label, cat no., barcode, discs · tracks
    ("Mara Lind", "Tidewater Songs", "2019", "NO", "CD", "Fjordlyd", "FJ-112", "0701234567891", "1 · 12"),
    ("Mara Lind", "Tidewater Songs", "2019", "XE", "Digital", "Fjordlyd", "No number", "No barcode", "1 · 12"),
    ("Mara Lind", "Tidewater Songs", "2020", "DE", "2×12″ Vinyl", "Kaimauer", "KM-07", "4012345678906", "2 · 13"),
    ("Mara Lind", "Tidewater Songs", "2022", "JP", "CD", "Umihara", "UMH-2041", "4580123456785", "1 · 13"),
    ("Mara Lind", "Tidewater (Live)", "2021", "NO", "CD", "Fjordlyd", "FJ-131", "0701234567990", "1 · 9"),
    ("Mara Lind", "Tidewater Songs", "2024", "XW", "Digital", "Fjordlyd", "No number", "No barcode", "1 · 14"),
    ("Mara Lind Trio", "Tidewater Sessions", "2016", "SE", "CD", "Strand", "STR 4", "No barcode", "1 · 7"),
    ("Mara Lind", "Low Water / Kestrel", "2018", "NO", "7″ Vinyl", "Fjordlyd", "FJS-9", "No barcode", "1 · 2"),
    ("Marlin Day", "Tide Water", "2008", "US", "CD", "Lowtide", "LT-22", "0098765432112", "1 · 11"),
    ("Marlin Day", "Tide Water", "2009", "GB", "CD", "Lowtide", "LTUK-22", "5012345678900", "1 · 11"),
]
PAIRS = [  # no., release title, length, your song, its length, difference, state
    ("1", "Salt Road", "3:41", "01 salt road.flac", "3:42", "+1 s", ""),
    ("2", "Harbour Lights", "4:05", "02 harbour lights.flac", "4:05", "0 s", ""),
    ("3", "The Long Shoal", "4:57", "track03.flac", "5:11", "+14 s", "off"),
    ("4", "Kestrel", "3:28", "04 kestrel.flac", "3:28", "0 s", ""),
    ("5", "Low Water", "4:46", "05 low water.flac", "4:47", "+1 s", ""),
    ("6", "Paper Boats", "3:55", "06 paper boats.flac", "3:56", "+1 s", ""),
    ("7", "Northern Shelf", "4:20", "07 northern shelf.flac", "4:20", "0 s", ""),
    ("8", "Fogbound", "6:01", "08 fogbound.flac", "6:02", "+1 s", ""),
    ("9", "Driftwood", "3:20", "No song", "", "", "nosong"),
    ("", "No track", "", "track09.flac", "2:58", "", "notrack"),
    ("10", "Ebb", "2:44", "10 ebb.flac", "2:44", "0 s", ""),
    ("11", "Lantern Hill", "4:10", "11 lantern hill.flac", "4:10", "0 s", ""),
    ("12", "Tidewater", "4:33", "12 tidewater.flac", "4:34", "+1 s", ""),
]


def terms_line(y, label, n):
    """The submitted terms folded into one line, with a way to change them."""
    r(256, y, 904, 34, "#2e2e2e", rx=6)
    path(268, y + 10, "M6 1a5 5 0 1 1 0 10a5 5 0 1 1 0-10M10 9l4 4", "#bbb", 1.6)
    t(294, y + 22, label, 13.5, "#eee")
    btn(1040, y + 3, 112, "Edit Terms…")
    badge(1020, y + 22, n)


def search_a(Y):
    chrome(Y, "Search MusicBrainz…")
    y = Y + 184
    t(256, y + 30, "Search MusicBrainz", 15, "#eee", weight=600)
    t(410, y + 30, "Filled from the draft. Only what you submit is sent.", 13, "#bbb")
    fy = y + 44
    x = 256
    for lab, val, w, ph in (("Artist", "Mara Lind", 180, False), ("Album", "Tidewater Songs", 200, False),
                            ("Song title", "optional", 170, True), ("Barcode", "optional", 150, True)):
        t(x, fy + 12, lab, 12.5, "#ccc", weight=600)
        box(x, fy + 18, w, val, "keep", drop=False, placeholder=ph)
        x += w + 12
    btn(x, fy + 18, 96, "Search", "primary", h=30)
    ly = fy + 64
    t(256, ly + 20, "Or paste a MusicBrainz release link or ID", 13, "#ccc")
    box(530, ly + 2, 330, "https://musicbrainz.org/release/…", "keep", drop=False, placeholder=True)
    btn(870, ly + 2, 70, "Open", h=30)
    badge(960, ly + 22, 15)
    ry = ly + 52
    t(256, ry + 14, "23 releases · page 1 of 3 · double-click or Enter opens one", 13, "#bbb")
    r(990, ry - 4, 82, 26, "#2b2b2b", rx=6)
    t(1031, ry + 13, "‹ Previous", 13, "#a8a8a8", "middle", 500)
    btn(1080, ry - 4, 80, "Next ›", h=26)
    badge(664, ry + 14, 16)
    hy = ry + 44
    cols = [(262, "Artist"), (380, "Title"), (532, "Year"), (578, "Country"), (640, "Format"), (740, "Label"),
            (832, "Catalogue no."), (936, "Barcode"), (1150, "Discs · tracks")]
    for cx, lab in cols:
        t(cx, hy, lab, 12.5, "#ccc", "end" if cx == 1150 else "start", 600)
    r(256, hy + 7, 904, 1, "#494949", rx=0)
    yy = hy + 10
    for i, row in enumerate(RESULTS):
        if i == 0:
            r(256, yy, 904, 28, "#344966", rx=4)
        for (cx, _), v in zip(cols, row):
            dim = v.startswith("No ") and i
            t(cx, yy + 19, v, 13, "#fff" if i == 0 else "#aaa" if dim else "#ddd", "end" if cx == 1150 else "start")
        yy += 30
    ay = Y + H - 84
    btn(924, ay, 92, "Cancel", h=30)
    btn(1026, ay, 134, "Open Edition", "primary", h=30)
    badge(904, ay + 20, 19)
    footer(Y, "MusicBrainz answered · 23 releases", "No files written", 20)


def search_b(Y):
    chrome(Y, "Search MusicBrainz…")
    y = Y + 184
    terms_line(y + 16, "Mara Lind · Tidewater Songs · 23 releases", 21)
    t(256, y + 82, "Tidewater Songs", 15, "#eee", weight=600)
    t(256, y + 102, "Mara Lind · NO 2019 · CD · Fjordlyd FJ-112 · 0701234567891 · 1 disc · 12 tracks", 13, "#bbb")
    t(256, y + 120, "11 of 12 songs paired by number and length, in release order. Choose a song to pair it "
      "differently.", 12.5, "#bbb")
    badge(1020, y + 82, 17)
    th = y + 150
    pc = [(262, "#"), (290, "Release track"), (500, "Length"), (526, "Your song"), (764, "Length"), (850, "Difference")]
    for cx, lab in pc:
        t(cx, th, lab, 12.5, "#ccc", "end" if lab in ("Length", "Difference") else "start", 600)
    r(256, th + 7, 604, 1, "#494949", rx=0)
    py = th + 10
    for no, title, ln, song, sl, diff, st in PAIRS:
        if st in ("nosong", "notrack"):
            r(256, py, 604, 28, "#3a2f1e", rx=4)
        t(262, py + 18, no, 13, "#ccc")
        if st == "notrack":
            r(286, py + 2, 180, 24, "#171717", WARN, sw=1.4)
            t(296, py + 19, "No track", 13, "#aaa", italic=True)
            path(450, py + 11, "M0 0l4 4 4-4", "#bbb", 1.4)
        else:
            t(290, py + 18, title, 13, "#ddd")
        t(500, py + 18, ln, 13, "#ccc", "end")
        if st == "notrack":
            t(536, py + 19, song, 13, "#eee")
        else:
            r(526, py + 2, 190, 24, "#171717", WARN if st == "nosong" else "#5a5a5a", sw=1.4 if st else 1)
            t(536, py + 19, song, 13, "#aaa" if song == "No song" else "#eee", italic=song == "No song")
            path(700, py + 11, "M0 0l4 4 4-4", "#bbb", 1.4)
        t(764, py + 18, sl, 13, "#ccc", "end")
        t(850, py + 18, diff, 13, WARN if st else "#ddd", "end", 600 if st else 400)
        py += 29
    ix = 900
    t(ix, th, "Import", 14, "#eee", weight=600)
    badge(ix + 56, th, 18)
    imports = [("Album", True), ("Album artist", True), ("Track artist", True), ("Year", True),
               ("Disc number and count", True), ("Track titles", True), ("Track numbers", True), ("Genre", False),
               ("Front cover", False)]
    iy = th + 30
    for lab, on in imports:
        checkbox(ix, iy - 12, on)
        t(ix + 26, iy, lab, 13, "#eee")
        iy += 27
    t(ix + 26, iy - 8, "Choose one with Search Cover…", 12, "#aaa")
    iy += 22
    t(ix, iy, "Replaces 3 titles you typed", 13, WARN, weight=600)
    t(1160, iy, "Show", 13, ACC, "end", 600)
    ay = Y + H - 84
    btn(966, ay, 92, "Cancel", h=30)
    btn(1068, ay, 92, "Apply", "primary", h=30)
    badge(946, ay + 20, 19)
    footer(Y, "Tracklist loaded · 12 tracks", "No files written", 20)


COVERS = [  # edition, source, size, state
    ("Current cover", "on 10 of 12 songs", "600 × 600 · JPEG", "current"),
    ("NO 2019 · CD", "Cover Art Archive", "1200 × 1200", "chosen"),
    ("DE 2020 · 2×12″ Vinyl", "Cover Art Archive", "3000 × 3000", ""),
    ("JP 2022 · CD", "Cover Art Archive", "Size not given", ""),
    ("XE 2019 · Digital", "Cover Art Archive", "No front cover", "none"),
    ("NO 2021 · CD (Live)", "Cover Art Archive", "Download failed", "failed"),
]


def cover_search(Y):
    chrome(Y, "Edit Tags…")
    y = Y + 184
    t(256, y + 30, "Search Cover", 15, "#eee", weight=600)
    t(366, y + 30, "Front covers of the editions that match. The one you use goes on 12 songs.", 13, "#bbb")
    terms_line(y + 46, "Mara Lind · Tidewater Songs · 5 editions, 4 with a front cover", 21)
    gy = y + 104
    cw, ch, gap = 286, 262, 23
    for i, (ed, src, size, st) in enumerate(COVERS):
        cx = 256 + (i % 3) * (cw + gap)
        cy_ = gy + (i // 3) * (ch + 16)
        chosen = st == "chosen"
        r(cx, cy_, cw, ch, "#2c3442" if chosen else "#2b2b2b", ACC if chosen else WARN if st == "failed" else "#444",
          rx=8, sw=2 if chosen or st == "failed" else 1)
        tx, ty = cx + 14, cy_ + 14
        if st in ("none", "failed"):
            o.append(f'<rect x="{tx}" y="{ty}" width="160" height="160" rx="6" fill="none" stroke="#666" '
                     f'stroke-dasharray="5 4"/>')
            t(tx + 80, ty + 86, "No picture" if st == "none" else "Not loaded", 13, "#aaa", "middle", italic=True)
        else:
            r(tx, ty, 160, 160, ["#3a4656", "#47506a", "#4a3f55", "#3f5249"][i % 4], rx=6)
            o.append(f'<circle cx="{tx+80}" cy="{ty+80}" r="40" fill="none" stroke="#9fb0c8" stroke-width="2"/>')
            o.append(f'<circle cx="{tx+80}" cy="{ty+80}" r="8" fill="none" stroke="#9fb0c8" stroke-width="2"/>')
        # radio
        off = st == "none"           # nothing to pick: the radio is disabled
        o.append(f'<circle cx="{cx + cw - 22}" cy="{cy_ + 24}" r="8" fill="{"#333" if off else "none"}" '
                 f'stroke="{ACC if chosen else "#555" if off else "#999"}" stroke-width="1.8"/>')
        if chosen:
            o.append(f'<circle cx="{cx + cw - 22}" cy="{cy_ + 24}" r="4" fill="{ACC}"/>')
        t(tx, ty + 186, ed, 13.5, "#eee", weight=600)
        t(tx, ty + 204, src, 12.5, "#bbb")
        t(tx, ty + 222, size, 12.5, WARN if st in ("none", "failed") else "#bbb", weight=600 if st else 400)
        if st == "failed":
            btn(cx + cw - 108, ty + 206, 94, "Try Again", h=26)
    badge(256 + cw - 60, gy + 30, 22)
    badge(256 + 2 * (cw + gap) + cw - 60, gy + ch + 46, 24)
    badge(256 + (cw + gap) + cw - 60, gy + ch + 46, 24)
    fy = gy + 2 * (ch + 16) + 8
    t(256, fy + 20, "Embed at", 13, "#ccc")
    box(320, fy + 2, 120, "500 px", "keep")
    t(452, fy + 20, "1200 × 1200 is scaled to 500 × 500 · JPEG", 13, "#bbb")
    badge(760, fy + 20, 23)
    ay = Y + H - 84
    btn(944, ay, 92, "Cancel", h=30)
    btn(1046, ay, 114, "Use Cover", "primary", h=30)
    badge(924, ay + 20, 25)
    footer(Y, "Thumbnails · 4 of 5 loaded, 1 failed", "No files written", 20)


IMPORTS = [  # file, type, artist from the name, length
    ("01 salt road.flac", "Track", "1 · salt road", "3:42"), ("02 harbour lights.flac", "Track", "2 · harbour lights", "4:05"),
    ("track03.flac", "Track", "No tags", "5:11"), ("04 kestrel.flac", "Track", "4 · kestrel", "3:28"),
    ("05 low water.flac", "Track", "5 · low water", "4:47"), ("06 paper boats.flac", "Track", "6 · paper boats", "3:56"),
    ("07 northern shelf.flac", "Track", "7 · northern shelf", "4:20"), ("08 fogbound.flac", "Track", "8 · fogbound", "6:02"),
    ("track09.flac", "Track", "No tags", "2:58"), ("10 ebb.flac", "Track", "10 · ebb", "2:44"),
    ("11 lantern hill.flac", "Track", "11 · lantern hill", "4:10"), ("12 tidewater.flac", "Track", "12 · tidewater", "4:34"),
    ("Night Ferry live.flac", "Long file", "No tags", "48:12"),
]


def import_view(Y):
    chrome(Y, None)
    # Import has no job open: cover the job heading and steps, then draw Import's own heading
    r(217, Y + 77, W - 217, 105, "#1e1e1e", rx=0)
    r(9, Y + 173, 197, 32, "#1b1b1b", rx=6)
    path(20, Y + 180, "M5 13V4l10-2v9M5 13a2 2 0 1 1-4 0a2 2 0 1 1 4 0M15 11a2 2 0 1 1-4 0a2 2 0 1 1 4 0", "#aaa")
    t(46, Y + 194, "North Coast", 14, "#bbb")
    t(236, Y + 116, "Files to process", 18, "#eee", weight=600)
    btn(1080, Y + 98, 100, "+ Add ▾")
    y = Y + 184
    hy = y + 32
    cols = [(282, "File"), (600, "Type"), (720, "Tags from the name"), (1150, "Length")]
    checkbox(260, hy - 12, "some")
    for cx, lab in cols:
        t(cx, hy, lab, 12.5, "#ccc", "end" if lab == "Length" else "start", 600)
    badge(1000, hy, 26)
    r(256, hy + 8, 904, 1, "#494949", rx=0)
    ry = hy + 12
    for i, (f, kind, tags, ln) in enumerate(IMPORTS):
        on = i < 12
        if on:
            r(256, ry, 904, 28, "#26303c", rx=4)
        checkbox(260, ry + 6, on)
        t(282, ry + 19, f, 13.5, "#eee")
        t(600, ry + 19, kind, 13, "#ccc")
        t(720, ry + 19, tags, 13, "#aaa" if tags == "No tags" else "#ddd", italic=tags == "No tags")
        t(1150, ry + 19, ln, 13, "#ccc", "end")
        ry += 30
    # what to do with the checked songs
    by = ry + 16
    r(256, by, 904, 52, "#2c3442", "#4a5a74", rx=8)
    t(274, by + 31, "12 checked songs, kept together as one album:", 13.5, "#eee", weight=600)
    btn(714, by + 12, 104, "Edit Tags…")
    btn(826, by + 12, 162, "Search MusicBrainz…")
    btn(996, by + 12, 150, "Clear Selection")
    badge(682, by + 31, 27)
    ay = Y + H - 84
    t(256, ay + 20, "13 files · 1 h 38 min", 13, "#ccc")
    btn(912, ay, 116, "Clear All", h=30)
    btn(1036, ay, 124, "Start", "primary", h=30)
    badge(892, ay + 20, 28)
    footer(Y, "Read 13 files", "No files written", 20)


def main():
    views = [("Import: the checked songs tagged by hand, or Start for automatic grouping", import_view),
             ("Edit Tags…: shared album fields over the songs, Track artist’s choices open", editor),
             ("Search MusicBrainz…, view A: terms and a page of results", search_a),
             ("Search MusicBrainz…, view B: the chosen edition, terms folded", search_b),
             ("Search Cover… from Edit Tags…: one chosen, one with no front cover, one failed", cover_search)]
    PW_, PH_ = 2 * W + GAP + 60, 3 * (H + GAP) + 20
    head = (f'<svg xmlns="http://www.w3.org/2000/svg" width="{PW_}" height="{PH_}">'
            '<style>text{font-family:-apple-system,BlinkMacSystemFont,system-ui,sans-serif;'
            'font-variant-numeric:tabular-nums}</style>'
            f'<rect x="0" y="0" width="{PW_}" height="{PH_}" fill="#141414"/>')
    for i, (cap, fn) in enumerate(views):
        gx, gy = 30 + (i % 2) * (W + GAP), 50 + (i // 2) * (H + GAP)
        o.append(f'<g transform="translate({gx} {gy})">')
        t(0, -16, cap, 15, "#ccc", weight=500)
        fn(0)
        o.append("</g>")
    with open(os.path.join(HERE, "desktop.svg"), "w") as f:
        f.write(head + "\n".join(o) + "</svg>")


if __name__ == "__main__":
    main()
