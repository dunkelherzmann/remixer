#!/usr/bin/env python3
"""How exact the duration sent to AcoustID must be: 120 s of the joined album from each Slip track's real start
(the Rust leg's --start/--len), looked up with the track's real duration moved by -10..+10 s. Markdown table."""
import json, os, subprocess, sys
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import lookup
album = os.path.join(HERE, ".cache/in/album/test-slip-album.mp3")
exe = os.path.join(HERE, "rust/target/release/remixer-proof")
bounds = [l.rstrip("\n").split("\t") for l in open(os.path.join(HERE, ".cache/in/bounds.tsv"))]
errs = [-10, -7, -5, -3, -2, 0, 2, 3, 5, 7, 10]
hits = {e: 0 for e in errs}
for b, s, d in bounds:
    t = lookup.TITLES[b.replace("test-slip-", "")]
    fp = json.loads(subprocess.run([exe, "--start", s, "--len", "120", album], capture_output=True, text=True).stdout)["fingerprint"]
    for e in errs:
        a = lookup.acoustid(fp, round(float(d)) + e)
        hits[e] += any(r["score"] >= 0.5 and any(lookup.norm(x.get("title", "")).startswith(lookup.norm(t))
                       for x in r.get("recordings", []) or []) for r in a.get("results", []))
print("| duration sent, off by | " + " | ".join(f"{e:+d} s" for e in errs) + " |")
print("|---|" + "---|" * len(errs))
print(f"| matched (of {len(bounds)}) | " + " | ".join(str(hits[e]) for e in errs) + " |")
