#!/usr/bin/env python3
"""Rough desktop mockup of the optional LRCLIB lyrics lookup in Herb's Remixer (E145): Settings ▸ Network and
cache with the new check box, the Tags step (Review & save) with a Lyrics column, and the chooser dialog.
Mac colours of desktop/src/theme.rs, light and dark, in the style of design/manual-timing/end-time-options.py.
Amber numbers are the rows of references.md. Arrangement and proportions only.
The tracks are Abbey Road's; which track gets which lyrics state, the LRCLIB answers and the words in the
previews are made up (real lyrics are under copyright).
Usage: python3 desktop.py   (writes desktop.svg and desktop-dark.svg beside it; render as layout.md says)
"""
import os
from xml.sax.saxutils import escape

HERE = os.path.dirname(os.path.abspath(__file__))
W, H = 980, 760
GAP = 70

# design/manual-timing/end-time-options.py's palettes, plus theme.rs's warn, selected, stripe and sheet colours
DARK = dict(name="dark", page="#141414", cap="#ccc", bg="#1e1e1e", title="#303030", title_ink="#ddd", bar="#262626",
            btn="#383838", btn_ink="#eee", step="#323232", on="#344964", field="#303030", field_line=None,
            ink="#eee", ink2="#ccc", muted="#9a9a9a", line="#393939", ring="#419cff", link="#419cff",
            primary="#0059d1", badge="#edbc83", check_off="#8a8a8a", stripe="#292929", sheet="#2a2a2a",
            warn="#ffbe61", scrim="#00000099", cover="#3a4656", cover_ink="#8fa3bd")
LIGHT = dict(name="light", page="#e9e9e9", cap="#444", bg="#ffffff", title="#e3e3e3", title_ink="#262626",
             bar="#f9f9f9", btn="#ececec", btn_ink="#262626", step="#ececec", on="#d6e6fb", field="#ffffff",
             field_line="#d0d0d0", ink="#262626", ink2="#4a4a4a", muted="#6e6e6e", line="#e6e6e6", ring="#0068da",
             link="#0068da", primary="#0064e1", badge="#a8600a", check_off="#8a8a8a", stripe="#f4f5f5",
             sheet="#f6f6f6", warn="#864500", scrim="#00000055", cover="#dfe7f1", cover_ink="#6d84a3")


def tw(s, size):
    """Rough width of a text in px."""
    w = 0.0
    for ch in s:
        w += 3.6 if ch in "iljtfr.,()'|1I:! ·" else 10.2 if ch in "mwMW" else 8.4 if ch.isupper() else 6.9
    return w * size / 13


class Pic:
    def __init__(self, c):
        self.c, self.o = c, []

    def r(self, x, y, w, h, fill, stroke=None, rx=5, sw=1):
        s = f' stroke="{stroke}" stroke-width="{sw}"' if stroke else ""
        self.o.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" fill="{fill}"{s}/>')

    def t(self, x, y, s, size=13.5, col=None, anchor="start", weight=400, italic=False):
        i = ' font-style="italic"' if italic else ""
        self.o.append(f'<text x="{x}" y="{y}" font-size="{size}" font-weight="{weight}" fill="{col or self.c["ink"]}" '
                      f'text-anchor="{anchor}"{i}>{escape(s)}</text>')

    def path(self, tx, ty, d, col=None, sw=1.6):
        self.o.append(f'<path transform="translate({tx} {ty})" d="{d}" stroke="{col or self.c["btn_ink"]}" '
                      f'stroke-width="{sw}" stroke-linecap="round" stroke-linejoin="round" fill="none"/>')

    def circ(self, cx, cy, r, fill="none", stroke=None, sw=1.6):
        s = f' stroke="{stroke}" stroke-width="{sw}"' if stroke else ""
        self.o.append(f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="{fill}"{s}/>')

    def badge(self, x, y, n):
        self.t(x, y, str(n), 12, self.c["badge"], weight=600)

    def btn(self, x, y, w, label, kind="plain", h=28, ink=None, size=13):
        c = self.c
        fill = {"plain": c["btn"], "on": c["on"], "step": c["step"], "primary": c["primary"]}[kind]
        self.r(x, y, w, h, fill, rx=6)
        col = ink or ("#fff" if kind == "primary" else c["btn_ink"])
        self.t(x + w / 2, y + h / 2 + 4.5, label, size, col, "middle", 500)

    def check(self, x, y, on):
        c = self.c
        if on:
            self.r(x, y, 16, 16, c["primary"], rx=4)
            self.path(x + 3, y + 4, "M0 4l3.5 3.5L10 1", "#fff", 1.8)
        else:
            self.r(x, y, 16, 16, c["field"], c["check_off"], rx=4)

    def radio(self, cx, cy, on):
        c = self.c
        if on:
            self.circ(cx, cy, 8, c["primary"])
            self.circ(cx, cy, 3, "#fff")
        else:
            self.circ(cx, cy, 7.5, c["field"], c["check_off"], 1.4)

    def spinner(self, cx, cy):
        c = self.c
        self.circ(cx, cy, 6, "none", c["line"], 2)
        self.o.append(f'<path d="M{cx} {cy - 6} A6 6 0 0 1 {cx + 6} {cy}" stroke="{c["muted"]}" stroke-width="2" '
                      f'fill="none" stroke-linecap="round"/>')


def chrome(p, job=True):
    """Title bar, toolbar (Add Files…, Add Folder…, Keep on Top, Main Menu) and, in a job, Queue, heading, steps."""
    c = p.c
    p.r(0, 0, W, H, c["bg"], rx=10)
    p.r(0, 0, W, 30, c["title"], rx=10)
    p.r(0, 20, W, 10, c["title"], rx=0)
    for i, col in enumerate(("#ff6059", "#ffbd44", "#28ca41")):
        p.circ(16 + 20 * i, 15, 6, col)
    p.t(W / 2, 20, "Herb’s Remixer", 13, c["title_ink"], "middle", 600)
    p.r(0, 30, W, 46, c["bar"], rx=0)
    p.r(0, 75, W, 1, c["line"], rx=0)
    p.r(12, 39, 111, 28, c["btn"], rx=7)
    p.t(44, 58, "Add Files…", 13, c["btn_ink"], weight=500)
    p.path(23, 46, "M7 1v12 M1 7h12")
    p.r(130, 39, 124, 28, c["btn"], rx=7)
    p.t(164, 58, "Add Folder…", 13, c["btn_ink"], weight=500)
    p.path(141, 46, "M0 2h6l2 2h8v9H0Z")
    p.r(W - 86, 39, 34, 28, c["btn"], rx=7)
    p.path(W - 77, 45, "M6 2h8M7 3v5l-3 3h12l-3-3V3M10 11v5")
    p.r(W - 46, 39, 34, 28, c["btn"], rx=7)
    p.path(W - 37, 45, "M1 3h14M1 8h14M1 13h14")
    if job:
        p.btn(20, 90, 84, "‹  Queue", h=30)
        p.t(122, 111, "The Beatles   /   Abbey Road", 17, c["ink"], weight=600)
        p.t(W - 20, 111, "9 single tracks · tagged as copies", 13, c["muted"], "end")
        p.btn(20, 136, 168, "1   Find album", "step", h=30)
        p.btn(195, 136, 168, "2   Review & save", "on", h=30)


# ------------------------------------------------------------------------------------------------ Settings
def settings(p):
    c = p.c
    chrome(p, job=False)
    p.t(20, 118, "Settings", 19, c["ink"], weight=600)
    for i, lab in enumerate(("Files", "Audio", "Matching", "Network and cache")):
        y = 140 + 40 * i
        if i == 3:
            p.r(20, y, 165, 36, c["on"], rx=6)
        p.t(34, y + 23, lab, 13.5, c["ink"], weight=600 if i == 3 else 400)
    p.r(200, 140, 1, H - 210, c["line"], rx=0)
    x = 222
    y = 150
    p.t(x, y + 12, "Personal AcoustID API key (optional)", 13.5, c["ink"])
    p.r(x, y + 22, 440, 28, c["field"], c["field_line"] or c["line"], rx=5)
    p.t(x, y + 68, "Stored in this app’s settings.", 11, c["muted"])
    y += 88
    p.check(x, y, False)
    p.t(x + 26, y + 13, "Look up music only on Wi-Fi", 13.5, c["ink"])
    y += 34
    # the new check box, right under the other lookup option [1]
    p.check(x, y, False)
    p.t(x + 26, y + 13, "Look up lyrics on LRCLIB", 13.5, c["ink"])
    p.badge(x + 214, y + 13, 1)
    p.t(x + 26, y + 34, "Sends each track’s title, artist, album and length to lrclib.net, never the audio.", 11,
        c["muted"])
    p.t(x + 26, y + 49, "Lyrics a file already has are kept. Off until you turn it on.", 11, c["muted"])
    p.badge(x + 470, y + 34, 2)
    y += 70
    p.r(x, y, 700, 1, c["line"], rx=0)
    p.t(x, y + 28, "Lookup cache   0.21 MB", 13.5, c["ink"])
    p.btn(x, y + 40, 104, "Clear cache…")
    # the form's own foot
    p.r(0, H - 58, W, 1, c["line"], rx=0)
    p.btn(W - 296, H - 44, 100, "Cancel", h=30)
    p.btn(W - 186, H - 44, 166, "Save and Close", "primary", h=30)
    p.r(0, H - 12, W, 12, c["bg"], rx=10)


# ------------------------------------------------------------------------------------------------ Tags
TRACKS = [  # no., title, length, file, lyrics state, label
    ("1", "Come Together", "4:20", "01 Come Together.mp3", "kept", "Keeps its own lyrics"),
    ("2", "Something", "3:03", "02 Something.mp3", "found", "Lyrics found"),
    ("3", "Maxwell’s Silver Hammer", "3:27", "03 Maxwell’s Silver Hammer.mp3", "chosen", "Lyrics chosen"),
    ("7", "Here Comes the Sun", "3:05", "07 Here Comes the Sun.mp3", "choose", "Choose lyrics (2 songs)"),
    ("8", "Because", "2:45", "08 Because.mp3", "nolyrics", "No lyrics (your choice)"),
    ("10", "Sun King", "2:26", "10 Sun King.mp3", "looking", "Looking up lyrics…"),
    ("11", "Mean Mr. Mustard", "1:06", "11 Mean Mr. Mustard.mp3", "unreached", "LRCLIB not reached"),
    ("15", "Her Majesty", "0:23", "15 Her Majesty.mp3", "notfound", "No lyrics on LRCLIB"),
    ("16", "The End", "2:20", "16 The End.mp3", "instrumental", "Instrumental"),
]
COLS = [(34, "Track"), (318, "Length"), (392, "Output file"), (650, "Status"), (744, "Lyrics")]


def cloud_off(p, x, y, col):
    """A cloud struck through, 14 px: a stand-in for the system's "not reachable" symbol."""
    p.path(x, y, "M4 11h7.5a2.8 2.8 0 0 0 .3-5.6A4 4 0 0 0 4.3 4.6 3.2 3.2 0 0 0 4 11Z", col, 1.3)
    p.path(x, y, "M1 1l13 12", col, 1.4)


def lyrics_cell(p, x, y, kind, label, sel=False):
    """Plain words for a settled state; a small button for the three that open the chooser [4, 5]. On the selected
    row the grey is the secondary ink: the muted grey measures 4.0:1 (light) and 3.3:1 (dark) on its fill."""
    c = p.c
    grey = c["ink2"] if sel else c["muted"]
    if kind in ("choose", "chosen", "nolyrics"):
        w = tw(label, 13) * 1.12 + 34
        warn = kind == "choose"
        p.btn(x - 6, y - 17, w, "", h=24)
        p.t(x + 4, y, label, 13, c["warn"] if warn else c["btn_ink"], weight=600 if warn else 500)
        p.path(x + w - 22, y - 9, "M0 0l3.5 3.5L0 7", c["warn"] if warn else c["btn_ink"], 1.5)
        return
    if kind == "looking":
        p.spinner(x + 6, y - 5)
        p.t(x + 20, y, label, 13, grey)
        return
    if kind == "unreached":   # static, grey, not a button: the core waits and tries again by itself [12]
        cloud_off(p, x, y - 11, grey)
        p.t(x + 20, y, label, 13, grey)
        return
    p.t(x, y, label, 13, c["ink"] if kind == "found" else grey)


CHANGES = {  # the selected track's Title, Album and Lyrics rows: (change, new, style)
    "7": ("Waits", "Nothing until you choose (2 songs)", "warn"),
    "11": ("Waits", "Not reached yet, tries again", "muted"),
}


def tags(p, badges=True, sel="7", hover=False):
    c = p.c
    chrome(p)
    y = 184
    p.r(20, y, W - 40, 30, c["stripe"], rx=0)
    for x, lab in COLS:
        p.t(x, y + 20, lab, 13, c["ink2"], weight=600)
    if badges:
        p.badge(796, y + 20, 3)
    y += 30
    for i, (n, title, ln, fn, kind, label) in enumerate(TRACKS):
        if n == sel:
            p.r(20, y, W - 40, 32, c["on"], rx=0)
            sel_title, sel_y = title, y
        p.r(20, y + 31, W - 40, 1, c["line"], rx=0)
        p.t(34, y + 21, f"{n}   {title}", 13.5, c["ink"], weight=600 if n == sel else 400)
        p.t(318, y + 21, ln, 13.5, c["ink"])
        p.t(392, y + 21, fn, 13.5, c["ink"])
        p.t(650, y + 21, "Matched", 13.5, c["ink"])
        lyrics_cell(p, 744, y + 21, kind, label, n == sel)
        y += 32
    if badges:
        p.badge(944, 214 + 21, 4)
        p.badge(944, 214 + 32 * 3 + 21, 5)
        p.badge(944, 214 + 32 * 5 + 21, 4)
        p.badge(944, 214 + 32 * 6 + 21, 12)
    # the selected track's changes
    y += 22
    p.t(20, y + 4, f"Changes to track {sel}", 14, c["ink"], weight=600)
    p.btn(170, y - 14, 128, "Match to Track ▾", h=26)
    y += 20
    p.r(20, y, 800, 28, c["stripe"], rx=0)
    for x, lab in ((34, "Tag"), (210, "Change"), (330, "Original"), (570, "New")):
        p.t(x, y + 19, lab, 13, c["ink2"], weight=600)
    y += 28
    ch, new, st = CHANGES[sel]
    rows = [("Lyrics", ch, "—", new, st),
            ("Title", "Change", sel_title.lower(), sel_title, None),
            ("Album", "Add", "—", "Abbey Road", None)]
    for tag, ch, old, new, st in rows:
        col = c[st] if st else c["ink"]
        bold = 600 if st == "warn" else 400   # a wait for the user is amber and bold; an outage is grey, like a settled line
        p.r(20, y + 29, 800, 1, c["line"], rx=0)
        p.t(34, y + 20, tag, 13.5, c["ink"], weight=600 if st else 400)
        p.t(210, y + 20, ch, 13.5, col, weight=bold)
        p.t(330, y + 20, old, 13.5, c["ink"])
        p.t(570, y + 20, new, 13.5, col, weight=bold)
        if badges and tag == "Lyrics":
            p.badge(830, y + 20, 6 if sel == "7" else 12)
        y += 30
    # the cover, at the right of the changes, as today
    cx, cy = 852, y - 104
    p.r(cx, cy, 96, 96, c["cover"], rx=4)
    p.circ(cx + 48, cy + 48, 26, "none", c["cover_ink"], 2)
    p.circ(cx + 48, cy + 48, 5, "none", c["cover_ink"], 2)
    # the foot: one line counting the unsettled tracks beside Back and Write Tags (its hover text says they are written
    # without new lyrics)
    p.r(0, H - 58, W, 1, c["line"], rx=0)
    count = "1 waits for lyrics · 2 still looking up"
    p.t(W - 276 - tw(count, 13), H - 24, count, 13, c["ink2"])
    if badges:
        p.badge(W - 300 - tw(count, 13), H - 28, 7)
    p.btn(W - 260, H - 44, 90, "‹ Back", h=30)
    p.btn(W - 160, H - 44, 140, "Write Tags", "primary", h=30)
    p.r(0, H - 12, W, 12, c["bg"], rx=10)
    if hover:   # the hover text of the not-reached cell, under the pointer [12]
        hy = sel_y + 30
        p.path(906, sel_y + 12, "M0 0v13l3.5-3.2 2.4 5 2-1-2.4-4.8H10Z", c["ink"], 1.2)
        tip = ("lrclib.net didn’t answer. Remixer tries again by itself;",
               "Write Tags writes this track without new lyrics.")
        tw_ = max(tw(t, 12) for t in tip) * 1.15 + 24
        p.r(W - 20 - tw_, hy, tw_, 46, c["sheet"], c["line"], rx=5)
        for i, t in enumerate(tip):
            p.t(W - 20 - tw_ + 12, hy + 19 + 17 * i, t, 12, c["ink"])


# ------------------------------------------------------------------------------------------------ chooser
SONGS = [  # title, artist · album, length, against the track, made-up first two lines, chosen
    ("Here Comes the Sun", "The Beatles · Abbey Road", "3:05", "Same length as your track", None,
     ("Morning light across the yard,", "the coldest days are through"), True),
    ("Here Comes the Sun", "The Beatles · Anthology 3", "3:19", "14 s longer than your track", "warn",
     ("Morning light across the yard,", "the coldest days are through (take 9)"), False),
]


def chooser(p):
    c = p.c
    tags(p, badges=False)
    p.r(0, 0, W, H, c["scrim"], rx=10)
    dw = 600
    dx, dy = (W - dw) / 2, 70
    dh = 36 + 62 + 2 * 120 + 52 + 22 + 30 + 22
    p.r(dx, dy, dw, dh, c["sheet"], c["line"], rx=12)
    x = dx + 24
    y = dy + 36
    p.t(x, y, "Choose lyrics for 7 Here Comes the Sun", 16, c["ink"], weight=600)
    p.t(x, y + 24, "Your track: 3:05 · The Beatles · Abbey Road", 13.5, c["ink"])
    p.badge(x + 330, y + 24, 8)
    p.t(x, y + 44, "2 songs on LRCLIB, best first. Nothing is written until you choose.", 12, c["muted"])
    y += 62
    for title, sub, ln, diff, st, words, on in SONGS:
        h = 112
        p.r(x - 8, y, dw - 32, h, c["on"] if on else c["bg"], c["ring"] if on else c["line"], rx=8,
            sw=1.6 if on else 1)
        p.radio(x + 12, y + 22, on)
        p.t(x + 32, y + 27, title, 14, c["ink"], weight=600)
        p.t(dx + dw - 36, y + 27, ln, 14, c["warn"] if st else c["ink"], "end", 600)
        p.t(x + 32, y + 46, sub, 13, c["ink2"])
        p.t(dx + dw - 36, y + 46, diff, 12, c["warn"] if st else c["ink2"], "end", 600 if st else 400)  # muted fell under 4.5:1 on the selected fill
        p.r(x + 32, y + 60, 2, 38, c["line"] if not on else c["ring"], rx=1)
        p.t(x + 44, y + 74, words[0], 13, c["ink2"], italic=True)
        p.t(x + 44, y + 92, words[1], 13, c["ink2"], italic=True)
        y += h + 8
    p.badge(dx + dw - 13, dy + 160, 9)
    p.r(x - 8, y, dw - 32, 52, c["bg"], c["line"], rx=8)
    p.radio(x + 12, y + 20, False)
    p.t(x + 32, y + 25, "No lyrics", 14, c["ink"], weight=600)
    p.t(x + 32, y + 43, "Write this track without lyrics.", 12, c["muted"])
    p.badge(dx + dw - 13, y + 30, 10)
    y += 52 + 22
    p.btn(dx + dw - 224, y, 96, "Cancel", h=30)
    p.btn(dx + dw - 120, y, 96, "Use", "primary", h=30)
    p.badge(dx + dw - 252, y + 20, 11)


def unreached(p):
    tags(p, sel="11", hover=True)


def main():
    views = [("Settings ▸ Network and cache: Look up lyrics on LRCLIB, off by default", settings),
             ("Review & save with lookup on: a Lyrics column, track 7 selected and waiting for a choice", tags),
             ("Choose lyrics (2 songs) on track 7: LRCLIB’s songs, best first, then No lyrics", chooser),
             ("LRCLIB not reached: track 11 selected, the pointer on its Lyrics cell", unreached)]
    for c in (LIGHT, DARK):
        PW_, PH_ = 2 * W + GAP + 60, 2 * (H + GAP) + 20
        o = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{PW_}" height="{PH_}">',
             '<style>text{font-family:-apple-system,BlinkMacSystemFont,system-ui,sans-serif;'
             'font-variant-numeric:tabular-nums}</style>',
             f'<rect x="0" y="0" width="{PW_}" height="{PH_}" fill="{c["page"]}"/>']
        for i, (cap, fn) in enumerate(views):
            gx, gy = 30 + (i % 2) * (W + GAP), 50 + (i // 2) * (H + GAP)
            p = Pic(c)
            p.t(0, -16, cap, 15, c["cap"], weight=500)
            fn(p)
            o.append(f'<g transform="translate({gx} {gy})">' + "\n".join(p.o) + "</g>")
        name = "desktop.svg" if c is LIGHT else "desktop-dark.svg"
        with open(os.path.join(HERE, name), "w") as f:
            f.write("\n".join(o) + "</svg>\n")


if __name__ == "__main__":
    main()
