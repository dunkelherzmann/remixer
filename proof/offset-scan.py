#!/usr/bin/env python3
"""How far from a track's real start a fingerprint may begin and still match on AcoustID, on the joined album.
For each Slip track (2..10), takes 120 s of the album starting OFFSET s from the track's start (the Rust leg's
--start/--len) and looks it up with the track's true duration, and with that duration off by 10 s and 30 s
(the app knows a duration only roughly before it knows the release). Prints a Markdown table: matches per cell."""
import json, os, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lookup
HERE = os.path.dirname(os.path.abspath(__file__))
album = os.path.join(HERE, ".cache/in/album/test-slip-album.mp3")
exe = os.path.join(HERE, "rust/target/release/remixer-proof")
bounds = [l.rstrip("\n").split("\t") for l in open(os.path.join(HERE, ".cache/in/bounds.tsv"))][1:]
offsets = [-10, -5, -2, -1, 0, 1, 2, 5, 10, 20]
derrs = [0, 10, 30]
hits = {(o, e): 0 for o in offsets for e in derrs}
rows = []
for b, s, d in bounds:
    key = b.replace("test-slip-", "")
    title = lookup.TITLES[key]
    for o in offsets:
        out = subprocess.run([exe, "--start", str(float(s) + o), "--len", "120", album], capture_output=True, text=True).stdout
        fp = json.loads(out)["fingerprint"]
        for e in derrs:
            a = lookup.acoustid(fp, round(float(d)) + e)
            ok = any(r["score"] >= 0.5 and any(lookup.norm(x.get("title", "")).startswith(lookup.norm(title))
                     for x in r.get("recordings", []) or []) for r in a.get("results", []))
            best = max((r["score"] for r in a.get("results", [])), default=0)
            hits[(o, e)] += ok
            rows.append(f"{key}\t{o}\t{e}\t{'yes' if ok else 'no'}\t{best:.3f}")
open(os.path.join(HERE, "results/offset-scan.tsv"), "w").write("track\toffset_s\tduration_error_s\tmatched\tbest_score\n" + "\n".join(rows) + "\n")
print("| start off by | " + " | ".join(f"duration off by {e} s" for e in derrs) + " |")
print("|---|" + "---|" * len(derrs))
for o in offsets:
    print(f"| {o:+d} s | " + " | ".join(f"{hits[(o, e)]}/{len(bounds)}" for e in derrs) + " |")
