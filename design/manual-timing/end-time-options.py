#!/usr/bin/env python3
"""Rough drafts of the end-time options for desktop Manual timing in Herb's Remixer, on the approved manual.svg.

Start times are the norm: each row has Track, Start and Length, and a track ends where the next one starts.
Option A: an End time check box on each row; ticking it shows that row's End field.
Option B: one Set end times check box by the count; on, every row gets an End field.
Each picture is drawn light and dark (Mac colours of desktop/src/theme.rs; dark as manual.svg), full size
(980 x 650, as manual.svg) and compact (760 x 520). Amber numbers are the rows of references.md.
Arrangement and proportions only. Fictional music only.
Usage: python3 end-time-options.py [--png]   (writes the SVGs beside it; --png renders each at 1x with headless Edge)
"""
import os
import subprocess
import sys
import tempfile
from xml.sax.saxutils import escape

HERE = os.path.dirname(os.path.abspath(__file__))
EDGE = "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge"

DARK = dict(bg="#1e1e1e", title="#303030", title_ink="#ddd", bar="#262626", btn="#383838", btn_ink="#eee",
            step="#323232", on="#344966", panel="#262626", frame="#484848", field="#303030", field_line=None,
            ink="#eee", ink2="#ccc", muted="#9a9a9a", line="#494949", ring="#419cff", link="#419cff",
            primary="#145cae", badge="#edbc83", check_off="#8a8a8a", scroll="#5a5a5a", gap="#2c2c2c")
LIGHT = dict(bg="#ffffff", title="#e3e3e3", title_ink="#262626", bar="#f9f9f9", btn="#ececec", btn_ink="#262626",
             step="#ececec", on="#d6e6fb", panel="#ffffff", frame="#dcdcdc", field="#ffffff", field_line="#e6e6e6",
             ink="#262626", ink2="#4a4a4a", muted="#6e6e6e", line="#e6e6e6", ring="#0068da", link="#0068da",
             primary="#0064e1", badge="#a8600a", check_off="#8a8a8a", scroll="#c4c4c4", gap="#f4f5f5")

REC = "00:28:46.500"
# Track 4's start was just typed (00:15:10.000), so Track 3's end and length followed it.
# Track 2 has an end set before Track 3's start: a 4.5 s gap.
TRACKS = [  # title, start, end (next start or recording end), length, length follows a typed start
    ("Arrival", "00:00:00.000", "00:05:24.000", "05:24.000", False),
    ("Night Ferry", "00:05:24.000", "00:09:46.500", "04:22.500", False),
    ("Breakwater", "00:09:46.500", "00:15:10.000", "05:23.500", True),
    ("Low Tide", "00:15:10.000", "00:21:10.000", "06:00.000", False),
    ("First Light", "00:21:10.000", REC, "07:36.500", False),
]
SET_END = {1: ("00:09:42.000", "04:18.000")}  # row index: typed end, new length
GAP = "00:04.500"


class Pic:
    def __init__(self, w, h, c):
        self.w, self.h, self.c, self.o = w, h, c, []

    def r(self, x, y, w, h, fill, stroke=None, rx=5, sw=1):
        s = f' stroke="{stroke}" stroke-width="{sw}"' if stroke else ""
        self.o.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" fill="{fill}"{s}/>')

    def t(self, x, y, s, size=14, col=None, anchor="start", weight=400, italic=False):
        i = ' font-style="italic"' if italic else ""
        self.o.append(f'<text x="{x}" y="{y}" font-size="{size}" font-weight="{weight}" fill="{col or self.c["ink"]}" '
                      f'text-anchor="{anchor}"{i}>{escape(s)}</text>')

    def path(self, tx, ty, d, col=None, sw=1.6):
        self.o.append(f'<path transform="translate({tx} {ty})" d="{d}" stroke="{col or self.c["btn_ink"]}" '
                      f'stroke-width="{sw}" stroke-linecap="round" stroke-linejoin="round" fill="none"/>')

    def badge(self, x, y, n):
        self.t(x, y, str(n), 12, self.c["badge"], weight=600)

    def btn(self, x, y, w, label, kind="plain", h=30):
        c = self.c
        fill = {"plain": c["btn"], "on": c["on"], "step": c["step"], "primary": c["primary"]}[kind]
        ink = "#fff" if kind == "primary" or (kind == "on" and c is DARK) else c["btn_ink"]
        if kind == "step" and c is DARK:
            ink = "#fff"
        self.r(x, y, w, h, fill)
        self.t(x + w / 2, y + h / 2 + 5, label, 13, ink, "middle", 500)

    def field(self, x, y, w, value, state="plain", h=30):
        """plain: typed value; focus: keyboard ring; follows: a muted value that follows the next start."""
        c = self.c
        if state == "focus":
            self.r(x, y, w, h, c["field"], c["ring"], sw=2)
        else:
            self.r(x, y, w, h, c["field"], c["field_line"])
        self.t(x + 14, y + h / 2 + 5, value, 14, c["muted"] if state == "follows" else c["ink"])
        if state == "focus":
            cx = x + 14 + len(value) * 7.6
            self.o.append(f'<line x1="{cx}" y1="{y+7}" x2="{cx}" y2="{y+h-7}" stroke="{c["ring"]}" stroke-width="1.5"/>')

    def check(self, x, y, on):
        c = self.c
        if on:
            self.r(x, y, 16, 16, c["primary"], rx=4)
            self.path(x + 3, y + 4, "M0 4l3.5 3.5L10 1", "#fff", 1.8)
        else:
            self.r(x, y, 16, 16, c["field"], c["check_off"], rx=4)

    def svg(self):
        head = (f'<svg xmlns="http://www.w3.org/2000/svg" width="{self.w}" height="{self.h}">\n'
                '<style>text{font-family:-apple-system,BlinkMacSystemFont,system-ui,sans-serif;'
                'font-variant-numeric:tabular-nums}</style>\n')
        return head + "\n".join(self.o) + "\n</svg>\n"


def wrap(s, chars):
    lines, cur = [], ""
    for word in s.split():
        if cur and len(cur) + 1 + len(word) > chars:
            lines.append(cur)
            cur = word
        else:
            cur = f"{cur} {word}".strip()
    return lines + [cur]


def chrome(p, compact):
    """Title bar, toolbar, Queue and album, steps: unchanged from manual.svg (compact narrows the steps)."""
    c, W = p.c, p.w
    p.r(0, 0, W, p.h, c["bg"], rx=0)
    p.r(0, 0, W, 30, c["title"], rx=0)
    for i, col in enumerate(("#ff6059", "#ffbd44", "#28ca41")):
        p.o.append(f'<circle cx="{16 + 20 * i}" cy="15" r="6" fill="{col}"/>')
    p.t(W / 2, 20, "Herb’s Remixer", 13, c["title_ink"], "middle", 600)
    p.r(0, 30, W, 46, c["bar"], rx=0)
    if c is LIGHT:
        p.r(0, 75, W, 1, c["line"], rx=0)
    p.r(12, 39, 111, 28, c["btn"], rx=7)
    p.t(44, 58, "Add Files…", 13, c["btn_ink"], weight=500)
    p.path(23, 46, "M7 1v12 M1 7h12")
    p.r(130, 39, 124, 28, c["btn"], rx=7)
    p.t(164, 58, "Add Folder…", 13, c["btn_ink"], weight=500)
    p.path(141, 46, "M0 2h6l2 2h8v9H0Z")
    p.badge(266, 57, 1)
    p.r(W - 86, 39, 34, 28, c["btn"], rx=7)
    p.path(W - 77, 45, "M6 2h8M7 3v5l-3 3h12l-3-3V3M10 11v5")
    p.r(W - 46, 39, 34, 28, c["btn"], rx=7)
    p.path(W - 37, 45, "M1 3h14M1 8h14M1 13h14")
    y = 84 if compact else 90
    p.btn(20 if not compact else 12, y, 84, "‹  Queue")
    p.t(122 if not compact else 114, y + 21, "North Coast   /   Live at the Pier", 17, c["ink"], weight=600)
    p.badge(402 if not compact else 394, y + 20, 2)
    y = 122 if compact else 136
    sw, x0 = (124, 12) if compact else (168, 20)
    for i, lab in enumerate(("1   Find album", "2   Check cuts", "3   Review & save")):
        p.btn(x0 + i * (sw + 7), y, sw, lab, "on" if i == 1 else "step")
    p.btn(W - 312 if not compact else W - 304, y, 141, "Detect Silence…")
    p.btn(W - 164 if not compact else W - 156, y, 143, "Manual timing…", "on")
    p.badge(W - 330 if not compact else W - 322, y + 19, 3)


def table(p, option, compact):
    """option: a, b-off or b-on."""
    c = p.c
    ends = option in ("a", "b-on")
    px, py = (12, 162) if compact else (20, 184)
    pw, ph = p.w - 2 * px, (p.h - py - 12) if compact else 440
    p.r(px, py, pw, ph, c["panel"], c["frame"])
    L = px + 24                     # left edge of the table's text
    R = px + pw - 24                # right edge
    # count row
    y = py + 14
    p.t(L, y + 21, "Number of tracks", 14, c["ink"], weight=550)
    p.field(L + 138, y, 66, "5")
    p.btn(L + 214, y, 82, "Update")
    p.badge(L + 304, y + 20, 4)
    if option.startswith("b"):
        bx = L + 330
        p.check(bx, y + 7, option == "b-on")
        p.t(bx + 24, y + 20, "Set end times", 14, c["ink"])
        p.badge(bx + 124, y + 20, 11)
    p.t(R, y + 21, "Recording length   " + REC, 14, c["ink2"], "end", 500)
    # columns
    if compact:
        xs = {"start": L + 196, "end": L + 366, "len": L + 572 if ends else L + 366}
        fw = 150
    else:
        xs = {"start": L + 364, "end": L + 551, "len": L + 774 if ends else L + 551}
        fw = 155
    hy = py + (72 if compact else 82)
    for key, lab in (("start", "Start"), ("end", "End"), ("len", "Length")):
        if key == "end" and not ends:
            continue
        p.t(xs[key] + (14 if key != "len" else 0), hy, lab, 13, c["ink2"], weight=600)
    p.t(L, hy, "Track", 13, c["ink2"], weight=600)
    p.badge(xs["len"] + 84, hy, 5)
    p.r(L - 4, hy + 11, R - L + 8, 1, c["line"], rx=0)
    # rows: tracks plus the gap after Track 2 where an end is set
    rows = []
    for i, tr in enumerate(TRACKS):
        rows.append(("track", i))
        if ends and i in SET_END:
            rows.append(("gap", i))
    RH = 40
    visible = 4 if compact else len(rows)
    first = 1 if compact else 0
    top = hy + 12
    for k, (kind, i) in enumerate(rows[first:first + visible]):
        ry = top + k * RH
        mid = ry + RH / 2
        if kind == "gap":
            p.r(L - 4, ry + 1, R - L + 8, RH - 2, c["gap"], rx=0)
            p.t(L + 36, mid + 5, "Gap, left out of every track", 14, c["muted"], italic=True)
            p.t(xs["len"], mid + 5, GAP, 14, c["muted"])
            p.badge(xs["len"] + 84, mid + 5, 10)
        else:
            title, start, end, length, follows = TRACKS[i]
            last = i == len(TRACKS) - 1
            p.t(L + 1, mid + 5, str(i + 1), 14, c["ink2"], weight=500)
            p.t(L + 36, mid + 5, title, 14, c["ink"])
            fy = ry + 5
            if i == 0:
                p.t(xs["start"] + 14, mid + 5, start, 14, c["ink2"])      # the recording's start: fixed
            else:
                p.field(xs["start"], fy, fw, start, "focus" if i == 3 else "plain")
            set_end = ends and i in SET_END
            if set_end:
                end, length = SET_END[i]
            if option == "a":
                p.check(xs["end"], mid - 8, set_end)
                if set_end:
                    p.field(xs["end"] + 26, fy, fw - 26, end)
                else:
                    p.t(xs["end"] + 26, mid + 5, "End time", 13, c["muted"])
                if i == 1:
                    p.badge(xs["end"] + fw + 8, mid + 5, 9)
            elif option == "b-on":
                p.field(xs["end"], fy, fw, end, "plain" if set_end else "follows")
            p.t(xs["len"], mid + 5, length, 14, c["link"] if follows else c["ink"], weight=600 if follows else 400)
            if follows:
                p.badge(xs["len"] + 84, mid + 5, 8)
            if last:
                p.badge(xs["len"] + 84, mid + 5, 12)
        if k < visible - 1:
            p.r(L - 4, ry + RH, R - L + 8, 1, c["line"], rx=0)
    bottom = top + visible * RH
    if compact:  # rows scroll under the fixed headings: a visible bar
        p.r(R + 10, top + 2, 4, visible * RH - 4, c["line"], rx=2)
        p.r(R + 10, top + 2 + 28, 4, (visible * RH - 4) * visible / len(rows), c["scroll"], rx=2)
    # the note and the buttons
    if compact:
        note = ["A track ends where the next one starts: typing a start moves the previous track’s end.",
                {"a": "Tick End time to end a track sooner; the rest until the next start is a gap.",
                 "b-off": "The last track ends with the recording. Set end times lets a track end sooner.",
                 "b-on": "Type an end to end a track sooner; the rest until the next start is a gap."}[option]]
    else:
        note = ["Each track ends where the next one starts: typing a start also moves the previous track’s end and length.",
                {"a": "Tick End time to end a track sooner; the time until the next start becomes a gap, left out of every track.",
                 "b-off": "The last track ends with the recording. Turn on Set end times to end a track sooner and leave a gap.",
                 "b-on": "Type an end to end a track sooner; the time until the next start becomes a gap, left out of every track."}[option]]
    lines = [ln for s in note for ln in wrap(s, 120)]
    ny = bottom + (20 if compact else 26)
    for j, ln in enumerate(lines):
        p.t(L, ny + j * 19, ln, 13.5 if compact else 14, c["ink2"])
    p.badge(R - 14, ny, 6)
    by = py + ph - 44
    p.btn(R - 194, by, 92, "Cancel")
    p.btn(R - 92, by, 92, "Apply", "primary")
    p.badge(R - 214, by + 20, 7)


def draw(option, dark, compact):
    p = Pic(760 if compact else 980, 520 if compact else 650, DARK if dark else LIGHT)
    chrome(p, compact)
    table(p, option, compact)
    return p.svg()


def main():
    names = []
    for option in ("a", "b-off", "b-on"):
        for compact in (False, True):
            for dark in (False, True):
                name = f"option-{option}" + ("-compact" if compact else "") + ("-dark" if dark else "")
                with open(os.path.join(HERE, name + ".svg"), "w") as f:
                    f.write(draw(option, dark, compact))
                names.append((name, 760 if compact else 980, 520 if compact else 650))
    if "--png" in sys.argv:
        with tempfile.TemporaryDirectory() as tmp:
            for name, w, h in names:
                png = os.path.join(HERE, name + ".png")
                last = None
                for _ in range(5):  # Edge now and then leaves part unpainted: keep a picture painted the same twice
                    subprocess.run([EDGE, "--headless", "--disable-gpu", f"--user-data-dir={tmp}", "--hide-scrollbars",
                                    "--force-device-scale-factor=1", "--allow-file-access-from-files",
                                    f"--window-size={w},{h}", f"--screenshot={png}",
                                    "file://" + os.path.join(HERE, name + ".svg")], capture_output=True)
                    s = subprocess.run(["magick", png, "-alpha", "off", "rgb:-"], capture_output=True).stdout
                    if s == last:
                        break
                    last = s
                subprocess.run(["magick", png, "-alpha", "off", png])
    print("\n".join(n for n, _, _ in names))


if __name__ == "__main__":
    main()
