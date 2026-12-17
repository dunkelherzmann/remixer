#!/usr/bin/env python3
"""Writes docs/recheck/RC6-desktop-identify-tags.md from the mutation runs in this folder.

An entry is met on macOS when each of its mutants passes its tests at HEAD and fails
at least one of them with the mutation (rc6/mutate.py, mutants in rc6/mutants.json).
"""
import glob
import json
import os
import re
import subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
DOC = os.path.join(HERE, "..", "RC6-desktop-identify-tags.md")
FAIL = ("FAILED", "timeout (blocked)")

MANUAL = {
    "E145": ("not met", "Never built: the code has no LRCLIB lookup, and the entry itself waits for my approval to build."),
    "B53": ("not proved", "No test reaches the chosen version's details or the disc-aware track match "
            "(`Real::release_details`, `match_by_index`). Proposed with its test as its own piece."),
}
# Entries with a clause no run proves: shown with their proofs, but not met.
PARTIAL = {
    "B231": "The cover image clause has no failing run. A desktop folder can't refuse a cover image while it accepts "
            "the songs written beside it, so no test reaches the Documents fallback without a hook. Proposed with B53.",
}
REMARK = {
    "B5": "The named end-to-end test `a_burst_keeps_the_host_limit` survives M-B5: it checks only the pace of arrivals. "
          "The two limiter unit tests carry the proof.",
    "B65": "The macOS default-route check (`connection::wifi` on macOS) reads the live system and has no test; "
           "the route rules proved here are the Linux parser's, which run in the Mac's test build.",
    "B377": "Not met at first: the 8252aa0 redesign of Release dropped the Saved choice label. Fixed on this branch "
            "(7dc4f83) with the new test.",
    "E134": "Next and Back follow the guided steps (B417, B431, B471 tests); manual corrections survive returning "
            "to the same album (B427).",
}


def entries():
    readme = open(os.path.join(HERE, "..", "README.md")).read()
    sec = readme.split("### RC6-desktop-identify-tags")[1].split("\n### ")[0]
    out = []
    for line in sec.strip().split("\n")[1:]:
        m = re.match(r"- ([EB]\d+) \([^)]*\): (.*)", line.strip())
        if not m:
            continue
        eid, prefix = m.groups()
        prefix = prefix.rstrip("…")[:40]
        tracker = open(os.path.join(ROOT, "enhancements.md" if eid[0] == "E" else "bugs.md")).read()
        full = next(l for l in tracker.split("\n") if prefix in l)
        out.append((eid, re.sub(r"^- \[[ x]\] ", "", full)))
    return out


def main():
    muts = {}
    for f in sorted(glob.glob(os.path.join(HERE, "mut[0-9]*.json"))):
        muts.update(json.load(open(f)))
    why = {m["id"]: m["why"] for m in json.load(open(os.path.join(HERE, "mutants.json")))}
    sha = subprocess.run(["git", "rev-parse", "HEAD"], cwd=HERE, capture_output=True, text=True).stdout.strip()
    rows, counts = [], {}
    for eid, line in entries():
        if eid in MANUAL:
            verdict, proof = MANUAL[eid]
        else:
            proofs, ok = [], True
            for mid, r in muts.items():
                if eid not in r["entries"]:
                    continue
                head_ok = all(v == "ok" for v in r["at_head"].values())
                failed = [t.split(":")[1] for t, v in r["mutated"].items() if v in FAIL]
                good = head_ok and failed
                ok = ok and bool(good)
                proofs.append(f"{mid} ({why[mid]}): "
                              + ("; ".join(f"`{t}` passes at HEAD, fails mutated" for t in failed) if good
                                 else f"NO proof: {r}"))
            if not proofs:
                ok = False
                proofs = ["no mutant"]
            verdict = "met (macOS)" if ok and eid not in PARTIAL else "not proved"
            notes = [REMARK.get(eid), PARTIAL.get(eid)]
            proof = "<br>".join(proofs + [n for n in notes if n])
        counts[verdict] = counts.get(verdict, 0) + 1
        # The tracker's own words are quoted as they stand, so a word the humanizer flags there is meant.
        meant = " <!-- humanize: ok -->" if re.search(r"\b(now|no longer)\b", line) else ""
        rows.append(f"| {eid} | {line.replace('|', '/')} | {verdict} | {proof} |{meant}")
    doc = [
        "# RC6-desktop-identify-tags: proof",
        "",
        "Checked on the Mac on branch recheck/rc6 (2026-12-17; each run's results are in rc6/mut*.json). Master Control had no screen or input on the Mac, and",
        "Linux is marked down, so every entry is proved by a test that passes at HEAD and fails with its fix taken",
        "out by a mutation at HEAD (`rc6/mutate.py`, mutants and their reasons in `rc6/mutants.json`, raw results",
        "in `rc6/mut*.json`). View entries use headless egui frames that draw the real view and click its buttons",
        "(`desktop/src/ui_test.rs`). Only the macOS sub-boxes are ticked; B235's Android box stays open.",
        "The board lists 27 entries; the README's RC6 list has 28, and all 28 are here.",
        "",
        "Counts: " + ", ".join(f"{k} {v}" for k, v in sorted(counts.items())),
        "",
        "| Entry | Tracker line | Verdict | Proof |",
        "|---|---|---|---|",
        *rows,
        "",
    ]
    open(DOC, "w").write("\n".join(doc))
    print(counts)


if __name__ == "__main__":
    main()
