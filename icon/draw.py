"""Draws Herb's Remixer's icon SVGs from one set of numbers, so the master, the small drawing and Android's adaptive
layers always agree. Run: python3 icon/draw.py   (writes icon/*.svg; icon/render.sh then makes the PNG previews)

The glyph: one waveform, cut straight through at two loud points into three pieces; its outline carries on across
both cuts, so it reads as one recording become three tracks (README.md).
"""
import os

HERE = os.path.dirname(os.path.abspath(__file__))
TILE = "#00897B"   # teal: free of his other apps' blue and green, Picard's purple, Kwave's blue, SoundCloud's orange
GLYPH = "#FFFFFF"

# The waveform's outline: (x, half-height) knots on the 1024 grid, centred on y = 512. A cut is the gap between two
# knots listed in CUTS; each piece is drawn from its own knots, with the curve's tangents taken across the cut so the
# outline lines up on both sides.
KNOTS = [(224, 60), (258, 150), (292, 110), (326, 220), (360, 170),                      # piece 1
         (384, 200),                                                                      # inside cut 1
         (408, 160), (440, 230), (472, 150), (504, 256), (536, 180), (568, 240), (600, 170),  # piece 2
         (624, 190),                                                                      # inside cut 2
         (648, 180), (686, 210), (724, 120), (762, 150), (800, 50)]                       # piece 3
CUTS = [(360, 408), (600, 648)]


def _segments(pts):
    """Catmull-Rom through all knots, as one cubic Bezier per pair of neighbours."""
    segs = []
    for i in range(len(pts) - 1):
        p0, p1, p2 = pts[max(i - 1, 0)], pts[i], pts[i + 1]
        p3 = pts[min(i + 2, len(pts) - 1)]
        c1 = (p1[0] + (p2[0] - p0[0]) / 6, p1[1] + (p2[1] - p0[1]) / 6)
        c2 = (p2[0] - (p3[0] - p1[0]) / 6, p2[1] - (p3[1] - p1[1]) / 6)
        segs.append((p1, c1, c2, p2))
    return segs


def _n(v):
    return f"{v:.1f}".rstrip("0").rstrip(".")


def pieces():
    """One closed path per piece: top outline left to right, down the cut, bottom outline back (mirrored)."""
    top = [(x, 512 - a) for x, a in KNOTS]
    segs = _segments(top)
    groups, cur = [], []
    for s in segs:
        if any(a <= s[0][0] < b for a, b in CUTS):   # the gap itself is not drawn
            if cur:
                groups.append(cur); cur = []
            continue
        cur.append(s)
    groups.append(cur)
    paths = []
    for g in groups:
        (x0, y0), (x1, y1) = g[0][0], g[-1][3]
        d = f"M{_n(x0)} {_n(1024 - y0)} L{_n(x0)} {_n(y0)}"
        for _, c1, c2, p2 in g:
            d += f" C{_n(c1[0])} {_n(c1[1])} {_n(c2[0])} {_n(c2[1])} {_n(p2[0])} {_n(p2[1])}"
        d += f" L{_n(x1)} {_n(1024 - y1)}"
        for p1, c1, c2, p2 in reversed(g):   # the same curve mirrored about y = 512, walked backwards
            d += f" C{_n(c2[0])} {_n(1024 - c2[1])} {_n(c1[0])} {_n(1024 - c1[1])} {_n(p1[0])} {_n(1024 - p1[1])}"
        paths.append(d + " Z")
    return paths


# The small drawing (48 px and under): each piece a solid stepped silhouette, every edge on the 64-unit grid (one
# pixel at 16 px, two at 32, three at 48), ten columns centred on 512, the middle piece the longest as in the master. Columns of 64; half-heights in multiples of 64 around y = 512.
SMALL = [[(192, 128), (256, 256)],                              # piece 1: columns starting at x, half-height
         [(384, 192), (448, 128), (512, 256), (576, 192)],      # piece 2 (x 320-384 is the first cut)
         [(704, 192), (768, 128)]]                              # piece 3 (x 640-704 is the second cut)


def small_pieces():
    paths = []
    for cols in SMALL:
        d = f"M{cols[0][0]} 512"
        for x, h in cols:
            d += f" L{x} {512 - h} L{x + 64} {512 - h}"
        for x, h in reversed(cols):
            d += f" L{x + 64} {512 + h} L{x} {512 + h}"
        paths.append(d + " Z")
    return paths


SVG = '<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{w}" viewBox="0 0 {w} {w}">\n'
TILE_RECT = f'  <rect x="100" y="100" width="824" height="824" rx="185" fill="{TILE}"/>\n'
# Android adaptive layers are 108 dp; the launcher shows the middle 72 dp and keeps a 66 dp circle (the safe zone)
# whole under every mask. The tile's 824 units map onto those 72 dp, as Herb's Download Manager does.
ADAPT = '  <g transform="translate(54 54) scale({s}) translate(-512 -512)">\n'.format(s=round(72 / 824, 6))


def write(name, body):
    with open(os.path.join(HERE, name), "w") as f:
        f.write(body)


def reach_dp():
    """How far the glyph (its curves' control points, which bound it) reaches from the centre, in dp."""
    import math, re
    nums = [float(v) for d in pieces() for v in re.findall(r"-?\d+\.?\d*", d)]
    return round(max(math.hypot(x - 512, y - 512) for x, y in zip(nums[0::2], nums[1::2])) * 72 / 824, 1)


def main():
    assert reach_dp() <= 33, "the glyph leaves the 66 dp safe circle"
    big = "".join(f'  <path d="{d}" fill="{GLYPH}"/>\n' for d in pieces())
    write("icon.svg", SVG.format(w=1024)
          + "  <!-- Herb's Remixer: one waveform cut into three pieces, the outline carrying on across both cuts: one long\n"
            "       recording become separate tracks. One white glyph on one teal tile (design.md rule 5). Drawn by draw.py.\n"
            "       macOS-style grid: an 824-unit rounded square centred on a 1024 canvas; 48 px and under use icon-small.svg. -->\n"
          + TILE_RECT + big + "</svg>\n")
    small = "".join(f'  <path d="{d}" fill="{GLYPH}"/>\n' for d in small_pieces())
    write("icon-small.svg", SVG.format(w=1024)
          + "  <!-- Herb's Remixer at 48 px and under: the same three pieces as solid steps, every edge on the 64-unit grid\n"
            "       (whole pixels at 16, 32 and 48 px). The curves of icon.svg blur this small. Drawn by draw.py. -->\n"
          + TILE_RECT + small + "</svg>\n")
    write("adaptive-background.svg", SVG.format(w=108)
          + "  <!-- Android adaptive icon, background layer: the tile's teal, full bleed (108 dp). -->\n"
          + f'  <rect width="108" height="108" fill="{TILE}"/>\n</svg>\n')
    fg = "".join(f'    <path d="{d}" fill="{GLYPH}"/>\n' for d in pieces())
    write("adaptive-foreground.svg", SVG.format(w=108)
          + "  <!-- Android adaptive icon, foreground layer: icon.svg's glyph, 824 units onto the visible 72 dp, inside the\n"
            f"       66 dp safe circle (its farthest point is {reach_dp()} dp from the centre). -->\n"
          + ADAPT + fg + "  </g>\n</svg>\n")
    mono = "".join(f'    <path d="{d}" fill="#000000"/>\n' for d in pieces())
    write("adaptive-monochrome.svg", SVG.format(w=108)
          + "  <!-- Android 13+ themed icon (monochrome layer): the same glyph in one colour; the launcher keeps only its\n"
            "       alpha and paints it in the wallpaper's tones. -->\n"
          + ADAPT + mono + "  </g>\n</svg>\n")


if __name__ == "__main__":
    main()
