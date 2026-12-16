#!/usr/bin/env python3
"""Writes the Android launcher icon's layers (res/drawable/ic_launcher_*.xml) from icon/adaptive-*.svg, so the app's
icon is always the one the Designer judged. Run after icon/draw.py changes the drawing: python3 scripts/android/icon-vectors.py
The SVGs hold a 108 dp rect (background) or paths in a group `translate(54 54) scale(k) translate(-512 -512)`."""
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
OUT = os.path.join(ROOT, "android/app/src/main/res/drawable")
HEAD = ('<?xml version="1.0" encoding="utf-8"?>\n<!-- {what} Written by scripts/android/icon-vectors.py from '
        'icon/adaptive-{name}.svg: edit the drawing there. -->\n<vector xmlns:android="http://schemas.android.com/apk/res/android"\n'
        '    android:width="108dp" android:height="108dp" android:viewportWidth="108" android:viewportHeight="108">\n')


def layer(name, what):
    svg = open(os.path.join(ROOT, f"icon/adaptive-{name}.svg")).read()
    body = []
    rect = re.search(r'<rect width="108" height="108" fill="(#[0-9A-Fa-f]{6})"', svg)
    if rect:
        body.append(f'    <path android:fillColor="#FF{rect[1][1:].upper()}" android:pathData="M0,0 H108 V108 H0 Z" />\n')
    group = re.search(r'translate\(54 54\) scale\(([0-9.]+)\) translate\(-512 -512\)', svg)
    paths = re.findall(r'<path d="([^"]+)"(?: fill="(#[0-9A-Fa-f]{6})")?', svg)
    if paths:
        if not group:
            sys.exit(f"icon-vectors: adaptive-{name}.svg has paths outside the expected group")
        k = float(group[1])
        # A VectorDrawable group scales about its pivot, then translates: 512 + k(x - 512) - 458 = 54 + k(x - 512).
        body.append(f'    <group android:pivotX="512" android:pivotY="512" android:scaleX="{k}" android:scaleY="{k}"'
                    ' android:translateX="-458" android:translateY="-458">\n')
        for d, fill in paths:
            color = "#FF" + (fill or "#FFFFFF")[1:].upper()
            body.append(f'        <path android:fillColor="{color}" android:pathData="{d}" />\n')
        body.append('    </group>\n')
    if not body:
        sys.exit(f"icon-vectors: nothing found in adaptive-{name}.svg")
    os.makedirs(OUT, exist_ok=True)
    with open(os.path.join(OUT, f"ic_launcher_{name}.xml"), "w") as f:
        f.write(HEAD.format(what=what, name=name) + "".join(body) + "</vector>\n")


layer("background", "The launcher icon's background layer: the tile's teal.")
layer("foreground", "The launcher icon's foreground layer: the waveform cut in three.")
layer("monochrome", "The themed icon (Android 13+): the same glyph; the launcher keeps only its alpha.")
print("icon-vectors: wrote ic_launcher_background, _foreground and _monochrome")
