#!/usr/bin/env python3
"""Rough phone mockup of manual tagging in Herb's Remixer (arrangement only), drawn with design/mockups.py's helpers
so it looks like the other phone drafts. Orange badges are the rows of references.md. Fictional music only.
Usage: python3 android.py   (writes android.svg beside it; render with ../render.sh's Edge line, see layout.md)
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.argv = [sys.argv[0], HERE]
sys.path.insert(0, os.path.dirname(HERE))
import mockups as m  # noqa: E402
m.LIGHT.update(warn="#9a5700", faint="#6b7075", off="#5f6368")   # disabled labels too, as Remixer's desktop review asked   # amber text and placeholders at 4.5:1 or more on white and #fcefdc
from mockups import PW, PH, TOP, tw  # noqa: E402

ALB, ART = "Tidewater Songs", "Mara Lind"
SONGS = [  # number, title, file, length
    ("1", "Salt Road", "01 salt road.flac", "3:42"),
    ("2", "Harbour Lights", "02 harbour lights.flac", "4:05"),
    ("3", "The Long Shoal", "track03.flac", "5:11"),
    ("4", "Kestrel", "04 kestrel.flac", "3:28"),
    ("5", "Low Water", "05 low water.flac", "4:47"),
    ("5", "Paper Boats", "06 paper boats.flac", "3:56"),
    ("7", "Northern Shelf", "07 northern shelf.flac", "4:20"),
    ("8", "Fogbound", "08 fogbound.flac", "6:02"),
    ("9", "", "track09.flac", "2:58"),
]


def helper(p, x, y, s, col):
    p.t(x + 14, y + 15, s, 12, col)


def tfield(p, x, y, w, label, value, state="keep", note=None, drop=True, focus=False, caret=False):
    """A shared field: keep (the common value), varies, changed (accent) or remove (struck, warning)."""
    c = p.c
    border = c["acc"] if (state == "changed" or focus) else c["warn"] if state == "remove" else c["line"]
    p.r(x, y, w, 52, c["field"], border, rx=8, sw=1.8 if state in ("changed", "remove") or focus else 1)
    p.r(x + 10, y - 7, tw(label, 11.5) + 8, 12, c["bg"])
    p.t(x + 14, y + 3, label, 11.5, c["acc"] if state == "changed" or focus else c["dim"])
    vx = x + 14
    if state == "varies":
        p.t(vx, y + 32, value, 14.5, c["dim"], italic=True)
    elif state == "remove":
        p.t(vx, y + 32, value, 14.5, c["dim"], strike=True)
    else:
        p.t(vx, y + 32, value, 14.5, c["text"], bold=(state == "changed"))
    if caret:
        cx = vx + tw(value, 14.5) + 2
        p.l(cx, y + 17, cx, y + 37, c["acc"], 1.6)
    if drop:
        p.g("down", x + w - 22, y + 26, c["dim"], 0.9)
    if note:
        col = c["acc"] if state == "changed" else c["warn"] if state in ("remove", "error") else c["dim"]
        helper(p, x, y + 52, note, col)


def form_tab(p, X, Y, menu_open=False):
    c = p.c
    p.r(X, Y + TOP, PW, PH - TOP, c["bg"])
    y = Y + TOP + 10 - (150 if menu_open else 0)   # scrolled so Track artist's choices clear the action bar
    # selection
    p.t(X + 20, y + 22, "Applies to", 14, c["dim"])
    w = m.chip(p, X + 98, y + 4, "12 of 12 songs  ▾", bg=c["btn"], h=32, size=13.5)
    m.vb(p, X + 98 + w + 16, y + 20, 2)
    y += 50
    # cover
    m.cover(p, X + 16, y, 72)
    p.t(X + 102, y + 20, "Front cover", 14.5, bold=True)
    p.t(X + 102, y + 40, "Keep · on 10 of 12 songs", 12.5, c["dim"])
    p.t(X + 102, y + 58, "600 × 600 · JPEG", 12.5, c["dim"])
    m.vb(p, X + PW - 26, y + 18, 5)
    y += 82
    bx = X + 16
    for lab in ("Choose Picture", "Search Cover", "Remove"):
        bw = tw(lab, 13.5) * 1.08 + 24
        p.r(bx, y, bw, 40, c["btn"], rx=20)
        p.t(bx + bw / 2, y + 25, lab, 13.5, c["text"], "middle", bold=True)
        bx += bw + 8
    y += 58
    fw = PW - 32
    tfield(p, X + 16, y, fw, "Album", ALB, "changed", "Sets 12 songs", drop=True)
    m.vb(p, X + PW - 26, y - 2, 3)
    y += 86
    tfield(p, X + 16, y, fw, "Album artist", "Varies", "varies", "Keeps each song's value")
    m.vb(p, X + PW - 26, y - 2, 4)
    y += 86
    ta = y
    tfield(p, X + 16, y, fw, "Track artist", "Varies", "varies", None if menu_open else "Keeps each song's value")
    y += 86
    hw = (fw - 12) / 2
    tfield(p, X + 16, y, hw, "Year", "2019", "keep")
    tfield(p, X + 28 + hw, y, hw, "Genre", "Folk", "remove", "Removes from 12")
    if not menu_open:
        m.vb(p, X + PW - 26, y - 2, 6)
    y += 86
    tw3 = (fw - 24) / 3
    tfield(p, X + 16, y, tw3, "Disc number", "1", "keep")
    tfield(p, X + 28 + tw3, y, tw3, "Disc count", "1", "keep")
    tfield(p, X + 40 + 2 * tw3, y, tw3, "Tracks on disc", "12", "keep")
    m.status_bar(p, X, Y)
    m.app_bar(p, X, Y, "Edit Tags", f"{ALB} · 12 songs", back=True)
    o = m.screen_bottom(p, X, Y, bar=("buttons", [(None, "Cancel", "tonal"), ("check", "Apply", "filled")]))
    p.badge(X + PW - 28, o["top"] + 12, 8)
    if menu_open:
        field_menu(p, X, ta + 54)
        p.badge(X + PW - 28, ta + 68, 4)


def field_menu(p, X, y):
    """Track artist's choices: Keep first (ticked), each value with its count, then Remove."""
    c = p.c
    x, w = X + 16, PW - 32
    items = [("Keep · Varies", "", True), ("Mara Lind", "9 songs", False), ("Mara Lind & Oskar Vey", "2 songs", False),
             ("Oskar Vey", "1 song", False),
             None, ("Remove from 12 songs", "", False)]
    h = 8 + sum(9 if i is None else 48 for i in items) + 8
    p.r(x + 2, y + 3, w, h, "#00000022", rx=10)
    p.r(x, y, w, h, c["sheet"], c["line"], rx=10, sw=0.8)
    yy = y + 8
    for it in items:
        if it is None:
            p.l(x, yy + 4, x + w, yy + 4, c["line"])
            yy += 9
            continue
        lab, cnt, on = it
        if on:
            p.r(x, yy, w, 48, c["chipsel"])
            p.g("check", x + 24, yy + 24, c["text"], 0.8)
        p.t(x + 48, yy + 29, lab, 15, c["warn"] if lab.startswith("Remove") else c["text"])
        if cnt:
            p.t(x + w - 16, yy + 29, cnt, 13, c["dim"], "end")
        yy += 48


def track_row(p, X, y, n, title, fname, length, dup=False):
    c = p.c
    h = 56
    p.r(X + 16, y + 10, 34, 26, c["warnbg"] if dup else c["btn"], c["warn"] if dup else None, rx=6)
    p.t(X + 33, y + 28, n, 13, c["warn"] if dup else c["text"], "middle", bold=True)
    p.t(X + 62, y + 27, title, 15, maxw=PW - 130)
    p.t(X + PW - 20, y + 27, length, 13.5, c["dim"], "end")
    p.t(X + 62, y + 46, fname, 12.5, c["dim"], maxw=PW - 90)
    p.l(X + 62, y + h - 1, X + PW - 16, y + h - 1, c["line"], 0.6)
    return y + h


def tracks_tab(p, X, Y):
    c = p.c
    p.r(X, Y + TOP, PW, PH - TOP, c["bg"])
    y = Y + TOP + 8
    p.t(X + 20, y + 26, "Tracks · 12", 15, bold=True)
    bw = tw("Number from…", 14) * 1.06 + 30
    p.r(X + PW - 16 - bw, y + 4, bw, 36, c["btn"], rx=18)
    p.t(X + PW - 16 - bw / 2, y + 27, "Number from…", 14, c["text"], "middle", bold=True)
    m.vb(p, X + PW - 26 - bw - 14, y + 22, 9)
    y += 48
    p.r(X + 12, y, PW - 24, 34, c["warnbg"], c["warn"], rx=10)
    p.g("warn", X + 30, y + 17, c["warn"], 0.8)
    p.t(X + 48, y + 22, "No. 5 is used twice · track 9 has no title", 13, c["warn"], bold=True)
    p.badge(X + PW - 30, y + 17, 10)
    y += 40
    for s in SONGS[6:8]:
        y = track_row(p, X, y, s[0], s[1], s[2], s[3])
    y += 4
    # the open row
    h = 206
    p.r(X + 8, y, PW - 16, h, c["card"], c["acc"], rx=14, sw=1.4)
    p.t(X + 24, y + 32, "track09.flac · 2:58", 12.5, c["dim"])
    m.vb(p, X + PW - 150, y + 28, 7)
    fy = y + 62
    tfield(p, X + 20, fy, PW - 40, "Title", "", "keep", drop=False, focus=True, caret=True)
    p.t(X + 34, fy + 32, "", 14)
    helper(p, X + 20, fy + 52, "Title missing · from file name: “track09”", c["warn"])
    fy += 84
    nw = 70
    tfield(p, X + 20, fy, nw, "No.", "9", "keep", drop=False)
    tfield(p, X + 28 + nw, fy, nw - 10, "Disc", "1", "keep", drop=False)
    aw = PW - 40 - nw - (nw - 10) - 16
    tfield(p, X + 36 + 2 * nw - 10, fy, aw, "Artist", "Same as album", "varies", drop=False)
    # Move Up / Move Down, 48 dp each, at the card's top right
    for k, d in enumerate((1, -1)):
        bx = X + PW - 128 + k * 56
        p.r(bx, y + 4, 48, 48, c["btn"], rx=24)
        cx, cy = bx + 24, y + 28
        p.path(f"M{cx-6},{cy+3*d} L{cx},{cy-3*d} L{cx+6},{cy+3*d}", stroke=c["text"], sw=2)
    ky = m.keyboard(p, X, Y)
    # the keyboard's action key says Next
    p.r(X + PW - 58, ky + 12 + 3 * 54, 52, 44, c["accfill"], rx=6)
    p.t(X + PW - 32, ky + 12 + 3 * 54 + 27, "Next", 12.5, c["onacc"], "middle", bold=True)
    m.status_bar(p, X, Y)
    m.app_bar(p, X, Y, "Edit Tags", f"{ALB} · 12 songs", back=True)


RESULTS = [  # title, artist, year · country, format · label · cat no., barcode, discs · tracks
    ("Tidewater Songs", ART, "2019 · NO", "CD · Fjordlyd · FJ-112", "0701234567891", "1 disc · 12 tracks"),
    ("Tidewater Songs", ART, "2019 · XE", "Digital · Fjordlyd", "No barcode", "1 disc · 12 tracks"),
    ("Tidewater Songs", ART, "2020 · DE", "2×12″ Vinyl · Kaimauer · KM-07", "4012345678906", "2 discs · 13 tracks"),
    ("Tidewater (Live)", ART, "2021 · NO", "CD · Fjordlyd · FJ-131", "0701234567990", "1 disc · 9 tracks"),
    ("Tidewater Sessions", "Mara Lind Trio", "2016 · SE", "CD · Strand · STR 4", "No barcode", "1 disc · 7 tracks"),
    ("Tide Water", "Marlin Day", "2008 · US", "CD · Lowtide · LT-22", "0098765432112", "1 disc · 11 tracks"),
]


def result_card(p, X, y, r, sel=False):
    c = p.c
    h = 104
    p.r(X + 12, y, PW - 24, h, c["chipsel"] if sel else c["card"], c["acc"] if sel else c["line"], rx=14,
        sw=1.4 if sel else 0.8)
    m.cover(p, X + 24, y + 14, 48)
    tx = X + 84
    p.t(tx, y + 26, r[0], 15, bold=True, maxw=PW - 110)
    p.t(tx, y + 45, f"{r[1]} · {r[2]}", 12.5, c["dim"], maxw=PW - 110)
    p.t(tx, y + 63, r[3], 12.5, c["dim"], maxw=PW - 110)
    p.t(tx, y + 81, r[4] if r[4].startswith("No ") else f"Barcode {r[4]}", 12.5, c["dim"], maxw=PW - 110)
    p.t(tx, y + 98, r[5], 12.5, c["dim"], maxw=PW - 110)
    return y + h + 8


def search_terms_tab(p, X, Y):
    c = p.c
    p.r(X, Y + TOP, PW, PH - TOP, c["bg"])
    y = Y + TOP + 14
    hw = (PW - 44) / 2
    m.field(p, X + 16, y, hw, "Artist", ART, h=48, bg=c["bg"])
    m.field(p, X + 28 + hw, y, hw, "Album", "Tidewater Songs", h=48, bg=c["bg"])
    m.vb(p, X + PW - 22, y - 4, 11)
    y += 62
    m.field(p, X + 16, y, hw, "Song title", "optional", h=48, bg=c["bg"], dim_value=True)
    m.field(p, X + 28 + hw, y, hw, "Barcode or link", "optional", h=48, bg=c["bg"], dim_value=True)
    y += 60
    p.t(X + 20, y + 14, "A MusicBrainz release link opens that edition.", 12.5, c["dim"])
    y += 26
    p.r(X + 16, y, PW - 32, 44, c["accfill"], rx=22)
    p.g("search", X + PW / 2 - 40, y + 22, c["onacc"], 0.75)
    p.t(X + PW / 2 + 8, y + 27, "Search", 14.5, c["onacc"], "middle", bold=True)
    y += 58
    p.t(X + 20, y + 14, "23 releases · MusicBrainz · page 1 of 3", 12.5, c["dim"])
    m.vb(p, X + PW - 26, y + 9, 12)
    y += 26
    for r in RESULTS[:4]:
        y = result_card(p, X, y, r)
    m.status_bar(p, X, Y)
    m.app_bar(p, X, Y, "Search MusicBrainz", f"{ALB} · 12 songs", back=True)
    m.screen_bottom(p, X, Y)


def results_tab(p, X, Y):
    c = p.c
    p.r(X, Y + TOP, PW, PH - TOP, c["bg"])
    y = Y + TOP
    # the terms, folded once the list scrolls; a tap opens them again
    p.r(X, y, PW, 48, c["surf"])
    p.g("search", X + 28, y + 24, c["dim"], 0.75)
    p.t(X + 52, y + 29, "Mara Lind · Tidewater Songs", 14.5, c["text"], maxw=PW - 140)
    p.g("edit", X + PW - 30, y + 24, c["text"], 0.8)
    m.vb(p, X + PW - 62, y + 24, 11)
    y += 58
    p.t(X + 20, y + 14, "23 releases · page 1 of 3", 12.5, c["dim"])
    y += 24
    for i, r in enumerate(RESULTS):
        y = result_card(p, X, y, r, sel=(i == 0))
    m.vb(p, X + PW - 30, Y + TOP + 120, 12)
    m.status_bar(p, X, Y)
    m.app_bar(p, X, Y, "Search MusicBrainz", f"{ALB} · 12 songs", back=True)
    o = m.screen_bottom(p, X, Y, bar=("buttons", [(None, "Previous", "dim"), (None, "Next page", "tonal")]))


PAIRS = [  # release no., title, length, local file, local length, off; "nosong" / "notrack" rows in place
    ("1", "Salt Road", "3:41", "01 salt road.flac", "3:42", ""),
    ("2", "Harbour Lights", "4:05", "02 harbour lights.flac", "4:05", ""),
    ("3", "The Long Shoal", "4:57", "track03.flac", "5:11", "+14 s"),
    ("4", "Kestrel", "3:28", "04 kestrel.flac", "3:28", ""),
    ("5", "Low Water", "4:46", "05 low water.flac", "4:47", ""),
    ("6", "Paper Boats", "3:55", "06 paper boats.flac", "3:56", ""),
    ("7", "Northern Shelf", "4:20", "07 northern shelf.flac", "4:20", ""),
    ("8", "Fogbound", "6:01", "08 fogbound.flac", "6:02", ""),
    ("9", "Driftwood", "3:20", "", "", "nosong"),
    ("", "", "", "track09.flac", "2:58", "notrack"),
    ("10", "Ebb", "2:44", "10 ebb.flac", "2:44", ""),
    ("11", "Lantern Hill", "4:10", "11 lantern hill.flac", "4:10", ""),
    ("12", "Tidewater", "4:33", "12 tidewater.flac", "4:34", ""),
]


def pair_row(p, X, y, no, t, ln, f, fl, off):
    c = p.c
    if off in ("nosong", "notrack"):
        h = 64
        p.r(X + 12, y + 4, PW - 24, h - 8, c["warnbg"], c["warn"], rx=10)
        if off == "nosong":
            p.t(X + 26, y + 27, f"{no} {t} · {ln}", 14, c["warn"], bold=True)
            p.t(X + 26, y + 46, "No song paired", 12.5, c["dim"])
            lab = "Pair Song…"
        else:
            p.t(X + 26, y + 27, f"{f} · {fl}", 14, c["warn"], bold=True)
            p.t(X + 26, y + 46, "No track for this song", 12.5, c["dim"])
            lab = "Pair Track…"
        bw = tw(lab, 13.5) * 1.12 + 34
        p.r(X + PW - 24 - bw, y + 12, bw, 40, c["bg"], c["line"], rx=20, sw=1.2)
        p.t(X + PW - 24 - bw / 2, y + 37, lab, 13.5, c["text"], "middle", bold=True)
        return y + h
    p.r(X + 16, y + 8, 30, 22, c["btn"], rx=6)
    p.t(X + 31, y + 24, no, 12, c["text"], "middle", bold=True)
    p.t(X + 58, y + 24, t, 14.5, maxw=PW - 140)
    p.t(X + PW - 20, y + 24, ln, 13, c["dim"], "end")
    p.t(X + 58, y + 43, "↳ " + f, 12.5, c["warn"] if off else c["dim"], maxw=PW - 150)
    p.t(X + PW - 20, y + 43, f"{fl} {off}".strip(), 12.5, c["warn"] if off else c["dim"], "end", bold=bool(off))
    p.l(X + 58, y + 53, X + PW - 16, y + 53, c["line"], 0.6)
    return y + 54


def import_chips(p, X, y):
    c = p.c
    p.t(X + 20, y + 14, "Import", 13, c["dim"], bold=True)
    m.vb(p, X + PW - 26, y + 8, 14)
    y += 24
    chips = [("Album", True), ("Album artist", True), ("Track artist", True), ("Year", True), ("Genre", False),
             ("Titles", True), ("Numbers", True), ("Discs", True), ("Cover", False)]
    cx = X + 16
    for lab, on in chips:
        w = tw(lab, 13) * 1.08 + (40 if on else 22)
        if cx + w > X + PW - 16:
            cx = X + 16
            y += 40
        p.r(cx, y, w, 32, c["chipsel"] if on else c["bg"], None if on else c["frame"], rx=8, sw=1)
        lx = cx + 11
        if on:
            p.g("check", cx + 16, y + 16, c["text"], 0.6)
            lx += 18
        p.t(lx, y + 21, lab, 13, c["text"], bold=on)
        cx += w + 8
    y += 44
    p.t(X + 20, y + 14, "Replaces 3 titles you typed", 12.5, c["warn"], bold=True)
    p.t(X + PW - 20, y + 14, "Show", 13, c["acc"], "end", bold=True)
    return y + 26


def edition_tab(p, X, Y, scrolled=False):
    c = p.c
    p.r(X, Y + TOP, PW, PH - TOP, c["bg"])
    y = Y + TOP + 10
    if not scrolled:
        m.cover(p, X + 16, y, 60)
        p.t(X + 90, y + 18, "Mara Lind · 1 disc · 12 tracks", 13, c["text"], bold=True, maxw=PW - 110)
        p.t(X + 90, y + 37, "Barcode 0701234567891", 12.5, c["dim"], maxw=PW - 110)
        p.t(X + 90, y + 55, "Front cover · 1200 × 1200", 12.5, c["dim"], maxw=PW - 110)
        y += 72
        p.l(X, y, X + PW, y, c["line"], 0.8)
        p.t(X + 20, y + 22, "Tracks and your songs · 11 of 12 paired", 13, c["dim"], bold=True)
        m.vb(p, X + PW - 26, y + 16, 13)
        y += 32
        for row in PAIRS[:9]:
            y = pair_row(p, X, y, *row)
    else:
        for row in PAIRS[6:]:
            y = pair_row(p, X, y, *row)
        m.vb(p, X + PW - 70, Y + TOP + 22, 13)
        y += 10
        import_chips(p, X, y)
    m.status_bar(p, X, Y)
    m.app_bar(p, X, Y, "Tidewater Songs", "NO · 2019 · CD · Fjordlyd FJ-112", back=True)
    o = m.screen_bottom(p, X, Y, bar=("buttons", [(None, "Cancel", "tonal"), ("check", "Apply", "filled")]))
    p.badge(X + PW - 28, o["top"] + 12, 15)


COVERS = [  # edition, source, size, state
    ("Current cover", "on 10 of 12 songs", "600 × 600 · JPEG", "current"),
    ("NO 2019 · CD", "Cover Art Archive", "1200 × 1200", "chosen"),
    ("DE 2020 · Vinyl", "Cover Art Archive", "3000 × 3000", ""),
    ("XE 2019 · Digital", "Cover Art Archive", "No front cover", "none"),
]


def cover_tab(p, X, Y):
    c = p.c
    p.r(X, Y + TOP, PW, PH - TOP, c["bg"])
    y = Y + TOP
    p.r(X, y, PW, 48, c["surf"])
    p.g("search", X + 28, y + 24, c["dim"], 0.75)
    p.t(X + 52, y + 29, "Mara Lind · Tidewater Songs", 14.5, c["text"], maxw=PW - 110)
    p.g("edit", X + PW - 30, y + 24, c["text"], 0.8)
    y += 58
    cw = (PW - 44) / 2
    T = 104                       # the thumbnail, centred, ending 12 dp above the title
    for i, (ed, src, size, st) in enumerate(COVERS):
        cx = X + 16 + (i % 2) * (cw + 12)
        cy = y + (i // 2) * 200
        chosen = st == "chosen"
        p.r(cx, cy, cw, 190, c["chipsel"] if chosen else c["card"], c["acc"] if chosen else c["line"], rx=14,
            sw=2 if chosen else 0.8)
        tx = cx + (cw - T) / 2
        if st == "none":
            p.r(tx, cy + 12, T, T, c["bg"], c["frame"], rx=8, dash=True)
            p.t(tx + T / 2, cy + 12 + T / 2 + 5, "No picture", 13, c["dim"], "middle", italic=True)
        else:
            m.cover(p, tx, cy + 12, T)
        rx_, ry_ = cx + cw - 22, cy + 140
        if st == "none":          # nothing to pick: a disabled radio
            p.circ(rx_, ry_, 9, c["btn"], c["line"], 2)
        else:
            m.radio(p, rx_, ry_, chosen)
        p.t(cx + 12, cy + 145, ed, 13.5, bold=True, maxw=cw - 50)
        p.t(cx + 12, cy + 164, src, 12.5, c["dim"], maxw=cw - 24)
        p.t(cx + 12, cy + 182, size, 12.5, c["warn"] if st == "none" else c["dim"], bold=st == "none",
            maxw=cw - 24)
    m.vb(p, X + 16 + cw + 12 + 12, y + 14, 16)
    m.vb(p, X + 16 + cw + 12 + 12, y + 214, 18)
    y += 2 * 200 + 6
    p.t(X + 20, y + 20, "Embed at", 14, c["dim"])
    m.chip(p, X + 90, y + 2, "500 px ▾", bg=c["btn"], h=32, size=13.5)
    p.t(X + 180, y + 22, "scaled to 500 × 500", 12.5, c["dim"])
    m.vb(p, X + PW - 26, y + 18, 17)
    m.status_bar(p, X, Y)
    m.app_bar(p, X, Y, "Search Cover", "3 editions · 2 with a front cover", back=True)
    o = m.screen_bottom(p, X, Y, bar=("buttons", [(None, "Cancel", "tonal"), ("check", "Use Cover", "filled")]),
                        note=("Download failed. Cover kept.", "Try Again"))
    p.badge(X + PW - 28, o["top"] + 12, 19)
    p.badge(X + 245, o["top"] - 32, 18)


IMPORTS = [("01 salt road.flac", "3:42", "1 · salt road"), ("02 harbour lights.flac", "4:05", "2 · harbour lights"),
           ("track03.flac", "5:11", ""), ("04 kestrel.flac", "3:28", "4 · kestrel"),
           ("05 low water.flac", "4:47", "5 · low water"), ("06 paper boats.flac", "3:56", "6 · paper boats"),
           ("07 northern shelf.flac", "4:20", "7 · northern shelf"), ("08 fogbound.flac", "6:02", "8 · fogbound")]


def nav_bar3(p, X, Y, sel=0, waiting=1):
    """mockups.py's bottom navigation bar, for however many destinations there are (History is gone)."""
    c = p.c
    n = len(m.DESTS)
    row_y = Y + PH - m.NAV - m.NAVB
    slot = PW / n
    cx = [X + slot * i + slot / 2 for i in range(n)]
    cy = row_y + 22
    p.r(X, row_y, PW, m.NAVB, c["hdr"])
    for i, (g, lab) in enumerate(m.DESTS):
        on = i == sel
        if on:
            p.r(cx[i] - 28, cy - 15, 56, 30, c["chipsel"], rx=15)
        p.g(g, cx[i], cy, c["text"], 0.9)
        p.t(cx[i], row_y + 54, lab, 12, c["text"] if on else c["dim"], "middle", bold=on)
    if waiting:
        bx, by = cx[1] + 9, cy - 16
        p.r(bx, by, 16, 16, c["cnt"], rx=8)
        p.t(bx + 8, by + 12, str(waiting), 10.5, c["cntfg"], "middle", bold=True)
    return dict(row=row_y, cx=cx, cy=cy)


m.nav_bar = nav_bar3


def import_select_tab(p, X, Y):
    """Import with songs checked (long press, then taps): the checked songs go to Edit Tags or Search MusicBrainz
    as one album; ✕ clears the checks, and Start groups everything automatically again."""
    c = p.c
    p.r(X, Y + TOP, PW, PH - TOP, c["bg"])
    y = Y + TOP + 6
    for f, ln, hint in IMPORTS:
        m.tick(p, X + 34, y + 28, True)
        p.t(X + 64, y + 24, f, 14.5, maxw=PW - 90)
        p.t(X + 64, y + 43, f"Track · {ln}", 12.5, c["dim"])
        p.g("tag", X + 152, y + 39, c["acc"] if hint else c["faint"], 0.55)
        p.t(X + 164, y + 43, hint or "No tags", 12.5, c["text"] if hint else c["faint"], italic=not hint,
            maxw=PW - 186)
        p.l(X + 64, y + 55, X + PW - 16, y + 55, c["line"], 0.6)
        y += 58
    m.vb(p, X + PW - 26, Y + TOP + 30, 20)
    m.status_bar(p, X, Y)
    p.r(X, Y + m.SB, PW, m.TITLE, c["chipsel"])
    m.title_row(p, X, Y, "12 selected", "of 13 added · 50 min", fill=c["chipsel"], lead="close")
    p.badge(X + 190, Y + m.SB + 22, 22)
    m.DESTS[:] = [d for d in m.DESTS if d[1] != "History"]   # the bar today: Import, Queue, Menu
    o = m.screen_bottom(p, X, Y, nav=0, waiting=1,
                        bar=("buttons", [("edit", "Edit Tags", "tonal"), ("search", "Search MusicBrainz", "filled")]))
    p.badge(X + PW - 28, o["top"] + 12, 21)


def release_tab(p, X, Y):
    c = p.c
    p.r(X, Y + TOP, PW, PH - TOP, c["bg"])
    y = Y + TOP + 8
    m.steps(p, X, y, 0, items=("Release", "Tags"), dot=0)
    y += 48
    p.t(X + 20, y + 14, "Tags from the file name", 12.5, c["dim"], bold=True)
    fw = (PW - 48) / 2
    m.field(p, X + 16, y + 30, fw, "Artist", ART, h=44, bg=c["bg"])
    m.field(p, X + 32 + fw, y + 30, fw, "Album", "tidewater", h=44, bg=c["bg"])
    y += 90
    p.g("warn", X + 28, y + 12, c["warn"], 0.8)
    for i, ln in enumerate(m.wrap("No release found: correct the artist or album above, or tag the songs yourself.",
                                  13.5, PW - 70)):
        p.t(X + 44, y + 17 + 19 * i, ln, 13.5, c["text"])
    y += 58
    for g, lab, sub in (("edit", "Edit Tags", "Type the album once, then each title"),
                        ("search", "Search MusicBrainz", "Artist, album, song, barcode or link")):
        p.r(X + 12, y, PW - 24, 64, c["card"], c["line"], rx=14, sw=0.8)
        p.g(g, X + 38, y + 32, c["text"], 0.9)
        p.t(X + 64, y + 28, lab, 15, bold=True)
        p.t(X + 64, y + 48, sub, 12.5, c["dim"], maxw=PW - 110)
        p.g("chev", X + PW - 34, y + 32, c["dim"], 0.8)
        y += 72
    m.vb(p, X + PW - 26, y - 150, 1)
    m.status_bar(p, X, Y)
    m.job_bar(p, X, Y, "No release found", title="12 songs")
    m.screen_bottom(p, X, Y, bar=("buttons", [(None, "Continue without a release", "tonal")]))


def draw(c):
    frames_ = [
        (import_select_tab, "Import with 12 songs checked: tag them by hand as one album"),
        (release_tab, "Release with no match: Edit Tags and Search MusicBrainz"),
        (form_tab, "Edit Tags: shared fields, Keep, Varies, changed and Remove"),
        (lambda p, X, Y: form_tab(p, X, Y, menu_open=True), "Track artist's choices"),
        (tracks_tab, "Tracks scrolled, one row open above the keyboard"),
        (search_terms_tab, "Search MusicBrainz: terms filled from the draft"),
        (results_tab, "Results, full height; one release tapped"),
        (edition_tab, "Edition: its facts and tracks paired with my songs, in release order"),
        (lambda p, X, Y: edition_tab(p, X, Y, scrolled=True), "Edition scrolled: unpaired track and song in place, Import"),
        (cover_tab, "Search Cover: one chosen, one with no front cover, a failed download"),
    ]
    p = m.new_pic(c, len(frames_), extra_h=30)
    for i, (fn, cap) in enumerate(frames_):
        X, Y = m.px(i), m.PY
        m.phone(p, X, Y, cap)
        p._foot = Y + PH - m.NAV - 64
        fn(p, X, Y)
    m.close_clip(p)
    m.frames(p)
    p.o.extend(p.late)
    with open(os.path.join(HERE, "android.svg"), "w") as f:
        f.write(p.svg())
    for t in m.TRUNCATED:
        print("cut short:", t, file=sys.stderr)


if __name__ == "__main__":
    draw(m.LIGHT)
