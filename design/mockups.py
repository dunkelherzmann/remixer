#!/usr/bin/env python3
"""Rough phone mockups of Herb's Remixer on Android (arrangement and proportions only).

Built on Herb's Cash Flow's Android generator (approved 2026-12-05) for the phone frame, sheets, dialogs, tooltips
and helpers; round 3 lays the screens out from phone apps (references.md): a bottom navigation bar (Import, Queue,
History, ☰ Menu), a job as its own full screen with ← and ⋮, each screen's main action in a bar at the thumb. The colours
are Android's Files app's (photographed by files-app.sh) and the glyphs stand in for Material Symbols; the only colours are the accent,
the warning amber (a cut to check, a length that is off, an unmatched track) and the orange badges, which point to
the rows of references.md. Every picture is drawn light and dark (NAME.svg and NAME-dark.svg). The sample album is
real-looking; every file, figure and score is made up.
Usage: python3 mockups.py OUTDIR [screen ...]
"""
import os
import re
import sys
from xml.sax.saxutils import escape

OUT = sys.argv[1] if len(sys.argv) > 1 else "."
HERE = os.path.dirname(os.path.abspath(__file__))
PW, PH = 360, 780          # phone screen in dp
SB, NAV = 28, 20           # status bar, gesture bar
INSET = 24                 # what a bottom sheet keeps free for the gesture bar
TITLE = 52                 # a tab's title row (Herb's DM's Sizes)
EROW, EPILL = 48, 40       # the bottom button row; fields over it
STRIP = 36                 # a mode strip (the Test Book)
TABS_N = 3                 # the pictures' open tabs: Month, Setup, History
FONT = "Roboto, 'Helvetica Neue', Arial, sans-serif"
VERSION = "0.1.98"   # what scripts/version.sh gives on 2026-12-05 (VERSION 0.1, build 98)

# Taken from Android's Files app (DocumentsUI 16) on the test emulator, light and dark: `sh design/files-app.sh`
# photographs it; references.md lists each value and whether it was measured there or derived from those measured.
LIGHT = dict(name="light", bg="#ffffff", hdr="#ffffff", surf="#f1f3f4", sheet="#ffffff", text="#1a1b21",
             dim="#5f6368", faint="#9aa0a6", off="#bdc1c6", line="#e0e0e0", chip="#ffffff", chipsel="#e3f2fd", pressed="#e3f2fd",
             btn="#eceef0", acc="#1e88e5", accfill="#1a73e8", onacc="#ffffff", ok="#34a853", red="#c0392b", scrim="#00000066",
             field="#ffffff", frame="#bdc1c6", badge="#e07b00", page="#f0f0f0", tip="#2f2f2f", tiptext="#f2f2f2",
             kbd="#dcdcdc", key="#ffffff", test="#fbe3c4", testfg="#7a4300", card="#ffffff")
DARK = dict(name="dark", bg="#202124", hdr="#202124", surf="#303134", sheet="#3c4043", text="#e3e2e9",
            dim="#bdbdbe", faint="#80868b", off="#5f6368", line="#5e6267", chip="#202124", chipsel="#394456", pressed="#394456",
            btn="#3c4043", acc="#8ab4f8", accfill="#8ab4f8", onacc="#202124", ok="#81c995", red="#e0705f", scrim="#00000099",
            field="#202124", frame="#5f6368", badge="#ff9a1f", page="#2f2f2f", tip="#e3e2e9", tiptext="#1a1b21",
            kbd="#262626", key="#3c4043", test="#4a3517", testfg="#ffd29a", card="#202124")

NARROW = set("iljtfr.,()'|1I:! ")
WIDE = set("mwMW")


def tw(s, size):
    w = 0.0
    for ch in s:
        w += 3.8 if ch in NARROW else 10.6 if ch in WIDE else 8.6 if ch.isupper() else 7.0
    return w * size / 13


TRUNCATED = []   # texts cut short with "…": the draft should have none


def wrap(s, size, maxw):
    out, cur = [], ""
    for w in s.split():
        t = (cur + " " + w).strip()
        if tw(t, size) > maxw and cur:
            out.append(cur)
            cur = w
        else:
            cur = t
    return out + [cur]


ICON_DEFS = ""


class Pic:
    def __init__(self, w, h, c):
        self.w, self.h, self.c, self.o = w, h, c, []
        self.phones, self.late = [], []
        self.ids = 0

    def uid(self):
        self.ids += 1
        return f"u{self.ids}"

    def r(self, x, y, w, h, fill="none", stroke=None, rx=0, sw=1, dash=False, op=None):
        st = f' stroke="{stroke}" stroke-width="{sw}"' if stroke else ""
        d = ' stroke-dasharray="5 4"' if dash else ""
        o = f' opacity="{op}"' if op is not None else ""
        self.o.append(f'<rect x="{x:.1f}" y="{y:.1f}" width="{max(w, 0):.1f}" height="{max(h, 0):.1f}" rx="{rx}" '
                      f'fill="{fill}"{st}{d}{o}/>')

    def t(self, x, y, s, size=14, col=None, anchor="start", bold=False, italic=False, maxw=None, strike=False):
        col = col or self.c["text"]
        if maxw and tw(s, size) > maxw:
            TRUNCATED.append(s)
            while s and tw(s + "…", size) > maxw:
                s = s[:-1]
            s = s.rstrip() + "…"
        b = ' font-weight="600"' if bold else ""
        i = ' font-style="italic"' if italic else ""
        d = ' text-decoration="line-through"' if strike else ""
        self.o.append(f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" fill="{col}" text-anchor="{anchor}"{b}{i}{d}>'
                      f'{escape(s)}</text>')

    def t2(self, x, y, a, b, size, col_a, col_b):
        """Two runs of text on one line, the second in its own colour."""
        self.o.append(f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" fill="{col_a}">{escape(a)}'
                      f'<tspan fill="{col_b}">{escape(b)}</tspan></text>')

    def l(self, x1, y1, x2, y2, col=None, sw=1, cap="butt"):
        self.o.append(f'<line x1="{x1:.1f}" y1="{y1:.1f}" x2="{x2:.1f}" y2="{y2:.1f}" stroke="{col or self.c["line"]}" '
                      f'stroke-width="{sw}" stroke-linecap="{cap}"/>')

    def circ(self, x, y, r, fill="none", stroke=None, sw=1.6):
        st = f' stroke="{stroke}" stroke-width="{sw}"' if stroke else ""
        self.o.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{r}" fill="{fill}"{st}/>')

    def path(self, d, fill="none", stroke=None, sw=1.8):
        st = f' stroke="{stroke}" stroke-width="{sw}" stroke-linejoin="round" stroke-linecap="round"' if stroke else ""
        self.o.append(f'<path d="{d}" fill="{fill}"{st}/>')

    def badge(self, x, y, n):
        """An orange number: the row of references.md this part comes from (drawn last, over everything)."""
        o, self.o = self.o, self.late
        self.circ(x, y, 10, self.c["badge"])
        self.t(x, y + 4, str(n), 11 if n < 10 else 10, "#ffffff", "middle", bold=True)
        self.o = o

    # glyphs (rough, monochrome; Material Symbols in the build) ---------------------------------------------
    def g(self, kind, cx, cy, col=None, s=1.0):
        col = col or self.c["text"]
        k = s
        if kind == "menu":
            for dy in (-6, 0, 6):
                self.l(cx - 9 * k, cy + dy * k, cx + 9 * k, cy + dy * k, col, 2, "round")
        elif kind == "plus":
            self.l(cx - 8 * k, cy, cx + 8 * k, cy, col, 2.4, "round")
            self.l(cx, cy - 8 * k, cx, cy + 8 * k, col, 2.4, "round")
        elif kind == "minus":
            self.l(cx - 7 * k, cy, cx + 7 * k, cy, col, 2.4, "round")
        elif kind == "back":
            self.l(cx - 8 * k, cy, cx + 8 * k, cy, col, 2, "round")
            self.path(f"M{cx-1*k},{cy-7*k} L{cx-8*k},{cy} L{cx-1*k},{cy+7*k}", stroke=col, sw=2)
        elif kind == "fwd":
            self.l(cx - 8 * k, cy, cx + 8 * k, cy, col, 2, "round")
            self.path(f"M{cx+1*k},{cy-7*k} L{cx+8*k},{cy} L{cx+1*k},{cy+7*k}", stroke=col, sw=2)
        elif kind == "close":
            self.l(cx - 7 * k, cy - 7 * k, cx + 7 * k, cy + 7 * k, col, 2, "round")
            self.l(cx + 7 * k, cy - 7 * k, cx - 7 * k, cy + 7 * k, col, 2, "round")
        elif kind == "check":
            self.path(f"M{cx-6*k},{cy} L{cx-2*k},{cy+4*k} L{cx+6*k},{cy-5*k}", stroke=col, sw=2.2)
        elif kind == "chev":       # a submenu's ›
            self.path(f"M{cx-3*k},{cy-6*k} L{cx+3*k},{cy} L{cx-3*k},{cy+6*k}", stroke=col, sw=2)
        elif kind == "chevl":      # previous month
            self.path(f"M{cx+3*k},{cy-7*k} L{cx-4*k},{cy} L{cx+3*k},{cy+7*k}", stroke=col, sw=2.2)
        elif kind == "chevr":      # next month
            self.path(f"M{cx-3*k},{cy-7*k} L{cx+4*k},{cy} L{cx-3*k},{cy+7*k}", stroke=col, sw=2.2)
        elif kind == "down":       # a section that is open
            self.path(f"M{cx-5*k},{cy-3*k} L{cx},{cy+3*k} L{cx+5*k},{cy-3*k}", stroke=col, sw=2)
        elif kind == "right":      # a section that is folded
            self.path(f"M{cx-3*k},{cy-5*k} L{cx+3*k},{cy} L{cx-3*k},{cy+5*k}", stroke=col, sw=2)
        elif kind == "cal":        # the month (the middle slot), a date's calendar
            self.r(cx - 9 * k, cy - 7 * k, 18 * k, 16 * k, stroke=col, rx=2.5, sw=1.8)
            self.l(cx - 9 * k, cy - 2 * k, cx + 9 * k, cy - 2 * k, col, 1.6)
            self.l(cx - 4 * k, cy - 10 * k, cx - 4 * k, cy - 5 * k, col, 1.8, "round")
            self.l(cx + 4 * k, cy - 10 * k, cx + 4 * k, cy - 5 * k, col, 1.8, "round")
            for dx in (-4, 0, 4):
                self.circ(cx + dx * k, cy + 3.5 * k, 1.2 * k, col)
        elif kind == "newmonth":   # New Month: the calendar with a +
            self.r(cx - 9 * k, cy - 7 * k, 18 * k, 16 * k, stroke=col, rx=2.5, sw=1.8)
            self.l(cx - 9 * k, cy - 2 * k, cx + 9 * k, cy - 2 * k, col, 1.6)
            self.l(cx - 4 * k, cy - 10 * k, cx - 4 * k, cy - 5 * k, col, 1.8, "round")
            self.l(cx + 4 * k, cy - 10 * k, cx + 4 * k, cy - 5 * k, col, 1.8, "round")
            self.l(cx - 3.5 * k, cy + 3.5 * k, cx + 3.5 * k, cy + 3.5 * k, col, 1.8, "round")
            self.l(cx, cy, cx, cy + 7 * k, col, 1.8, "round")
        elif kind == "list":       # Months
            for dy in (-5, 0, 5):
                self.circ(cx - 7 * k, cy + dy * k, 1.4 * k, col)
                self.l(cx - 3 * k, cy + dy * k, cx + 8 * k, cy + dy * k, col, 1.8, "round")
        elif kind == "gear":       # Setup
            import math
            self.circ(cx, cy, 3 * k, stroke=col, sw=1.8)
            self.circ(cx, cy, 6.5 * k, stroke=col, sw=1.8)
            for i in range(8):
                a = i * math.pi / 4
                self.l(cx + 6.5 * k * math.cos(a), cy + 6.5 * k * math.sin(a), cx + 9.5 * k * math.cos(a),
                       cy + 9.5 * k * math.sin(a), col, 2.6, "round")
        elif kind == "history":    # a clock with an arrow running back round it
            self.path(f"M{cx-7*k},{cy-4*k} A{8*k} {8*k} 0 1 1 {cx-8*k},{cy+1*k}", stroke=col, sw=1.8)
            self.path(f"M{cx-9*k},{cy-8*k} L{cx-7*k},{cy-4*k} L{cx-3*k},{cy-5*k}", stroke=col, sw=1.8)
            self.path(f"M{cx},{cy-4*k} L{cx},{cy+1*k} L{cx+4*k},{cy+3*k}", stroke=col, sw=1.8)
        elif kind == "pdf":
            self.path(f"M{cx-7*k},{cy-9*k} L{cx+3*k},{cy-9*k} L{cx+7*k},{cy-5*k} L{cx+7*k},{cy+9*k} L{cx-7*k},{cy+9*k} Z",
                      stroke=col, sw=1.6)
            self.t(cx, cy + 4 * k, "PDF", 6.5 * k, col, "middle", bold=True)
        elif kind == "template":   # a page of dashed lines
            self.r(cx - 8 * k, cy - 9 * k, 16 * k, 18 * k, stroke=col, rx=2, sw=1.7)
            for dy in (-4, 0, 4):
                self.l(cx - 4.5 * k, cy + dy * k, cx + 4.5 * k, cy + dy * k, col, 1.5, "round")
        elif kind == "share":
            for px_, py_ in ((6, -7), (-6, 0), (6, 7)):
                self.circ(cx + px_ * k, cy + py_ * k, 2.8 * k, col)
            self.l(cx - 6 * k, cy, cx + 6 * k, cy - 7 * k, col, 1.6)
            self.l(cx - 6 * k, cy, cx + 6 * k, cy + 7 * k, col, 1.6)
        elif kind == "folder":
            self.path(f"M{cx-9*k},{cy-6*k} L{cx-3*k},{cy-6*k} L{cx-1*k},{cy-3*k} L{cx+9*k},{cy-3*k} "
                      f"L{cx+9*k},{cy+7*k} L{cx-9*k},{cy+7*k} Z", stroke=col, sw=1.8)
        elif kind == "edit":
            self.path(f"M{cx-7*k},{cy+7*k} L{cx-6*k},{cy+2*k} L{cx+4*k},{cy-8*k} L{cx+8*k},{cy-4*k} "
                      f"L{cx-2*k},{cy+6*k} Z", stroke=col, sw=1.7)
        elif kind == "trash":
            self.r(cx - 6 * k, cy - 5 * k, 12 * k, 14 * k, stroke=col, rx=2, sw=1.8)
            self.l(cx - 9 * k, cy - 6 * k, cx + 9 * k, cy - 6 * k, col, 1.8, "round")
            self.l(cx - 3 * k, cy - 9 * k, cx + 3 * k, cy - 9 * k, col, 1.8, "round")
        elif kind == "paid":       # Mark as Paid: a tick in a circle
            self.circ(cx, cy, 8.5 * k, stroke=col, sw=1.8)
            self.path(f"M{cx-4*k},{cy} L{cx-1*k},{cy+3*k} L{cx+4.5*k},{cy-3.5*k}", stroke=col, sw=1.8)
        elif kind == "pending":    # Mark as Pending: an empty circle with a clock hand
            self.circ(cx, cy, 8.5 * k, stroke=col, sw=1.8)
            self.path(f"M{cx},{cy-4.5*k} L{cx},{cy} L{cx+3.5*k},{cy+2*k}", stroke=col, sw=1.8)
        elif kind == "carry":      # Carry Over: an arrow into the next box
            self.l(cx - 9 * k, cy, cx + 3 * k, cy, col, 1.9, "round")
            self.path(f"M{cx-1*k},{cy-4*k} L{cx+3*k},{cy} L{cx-1*k},{cy+4*k}", stroke=col, sw=1.9)
            self.l(cx + 8 * k, cy - 8 * k, cx + 8 * k, cy + 8 * k, col, 1.9, "round")
        elif kind == "bringback":
            self.l(cx + 9 * k, cy, cx - 3 * k, cy, col, 1.9, "round")
            self.path(f"M{cx+1*k},{cy-4*k} L{cx-3*k},{cy} L{cx+1*k},{cy+4*k}", stroke=col, sw=1.9)
            self.l(cx - 8 * k, cy - 8 * k, cx - 8 * k, cy + 8 * k, col, 1.9, "round")
        elif kind == "drag":       # long press and drag: a hand's grip of six dots
            for dx in (-3, 3):
                for dy in (-6, 0, 6):
                    self.circ(cx + dx * k, cy + dy * k, 1.6 * k, col)
        elif kind == "undo":
            self.path(f"M{cx-6*k},{cy-5*k} L{cx+3*k},{cy-5*k} A{5*k} {5*k} 0 0 1 {cx+3*k},{cy+5*k} L{cx-4*k},{cy+5*k}",
                      stroke=col, sw=1.8)
            self.path(f"M{cx-3*k},{cy-9*k} L{cx-7*k},{cy-5*k} L{cx-3*k},{cy-1*k}", stroke=col, sw=1.8)
        elif kind == "upload":     # Export: an arrow going up out of a tray
            self.l(cx, cy - 9 * k, cx, cy + 3 * k, col, 2, "round")
            self.path(f"M{cx-5*k},{cy-4*k} L{cx},{cy-9*k} L{cx+5*k},{cy-4*k}", stroke=col, sw=2)
            self.path(f"M{cx-9*k},{cy+3*k} L{cx-9*k},{cy+8*k} L{cx+9*k},{cy+8*k} L{cx+9*k},{cy+3*k}", stroke=col, sw=2)
        elif kind == "dl":         # Import: an arrow coming down into a tray
            self.l(cx, cy - 9 * k, cx, cy + 3 * k, col, 2, "round")
            self.path(f"M{cx-5*k},{cy-2*k} L{cx},{cy+3*k} L{cx+5*k},{cy-2*k}", stroke=col, sw=2)
            self.path(f"M{cx-9*k},{cy+3*k} L{cx-9*k},{cy+8*k} L{cx+9*k},{cy+8*k} L{cx+9*k},{cy+3*k}", stroke=col, sw=2)
        elif kind == "fetch":      # Fetch from the ECB: a circular arrow
            self.path(f"M{cx+7*k},{cy-1*k} A{7*k} {7*k} 0 1 1 {cx+3*k},{cy-6*k}", stroke=col, sw=1.9)
            self.path(f"M{cx+1*k},{cy-10*k} L{cx+5*k},{cy-6*k} L{cx+1*k},{cy-2*k}", stroke=col, sw=1.9)
        elif kind == "note":       # Add Note: a line of text with a +
            self.l(cx - 9 * k, cy - 4 * k, cx + 3 * k, cy - 4 * k, col, 1.8, "round")
            self.l(cx - 9 * k, cy + 2 * k, cx + 1 * k, cy + 2 * k, col, 1.8, "round")
            self.l(cx + 3 * k, cy + 4 * k, cx + 9 * k, cy + 4 * k, col, 1.8, "round")
            self.l(cx + 6 * k, cy + 1 * k, cx + 6 * k, cy + 7 * k, col, 1.8, "round")
        elif kind == "sweep":      # Clear History
            self.l(cx + 7 * k, cy - 9 * k, cx - 1 * k, cy + 1 * k, col, 1.9, "round")
            self.path(f"M{cx-4*k},{cy-1*k} L{cx+2*k},{cy+4*k} L{cx-2*k},{cy+9*k} L{cx-9*k},{cy+4*k} Z", stroke=col, sw=1.7)
        elif kind == "send":       # Mark as Paid of a group: a tick
            self.path(f"M{cx-6*k},{cy} L{cx-2*k},{cy+4*k} L{cx+6*k},{cy-5*k}", stroke=col, sw=2.2)
        elif kind == "search":
            self.circ(cx - 2 * k, cy - 2 * k, 6.5 * k, stroke=col, sw=2)
            self.l(cx + 3 * k, cy + 3 * k, cx + 8 * k, cy + 8 * k, col, 2.2, "round")
        elif kind == "info":
            self.circ(cx, cy, 8.5 * k, stroke=col, sw=1.7)
            self.t(cx, cy + 4.5 * k, "i", 12 * k, col, "middle", bold=True)

    def svg(self):
        head = (f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" '
                f'width="{self.w}" height="{self.h}" viewBox="0 0 {self.w} {self.h}" font-family="{FONT}">'
                f'<defs>{ICON_DEFS}</defs>')
        return head + f'<rect width="{self.w}" height="{self.h}" fill="{self.c["page"]}"/>' + "".join(self.o) + "</svg>"




# --------------------------------------------------------------------------------------------------------
# building blocks, each drawn inside a phone whose screen starts at (X, Y)

def rrect(x, y, w, h, r):
    return (f"M{x+r},{y} H{x+w-r} A{r} {r} 0 0 1 {x+w},{y+r} V{y+h-r} A{r} {r} 0 0 1 {x+w-r},{y+h} "
            f"H{x+r} A{r} {r} 0 0 1 {x},{y+h-r} V{y+r} A{r} {r} 0 0 1 {x+r},{y} Z")


def phone(p, X, Y, caption=None):
    """A phone's screen; what is drawn in it is clipped to it (closed by the next phone or by save)."""
    close_clip(p)
    cid = p.uid()
    p.o.append(f'<clipPath id="{cid}"><path d="{rrect(X, Y, PW, PH, 24)}"/></clipPath><g clip-path="url(#{cid})">')
    p._open = True
    p.r(X, Y, PW, PH, p.c["bg"], rx=24)
    p.phones.append((X, Y, caption))
    p._phone_bottom = Y + PH
    p._screen = (X, Y)


def close_clip(p):
    if getattr(p, "_open", False):
        p.o.append("</g>")
        p._open = False


def vb(p, x, y, n):
    """A badge only where the part is in sight (between the title row and the button row)."""
    X, Y = p._screen
    if Y + SB + 8 < y < getattr(p, "_foot", Y + PH - NAV - EROW) - 4:
        p.badge(x, y, n)


def frames(p):
    """Drawn last: the page around each phone and its frame hide whatever runs past the screen's edge."""
    c = p.c
    for X, Y, caption in p.phones:
        outer = rrect(X - 10, Y - 10, PW + 20, PH + 20, 34)
        p.o.append(f'<path d="M{X-30},{Y-30} h{PW+60} v{PH+60} h-{PW+60} Z {outer}" fill="{c["page"]}" '
                   f'fill-rule="evenodd"/>')
        p.o.append(f'<path d="{outer} {rrect(X, Y, PW, PH, 24)}" fill="{c["frame"]}" fill-rule="evenodd"/>')
        if caption:
            for i, ln in enumerate(wrap(caption, 15, PW + 30)):
                p.t(X + PW / 2, Y + PH + 40 + 19 * i, ln, 15, c["dim"], "middle")


def status_bar(p, X, Y, fill=None):
    c = p.c
    p.r(X, Y, PW, SB, fill or c["hdr"])
    p.r(X, Y, PW, 14, fill or c["hdr"], rx=24)
    p.t(X + 22, Y + 19, "9:41", 12, c["text"], bold=True)
    p.r(X + PW - 58, Y + 10, 12, 9, c["dim"], rx=1)
    p.r(X + PW - 40, Y + 10, 20, 9, stroke=c["dim"], rx=2)
    p.r(X + PW - 38, Y + 12, 12, 5, c["dim"])


def gesture_bar(p, X, Y):
    p.r(X + PW / 2 - 54, Y + PH - 12, 108, 4, p.c["dim"], rx=2)


def title_row(p, X, Y, title, sub=None, right=0, fill=None, lead=None):
    c = p.c
    y0 = Y + SB
    p.r(X, y0, PW, TITLE, fill or c["hdr"])
    tx = X + 20
    if lead:
        p.g(lead, X + 28, y0 + TITLE / 2, c["text"])
        tx = X + 56
    maxw = X + PW - 16 - right - tx
    if sub:
        p.t(tx, y0 + 22, title, 17, bold=True, maxw=maxw)
        p.t(tx, y0 + 41, sub, 12.5, c["dim"], maxw=maxw)
    else:
        p.t(tx, y0 + 34, title, 20, bold=True, maxw=maxw)
    return y0 + TITLE




def bottom(p, X, Y, above, fill=None):
    """The bottom block: `above` dp of the tab's own things over the button row; returns its top."""
    c = p.c
    bar = c["hdr"]
    row_y = Y + PH - NAV - EROW
    top = row_y - above
    p.r(X, top, PW, Y + PH - top - 24, fill or bar)
    p.r(X, row_y, PW, Y + PH - row_y - 24, bar)
    p.r(X, Y + PH - 40, PW, 40, bar, rx=24)
    p.l(X, top, X + PW, top, c["line"], 0.8)
    return top


def button_row(p, X, Y, mid="month", tabs=TABS_N, back=True, fwd=False, tabs_on=False):
    """Herb's DM's button row: five slots sharing the width, 24 dp icons, no labels, no frames [2]:
    ‹ Back · › Forward · the middle (+ Add on the Month tab, the Month elsewhere) · the tab button · ☰."""
    c = p.c
    row_y = Y + PH - NAV - EROW
    slot = PW / 5
    cx = [X + slot * i + slot / 2 for i in range(5)]
    cy = row_y + EROW / 2
    p.g("back", cx[0], cy, c["text"] if back else c["off"], 0.9)
    p.g("fwd", cx[1], cy, c["text"] if fwd else c["off"], 0.9)
    if mid == "add":
        p.r(cx[2] - 22, cy - 15, 44, 30, c["accfill"], rx=15)
        p.g("plus", cx[2], cy, c["onacc"], 0.9)
    else:
        p.g("cal", cx[2], cy, c["text"], 0.95)
    if tabs_on:
        p.r(cx[3] - 26, cy - 18, 52, 36, c["chipsel"], rx=18)
    p.r(cx[3] - 11, cy - 11, 22, 22, stroke=c["text"], rx=5, sw=1.9)
    p.t(cx[3], cy + 4.5, str(tabs), 12, c["text"], "middle", bold=True)
    p.g("menu", cx[4], cy, c["text"])
    return dict(row=row_y, cx=cx, cy=cy)


def plain_bottom(p, X, Y, mid="month", tabs=TABS_N, back=True, note=None, tabs_on=False):
    top = bottom(p, X, Y, 0)
    o = button_row(p, X, Y, mid=mid, tabs=tabs, back=back, tabs_on=tabs_on)
    o["top"] = top
    if note:
        o["note"] = note_bar(p, X, top - 8, *note)
    return o


def action_row(p, X, y, items, h=58, fill=None):
    """A row of labelled commands (icon over a short word); items = [(glyph, label, dim)]."""
    c = p.c
    p.r(X, y, PW, h, fill or c["hdr"])
    w = PW / len(items)
    for i, (ic, lab, dim) in enumerate(items):
        cx = X + w * i + w / 2
        col = c["off"] if dim else c["text"]
        p.g(ic, cx, y + 20, col, 0.85)
        p.t(cx, y + 47, lab, 11.5, col, "middle")
    return y + h


def pill_row(p, X, top, items):
    """The tab's own commands over the button row: pills with an icon and a word, centred; items = [(glyph, label,
    dim)]. Returns each pill's left edge."""
    c = p.c
    ws = [tw(lab, 14) * 1.06 + 62 for _, lab, _ in items]
    x = X + PW / 2 - (sum(ws) + 10 * (len(ws) - 1)) / 2
    xs = []
    for (ic, lab, dim), w in zip(items, ws):
        col = c["off"] if dim else c["text"]
        p.r(x, top + 8, w, EPILL, c["btn"], rx=EPILL / 2)
        p.g(ic, x + 26, top + 8 + EPILL / 2, col, 0.8)
        p.t(x + 44, top + 8 + EPILL / 2 + 5, lab, 14, col, bold=True)
        xs.append(x)
        x += w + 10
    return xs


def action_bottom(p, X, Y, items, mid="month", tabs=TABS_N, note=None):
    top = bottom(p, X, Y, 56)
    pill_row(p, X, top, items)
    o = button_row(p, X, Y, mid=mid, tabs=tabs)
    o["top"] = top
    if note:
        o["note"] = note_bar(p, X, top - 8, *note)
    return o


def tooltip(p, x_right, y_bottom, lines):
    """A long-press tooltip: its label, then what it does in lower case [35]."""
    c = p.c
    w = max(tw(s, 12.5) * 1.08 for s in lines) + 24
    h = 14 + 18 * len(lines)
    x, y = x_right - w, y_bottom - h
    p.r(x, y, w, h, c["tip"], rx=6)
    for i, s in enumerate(lines):
        p.t(x + 12, y + 24 + 18 * i, s, 12.5, c["tiptext"], bold=(i == 0))
    return y


def tip_at(p, X, cx, y_bottom, lines):
    w = max(tw(s, 12.5) * 1.08 for s in lines) + 24
    right = min(X + PW - 8, max(X + 8 + w, cx + w / 2))
    return tooltip(p, right, y_bottom, lines)


def note_bar(p, X, y_bottom, text, action=None):
    """A short note for a few seconds after an action, with its way back (Undo) [39]."""
    c = p.c
    x, w, h = X + 12, PW - 24, 48
    y = y_bottom - h
    p.r(x, y, w, h, c["tip"], rx=8)
    p.t(x + 16, y + 30, text, 14, c["tiptext"], maxw=w - (90 if action else 32))
    if action:
        p.t(x + w - 16, y + 30, action, 14, "#0b57d0" if c["name"] == "dark" else DARK["acc"], "end", bold=True)   # Material's inverse primary
    return y


def scrim(p, X, Y):
    p.r(X, Y, PW, PH, p.c["scrim"], rx=24)


def sheet_top(p, X, y, title=None, sub=None, bottom_y=None):
    c = p.c
    p.r(X, y, PW, (bottom_y or p._phone_bottom) - y, c["sheet"], rx=24)
    if bottom_y:
        p.r(X, bottom_y - 30, PW, 30, c["sheet"])
    p.r(X + PW / 2 - 16, y + 10, 32, 4, c["faint"], rx=2)
    if title:
        p.t(X + 20, y + 46, title, 19, bold=True, maxw=PW - 40)
    if sub:
        p.t(X + 20, y + 68, sub, 13, c["dim"], maxw=PW - 40)
        return y + 84
    return y + 64


def field(p, x, y, w, label, value, h=52, trailing=None, dim_value=False, bg=None, focus=False, right=False,
          caret=False):
    c = p.c
    p.r(x, y, w, h, c["field"], c["acc"] if focus else c["line"], rx=8, sw=1.8 if focus else 1)
    p.r(x + 10, y - 7, tw(label, 11.5) + 8, 12, bg or c["sheet"])
    p.t(x + 14, y + 3, label, 11.5, c["acc"] if focus else c["dim"])
    tx = x + w - (44 if trailing else 14) if right else x + 14
    p.t(tx, y + h / 2 + 6, value, 14.5, c["faint"] if dim_value else c["text"], "end" if right else "start",
        maxw=w - (60 if trailing else 24))
    if caret:
        cx = tx if right else tx + tw(value, 14.5) + 1
        p.l(cx + 1, y + h / 2 - 9, cx + 1, y + h / 2 + 9, c["acc"], 1.6)
    if trailing:
        p.g(trailing, x + w - 24, y + h / 2, c["text"], 0.85)


def button(p, x, y, label, kind="tonal", w=None, h=40, dim=False):
    c = p.c
    w = w or tw(label, 14) + 36
    col = c["off"] if dim else c["text"]
    if kind == "filled":
        p.r(x, y, w, h, c["off"] if dim else c["accfill"], rx=h / 2)
        p.t(x + w / 2, y + h / 2 + 5, label, 14, c["onacc"], "middle", bold=True)
    elif kind == "outlined":
        p.r(x, y, w, h, stroke=c["line"], rx=h / 2, sw=1.2)
        p.t(x + w / 2, y + h / 2 + 5, label, 14, col, "middle", bold=True)
    elif kind == "text":
        p.t(x + w / 2, y + h / 2 + 5, label, 14, c["off"] if dim else c["acc"], "middle", bold=True)
    else:
        p.r(x, y, w, h, c["btn"], rx=h / 2)
        p.t(x + w / 2, y + h / 2 + 5, label, 14, col, "middle", bold=True)
    return w


def buttons_right(p, X, y, items, right=None):
    """Buttons from the right: items = [(label, kind)] in reading order, the default filled and last."""
    bx = right if right is not None else X + PW - 20
    for lab, kind in reversed(items):
        w = tw(lab, 14) + 36
        bx -= w
        button(p, bx, y, lab, kind, w=w)
        bx -= 8
    return bx


def dialog(p, X, Y, title, lines=(), options=(), buttons=(), top=None):
    """A question near the top (convention 13) that ends at its last line [31]. options = [(label, sub, on)]."""
    c = p.c
    dx, dw = X + 24, PW - 48
    dy = top or Y + SB + TITLE + 20
    tl = wrap(title, 18, dw - 48)
    h = 24 + 26 * len(tl) + 8 + 20 * len(lines) + (8 if options else 0) + 56 * len(options) + 16 + 40 + 20
    p.r(dx, dy, dw, h, c["sheet"], rx=24)
    y = dy + 24
    for s in tl:
        p.t(dx + 24, y + 20, s, 18, bold=True)
        y += 26
    y += 8
    for ln in lines:
        p.t(dx + 24, y + 14, ln, 14, c["dim"], maxw=dw - 48)
        y += 20
    if options:
        y += 8
    for lab, sub, on in options:
        radio(p, dx + 34, y + 20, on)
        p.t(dx + 54, y + 24, lab, 14.5, maxw=dw - 70)
        p.t(dx + 54, y + 43, sub, 12, c["dim"], maxw=dw - 70)
        y += 56
    y += 16
    buttons_right(p, X, y, buttons, right=dx + dw - 20)
    return dy, dy + h


def radio(p, cx, cy, on):
    c = p.c
    p.circ(cx, cy, 9, stroke=c["acc"] if on else c["dim"], sw=2)
    if on:
        p.circ(cx, cy, 5, c["acc"])


def tick(p, cx, cy, state, s=1.0):
    """A payment's tick: on, off or a dash (some paid); its touch target is the whole 48 dp square."""
    c = p.c
    h = 10 * s
    if state is True:
        p.r(cx - h, cy - h, 2 * h, 2 * h, c["accfill"], rx=4)
        p.g("check", cx, cy, c["onacc"], 0.8 * s)
    elif state == "some":
        p.r(cx - h, cy - h, 2 * h, 2 * h, c["accfill"], rx=4)
        p.l(cx - 5 * s, cy, cx + 5 * s, cy, c["onacc"], 2.2, "round")
    else:
        p.r(cx - h, cy - h, 2 * h, 2 * h, stroke=c["dim"], rx=4, sw=1.8)


def keyboard(p, X, Y):
    """The phone's letter keyboard (270 dp at the foot)."""
    c = p.c
    ky = Y + PH - 270
    p.r(X, ky, PW, 270, c["kbd"])
    p.r(X, Y + PH - 24, PW, 24, c["kbd"], rx=24)
    for i, n in enumerate((10, 9, 9, 5)):
        x = X + 6 + (16 if i == 1 else 0)
        yy = ky + 12 + i * 54
        if i < 3:
            ww = (PW - 12 - 6 * (n - 1)) / n if i != 1 else (PW - 44 - 6 * (n - 1)) / n
            for _ in range(n):
                p.r(x, yy, ww, 44, c["key"], rx=6)
                x += ww + 6
        else:
            for ww in (52, 40, 132, 40, 52):
                p.r(x, yy, ww, 44, c["key"], rx=6)
                x += ww + 6
    p.t(X + PW / 2, Y + PH - 34, "keyboard", 12, c["faint"], "middle", italic=True)
    return ky


def keypad(p, X, Y):
    """The phone's number pad, which amount fields ask for (decimal input) [12]."""
    c = p.c
    kh = 236
    ky = Y + PH - kh
    p.r(X, ky, PW, kh, c["kbd"])
    p.r(X, Y + PH - 24, PW, 24, c["kbd"], rx=24)
    keys = [["1", "2", "3", "−"], ["4", "5", "6", "␣"], ["7", "8", "9", "⌫"], [",", "0", ".", "✓"]]
    kw = (PW - 12 - 18) / 4
    for i, row_ in enumerate(keys):
        for j, k in enumerate(row_):
            x = X + 6 + j * (kw + 6)
            y = ky + 10 + i * 50
            last = j == 3
            p.r(x, y, kw, 44, c["accfill"] if k == "✓" else c["btn"] if last else c["key"], rx=8)
            if k == "⌫":   # backspace: a key-shaped outline with an ×
                bx, by = x + kw / 2, y + 22
                p.path(f"M{bx-12},{by} L{bx-6},{by-8} L{bx+12},{by-8} L{bx+12},{by+8} L{bx-6},{by+8} Z",
                       stroke=c["text"], sw=1.6)
                p.l(bx - 1, by - 4, bx + 7, by + 4, c["text"], 1.6, "round")
                p.l(bx + 7, by - 4, bx - 1, by + 4, c["text"], 1.6, "round")
            elif k == "✓":
                p.g("check", x + kw / 2, y + 22, c["onacc"], 1.0)
            elif k == "␣":
                p.l(x + kw / 2 - 9, y + 26, x + kw / 2 + 9, y + 26, c["text"], 1.6)
                p.l(x + kw / 2 - 9, y + 22, x + kw / 2 - 9, y + 26, c["text"], 1.6)
                p.l(x + kw / 2 + 9, y + 22, x + kw / 2 + 9, y + 26, c["text"], 1.6)
            else:
                p.t(x + kw / 2, y + 29, k, 19, c["text"], "middle")
    return ky


def menu_rows(p, X, y, items, x0=None, x1=None):
    """Text rows of a sheet: (label, trailing glyph or text, dim)."""
    c = p.c
    x0 = X + 24 if x0 is None else x0
    x1 = X + PW - 30 if x1 is None else x1
    for it in items:
        if it is None:
            p.l(x0 - 8, y + 6, x1 + 14, y + 6, c["line"])
            y += 12
            continue
        lab, tr, dim = (it + (None, False))[:3]
        p.t(x0, y + 26, lab, 15, c["off"] if dim else c["text"], maxw=x1 - x0 - 30)
        if tr in ("chev", "check"):
            p.g(tr, x1, y + 21, c["dim"], 0.8)
        elif tr and tr.endswith(" ›"):   # a submenu that shows its choice
            p.t(x1 - 12, y + 26, tr[:-2], 12.5, c["faint"], "end")
            p.g("chev", x1, y + 21, c["dim"], 0.8)
        elif tr:
            p.t(x1 + 6, y + 26, tr, 12.5, c["faint"], "end")
        y += 40
    return y


def menu_height(items):
    return sum(12 if it is None else 40 for it in items)


def popup(p, x, y, items, w=214):
    """A long-press menu next to the row (Herb's DM's row menu) [14]: items = [(glyph, label, dim)]."""
    c = p.c
    h = 8 + sum(9 if it is None else 48 for it in items) + 8
    p.r(x + 2, y + 3, w, h, "#00000022", rx=10)
    p.r(x, y, w, h, c["sheet"], c["line"], rx=10, sw=0.8)
    yy = y + 8
    for it in items:
        if it is None:
            p.l(x, yy + 4, x + w, yy + 4, c["line"])
            yy += 9
            continue
        g, lab, dim = (it + (False,))[:3]
        col = c["off"] if dim else c["text"]
        p.g(g, x + 26, yy + 24, col, 0.8)
        p.t(x + 52, yy + 29, lab, 15, col, maxw=w - 60)
        yy += 48
    return y + h


def new_pic(c, n=1, extra_h=0):
    return Pic(px(n - 1) + PW + 30, PH + 100 + extra_h, c)


def px(i):
    return 30 + i * (PW + 60)


PY = 30


def save(p, name):
    close_clip(p)
    frames(p)
    p.o.extend(p.late)
    if p.c["name"] == "dark":
        name += "-dark"
    with open(os.path.join(OUT, name + ".svg"), "w") as f:
        f.write(p.svg())
    for t in TRUNCATED:
        print(f"cut short in {name}: {t}", file=sys.stderr)
    TRUNCATED.clear()


def cap(c, s):
    return s + (", dark" if c["name"] == "dark" else "")


# ========================================================================================================
# Herb's Remixer from here on
import math

# sheetbtn: a tonal button on a sheet; dark's sheet is #3c4043, the same as btn, so a sheet's tonal button needs its own fill
LIGHT.update(sheetbtn="#eceef0", cnt="#b3261e", cntfg="#ffffff", warn="#b06400", warnbg="#fcefdc", wave="#a9b0b8", wavesel="#5a9fe8", band="#e3f2fd")
DARK.update(sheetbtn="#4a4e52", cnt="#f2b8b5", cntfg="#601410", warn="#f0a43c", warnbg="#3b2d16", wave="#5f6368", wavesel="#8ab4f8", band="#394456")
TITLE = 56                 # the top app bar (Material's 56 dp)
TOP = SB + TITLE


def fmt(s, frac=False):
    s = max(0, s)
    m, sec = divmod(s, 60)
    if frac:
        return f"{int(m)}:{sec:04.1f}"
    return f"{int(m)}:{int(round(sec)):02d}" if round(sec) < 60 else f"{int(m) + 1}:00"


# --------------------------------------------------------------------------------------------------------
# the sample: a vinyl rip of a real-looking album saved as one file (lengths made up but close)

ALBUM, ARTIST, YEAR = "Rumours", "Fleetwood Mac", 1977
LONG_FILE = "Fleetwood Mac - Rumours (1977) [Vinyl Rip].mp3"
# (number, title, release length, length in the file)
TRACKS = [("A1", "Second Hand News", 163, 163), ("A2", "Dreams", 254, 254), ("A3", "Never Going Back Again", 122, 122),
          ("A4", "Don't Stop", 191, 191), ("A5", "Go Your Own Way", 218, 218), ("A6", "Songbird", 200, 224),
          ("B1", "The Chain", 270, 270), ("B2", "You Make Loving Fun", 211, 211), ("B3", "I Don't Want to Know", 195, 195),
          ("B4", "Oh Daddy", 234, 234), ("B5", "Gold Dust Woman", 291, 291)]
LEAD, FLIP, TAIL = 4, 12, 5
CUTS = []                  # the 10 cut points, in seconds
_t = LEAD
for i, (n, _, _, fl) in enumerate(TRACKS[:-1]):
    _t += fl
    if n == "A6":
        _t += FLIP / 2
        CUTS.append(_t)
        _t += FLIP / 2
    else:
        CUTS.append(_t)
LENGTH = _t + TRACKS[-1][3] + TAIL
SIDE_CUT = 6               # cut 6 is the side break
CHECK_CUT = 3              # cut 3 found no quiet point near the release's offset
JOB_SUB = "1 split point to check"   # the job's one line under its title, the same on every step


# --------------------------------------------------------------------------------------------------------
# glyphs this app adds (rough; Material Symbols in the build)

_g_base = Pic.g


def _g(self, kind, cx, cy, col=None, s=1.0):
    col = col or self.c["text"]
    k = s
    if kind == "note":         # a track: a music note
        self.circ(cx - 3 * k, cy + 5 * k, 3.2 * k, col)
        self.l(cx - 0.2 * k, cy + 5 * k, cx - 0.2 * k, cy - 8 * k, col, 1.8)
        self.path(f"M{cx-0.2*k},{cy-8*k} L{cx+6*k},{cy-5*k}", stroke=col, sw=1.8)
    elif kind == "wave":       # a long file: a waveform
        for i, a in enumerate((3, 7, 9, 5, 8, 4, 2)):
            x = cx - 9 * k + i * 3 * k
            self.l(x, cy - a * k, x, cy + a * k, col, 1.7, "round")
    elif kind == "layers":     # Batch: stacked layers
        for dy in (-5, 0, 5):
            self.path(f"M{cx-9*k},{cy+dy*k} L{cx},{cy+dy*k-4*k} L{cx+9*k},{cy+dy*k} L{cx},{cy+dy*k+4*k} Z",
                      stroke=col, sw=1.5)
    elif kind == "queue":      # Queue: a list with a play sign
        for dy in (-6, 0, 6):
            self.l(cx - 9 * k, cy + dy * k, cx + (1 if dy < 6 else -2) * k, cy + dy * k, col, 1.8, "round")
        self.path(f"M{cx+3*k},{cy+1*k} L{cx+10*k},{cy+5*k} L{cx+3*k},{cy+9*k} Z", fill=col)
    elif kind == "restore":    # Restore: an arrow coming back round
        self.path(f"M{cx-7*k},{cy-1*k} A{7*k} {7*k} 0 1 0 {cx-3*k},{cy-6*k}", stroke=col, sw=1.9)
        self.path(f"M{cx-1*k},{cy-10*k} L{cx-5*k},{cy-6*k} L{cx-1*k},{cy-2*k}", stroke=col, sw=1.9)
    elif kind == "emptytrash": # Empty Trash: the bin with lines beside it
        self.r(cx - 8 * k, cy - 5 * k, 10 * k, 14 * k, stroke=col, rx=2, sw=1.8)
        self.l(cx - 10 * k, cy - 6 * k, cx + 4 * k, cy - 6 * k, col, 1.8, "round")
        for dy in (-2, 2, 6):
            self.l(cx + 5 * k, cy + dy * k, cx + 10 * k, cy + dy * k, col, 1.6, "round")
    elif kind == "play":
        self.path(f"M{cx-5*k},{cy-7*k} L{cx+7*k},{cy} L{cx-5*k},{cy+7*k} Z", fill=col)
    elif kind == "pause":
        self.r(cx - 6 * k, cy - 7 * k, 4 * k, 14 * k, col, rx=1)
        self.r(cx + 2 * k, cy - 7 * k, 4 * k, 14 * k, col, rx=1)
    elif kind == "addcut":     # a cut line with a +
        self.l(cx - 4 * k, cy - 9 * k, cx - 4 * k, cy + 9 * k, col, 2, "round")
        self.l(cx + 1 * k, cy, cx + 9 * k, cy, col, 2, "round")
        self.l(cx + 5 * k, cy - 4 * k, cx + 5 * k, cy + 4 * k, col, 2, "round")
    elif kind == "rmcut":      # a cut line with a −
        self.l(cx - 4 * k, cy - 9 * k, cx - 4 * k, cy + 9 * k, col, 2, "round")
        self.l(cx + 1 * k, cy, cx + 9 * k, cy, col, 2, "round")
    elif kind == "snap":       # a cut moving into a gap: an arrow onto a line between two waves
        for x0 in (-9, 5):
            for i, a in enumerate((4, 6, 3)):
                self.l(cx + (x0 + i * 2) * k, cy - a * k, cx + (x0 + i * 2) * k, cy + a * k, col, 1.3, "round")
        self.l(cx, cy - 9 * k, cx, cy + 9 * k, col, 2, "round")
    elif kind == "tune":       # silence settings: two sliders
        self.l(cx - 9 * k, cy - 4 * k, cx + 9 * k, cy - 4 * k, col, 1.7, "round")
        self.l(cx - 9 * k, cy + 4 * k, cx + 9 * k, cy + 4 * k, col, 1.7, "round")
        self.circ(cx - 3 * k, cy - 4 * k, 2.6 * k, self.c["bg"], col, 1.7)
        self.circ(cx + 4 * k, cy + 4 * k, 2.6 * k, self.c["bg"], col, 1.7)
    elif kind == "redo":
        self.path(f"M{cx+6*k},{cy-5*k} L{cx-3*k},{cy-5*k} A{5*k} {5*k} 0 0 0 {cx-3*k},{cy+5*k} L{cx+4*k},{cy+5*k}",
                  stroke=col, sw=1.8)
        self.path(f"M{cx+3*k},{cy-9*k} L{cx+7*k},{cy-5*k} L{cx+3*k},{cy-1*k}", stroke=col, sw=1.8)
    elif kind == "disc":       # a release
        self.circ(cx, cy, 9 * k, stroke=col, sw=1.6)
        self.circ(cx, cy, 2.5 * k, stroke=col, sw=1.4)
    elif kind == "cue":        # a CUE sheet: a page with a play mark
        self.path(f"M{cx-7*k},{cy-9*k} L{cx+3*k},{cy-9*k} L{cx+7*k},{cy-5*k} L{cx+7*k},{cy+9*k} L{cx-7*k},{cy+9*k} Z",
                  stroke=col, sw=1.6)
        self.path(f"M{cx-2*k},{cy-3*k} L{cx+3*k},{cy+1*k} L{cx-2*k},{cy+5*k} Z", fill=col)
    elif kind == "tracklist":  # timestamped lines
        for dy in (-5, 0, 5):
            self.l(cx - 9 * k, cy + dy * k, cx - 5 * k, cy + dy * k, col, 1.8, "round")
            self.l(cx - 2 * k, cy + dy * k, cx + 9 * k, cy + dy * k, col, 1.8, "round")
    elif kind == "help":
        self.circ(cx, cy, 8.5 * k, stroke=col, sw=1.7)
        self.t(cx, cy + 4.5 * k, "?", 12 * k, col, "middle", bold=True)
    elif kind == "power":      # Quit
        self.path(f"M{cx-5*k},{cy-6*k} A{8*k} {8*k} 0 1 0 {cx+5*k},{cy-6*k}", stroke=col, sw=1.8)
        self.l(cx, cy - 9 * k, cx, cy - 1 * k, col, 1.8, "round")
    elif kind == "move":       # Move to Group: an arrow into a box
        self.r(cx - 1 * k, cy - 8 * k, 10 * k, 16 * k, stroke=col, rx=2, sw=1.6)
        self.l(cx - 9 * k, cy, cx + 4 * k, cy, col, 1.8, "round")
        self.path(f"M{cx+1*k},{cy-3*k} L{cx+4*k},{cy} L{cx+1*k},{cy+3*k}", stroke=col, sw=1.8)
    elif kind == "warn":       # a small warning triangle
        self.path(f"M{cx},{cy-7*k} L{cx+7.5*k},{cy+6*k} L{cx-7.5*k},{cy+6*k} Z", fill=col)
        self.t(cx, cy + 4.6 * k, "!", 9.5 * k, self.c["bg"], "middle", bold=True)
    elif kind == "tag":
        self.path(f"M{cx-8*k},{cy-8*k} L{cx},{cy-8*k} L{cx+8*k},{cy} L{cx},{cy+8*k} L{cx-8*k},{cy} Z", stroke=col, sw=1.6)
        self.circ(cx - 4 * k, cy - 4 * k, 1.4 * k, col)
    elif kind == "more":       # a screen's own menu: three dots, one above the other
        for dy in (-6, 0, 6):
            self.circ(cx, cy + dy * k, 1.9 * k, col)
    elif kind == "copy":
        self.r(cx - 7 * k, cy - 4 * k, 11 * k, 13 * k, stroke=col, rx=2, sw=1.6)
        self.path(f"M{cx-3*k},{cy-8*k} L{cx+7*k},{cy-8*k} L{cx+7*k},{cy+5*k}", stroke=col, sw=1.6)
    else:
        _g_base(self, kind, cx, cy, col, s)


Pic.g = _g


# --------------------------------------------------------------------------------------------------------
# the frame's parts this app changes

NAVB = 64                  # the bottom navigation bar: an icon over its word
DESTS = [("dl", "Import"), ("queue", "Queue"), ("history", "History"), ("menu", "Menu")]
WAITING = 2                # jobs that need input: the Queue's badge


def nav_bar(p, X, Y, sel=0, waiting=WAITING):
    """The bottom navigation bar on the three main screens [1]: Import · Queue · History · ☰ Menu, each an icon over
    its word, the one in sight on a tinted pill; the Queue's amber badge counts the jobs that need input [2]."""
    c = p.c
    row_y = Y + PH - NAV - NAVB
    slot = PW / 4
    cx = [X + slot * i + slot / 2 for i in range(4)]
    cy = row_y + 22
    p.r(X, row_y, PW, NAVB, c["hdr"])
    for i, (g, lab) in enumerate(DESTS):
        on = i == sel
        if on:
            p.r(cx[i] - 28, cy - 15, 56, 30, c["chipsel"], rx=15)
        p.g(g, cx[i], cy, c["text"], 0.9)
        p.t(cx[i], row_y + 54, lab, 12, c["text"] if on else c["dim"], "middle", bold=on)
    if waiting:
        bx, by = cx[1] + 9, cy - 16          # Material's large badge: 16 high, the error colour, at the icon's corner
        p.r(bx, by, 16, 16, c["cnt"], rx=8)
        p.t(bx + 8, by + 12, str(waiting), 10.5, c["cntfg"], "middle", bold=True)
    return dict(row=row_y, cx=cx, cy=cy)


def bar_buttons(p, X, y, items, h=64, on_sheet=False):
    """A bottom action bar of buttons [9, 27, 32]: one fills the width; with two, the first fits its word and the
    second (filled) takes the rest. items = [(glyph or None, label, kind)]. on_sheet: the tonal buttons take
    sheetbtn, so they stand out from a dark sheet."""
    c = p.c
    xs = []
    if len(items) == 1:
        ws = [PW - 32]
    else:
        w0 = tw(items[0][1], 14) * 1.06 + (60 if items[0][0] else 40)
        ws = [w0, PW - 32 - 10 - w0]
    x = X + 16
    for (g, lab, kind), w in zip(items, ws):
        filled = kind == "filled"
        dim = kind == "dim"
        col = c["onacc"] if filled else c["off"] if dim else c["text"]
        p.r(x, y + 10, w, 44, c["accfill"] if filled else c["sheetbtn"] if on_sheet else c["btn"], rx=22)
        lw = tw(lab, 14.5) * 1.06 + (26 if g else 0)
        lx = x + w / 2 - lw / 2
        if g:
            p.g(g, lx + 9, y + 32, col, 0.8)
            lx += 26
        p.t(lx, y + 37, lab, 14.5, col, bold=True)
        xs.append((x, w))
        x += w + 10
    return xs


def bar_tools(p, X, y, items, h=64, pressed=None):
    """A bottom bar of tools, an icon over a word (AudioLab's edit bar) [16]; items = [(glyph, label, dim)]."""
    c = p.c
    ws = [PW / len(items)] * len(items)
    cxs = []
    x0 = X
    for i, (g, lab, dim) in enumerate(items):
        w = ws[i]
        cx = x0 + w / 2
        x0 += w
        col = c["off"] if dim else c["text"]
        if pressed == i:
            p.r(cx - w / 2 + 4, y + 4, w - 8, h - 8, c["pressed"], c["acc"], rx=12, sw=1.2)
        lines = lab.split("\n")                 # a label of two words over two lines
        p.g(g, cx, y + (24 if len(lines) == 1 else 18), col, 0.85)
        for k, ln in enumerate(lines):
            p.t(cx, y + (50 if len(lines) == 1 else 41 + 13 * k), ln, 11.5, col, "middle")
        cxs.append(cx)
    return cxs


def screen_bottom(p, X, Y, nav=None, bar=None, note=None, waiting=WAITING, pressed=None):
    """The foot of a screen: `bar` (("buttons", items) or ("tools", items)) over the navigation bar on a main screen
    (`nav` = which one) or over the gesture bar on a job's or a pushed screen. Returns where things are."""
    c = p.c
    base = Y + PH - NAV - (NAVB if nav is not None else 0)
    top = base - (64 if bar else 0)
    o = dict(top=top, base=base)
    p._foot = top
    if top < Y + PH - NAV:
        p.r(X, top, PW, Y + PH - top - 24, c["hdr"])
        p.r(X, Y + PH - 40, PW, 40, c["hdr"], rx=24)
        p.l(X, top, X + PW, top, c["line"], 0.8)
    else:
        p.r(X, Y + PH - NAV, PW, NAV - 4, c["bg"])
    if bar:
        kind, items = bar
        if kind == "buttons":
            o["btns"] = bar_buttons(p, X, top, items)
        else:
            o["tools"] = bar_tools(p, X, top, items, pressed=pressed)
    if nav is not None:
        o.update(nav_bar(p, X, Y, nav, waiting))
    if note:
        o["note"] = note_bar(p, X, top - 8, *note)
    return o


def app_bar(p, X, Y, title, sub=None, back=False, actions=()):
    """The top app bar [4]: ← on a job's or a pushed screen, the title with one line under it, the screen's own
    actions at its right. actions = [("icon", glyph, on) or ("btn", glyph, label)] in reading order."""
    c = p.c
    cy = Y + SB + TITLE / 2
    ws = [40 if a[0] == "icon" else tw(a[2], 14) * 1.06 + 50 for a in actions]
    right = sum(ws) + 4 * len(ws)
    title_row(p, X, Y, title, sub, right=right, lead="back" if back else None)
    x = X + PW - 8
    xs = []
    for a, w in zip(reversed(actions), reversed(ws)):
        x -= w
        if a[0] == "icon":
            p.g(a[1], x + w / 2, cy, c["text"] if a[2] else c["off"], 0.85)
        else:
            p.r(x, cy - 17, w, 34, c["btn"], rx=17)
            p.g(a[1], x + 20, cy, c["text"], 0.75)
            p.t(x + 36, cy + 5, a[2], 14, c["text"], bold=True)
        xs.insert(0, (x, w))
        x -= 4
    return dict(cy=cy, xs=xs)


def frame_btn(p, x, cy, glyph, on=True, w=40):
    c = p.c
    p.r(x, cy - 16, w, 32, stroke=c["frame"], rx=16, sw=1.2)
    p.g(glyph, x + w / 2, cy, c["text"] if on else c["off"], 0.8)


def steps(p, X, y, sel, items=("Split", "Release", "Tags"), dot=None):
    """A job's steps as one switch under its title (Cash Flow's Payments | Balances) [9]; a dot on a step that
    needs a look."""
    c = p.c
    x, w, h = X + 12, PW - 24, 38
    p.r(X, y - 8, PW, h + 16, c["bg"])
    p.r(x, y, w, h, stroke=c["frame"], rx=h / 2, sw=1.1)
    part = w / len(items)
    p.r(x + sel * part, y, part, h, c["chipsel"], rx=h / 2)
    for i in range(1, len(items)):
        if i != sel and i != sel + 1:
            p.l(x + part * i, y + 8, x + part * i, y + h - 8, c["frame"], 1)
    for i, lab in enumerate(items):
        cx = x + part * i + part / 2
        lw = tw(lab, 14) * 1.12 + (20 if i == sel else 0)
        lx = cx - lw / 2
        if i == sel:
            p.g("check", lx + 6, y + h / 2, c["text"], 0.7)
            lx += 20
        p.t(lx, y + h / 2 + 5, lab, 14, bold=(i == sel))
        if dot == i:
            p.circ(lx + tw(lab, 14) * 1.12 + 7, y + h / 2 - 5, 4.5, c["warn"])
    return y + h


def cover(p, x, y, s, known=True):
    """A cover: the release's (a disc on a tinted tile) or none yet (a note on grey)."""
    c = p.c
    p.r(x, y, s, s, c["chipsel"] if known else c["btn"], rx=6)
    p.g("disc" if known else "note", x + s / 2, y + s / 2, c["dim"], s / 30)


def chip(p, x, y, label, col=None, bg=None, h=22, size=11.5, bold=True, stroke=None):
    c = p.c
    w = tw(label, size) * 1.08 + 18
    p.r(x, y, w, h, bg or c["btn"], stroke, rx=h / 2, sw=1)
    p.t(x + w / 2, y + h / 2 + size * 0.36, label, size, col or c["text"], "middle", bold=bold)
    return w


def score_pill(p, x_right, y, score):
    """A release's score out of 100 [20]: a number, tinted when it clears the auto-pick level."""
    c = p.c
    s = str(score)
    w = 44
    hi = score >= 85
    p.r(x_right - w, y, w, 30, c["chipsel"] if hi else c["btn"], rx=15)
    p.t(x_right - w / 2, y + 21, s, 16, c["text"] if hi else c["dim"], "middle", bold=True)
    p.t(x_right - w / 2, y + 44, "of 100", 10.5, c["faint"], "middle")


def bar(p, x, y, w, frac, h=4):
    c = p.c
    p.r(x, y, w, h, c["line"], rx=h / 2)
    p.r(x, y, w * frac, h, c["acc"], rx=h / 2)


# --------------------------------------------------------------------------------------------------------
# the waveform

def amp(t):
    """A made-up loudness (0..1) at t seconds: music between the cuts, quiet in the gaps, vinyl crackle in the flip."""
    base = 0.55 + 0.25 * math.sin(t / 23.0) * math.sin(t / 7.3) + 0.15 * math.sin(t * 1.7) * math.sin(t * 0.37)
    for i, ct in enumerate(CUTS, 1):
        d = abs(t - ct)
        if i == SIDE_CUT:
            if d < FLIP / 2:
                return 0.06 + 0.05 * (math.sin(t * 9.1) > 0.85)
        elif i == CHECK_CUT:
            if d < 2.5:
                base *= 0.55 + 0.12 * d          # Never Going Back Again runs straight into Don't Stop
        elif d < 1.1:
            return 0.03
        elif d < 2.6:
            base *= (d - 1.1) / 1.5
    if t < LEAD - 0.5 or t > LENGTH - TAIL + 0.5:
        return 0.04
    return max(0.05, min(1.0, base))


def wave(p, x, y, w, h, t0, t1, step=2.0, col=None, sel=None):
    """Bars of loudness from t0 to t1 across w dp; `sel` (a, b) draws that stretch in the selected colour."""
    c = p.c
    n = int(w / step)
    for i in range(n):
        t = t0 + (t1 - t0) * (i + 0.5) / n
        a = amp(t) * (h / 2 - 2)
        xx = x + i * step + step / 2
        cc = c["wavesel"] if sel and sel[0] <= t <= sel[1] else (col or c["wave"])
        p.l(xx, y + h / 2 - a, xx, y + h / 2 + a, cc, step * 0.7)


def overview(p, X, y, selected=CHECK_CUT, zoom=(None, None), flagged=True):
    """The whole file with its numbered cuts [10] and the side break [16]; the zoomed stretch bracketed."""
    c = p.c
    x0, w, h = X + 16, PW - 32, 44
    p.t(x0, y + 12, "Whole file", 12, c["dim"])
    p.t(x0 + w, y + 12, fmt(LENGTH), 12, c["dim"], "end")
    wy = y + 38
    wave(p, x0, wy, w, h, 0, LENGTH, step=1.5)
    tx = lambda t: x0 + w * t / LENGTH
    if zoom[0] is not None:
        a, b = tx(zoom[0]), tx(zoom[1])
        p.r(a - 1, wy - 2, b - a + 2, h + 4, stroke=c["acc"], rx=3, sw=1.4)
    for i, ct in enumerate(CUTS, 1):
        cx = tx(ct)
        if i == SIDE_CUT:
            p.r(cx - 3, wy - 2, 6, h + 4, c["bg"])
            p.l(cx, wy - 4, cx, wy + h + 4, c["text"], 2.2)
            p.t(cx + 4, wy + h + 15, "Side B", 10.5, c["text"], bold=True)
            p.t(cx - 4, wy + h + 15, "Side A", 10.5, c["dim"], "end")
            ry = wy - 12                         # the side break keeps its number; its line stays heavier [16]
            p.circ(cx, ry, 7, c["bg"], c["text"], 1.6)
            p.t(cx, ry + 3.6, str(i), 9.5, c["text"], "middle", bold=True)
            continue
        col = c["warn"] if (i == CHECK_CUT and flagged) else c["accfill"] if i == selected else c["dim"]
        p.l(cx, wy, cx, wy + h, col, 1.6 if i == selected else 1.1)
        ry = wy - 12 - (8 if i in (3, 8) else 0)
        warn = i == CHECK_CUT and flagged     # a flagged cut: an amber ring and number, never a filled orange disc
        p.circ(cx, ry, 7, c["warnbg"] if warn else col if i == selected else c["bg"], col, 2.0 if warn else 1.3)
        p.t(cx, ry + 3.6, str(i), 9.5, col if warn else c["onacc"] if i == selected else col, "middle", bold=True)
    return wy + h + 20


def zoom_strip(p, X, y, cut=CHECK_CUT, offset=0.0, flagged=True, span=6.0):
    """The stretch around the selected cut [11]: its handle, numbered [10], the ±10 s it searched for silence and,
    for a cut it couldn't place, Check this cut [12]."""
    c = p.c
    x0, w, h = X + 16, PW - 32, 96
    ct = CUTS[cut - 1] + offset
    t0, t1 = ct - span, ct + span
    tx = lambda t: x0 + w * (t - t0) / (t1 - t0)
    p.r(x0, y, w, h, c["surf"], rx=8)
    a, b = tx(ct - 5), tx(ct + 5)
    p.r(a, y, b - a, h, c["band"])
    wave(p, x0 + 2, y + 6, w - 4, h - 12, t0, t1, step=3.0)
    col = c["warn"] if flagged else c["accfill"]
    cx = tx(ct)
    p.l(cx, y - 6, cx, y + h, col, 2.4)
    if flagged:                        # amber ring and number (the Check Split Point colour), unlike the orange notes
        p.circ(cx, y - 12, 11, c["warnbg"], col, 2.4)
        p.t(cx, y - 7.6, str(cut), 12.5, col, "middle", bold=True)
    else:
        p.circ(cx, y - 12, 11, col)
        p.t(cx, y - 7.6, str(cut), 12.5, c["onacc"], "middle", bold=True)
    for k in range(-6, 7, 3):          # a time every 3 s
        tt = ct + k
        xx = tx(tt)
        p.l(xx, y + h, xx, y + h + 4, c["faint"], 1)
        p.t(xx, y + h + 16, fmt(tt), 10.5, c["faint"], "middle")
    if flagged:
        cw = tw("Check Split Point", 12) * 1.08 + 30
        p.r(cx + 16, y - 22, cw, 22, c["warnbg"], c["warn"], rx=11, sw=1)
        p.g("warn", cx + 28, y - 11, c["warn"], 0.75)
        p.t(cx + 38, y - 6.5, "Check Split Point", 12, c["warn"], bold=True)
    return y + h + 22


def cut_line(p, X, y, cut=CHECK_CUT, flagged=True, offset=0.0):
    """Under the strip [15]: ‹ › to the cut before and after around which cut, where and why; then the nudges
    (−0.1 s, +0.1 s: MP3 Cutter's steppers) either side of one big Play across the cut (2 s each side)."""
    c = p.c
    a, b = TRACKS[cut - 1][0], TRACKS[cut][0]
    p.g("chevl", X + 32, y + 20, c["text"], 0.9)
    p.g("chevr", X + PW - 32, y + 20, c["text"], 0.9)
    p.t(X + PW / 2, y + 15, f"Split point {cut} · {fmt(CUTS[cut - 1] + offset, True)}", 14.5, bold=True, anchor="middle")
    sub = "no silence within 10 s" if flagged else f"between {a} and {b}"
    p.t(X + PW / 2, y + 34, sub, 12, c["warn"] if flagged else c["dim"], "middle")
    y += 46
    cx = X + PW / 2
    for lab, x in (("− 0.1 s", cx - 132), ("+ 0.1 s", cx + 52)):
        p.r(x, y + 6, 80, 36, stroke=c["line"], rx=18, sw=1.2)
        p.t(x + 40, y + 29, lab, 13.5, c["text"], "middle", bold=True)
    p.circ(cx, y + 24, 24, c["accfill"])
    p.g("play", cx + 1.5, y + 24, c["onacc"], 0.95)
    return y + 50


CUT_TOOLS = [("addcut", "Add\nSplit Point", False), ("rmcut", "Remove\nSplit Point", False), ("snap", "Snap to\nSilence", False),
             ("tune", "Detect\nSilence…", False)]


def track_rows(p, X, y, rows, y_end, off_tip=False):
    """Each track's number, title and length [20]; a length far from the release's is in the warning colour, its
    figures in the long-press tooltip; a side's first track starts with the side's name [19]."""
    c = p.c
    hit = None
    for n, title, rel, fl in rows:
        if n == "B1":
            if y + 30 > y_end:
                break
            p.t(X + 20, y + 22, "Side B", 12.5, c["dim"], bold=True)
            p.l(X + 76, y + 18, X + PW - 20, y + 18, c["line"])
            y += 30
        if y + 40 > y_end + 30:
            break
        off = abs(fl - rel) > 10
        p.r(X + 16, y + 9, 32, 22, c["btn"], rx=6)
        p.t(X + 32, y + 24, n, 12, c["text"], "middle", bold=True)
        p.t(X + 58, y + 25, title, 14.5, maxw=PW - 140)
        if off:
            p.g("warn", X + PW - 74, y + 20, c["warn"], 0.75)
            hit = (X + PW - 40, y)
        p.t(X + PW - 20, y + 25, fmt(fl), 14.5, c["warn"] if off else c["dim"], "end", bold=off)
        y += 40
    return y, hit


def job_bar(p, X, Y, sub, title=ALBUM, undo=None):
    """A job's own screen: ← back to where it was opened, its album and one line, then Undo and Redo on the Cuts
    step [17] and ⋮, the job's own menu [18]."""
    acts = ([("icon", "undo", True), ("icon", "redo", False)] if undo else []) + [("icon", "more", True)]
    return app_bar(p, X, Y, title, sub, back=True, actions=acts)


def waveform_tab(p, X, Y, scroll=0, snapped=False, note=None, pressed=None):
    """The Cuts step of a long file's job (spec §4): the waveform block stays put, the track rows scroll under it,
    the cut tools sit at the foot where the thumb is."""
    c = p.c
    o = {}
    y = Y + TOP + 8
    block = 8 + 38 + 12 + 102 + 24 + 118 + 96 + 4
    p.r(X, Y + TOP, PW, PH - TOP, c["bg"])
    foot = Y + PH - NAV - 64
    ry = Y + TOP + block - scroll
    rows_end, hit = track_rows(p, X, ry, TRACKS, foot - 4)
    o["rows"] = ry
    o["hit"] = hit
    p.r(X, Y + TOP, PW, block, c["bg"])
    p.l(X, Y + TOP + block, X + PW, Y + TOP + block, c["line"], 0.8)
    o["steps"] = y
    steps(p, X, y, 0, dot=None if snapped else 0)
    y += 38 + 12
    off = 1.2 if snapped else 0.0
    o["ov"] = y
    y = overview(p, X, y, zoom=(CUTS[CHECK_CUT - 1] - 6, CUTS[CHECK_CUT - 1] + 6), flagged=not snapped)
    y += 24
    o["zoom"] = y
    y = zoom_strip(p, X, y, offset=off, flagged=not snapped)
    o["line"] = y
    y = cut_line(p, X, y, flagged=not snapped, offset=off)
    o["play"] = y - 26
    status_bar(p, X, Y)
    o["bar"] = job_bar(p, X, Y, "all split points checked" if snapped else JOB_SUB, undo=True)
    o["b"] = screen_bottom(p, X, Y, bar=("tools", CUT_TOOLS), note=note, pressed=pressed)
    o["tools"] = o["b"]["top"]
    return o


# --------------------------------------------------------------------------------------------------------
# the pictures

WAYS = [("wave", "Split One Long File", "An album, a vinyl side or a mix, or its CUE"),
        ("note", "Tag Tracks", "One or many single tracks that need their tags"),
        ("layers", "Batch", "A folder of both kinds, sorted into albums")]


def ways_in(p, X, y, bg=None):
    """The three ways in [6]: large rows on the empty Import, the same rows in + Add's sheet."""
    c = p.c
    for g, t, sub in WAYS:
        p.r(X + 12, y, PW - 24, 60, bg or c["card"], c["line"], rx=14, sw=0.8)
        p.r(X + 24, y + 12, 36, 36, c["btn"], rx=10)
        p.g(g, X + 42, y + 30, c["text"], 0.85)
        p.t(X + 72, y + 27, t, 15, bold=True)
        p.t(X + 72, y + 46, sub, 12, c["dim"], maxw=PW - 110)
        p.g("chev", X + PW - 30, y + 30, c["dim"], 0.7)
        y += 68
    return y


def import_tab(p, X, Y, note=None, empty=False):
    c = p.c
    o = {}
    status_bar(p, X, Y)
    if empty:
        app_bar(p, X, Y, "Import", "Nothing added yet")
        y = Y + TOP + 16
        o["choices"] = y
        y = ways_in(p, X, y)
        y += 24
        o["empty"] = y
        for k, ln in enumerate(("Or share files to Remixer from any app.",
                                "What you add shows here, with what it is",
                                "and the tags read from its name.")):
            p.t(X + PW / 2, y + 16 + 20 * k, ln, 13, c["dim"], "middle")
        o["b"] = screen_bottom(p, X, Y, nav=0, waiting=0)
        return o
    o["bar"] = app_bar(p, X, Y, "Import", "4 added · 2 h 5 min in all", actions=[("btn", "plus", "Add")])
    y = Y + TOP + 8
    o["added"] = y
    rows = [("wave", LONG_FILE, f"Long file · {fmt(LENGTH)}", "Fleetwood Mac · Rumours · 1977", False),
            ("wave", "Kind of Blue / Side A.mp3, Side B.mp3", "2 sides of one album · 45:44", "Miles Davis · Kind of Blue",
             False),
            ("layers", "Music/To sort", "Batch · 23 tracks in 3 folders", "from their tags: The Beatles, Queen, ABBA", False),
            ("note", "track07.mp3", "Track · 3:58", "No tags: identified by fingerprint", True)]
    o["rows"] = []
    for g, name, kind, hint, nohint in rows:
        nl = wrap(name, 14, PW - 88)
        h = 62 + 18 * len(nl)
        p.r(X + 24, y + 12, 36, 36, c["btn"], rx=10)
        p.g(g, X + 42, y + 30, c["dim"], 0.8)
        for k, ln in enumerate(nl):
            p.t(X + 72, y + 26 + 18 * k, ln, 14)
        yy = y + 26 + 18 * len(nl)
        p.t(X + 72, yy, kind, 12.5, c["dim"])
        p.g("tag", X + 79, yy + 15, c["faint"] if nohint else c["acc"], 0.55)
        p.t(X + 90, yy + 19, hint, 12.5, c["faint"] if nohint else c["text"], italic=nohint, maxw=PW - 112)
        o["rows"].append(y)
        y += h
        p.l(X + 72, y - 4, X + PW - 16, y - 4, c["line"], 0.6)
    o["b"] = screen_bottom(p, X, Y, nav=0,
                           bar=("buttons", [("close", "Clear All", "tonal"), ("play", "Start 4 Jobs", "filled")]),
                           note=note)
    return o


def add_sheet(p, X, Y):
    """+ Add in Import's top bar once files are added: the same three ways in [5, 6]."""
    h = 30 + 48 + len(WAYS) * 68 + 8
    top = Y + PH - INSET - h
    sheet_top(p, X, top, "Add")
    ways_in(p, X, top + 70, bg=p.c["bg"])
    return top


def nav_badges(p, b):
    """The navigation bar's rows: the bar [1], the Queue's count [2], ☰ Menu [3]."""
    cx, cy = b["cx"], b["cy"]
    p.badge(cx[0] - 26, cy - 14, 1)
    p.badge(cx[1] + 40, cy + 30, 2)
    p.badge(cx[3] + 24, cy - 14, 3)


def import_(c):
    p = new_pic(c, 2)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "Import with files added: the list takes the room; Start at the thumb, + Add at the top"))
    o = import_tab(p, X, Y)
    x, w = o["bar"]["xs"][0]
    p.badge(x + w - 2, o["bar"]["cy"] - 18, 5)
    p.badge(X + 108, Y + SB + 10, 4)
    p.badge(X + 14, o["rows"][0] + 14, 7)
    p.badge(X + PW - 40, o["rows"][0] + 74, 8)
    bx, bw = o["b"]["btns"][1]
    p.badge(bx + bw - 6, o["b"]["top"] + 10, 9)
    nav_badges(p, o["b"])
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "+ Add: the same three ways to add, as a sheet"))
    import_tab(p, X, Y)
    scrim(p, X, Y)
    top = add_sheet(p, X, Y)
    p.badge(X + PW - 30, top + 40, 5)
    p.badge(X + 14, top + 76, 6)
    gesture_bar(p, X, Y)
    save(p, "import")


def waveform(c):
    p = new_pic(c, 2)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "A long file's job, opened from its Queue card; Split: split point 3 found no silence near "
                          "the release's offset"))
    o = waveform_tab(p, X, Y)
    p.badge(X + 12, Y + SB + 12, 10)
    xs = o["bar"]["xs"]
    p.badge(xs[0][0] + 4, o["bar"]["cy"] - 16, 17)
    p.badge(xs[2][0] + 36, o["bar"]["cy"] - 16, 18)
    p.badge(X + 14, o["steps"] + 4, 11)
    p.badge(X + 14, o["ov"] + 30, 12)
    p.badge(X + PW - 70, o["ov"] + 90, 19)
    p.badge(X + 12, o["zoom"] + 20, 13)
    p.badge(X + PW - 18, o["zoom"] - 18, 14)
    p.badge(X + PW / 2 + 40, o["play"] - 20, 15)
    vb(p, X + 12, o["rows"] + 14, 20)
    p.badge(X + 14, o["tools"] + 10, 16)
    p.badge(X + PW - 14, o["tools"] + 10, 21)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "After Snap to Silence: note with Undo; rows scrolled to Side B; "
                          "long press on A6's length"))
    o = waveform_tab(p, X, Y, scroll=150, snapped=True, note=("Split point 3 moved 1.2 s into silence", "Undo"))
    hx, hy = o["hit"]
    tooltip(p, X + PW - 12, hy + 2, ["A6 Songbird: 3:44 in the file", "the release says 3:20 (24 s longer)"])
    p.badge(X + PW - 16, o["b"]["note"] - 2, 39)
    p.badge(X + 14, hy + 4, 40)
    gesture_bar(p, X, Y)
    save(p, "waveform")


# the Release step

CANDS = [("Rumours", f"{ARTIST} · 1977", "12″ Vinyl · 11 tracks", 96),
         ("Rumours (Super Deluxe)", f"{ARTIST} · 2013", "3 CD + DVD + 12″ · 38 tracks", 71),
         ("Greatest Hits", f"{ARTIST} · 1988", "CD · 16 tracks", 34),
         ("Dreams", f"{ARTIST} · 1977", "7″ single · 2 tracks", 22)]
EDITIONS = [("GB · 1977 · Warner Bros. K 56344", "12″ Vinyl", True), ("US · 1977 · Warner Bros. BSK 3010", "12″ Vinyl", False),
            ("DE · 1977 · Warner Bros. WB 56 344", "12″ Vinyl", False), ("US · 1987 · Warner Bros. 3010-2", "CD", False)]


def hints_card(p, X, y):
    """The hints read from the file's name and tags, editable: a change searches again [22]."""
    c = p.c
    p.t(X + 20, y + 14, "Tags from the file name", 12.5, c["dim"], bold=True)
    p.t(X + PW - 20, y + 14, "1977 · vinyl", 12.5, c["dim"], "end")
    fw = (PW - 48) / 2
    field(p, X + 16, y + 30, fw, "Artist", ARTIST, h=44, bg=c["bg"])
    field(p, X + 32 + fw, y + 30, fw, "Album", ALBUM, h=44, bg=c["bg"])
    return y + 86


def cand_card(p, X, y, cand, expanded=False):
    c = p.c
    title, sub, media, score = cand
    h = 76 + (36 + 34 * len(EDITIONS) + 6 if expanded else 0)
    p.r(X + 12, y, PW - 24, h, c["card"], c["acc"] if expanded else c["line"], rx=14, sw=1.4 if expanded else 0.8)
    cover(p, X + 24, y + 12, 52)
    p.t(X + 88, y + 28, title, 15, bold=True, maxw=PW - 160)
    p.t(X + 88, y + 47, sub, 12.5, c["dim"], maxw=PW - 160)
    p.t(X + 88, y + 65, media, 12.5, c["dim"], maxw=PW - 160)
    score_pill(p, X + PW - 24, y + 14, score)
    o = dict(top=y, h=h)
    if expanded:
        yy = y + 80
        p.l(X + 24, yy, X + PW - 24, yy, c["line"], 0.8)
        p.t(X + 24, yy + 22, f"Pick the version · {len(EDITIONS)} versions", 12.5, c["dim"], bold=True)
        o["ed"] = yy
        yy += 32
        for lab, med, on in EDITIONS:
            radio(p, X + 36, yy + 16, on)
            p.t(X + 56, yy + 21, lab, 13, maxw=PW - 150)
            p.t(X + PW - 28, yy + 21, med, 12.5, c["dim"], "end")
            yy += 34
    return o


def release_tab(p, X, Y):
    """The Release step with every release, best first; the one tapped opens with its editions [23, 25]."""
    c = p.c
    o = {}
    y = Y + TOP + 8
    p.r(X, Y + TOP, PW, PH - TOP, c["bg"])
    o["steps"] = y
    steps(p, X, y, 1, dot=0)
    y += 38 + 10
    o["hints"] = y
    y = hints_card(p, X, y)
    y += 6
    p.t(X + 20, y + 14, "4 releases, best first · tap one to pick it", 12.5, c["dim"])
    y += 24
    o["cards"] = []
    for i, cand in enumerate(CANDS):
        r = cand_card(p, X, y, cand, expanded=(i == 0))
        o["cards"].append(r)
        y += r["h"] + 8
    status_bar(p, X, Y)
    o["bar"] = job_bar(p, X, Y, JOB_SUB)
    o["b"] = screen_bottom(p, X, Y, bar=("buttons", [(None, "Compare Lengths", "tonal"),
                                                     ("check", "Use This Release", "filled")]))
    return o


def release_found_tab(p, X, Y):
    """The Release step when it picked one by itself: that release as one big answer, as a song-finder shows its
    match [24]; the others in short rows under it, a tap opens the full list."""
    c = p.c
    o = {}
    y = Y + TOP + 8
    p.r(X, Y + TOP, PW, PH - TOP, c["bg"])
    o["steps"] = y
    steps(p, X, y, 1, dot=0)
    y += 38 + 16
    o["found"] = y
    s = 132
    cover(p, X + PW / 2 - s / 2, y, s)
    y += s + 14
    p.t(X + PW / 2, y + 18, ALBUM, 21, bold=True, anchor="middle")
    p.t(X + PW / 2, y + 40, f"{ARTIST} · 1977", 14, c["dim"], "middle")
    p.t(X + PW / 2, y + 60, "GB · Warner Bros. K 56344 · 12″ Vinyl · 11 tracks", 12.5, c["dim"], "middle")
    y += 74
    lab = "Best match · score 96, ahead by 25"
    w = tw(lab, 12.5) * 1.08 + 40
    p.r(X + PW / 2 - w / 2, y, w, 28, c["chipsel"], rx=14)
    p.g("check", X + PW / 2 - w / 2 + 18, y + 14, c["text"], 0.65)
    p.t(X + PW / 2 - w / 2 + 32, y + 18.5, lab, 12.5, c["text"], bold=True)
    o["chip"] = y
    y += 44
    p.t(X + 20, y + 14, "Other releases · 3", 12.5, c["dim"], bold=True)
    o["others"] = y
    y += 22
    for title, sub, media, score in CANDS[1:]:
        cover(p, X + 20, y + 8, 36)
        p.t(X + 68, y + 24, title, 14.5, maxw=PW - 140)
        p.t(X + 68, y + 42, f"{sub.split(' · ')[1]} · {media}", 12, c["dim"], maxw=PW - 140)
        p.t(X + PW - 24, y + 31, str(score), 15, c["dim"], "end", bold=True)
        y += 52
    status_bar(p, X, Y)
    o["bar"] = job_bar(p, X, Y, JOB_SUB)
    o["b"] = screen_bottom(p, X, Y, bar=("buttons", [(None, "Compare Lengths", "tonal")]))
    return o


def compare_sheet(p, X, Y):
    """Compare Lengths: the release's tracks beside the file's pieces, in order [26]."""
    c = p.c
    rows = TRACKS
    h = 96 + 28 + 30 * (len(rows) + 1) + 6 + 56
    top = Y + PH - INSET - h
    sheet_top(p, X, top, "Rumours · GB 1977 · 12″ Vinyl",
              "Score 96: fingerprints 10 of 11 · lengths · file name")
    y = top + 92
    cols = (X + 24, X + PW - 128, X + PW - 72, X + PW - 24)
    p.t(cols[0], y + 14, "Track", 12, c["dim"], bold=True)
    p.t(cols[1], y + 14, "Release", 12, c["dim"], "end", bold=True)
    p.t(cols[2], y + 14, "This file", 12, c["dim"], "end", bold=True)
    p.t(cols[3], y + 14, "Off", 12, c["dim"], "end", bold=True)
    y += 24
    p.l(X + 20, y, X + PW - 20, y, c["line"])
    for n, t, rel, fl in rows:
        if n == "B1":
            p.t(cols[0], y + 20, "Side B", 12, c["dim"], bold=True)
            y += 30
        off = fl - rel
        warn = abs(off) > 10
        p.t(cols[0], y + 20, f"{n}  {t}", 13, maxw=cols[1] - cols[0] - 34)
        p.t(cols[1], y + 20, fmt(rel), 13, c["dim"], "end")
        p.t(cols[2], y + 20, fmt(fl), 13, c["warn"] if warn else c["text"], "end", bold=warn)
        p.t(cols[3], y + 20, f"+{off} s" if off else "—", 13, c["warn"] if warn else c["faint"], "end", bold=warn)
        y += 30
    y += 12
    buttons_right(p, X, y, [("Close", "text"), ("Use This Release", "filled")])
    return top


def candidates(c):
    p = new_pic(c, 3)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "Release, the best match used automatically: one big answer, its score in words; "
                          "the others under it"))
    o = release_found_tab(p, X, Y)
    p.badge(X + 14, o["steps"] + 4, 11)
    p.badge(X + PW / 2 + 80, o["found"] + 10, 24)
    p.badge(X + 156, o["others"] + 9, 23)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "None far enough ahead, or a tap on another: every release best first, the one tapped "
                          "open"))
    o = release_tab(p, X, Y)
    p.badge(X + PW / 2 + 40, o["hints"] + 8, 22)
    c0 = o["cards"][0]
    p.badge(X + PW - 14, c0["top"] + 10, 23)
    p.badge(X + PW - 20, c0["ed"] + 16, 25)
    b = o["b"]["btns"]
    p.badge(b[0][0] + 6, o["b"]["top"] + 10, 26)
    p.badge(b[1][0] + b[1][1] - 6, o["b"]["top"] + 10, 27)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "Compare Lengths: its tracks beside the file's pieces"))
    release_tab(p, X, Y)
    scrim(p, X, Y)
    top = compare_sheet(p, X, Y)
    p.badge(X + PW - 26, top + 40, 26)
    gesture_bar(p, X, Y)
    save(p, "candidates")


# the Tags step

def tags_head(p, X, y, title=ALBUM, sub="Fleetwood Mac · 1977 · GB · 12″ Vinyl", count="11 tracks · 1 unmatched",
              folder="Music/Fleetwood Mac/Rumours (1977)/"):
    """The release, its cover at the chosen size [24], and where the files go [27]."""
    c = p.c
    cover(p, X + 16, y, 76)
    p.t(X + 106, y + 18, title, 17, bold=True, maxw=PW - 124)
    p.t(X + 106, y + 38, sub, 12.5, c["dim"], maxw=PW - 124)
    p.t(X + 106, y + 56, count, 12.5, c["warn"] if "unmatched" in count else c["dim"], maxw=PW - 124)
    w = chip(p, X + 106, y + 64, "Cover 500 px ▾", bg=c["btn"], h=24, size=12)
    y += 92
    p.g("folder", X + 28, y + 12, c["dim"], 0.7)
    p.t(X + 44, y + 17, folder, 12.5, c["dim"], maxw=PW - 64)
    return y + 30


def tag_row(p, X, y, n, title, length, fname, unmatched=False):
    c = p.c
    if unmatched:
        h = 108
        p.r(X + 12, y, PW - 24, h, c["warnbg"], c["warn"], rx=12, sw=1)
        p.r(X + 22, y + 11, 32, 22, c["btn"], rx=6)
        p.t(X + 38, y + 26, n, 12, c["text"], "middle", bold=True)
        p.t(X + 64, y + 27, "Unmatched", 14.5, c["warn"], bold=True)
        p.t(X + PW - 26, y + 27, length, 14, c["warn"], "end", bold=True)
        p.t(X + 64, y + 46, "Not tagged from the release", 12.5, c["dim"])
        p.t(X + 64, y + 64, fname, 12.5, c["dim"], maxw=PW - 100)
        button(p, X + PW - 26 - (tw("Match to Track…", 14) + 36), y + 70, "Match to Track…", "outlined", h=32)
        return y + h + 6
    h = 52
    p.r(X + 22, y + 9, 32, 22, c["btn"], rx=6)
    p.t(X + 38, y + 24, n, 12, c["text"], "middle", bold=True)
    p.t(X + 64, y + 25, title, 14.5, maxw=PW - 130)
    p.t(X + PW - 26, y + 25, length, 13.5, c["dim"], "end")
    p.t(X + 64, y + 43, fname, 12, c["dim"], maxw=PW - 100)
    p.l(X + 64, y + h - 1, X + PW - 20, y + h - 1, c["line"], 0.6)
    return y + h


def tags_tab(p, X, Y, note=None):
    c = p.c
    o = {}
    p.r(X, Y + TOP, PW, PH - TOP, c["bg"])
    y = Y + TOP + 8
    o["steps"] = y
    steps(p, X, y, 2, dot=0)
    y += 38 + 14
    o["head"] = y
    y = tags_head(p, X, y)
    o["rows"] = y
    for i, (n, t, rel, fl) in enumerate(TRACKS[:7]):
        if n == "A6":
            o["un"] = y
            y = tag_row(p, X, y, n, t, fmt(fl), "06 Track 6.mp3", unmatched=True)
        else:
            y = tag_row(p, X, y, n, t, fmt(rel), f"{i + 1:02d} {t}.mp3")
    status_bar(p, X, Y)
    o["bar"] = job_bar(p, X, Y, JOB_SUB)
    o["b"] = screen_bottom(p, X, Y, bar=("buttons", [("tag", "Split and Write Tags", "filled")]), note=note)
    return o


BEATLES = [("1", "Come Together", "4:20", "01 Come Together.mp3"), ("2", "Something", "3:03", "02 Something.mp3"),
           ("3", "Maxwell's Silver Hammer", "3:27", "03 Maxwell's Silver Hammer.mp3"),
           ("7", "Here Comes the Sun", "3:05", "07 Here Comes the Sun.mp3"), ("10", "Sun King", "2:26", "10 Sun King.mp3"),
           ("16", "The End", "2:20", "16 The End.mp3")]
OLDNEW = [("Title", "come together", "Come Together"), ("Artist", "Beatles", "The Beatles"),
          ("Album", None, "Abbey Road"), ("Track", "01", "1 of 17"), ("Date", "2009", "1969-09-26"),
          ("Cover", None, "500 px, from the release")]


def tags_tracks_tab(p, X, Y, pressed=None):
    """A group of loose tracks (Tag Tracks or a batch group): the same Tags step, old → new per changed field [25]."""
    c = p.c
    o = {}
    p.r(X, Y + TOP, PW, PH - TOP, c["bg"])
    y = Y + TOP + 8
    o["steps"] = y
    steps(p, X, y, 1, items=("Release", "Tags"))
    y += 38 + 14
    y = tags_head(p, X, y, "Abbey Road", "The Beatles · 1969 · GB · 12″ Vinyl", "6 of 17 tracks · tagged as copies",
                  "Music/The Beatles/Abbey Road (1969)/")
    o["rows"] = []
    for i, (n, t, ln, fn) in enumerate(BEATLES):
        o["rows"].append(y)
        if i == 0:
            p.r(X + 12, y, PW - 24, 58 + 26 * len(OLDNEW) + 34, c["card"], c["line"], rx=12, sw=0.8)
            p.r(X + 22, y + 9, 32, 22, c["btn"], rx=6)
            p.t(X + 38, y + 24, n, 12, c["text"], "middle", bold=True)
            p.t(X + 64, y + 25, t, 14.5, maxw=PW - 130)
            p.t(X + PW - 26, y + 25, ln, 13.5, c["dim"], "end")
            p.t(X + 64, y + 43, fn, 12, c["dim"], maxw=PW - 100)
            yy = y + 58
            o["old"] = yy
            for f, old, new in OLDNEW:
                p.t(X + 64, yy + 17, f, 12.5, c["dim"])
                ox = X + 120
                if old:
                    p.t(ox, yy + 17, old, 12.5, c["faint"], strike=True)
                    ox += max(tw(old, 12.5) * 1.08, 14) + 6
                else:
                    p.t(ox, yy + 17, "none", 12.5, c["faint"], italic=True)
                    ox += tw("none", 12.5) * 1.08 + 6
                p.t(ox, yy + 17, "→", 12.5, c["dim"])
                p.t(ox + 18, yy + 17, new, 12.5, c["text"], bold=True, maxw=X + PW - 30 - ox - 18)
                yy += 26
            p.t(X + 64, yy + 17, "and 11 more: MusicBrainz IDs, label, ISRC …", 12.5, c["dim"])
            p.t(X + 64, yy + 17 + 0, "", 12.5)
            y = yy + 34
            continue
        if pressed == i:
            p.r(X + 4, y + 2, PW - 8, 48, c["pressed"], rx=10)
        y = tag_row(p, X, y, n, t, ln, fn)
    status_bar(p, X, Y)
    o["bar"] = job_bar(p, X, Y, "The Beatles · 6 tracks", title="Abbey Road")
    o["b"] = screen_bottom(p, X, Y, bar=("buttons", [("tag", "Write Tags", "filled")]))
    return o


def match_dialog(p, X, Y):
    """Match to Track…: all the release's tracks in a scrolling list between dividers (cut off at both ends, a
    scroll bar at the right), Leave Unmatched fixed under it, last [30, 41]."""
    c = p.c
    dx, dw = X + 24, PW - 48
    dy = Y + SB + TITLE + 20
    vh, rh, off = 272, 56, 192                      # the list's window, a row, how far it is scrolled
    h = 24 + 26 + 8 + 20 + 12 + vh + 8 + 56 + 16 + 40 + 20
    p.r(dx, dy, dw, h, c["sheet"], rx=24)
    y = dy + 24
    p.t(dx + 24, y + 20, "Which track is A6 (3:44)?", 18, bold=True)
    y += 34
    p.t(dx + 24, y + 14, "Its sound matched no track well enough.", 14, c["dim"], maxw=dw - 48)
    y += 32
    p.l(dx, y, dx + dw, y, c["line"], 1)
    cid = p.uid()
    p.o.append(f'<clipPath id="{cid}"><rect x="{dx:.1f}" y="{y:.1f}" width="{dw:.1f}" height="{vh}"/></clipPath>'
               f'<g clip-path="url(#{cid})">')
    for i, (n, title, ln, _) in enumerate(TRACKS):
        ry = y - off + i * rh
        if ry > y + vh or ry + rh < y:
            continue
        sub = ("its place: the 6th on side A" if n == "A6" else
               "already matched to 07 The Chain.mp3" if n == "B1" else f"matched to {i + 1:02d} {title}.mp3")
        radio(p, dx + 34, ry + 20, n == "A6")
        p.t(dx + 54, ry + 24, f"{n} {title} · {fmt(ln)}", 14.5, maxw=dw - 78)
        p.t(dx + 54, ry + 43, sub, 12, c["dim"], maxw=dw - 78)
    p.o.append("</g>")
    total = rh * len(TRACKS)                         # the scroll bar: where the window is in the whole list
    p.r(dx + dw - 8, y + 4 + (vh - 8) * off / total, 3, (vh - 8) * vh / total, c["faint"], rx=1.5)
    y += vh
    p.l(dx, y, dx + dw, y, c["line"], 1)
    y += 8
    radio(p, dx + 34, y + 20, False)
    p.t(dx + 54, y + 24, "Leave Unmatched", 14.5)
    p.t(dx + 54, y + 43, "written without the release's tags", 12, c["dim"])
    y += 56 + 16
    buttons_right(p, X, y, [("Cancel", "text"), ("Match", "filled")], right=dx + dw - 20)
    return dy, dy + h


def stacked_dialog(p, X, Y, title, lines, buttons):
    """A question near the top whose buttons don't fit one row: stacked at the right, in reading order, Cancel
    first and the filled one last [41]."""
    c = p.c
    dx, dw = X + 24, PW - 48
    dy = Y + SB + TITLE + 20
    tl = wrap(title, 18, dw - 48)
    h = 24 + 26 * len(tl) + 8 + 20 * len(lines) + 16 + 48 * len(buttons) + 12
    p.r(dx, dy, dw, h, c["sheet"], rx=24)
    y = dy + 24
    for s in tl:
        p.t(dx + 24, y + 20, s, 18, bold=True)
        y += 26
    y += 8
    for ln in lines:
        p.t(dx + 24, y + 14, ln, 14, c["dim"], maxw=dw - 48)
        y += 20
    y += 16
    for lab, kind in buttons:
        w = tw(lab, 14) + 36
        button(p, dx + dw - 20 - w, y, lab, kind, w=w)
        y += 48
    return dy, dy + h


def tag_preview(c):
    p = new_pic(c, 4)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "Tags of the long file's job: the cover at its size, where the files go, each file's name; "
                          "A6 Unmatched"))
    o = tags_tab(p, X, Y)
    p.badge(X + 14, o["steps"] + 4, 11)
    p.badge(X + 14, o["head"] + 6, 28)
    p.badge(X + PW - 20, o["rows"] - 18, 31)
    p.badge(X + 14, o["un"] + 10, 30)
    bx, bw = o["b"]["btns"][0]
    p.badge(bx + bw - 6, o["b"]["top"] + 10, 32)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "Tags of 6 single tracks: old → new for every field that changes"))
    o = tags_tracks_tab(p, X, Y)
    p.badge(X + 14, o["old"] + 10, 29)
    bx, bw = o["b"]["btns"][0]
    p.badge(bx + bw - 6, o["b"]["top"] + 10, 32)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "Match to Track… on A6: the release's 11 tracks scroll; Leave Unmatched stays last"))
    tags_tab(p, X, Y)
    scrim(p, X, Y)
    match_dialog(p, X, Y)
    p.badge(X + 30, Y + TOP + 26, 30)
    p.badge(X + PW - 30, Y + TOP + 26, 41)
    gesture_bar(p, X, Y)
    X = px(3)
    phone(p, X, Y, cap(c, "Split and Write Tags with split point 3 still flagged: it asks first, Cancel first"))
    o = tags_tab(p, X, Y)
    scrim(p, X, Y)
    dy, _ = stacked_dialog(p, X, Y, "1 split point not checked. Split anyway?",
                           wrap("Split point 3 found no silence within 10 s, so a track may start or end in "
                                "the wrong place.", 14, PW - 96),
                           [("Cancel", "text"), ("Check Split Point", "text"), ("Split Anyway", "filled")])
    p.badge(X + 30, dy + 2, 41)
    p.badge(X + PW - 30, dy + 2, 14)
    gesture_bar(p, X, Y)
    save(p, "tag-preview")


# Batch: the queue

GROUPS = [("wait", [("Kind of Blue", "Miles Davis · 2 sides", "Needs your pick: 3 versions", "Pick…", None, False),
                    (ALBUM, f"{ARTIST} · long file", "1 split point to check", "Open", None, True)]),
          ("run", [("Abbey Road", "The Beatles · 6 tracks", "Fingerprinting 4 of 6", None, 0.66, True)]),
          ("next", [("Greatest Hits", "Queen · 4 tracks", "Waiting", None, None, False),
                    ("1 track", "track07.mp3 · 3:58", "No network: waits to retry", None, None, False)]),
          ("done", [("Blue", "Joni Mitchell · 10 tracks", "Done · written to Music/Joni Mitchell", None, None, True)])]
HEADS = {"wait": "Waiting for you · 2", "run": "Running · 1", "next": "Next · 2", "done": "Done today · 1"}


def batch_tab(p, X, Y, paused=False, note=None, pressed=None):
    c = p.c
    o = dict(cards=[])
    p.r(X, Y + TOP, PW, PH - TOP, c["bg"])
    y = Y + TOP + 6
    for key, cards in GROUPS:
        head = "Paused · 1" if (paused and key == "run") else HEADS[key]
        p.t(X + 20, y + 20, head, 13, c["warn"] if key == "wait" else c["dim"], bold=True)
        o[key] = y
        y += 30
        for title, sub, state, act, prog, known in cards:
            h = 76 if prog is None else 84
            hl = key == "wait"
            if pressed == title:
                p.r(X + 12, y, PW - 24, h, c["pressed"], c["line"], rx=14, sw=0.8)
            else:
                p.r(X + 12, y, PW - 24, h, c["card"], c["warn"] if hl else c["line"], rx=14, sw=1 if hl else 0.8)
            cover(p, X + 24, y + 12, 52, known)
            right = 120 if act else 40
            p.t(X + 88, y + 27, title, 15, bold=True, maxw=PW - 88 - right)
            p.t(X + 88, y + 46, sub, 12.5, c["dim"], maxw=PW - 88 - right + 10)
            scol = c["warn"] if (hl or "No network" in state) else c["ok"] if key == "done" else c["text"]
            st = state if not (paused and key == "run") else "Paused · 4 of 6 fingerprinted"
            p.t(X + 88, y + 65, st, 12.5, scol, bold=hl, maxw=PW - 88 - 30)
            if prog is not None:
                bar(p, X + 88, y + 73, PW - 88 - 32, prog)
            if act:
                button(p, X + PW - 24 - (tw(act, 14) + 30), y + 14, act, "outlined", w=tw(act, 14) + 30, h=32)
            if key == "done":
                p.g("check", X + PW - 36, y + 26, c["ok"], 0.9)
            o["cards"].append((title, y))
            y += h + 8
        y += 2
    status_bar(p, X, Y)
    o["bar"] = app_bar(p, X, Y, "Queue", "6 jobs · 2 wait for you" + (" · paused" if paused else ""),
                       actions=[("btn", "play", "Resume All") if paused else ("btn", "pause", "Pause All")])
    o["b"] = screen_bottom(p, X, Y, nav=1, note=note)
    return o


def notification_shade(p, X, Y):
    """Android's shade, drawn roughly: the queue's progress notification [32]."""
    c = p.c
    dark = c["name"] == "dark"
    shade, card = ("#0e0e0e", "#303134") if dark else (c["hdr"], c["sheet"])   # Android's shade and its cards
    p.r(X, Y, PW, PH, shade, rx=24)
    p.t(X + 22, Y + 19, "9:41", 12, c["text"], bold=True)
    y = Y + 40
    for i in range(4):
        p.r(X + 16 + i * 84, y, 76, 52, card if dark else c["btn"], rx=26)
    y += 70
    p.r(X + 12, y, PW - 24, 152, card, rx=22)
    k = 18 / 640                                    # the small icon: icon-small.svg's glyph, 18 dp wide, in the accent
    p.o.append(f'<g transform="translate({X + 34 - 512 * k:.2f},{y + 24 - 512 * k:.2f}) scale({k:.5f})" fill="{c["acc"]}">'
               + "".join(re.findall(r'<path d="[^"]*"', open(os.path.join(HERE, "..", "icon", "icon-small.svg")).read())).replace('"<path', '"/><path') + '/></g>')
    p.t(X + 52, y + 28, "Remixer · now", 12, c["dim"])
    p.t(X + 28, y + 56, "Fingerprinting Abbey Road: 4 of 6", 15, bold=True)
    p.t(X + 28, y + 76, "5 jobs left · 2 wait for you", 13, c["dim"])
    bar(p, X + 28, y + 90, PW - 80, 0.66, h=5)
    p.t(X + 28, y + 130, "Pause All", 14, c["acc"], bold=True)
    p.t(X + 128, y + 130, "Open Queue", 14, c["acc"], bold=True)
    o = y
    y += 164
    p.r(X + 12, y, PW - 24, 76, card, rx=22)
    p.r(X + 28, y + 20, 140, 10, c["btn"], rx=5)
    p.r(X + 28, y + 42, 220, 10, c["btn"], rx=5)
    p.t(X + PW / 2, Y + PH - 60, "Android's notification shade", 11, c["faint"], "middle", italic=True)
    return o


def batch(c):
    p = new_pic(c, 3)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "Queue: one card per album, what waits for you first; a tap opens the job"))
    o = batch_tab(p, X, Y)
    p.badge(X + PW / 2 + 20, o["wait"] + 14, 33)
    vb(p, X + 14, o["run"] + 50, 34)
    x, w = o["bar"]["xs"][0]
    p.badge(x + w - 2, o["bar"]["cy"] - 18, 35)
    nav_badges(p, o["b"])
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "Pause All: every job waits; the note with Undo; the button turns to Resume All"))
    o = batch_tab(p, X, Y, paused=True, note=("Queue paused", "Undo"))
    p.badge(X + PW - 16, o["b"]["note"] - 2, 39)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "Android's notification while the queue runs (the screen may be off)"))
    ny = notification_shade(p, X, Y)
    p.badge(X + PW - 20, ny + 8, 36)
    gesture_bar(p, X, Y)
    save(p, "batch")


# ☰

MENU_ROWS = [("gear", "Settings"), ("trash", "Trash"), None, ("upload", "Back Up…"),
             ("restore", "Restore from Backup…"), None, ("help", "Help"), ("info", "About Herb's Remixer"), None,
             ("power", "Quit Herb's Remixer")]
JOB_MENU = [("tracklist", "Export Tracklist…"), ("cue", "Export Cue Sheet…"), None, ("pause", "Pause This Job"),
            ("close", "Cancel Job…"), None, ("help", "Help")]


def icon_rows(p, X, y, items):
    """A sheet's rows: an icon, then its words; None is a line between groups."""
    c = p.c
    for it in items:
        if it is None:
            p.l(X + 16, y + 6, X + PW - 16, y + 6, c["line"])
            y += 12
            continue
        g, lab = it
        p.g(g, X + 34, y + 24, c["text"], 0.8)
        p.t(X + 64, y + 29, lab, 15)
        y += 48
    return y


def rows_height(items):
    return sum(12 if it is None else 48 for it in items)


def menu_sheet(p, X, Y):
    """☰ Menu, the last item of the navigation bar: what the bar doesn't hold, ending in Quit [3]."""
    c = p.c
    h = 28 + 34 + rows_height(MENU_ROWS) + 10
    top = Y + PH - NAV - NAVB - h
    p.r(X, top, PW, Y + PH - NAV - NAVB - top, c["sheet"], rx=24)
    p.r(X, Y + PH - NAV - NAVB - 30, PW, 30, c["sheet"])
    p.r(X + PW / 2 - 16, top + 10, 32, 4, c["faint"], rx=2)
    p.t(X + 20, top + 46, "Menu", 19, bold=True)
    icon_rows(p, X, top + 58, MENU_ROWS)
    return top


def job_menu(p, X, Y):
    """⋮ on a job's screen: what acts on this job only [18]; a menu under the button, as Android's overflow."""
    w = 226
    x = X + PW - 8 - w
    return x, popup(p, x, Y + SB + 8, JOB_MENU, w=w)


def menu(c):
    p = new_pic(c, 3)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "☰ Menu in the navigation bar: Settings, Trash, backups, Help, About, then Quit"))
    batch_tab(p, X, Y)
    p.r(X, Y, PW, PH - NAV - NAVB, c["scrim"])
    top = menu_sheet(p, X, Y)
    b = nav_bar(p, X, Y, 3)
    p.badge(X + PW - 30, top + 40, 3)
    p.badge(b["cx"][3] + 24, b["cy"] - 14, 3)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "⋮ on a job's screen: what acts on this job"))
    tags_tab(p, X, Y)
    x, bot = job_menu(p, X, Y)
    p.badge(x + 226 - 14, Y + SB + 22, 18)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "Quit Herb's Remixer while jobs are left: the question"))
    batch_tab(p, X, Y)
    scrim(p, X, Y)
    dialog(p, X, Y, "Quit with 5 jobs left?",
           wrap("2 of them wait for you. The queue stops and the notification goes. The jobs wait, as they are, "
                "until you open Herb's Remixer again.", 14, PW - 96), [], [("Cancel", "text"), ("Quit", "filled")])
    p.badge(X + 30, Y + TOP + 26, 41)
    gesture_bar(p, X, Y)
    save(p, "menu")


# the sheets

def silence_sheet(p, X, Y):
    """Silence… on the Cuts step: what counts as a gap, and how many tracks [21]."""
    c = p.c
    h = 84 + 3 * 74 + 72
    top = Y + PH - INSET - h
    sheet_top(p, X, top, "Detect Silence", "Split points go in the middle of each silence")
    y = top + 92
    for lab, val, frac, lo, hi in (("Threshold", "−50 dB", 0.5, "−70 dB", "−30 dB"),
                                   ("Minimum duration", "1.5 s", 0.3, "0.5 s", "5 s")):
        p.t(X + 24, y + 14, lab, 14)
        p.t(X + PW - 24, y + 14, val, 14, bold=True, anchor="end")
        sx, sw_ = X + 24, PW - 48
        p.r(sx, y + 32, sw_, 4, c["line"], rx=2)
        p.r(sx, y + 32, sw_ * frac, 4, c["acc"], rx=2)
        p.circ(sx + sw_ * frac, y + 34, 9, c["acc"])
        p.t(sx, y + 58, lo, 11, c["faint"])
        p.t(sx + sw_, y + 58, hi, 11, c["faint"], "end")
        y += 74
    p.t(X + 24, y + 14, "Number of tracks", 14)
    p.t(X + 24, y + 34, "from the release", 12, c["dim"])
    field(p, X + PW - 104, y, 80, "Tracks", "11", h=40, right=True)
    y += 74
    buttons_right(p, X, y, [("Cancel", "text"), ("Detect Again", "filled")])
    return top


def tracklist_sheet(p, X, Y):
    """⋮ ▸ Export Tracklist…: the lines it writes, then Copy, Share… and Save to Files… [34]."""
    c = p.c
    lines = []
    t = LEAD
    for i, (n, ti, rel, fl) in enumerate(TRACKS):
        start = LEAD if i == 0 else CUTS[i - 1]
        mm, ss = divmod(int(round(start)), 60)
        lines.append(f"{mm:02d}:{ss:02d}  " + ("Unknown" if n == "A6" else f"{ARTIST} – {ti}"))
    show = lines[:8]
    h = 84 + 24 * len(show) + 28 + 60 + 64
    top = Y + PH - INSET - h
    sheet_top(p, X, top, "Export Tracklist", f"{ALBUM}.txt · 11 lines · unmatched parts say Unknown")
    y = top + 88
    p.r(X + 16, y, PW - 32, 24 * len(show) + 30, c["field"], c["line"], rx=8)
    for i, ln in enumerate(show):
        p.t(X + 28, y + 22 + 24 * i, ln, 13, c["faint"] if "Unknown" in ln else c["text"], maxw=PW - 60)
    p.t(X + 28, y + 22 + 24 * len(show), "… 3 more", 12.5, c["dim"])
    y += 24 * len(show) + 44
    p.t(X + 24, y + 12, "Tracklist only: no split files", 14)
    switch(p, X + PW - 64, y - 2, False)
    y += 44
    bx = X + 16
    for g, lab, kind in (("copy", "Copy", "outlined"), ("share", "Share…", "outlined"), ("folder", "Save to Files…", "filled")):
        w = tw(lab, 14) * 1.06 + 44
        button(p, bx, y, "", kind, w=w)
        col = c["onacc"] if kind == "filled" else c["text"]
        p.g(g, bx + 17, y + 20, col, 0.65)
        p.t(bx + 30, y + 25, lab, 14, col, bold=True)
        bx += w + 6
    return top


def switch(p, x, y, on):
    c = p.c
    p.r(x, y, 44, 26, c["accfill"] if on else c["surf"], c["frame"], rx=13, sw=1)
    p.circ(x + (31 if on else 13), y + 13, 9, c["onacc"] if on else c["dim"])


def sheets(c):
    p = new_pic(c, 4)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "Detect Silence… on the Split step"))
    waveform_tab(p, X, Y)
    scrim(p, X, Y)
    top = silence_sheet(p, X, Y)
    p.badge(X + PW - 30, top + 40, 21)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "Long press on a single track: its menu"))
    o = tags_tracks_tab(p, X, Y, pressed=2)
    ry = o["rows"][2]
    popup(p, X + PW - 230, ry + 6 - 225, [("play", "Play"), ("edit", "Match to Track…"), ("move", "Move to Album…"), None,
                                       ("close", "Remove from Job…")], w=214)
    p.badge(X + PW - 26, ry + 6 - 225 + 8 + 48 * 2 + 20, 37)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "Move to Album…: the other albums, or On its own"))
    tags_tracks_tab(p, X, Y)
    scrim(p, X, Y)
    opts = [("Abbey Road · The Beatles", "this album, 6 tracks", True), ("Greatest Hits · Queen", "4 tracks", False),
            ("Kind of Blue · Miles Davis", "2 sides", False), ("On its own", "a job of its own", False)]
    items = len(opts)
    h = 84 + 56 * items + 70
    top = Y + PH - INSET - h
    sheet_top(p, X, top, "Move to Album", "03 Maxwell's Silver Hammer.mp3")
    y = top + 90
    for lab, sub, on in opts:
        radio(p, X + 34, y + 18, on)
        p.t(X + 56, y + 22, lab, 14.5)
        p.t(X + 56, y + 41, sub, 12, c["dim"])
        y += 56
    buttons_right(p, X, y + 10, [("Cancel", "text"), ("Move", "filled")])
    p.badge(X + PW - 30, top + 40, 37)
    gesture_bar(p, X, Y)
    X = px(3)
    phone(p, X, Y, cap(c, "⋮ ▸ Export Tracklist… on the long file's job"))
    tags_tab(p, X, Y)
    scrim(p, X, Y)
    top = tracklist_sheet(p, X, Y)
    p.badge(X + PW - 30, top + 40, 38)
    gesture_bar(p, X, Y)
    save(p, "sheets")


# empty states

def empty_state(p, X, Y, glyph, heading, lines):
    """A screen with nothing on it [49]: its glyph, one heading, how to get something there; the top bar keeps only
    its title."""
    c = p.c
    y = Y + PH / 2 - 90
    p.r(X + PW / 2 - 36, y, 72, 72, c["btn"], rx=20)
    p.g(glyph, X + PW / 2, y + 36, c["dim"], 1.8)
    p.t(X + PW / 2, y + 108, heading, 18, bold=True, anchor="middle")
    for k, ln in enumerate(lines):
        p.t(X + PW / 2, y + 136 + 20 * k, ln, 13.5, c["dim"], "middle", maxw=PW - 32)
    return y + 108


def queue_empty_tab(p, X, Y):
    status_bar(p, X, Y)
    app_bar(p, X, Y, "Queue")
    msg = empty_state(p, X, Y, "queue", "No jobs", ("Add files on Import, then Start:", "each album becomes a job here."))
    return dict(msg=msg, b=screen_bottom(p, X, Y, nav=1, waiting=0))


def history_empty_tab(p, X, Y):
    status_bar(p, X, Y)
    app_bar(p, X, Y, "History")
    msg = empty_state(p, X, Y, "history", "No finished jobs",
                      ("Each job shows here once its files are", "written, with where they went and Undo."))
    return dict(msg=msg, b=screen_bottom(p, X, Y, nav=2, waiting=0))


def trash_empty_tab(p, X, Y):
    status_bar(p, X, Y)
    app_bar(p, X, Y, "Trash", back=True)
    msg = empty_state(p, X, Y, "trash", "The Trash is empty",
                      ("What History's Undo takes away waits", "here until you delete it forever."))
    return dict(msg=msg, b=screen_bottom(p, X, Y))


def empty(c):
    p = new_pic(c, 4)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "Import with nothing added: the three ways to add as large rows"))
    o = import_tab(p, X, Y, empty=True)
    p.badge(X + 14, o["choices"] + 6, 6)
    p.badge(X + PW - 24, o["empty"] + 10, 49)
    nav_badges(p, o["b"])
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "Queue with no jobs: no Pause All until there is something to pause"))
    o = queue_empty_tab(p, X, Y)
    p.badge(X + PW / 2 + 52, o["msg"] - 8, 49)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "History with no finished jobs"))
    o = history_empty_tab(p, X, Y)
    p.badge(X + PW / 2 + 98, o["msg"] - 8, 49)
    gesture_bar(p, X, Y)
    X = px(3)
    phone(p, X, Y, cap(c, "☰ ▸ Trash, empty: no foot bar until there is something to restore"))
    o = trash_empty_tab(p, X, Y)
    p.badge(X + PW / 2 + 100, o["msg"] - 8, 49)
    gesture_bar(p, X, Y)
    save(p, "empty")


# History

HIST = [("Blue", "Joni Mitchell", "10 tracks tagged as copies · today 09:15", "Music/Joni Mitchell/Blue (1971)/", True),
        ("Purple Rain", "Prince", "A long file split into 9 tracks · yesterday", "Music/Prince/Purple Rain (1984)/", True),
        ("Back in Black", "AC/DC", "10 tracks tagged in place · 3 Dec", "Music/Rock/Back in Black/", True),
        ("Late Night Mix", "Various", "Tracklist only: 24 lines · 1 Dec", "Music/Mixes/Late Night Mix.txt", True),
        ("Thriller", "Michael Jackson", "Undone 28 Nov: its 9 tracks are in the Trash", "Music/Michael Jackson/Thriller (1982)/",
         False)]


def history_tab(p, X, Y, pressed=None):
    """Finished jobs, newest first: what was done, where the files went, Undo [43]."""
    c = p.c
    o = dict(rows=[])
    p.r(X, Y + TOP, PW, PH - TOP, c["bg"])
    y = Y + TOP + 4
    for i, (t, artist, what, where, can) in enumerate(HIST):
        h = 84
        if pressed == i:
            p.r(X + 4, y + 2, PW - 8, h - 4, c["pressed"], rx=10)
        o["rows"].append(y)
        right = 96 if can else 24
        p.t(X + 20, y + 26, f"{t} · {artist}", 15, c["text"] if can else c["dim"], bold=True, maxw=PW - 20 - right)
        p.t(X + 20, y + 46, what, 12.5, c["dim"], maxw=PW - 44)
        p.g("folder", X + 27, y + 62, c["faint"], 0.6)
        p.t(X + 40, y + 67, where, 12.5, c["dim"], maxw=PW - 60, strike=not can)
        if can:
            button(p, X + PW - 20 - (tw("Undo…", 14) + 32), y + 10, "Undo…", "outlined", w=tw("Undo…", 14) + 32, h=32)
        y += h
        p.l(X + 20, y - 1, X + PW - 20, y - 1, c["line"], 0.6)
    p.t(X + 20, y + 26, "Undo sends a split's tracks to the Trash, or puts", 12, c["faint"], italic=True)
    p.t(X + 20, y + 44, "the old tags back on files tagged in place.", 12, c["faint"], italic=True)
    status_bar(p, X, Y)
    app_bar(p, X, Y, "History", "5 finished jobs")
    o["b"] = screen_bottom(p, X, Y, nav=2)
    return o


def history(c):
    p = new_pic(c, 3)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "History in the navigation bar: each finished job with where its files went and Undo…"))
    o = history_tab(p, X, Y)
    p.badge(X + PW - 112, o["rows"][0] + 20, 43)
    p.badge(X + PW - 18, o["rows"][0] + 8, 44)
    nav_badges(p, o["b"])
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "Long press on a finished job: its menu"))
    o = history_tab(p, X, Y, pressed=1)
    ry = o["rows"][1]
    popup(p, X + PW - 236, ry + 70, [("folder", "Open in Files"), ("disc", "Change Release…"), ("cue", "Export Cue Sheet…"),
                                     None, ("undo", "Undo…")], w=220)
    p.badge(X + PW - 22, ry + 78, 43)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "Undo… on a split: the question first, Cancel first"))
    history_tab(p, X, Y)
    scrim(p, X, Y)
    dialog(p, X, Y, "Undo Purple Rain?",
           wrap("Its 9 tracks go to the Trash, where Restore puts them back. The long file was never changed.", 14,
                PW - 96), [], [("Cancel", "text"), ("Undo", "filled")])
    p.badge(X + 30, Y + TOP + 26, 44)
    gesture_bar(p, X, Y)
    save(p, "history")


# Settings

SETTINGS = [(None, "Language", "Follow the phone (English)", None),
            ("Files", "Output folder", "Music", None),
            (None, "File naming", "Artist/Album (Year)/NN Title", None),
            (None, "Single tracks", "Tagged as copies; the originals stay", None),
            (None, "ID3 version", "ID3v2.4", None),
            ("Cover Art", "Cover art size", "500 px", None),
            (None, "Save cover.jpg", "Also as a file in the album folder", False),
            ("Splitting", "Trim silence", "At the start and end of each track", True),
            (None, "Padding", "0.3 s of silence kept", None),
            (None, "Silence threshold", "−50 dB", None),
            (None, "Minimum silence duration", "1.5 s", None),
            ("Matching", "Use the best match automatically", "Score above 85, and 10 ahead of the next", "split"),
            (None, "Match threshold", "60: below it a track stays Unmatched", None),
            ("Vinyl", "Click removal", "Re-encodes the tracks; asks first", False),
            ("Lookups", "Only on Wi-Fi", "Lookups wait while on mobile data", False),
            (None, "Clear Cache…", "214 MB of releases and covers", None),
            ("AcoustID", "API key", "None: the app's own key", None)]


def settings_tab(p, X, Y, scroll=0):
    """One page, sections in the accent colour, each setting's value under its name, switches at the right (Herb's
    DM's Settings) [45]."""
    c = p.c
    o = dict(at={})
    p.r(X, Y + TOP, PW, PH - TOP, c["bg"])
    y = Y + TOP + 6 - scroll
    for head, lab, val, sw in SETTINGS:
        if head:
            p.t(X + 20, y + 22, head, 13, c["acc"], bold=True)
            o["at"][head] = y
            y += 32
        o["at"][lab] = y
        p.t(X + 20, y + 22, lab, 15, maxw=PW - 100)
        p.t(X + 20, y + 41, val, 12.5, c["dim"], maxw=PW - (100 if sw is not None else 40))
        if sw == "split":               # the words open the level's picker; the switch turns it on or off
            p.l(X + PW - 80, y + 10, X + PW - 80, y + 42, c["line"], 1)
            switch(p, X + PW - 64, y + 13, True)
        elif sw is not None:
            switch(p, X + PW - 64, y + 13, sw)
        y += 52
    o["end"] = y
    status_bar(p, X, Y)
    app_bar(p, X, Y, "Settings", back=True)
    o["b"] = screen_bottom(p, X, Y)
    return o


def settings(c):
    p = new_pic(c, 3)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "☰ ▸ Settings: a screen of its own, ← back; a tap on a setting opens its picker"))
    o = settings_tab(p, X, Y)
    p.badge(X + PW - 30, Y + SB + 28, 45)
    gesture_bar(p, X, Y)
    X = px(1)
    full = sum((32 if head else 0) + 52 for head, _, _, _ in SETTINGS)
    phone(p, X, Y, cap(c, "Settings, scrolled to the end"))
    scroll = full - (PH - TOP - NAV - 18)
    o = settings_tab(p, X, Y, scroll=scroll)
    vb(p, X + PW - 76, o["at"]["Click removal"] + 10, 46)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "Turning on Click removal: it re-encodes, so it asks first"))
    settings_tab(p, X, Y, scroll=scroll)
    scrim(p, X, Y)
    dialog(p, X, Y, "Turn on click removal?",
           wrap("This re-encodes the tracks: MP3 tracks are re-encoded at the source's bitrate. It applies to every "
                "job written while it is on.", 14, PW - 96), [], [("Cancel", "text"), ("Turn On", "filled")])
    p.badge(X + 30, Y + TOP + 26, 46)
    gesture_bar(p, X, Y)
    save(p, "settings")


# Trash

TRASH = [("Thriller", "9 tracks · 81 MB · undone 28 Nov", True),
         ("Tusk", "20 tracks · 166 MB · undone 20 Nov", False),
         ("Mix 2026-10.txt", "a tracklist · 1 KB · undone 12 Nov", False)]


def trash_tab(p, X, Y, sel=0):
    c = p.c
    o = {}
    p.r(X, Y + TOP, PW, PH - TOP, c["bg"])
    y = Y + TOP
    for i, (t, sub, _) in enumerate(TRASH):
        h = 64
        if i == sel:
            p.r(X, y, PW, h, c["chipsel"])
            p.circ(X + 34, y + 32, 12, c["accfill"])
            p.g("check", X + 34, y + 32, c["onacc"], 0.7)
        else:
            p.g("note" if i < 2 else "tracklist", X + 34, y + 32, c["dim"], 0.9)
        p.t(X + 60, y + 27, t, 15)
        p.t(X + 60, y + 47, sub, 12.5, c["dim"], maxw=PW - 80)
        y += h
        p.l(X + 60, y - 1, X + PW, y - 1, c["line"], 0.6)
    o["note"] = y
    for k, ln in enumerate(("Files stay here until you delete them forever or",
                            "empty the Trash. Restore puts them back where",
                            "they were written, and the job back in History.")):
        p.t(X + 16, y + 28 + 18 * k, ln, 12, c["faint"], italic=True)
    status_bar(p, X, Y)
    app_bar(p, X, Y, "Trash", "3 items · 247 MB", back=True)
    o["b"] = screen_bottom(p, X, Y, bar=("tools", [("restore", "Restore", sel is None),
                                                   ("trash", "Delete Forever…", sel is None),
                                                   ("emptytrash", "Empty Trash…", False)]))
    o["top"] = o["b"]["top"]
    return o


def trash(c):
    p = new_pic(c, 2)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "☰ ▸ Trash: a screen of its own, ← back; tap an item to pick it"))
    o = trash_tab(p, X, Y)
    p.badge(X + PW - 24, Y + SB + 26, 47)
    p.badge(X + PW - 24, o["top"] + 6, 47)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "Empty Trash… asks first, Cancel first"))
    trash_tab(p, X, Y, sel=None)
    scrim(p, X, Y)
    dialog(p, X, Y, "Empty the Trash?", ["3 items (247 MB) are deleted for good.", "This can't be undone."], [],
           [("Cancel", "text"), ("Empty Trash", "filled")])
    p.badge(X + 30, Y + TOP + 26, 47)
    gesture_bar(p, X, Y)
    save(p, "trash")


# About

def about(c):
    p = new_pic(c, 1)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "☰ ▸ About Herb's Remixer"))
    import_tab(p, X, Y)
    scrim(p, X, Y)
    dx, dw, dy = X + 24, PW - 48, Y + SB + TITLE + 20
    h = 24 + 96 + 20 + 30 + 24 + 34 + 28 + 28 + 24 + 40 + 24
    p.r(dx, dy, dw, h, c["sheet"], rx=24)
    cx = X + PW / 2
    y = dy + 24
    art = open(os.path.join(HERE, "..", "icon", "icon.svg")).read()     # the app icon (icon/), its 824 tile at 96 dp
    art = re.sub(r"<!--.*?-->", "", art[art.index(">", art.index("<svg")) + 1:art.rindex("</svg>")], flags=re.S)
    k = 96 / 824
    p.o.append(f'<g transform="translate({cx - 48 - 100 * k:.2f},{y - 100 * k:.2f}) scale({k:.5f})">{art}</g>')
    y += 96 + 20
    p.t(cx, y + 20, "Herb's Remixer", 18, bold=True, anchor="middle")
    y += 30
    p.t(cx, y + 16, "Version X (X)", 13, c["dim"], "middle")
    y += 24
    p.t(cx, y + 22, "Long recordings into tagged tracks.", 14, anchor="middle", maxw=dw - 32)
    y += 34
    p.t(cx, y + 18, "By dunkelherzmann", 13, c["dim"], "middle")
    y += 28
    p.t(cx, y + 18, "github.com/dunkelherzmann/remixer", 13, c["acc"], "middle", maxw=dw - 24)
    y += 28 + 24
    buttons_right(p, X, y, [("Close", "filled")], right=dx + dw - 20)
    p.badge(dx + dw - 6, dy + 6, 48)
    gesture_bar(p, X, Y)
    save(p, "about")


# long-press tooltips on the bar and a Cuts tool

def tip_below(p, X, cx, y_top, lines):
    """A tooltip under a control at the top of the screen."""
    w = max(tw(s, 12.5) * 1.08 for s in lines) + 24
    h = 14 + 18 * len(lines)
    right = min(X + PW - 8, max(X + 8 + w, cx + w / 2))
    return tooltip(p, right, y_top + h, lines)


def bar_tooltips(c):
    p = new_pic(c, 4)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "Long press on + Add (Import's top bar)"))
    o = import_tab(p, X, Y)
    x, w = o["bar"]["xs"][0]
    p.r(x, o["bar"]["cy"] - 17, w, 34, c["pressed"], c["acc"], rx=17, sw=1.2)
    p.g("plus", x + 20, o["bar"]["cy"], c["text"], 0.75)
    p.t(x + 36, o["bar"]["cy"] + 5, "Add", 14, c["text"], bold=True)
    tip_below(p, X, x + w / 2, o["bar"]["cy"] + 24, ["Add", "pick a long file, tracks or a folder:", "the three ways to add"])
    p.badge(x + w - 2, o["bar"]["cy"] - 18, 40)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "Long press on Queue in the navigation bar: what its number counts"))
    o = history_tab(p, X, Y)
    b = o["b"]
    tip_at(p, X, b["cx"][1], b["row"] + 2, ["Queue", "6 jobs; 2 wait for you to pick", "a release or check a split point"])
    p.badge(b["cx"][1] - 30, b["cy"] - 14, 40)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "Long press on ☰ Menu"))
    o = batch_tab(p, X, Y)
    b = o["b"]
    tip_at(p, X, b["cx"][3], b["row"] + 2, ["Menu", "Settings, Trash, backups, Help, About,", "then Quit Herb's Remixer"])
    p.badge(b["cx"][3] + 24, b["cy"] - 14, 40)
    gesture_bar(p, X, Y)
    X = px(3)
    phone(p, X, Y, cap(c, "Long press on Snap to Silence (Split)"))
    o = waveform_tab(p, X, Y, pressed=2)
    tx = o["b"]["tools"][2]
    tip_at(p, X, tx, o["tools"] - 4, ["Snap to Silence", "move split point 3 to the quietest", "point within 10 s; Undo puts it back"])
    p.badge(tx + 38, o["tools"] + 10, 40)
    gesture_bar(p, X, Y)
    save(p, "bar-tooltips")


def press_icon(p, cx, cy, glyph):
    """A top-bar icon held down: the pressed ring, the glyph over it."""
    c = p.c
    p.circ(cx, cy, 20, c["pressed"], c["acc"], sw=1.2)
    p.g(glyph, cx, cy, c["text"], 1.0 if glyph == "back" else 0.85)


def top_tooltips(c):
    p = new_pic(c, 4)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "Long press on ← (a job's screen)"))
    o = waveform_tab(p, X, Y)
    cy = o["bar"]["cy"]
    press_icon(p, X + 28, cy, "back")
    tip_below(p, X, X + 28, cy + 24, ["Back", "to the Queue; the job keeps its place"])
    p.badge(X + 12, cy - 17, 40)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "Long press on ⋮ (a job's screen)"))
    o = waveform_tab(p, X, Y)
    x, w = o["bar"]["xs"][-1]
    press_icon(p, x + w / 2, cy, "more")
    tip_below(p, X, x + w / 2, cy + 24, ["This job", "export it, pause it, cancel it; help"])
    p.badge(x + w / 2 - 22, cy - 18, 40)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "Long press on Undo after Snap to Silence (Split step only)"))
    o = waveform_tab(p, X, Y, snapped=True)
    x, w = o["bar"]["xs"][0]
    press_icon(p, x + w / 2, cy, "undo")
    tip_below(p, X, x + w / 2, cy + 24, ["Undo", "put split point 3 back where it was", "before Snap to Silence moved it"])
    p.badge(x + w / 2 - 22, cy - 18, 40)
    gesture_bar(p, X, Y)
    X = px(3)
    phone(p, X, Y, cap(c, "Long press on Pause All (Queue)"))
    o = batch_tab(p, X, Y)
    x, w = o["bar"]["xs"][0]
    p.r(x, cy - 17, w, 34, c["pressed"], c["acc"], rx=17, sw=1.2)
    p.g("pause", x + 20, cy, c["text"], 0.75)
    p.t(x + 36, cy + 5, "Pause All", 14, c["text"], bold=True)
    tip_below(p, X, x + w / 2, cy + 24, ["Pause All", "every job waits; the running one stops", "where it is; Resume All goes on"])
    p.badge(x + w - 2, cy - 18, 40)
    gesture_bar(p, X, Y)
    save(p, "top-tooltips")


SCREENS = [import_, waveform, candidates, tag_preview, batch, menu, sheets, empty, history, settings, trash, about,
           bar_tooltips, top_tooltips]
NAMES = {"import_": "import", "tag_preview": "tag-preview", "bar_tooltips": "bar-tooltips",
         "top_tooltips": "top-tooltips"}

if __name__ == "__main__":
    only = set(sys.argv[2:])
    for s in SCREENS:
        if only and NAMES.get(s.__name__, s.__name__) not in only:
            continue
        for col in (LIGHT, DARK):
            s(col)
