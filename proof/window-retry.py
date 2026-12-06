#!/usr/bin/env python3
"""The mid-track windows taken at 50 % of each track, looked up again with the whole track's true duration instead
of the window's own length: does AcoustID's duration filter explain the 0/72? Prints one line per window and a count."""
import json, os, sys
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import lookup
src = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "results/mac-rust-fingerprints.jsonl")
rows = [json.loads(l) for l in open(src)]
win = {l.split("\t")[0]: l.rstrip("\n").split("\t") for l in open(os.path.join(HERE, ".cache/in/window.tsv"))}
dur = {r["file"][6:-4]: r["duration_ms"] / 1000 for r in rows if r["file"].startswith("whole/")}
n = hits = 0
for r in rows:
    if r["file"].startswith("window/") and "-at50" in r["file"]:
        b = win[r["file"]][1]
        res = lookup.acoustid(r["fingerprint"], round(dur[b])).get("results", [])
        n += 1
        hits += bool(res)
        print(f"{r['file']}\ttrack length {round(dur[b])} s\t{len(res)} results")
print(f"windows with any result: {hits} of {n}")
