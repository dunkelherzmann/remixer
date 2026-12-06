#!/usr/bin/env python3
"""How well ffmpeg's silencedetect finds The Slip's real track boundaries, at several settings.
A boundary counts as found when a silence's midpoint is within 2 s of it. Prints a Markdown table."""
import re, subprocess, sys
album, bounds = sys.argv[1], sys.argv[2]
truth = [float(l.split("\t")[1]) for l in open(bounds)][1:]  # starts of tracks 2..10
print("| noise | min. silence | silences | boundaries found (of %d) | false cuts |" % len(truth))
print("|---|---|---|---|---|")
for noise in (-60, -50, -45, -40, -35, -30):
    for d in (0.3, 0.5, 1.0):
        err = subprocess.run(["ffmpeg", "-v", "info", "-i", album, "-af", f"silencedetect=noise={noise}dB:d={d}",
                              "-f", "null", "-"], capture_output=True, text=True).stderr
        s = [float(x) for x in re.findall(r"silence_start: ([\d.]+)", err)]
        e = [float(x) for x in re.findall(r"silence_end: ([\d.]+)", err)]
        mids = [(a + b) / 2 for a, b in zip(s, e)]
        found = sum(any(abs(m - t) <= 2 for m in mids) for t in truth)
        false = sum(not any(abs(m - t) <= 2 for t in truth) for m in mids)
        print(f"| {noise} dB | {d} s | {len(mids)} | {found} | {false} |")
