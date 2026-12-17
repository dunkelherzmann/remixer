#!/usr/bin/env python3
"""Writes docs/recheck/RC4-desktop-file-safety.md from the proof runs in this folder.

An entry is met on macOS when every one of its tests passes at HEAD and each also failed
in at least one run without its fix (the commit before the fix with the test applied,
or a mutation at HEAD that undoes the fix).
"""
import glob
import json
import os
import subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
DOC = os.path.join(HERE, "..", "RC4-desktop-file-safety.md")
FAIL = ("FAILED", "timeout (blocked)")

ENTRIES = [l.split(": ", 1) for l in open(os.path.join(HERE, "entries.txt")).read().strip().split("\n")]
MANUAL = {
    "B41": ("not checked", "Windows only; the Windows worker was unreachable (no route to host), and the fix 07fe55c has no test. Proposed as RC4b."),
    "B134": ("not checked", "Windows only; the Windows worker was unreachable, and no Windows test covers it. Proposed as RC4b."),
    "B208": ("not checked", "Windows only; the Windows worker was unreachable, and no Windows test covers it. Proposed as RC4b."),
    "B210": ("not proved", "Half proved: `queued_tagged_copy_is_private` fails at 293f5ca^, so the temporary stage file is private. "
             "The fallback copy (`copy_new`, used only when a no-replace rename is unsupported) has no failing run: M-B210 reverts it "
             "and survives, because no test can reach it without a filesystem that needs root to mount. A small test hook is needed (RC4b)."),
    "B102": ("superseded", "superseded by E124 (2026-12-16, 8252aa0): finished jobs leave the queue and no removal offers to delete files any more; the old test went with it."),
}

# M-B126 flips the B136 recovery branch, not d062b13's checks; M-B126c and M-B126d replace it (review, 2026-12-17).
NOT_PROOF = {"M-B126"}
REMARK = {
    "B57": "The mutant drops the regular-file check, so a linked file and a named pipe in the batch folder are both queued. "
           "Names that display alike come from bytes that aren't UTF-8, which a Mac file name can't hold; that case is Linux-only (RC4b).",
}


def load(name):
    p = os.path.join(HERE, name)
    return json.load(open(p)) if os.path.exists(p) else {}


def main():
    m = load("map.json")
    head = load("head.json").get("results", {})
    parent = load("parent.json")
    muts = {}
    for f in sorted(glob.glob(os.path.join(HERE, "mut*.json"))):
        if f.endswith("mutants.json"):
            continue
        for mid, r in json.load(open(f)).items():
            muts[mid] = r  # a later run of the same mutant wins
    # the new B514 test is proved by M2 alone
    m.setdefault("B514", ["-", ["hrx-ffi:cached_waveform_is_refused_after_the_recording_becomes_a_pipe"]])
    sha = load("head.json").get("head", "?")
    rows, counts = [], {}
    for bid, line in ENTRIES:
        if bid in MANUAL:
            verdict, proof = MANUAL[bid]
        else:
            commit, tests = m[bid]
            proofs, ok = [], True
            for t in tests:
                at_head = head.get(t)
                if at_head is None:
                    at_head = next((r["at_head"][t] for r in muts.values() if t in r.get("at_head", {})), None)
                fails = []
                pr = parent.get(f"{commit} {t}")
                if pr in FAIL:
                    fails.append(f"fails at {commit}^ with the test applied")
                for mid, r in muts.items():
                    if mid in NOT_PROOF or bid not in r.get("entries", [bid]):
                        continue
                    if r.get("mutated", {}).get(t) in FAIL:
                        fails.append(f"fails under {mid}")
                good = at_head == "ok" and fails
                ok = ok and bool(good)
                proofs.append(f"`{t.split(':')[1]}`: passes at HEAD ({at_head}); " + ("; ".join(fails) or "NO failing run"))
            verdict = "met (macOS)" if ok else "not proved"
            proof = "<br>".join(proofs + ([REMARK[bid]] if bid in REMARK else []))
        counts[verdict] = counts.get(verdict, 0) + 1
        rows.append(f"| {bid} | {line.replace('|', '/')} | {verdict} | {proof} |")
    out = [
        "# RC4-desktop-file-safety: proof",
        "",
        f"Checked on the Mac at `{sha[:9]}` (2026-12-17; the same code as this branch before its rebase, plus a named pipe",
        "added to B57's test and run with its mutant). Every entry here is a race, an interrupted write, a",
        "replaced file or a permission, which the desktop window can't set up, so each is proved by its regression",
        "test: it passes at HEAD and fails without its fix. \"Without the fix\" is either the fix commit's parent",
        "with only the test files applied (`rc4/prove.py`), or a mutation at HEAD that takes the fix out",
        "(`rc4/mutate.py`, mutants in `rc4/mutants.json` and the script itself). Raw results: `rc4/*.json`.",
        "Master Control on the Mac had no screen or input access, and the Linux and Windows workers were unreachable, so",
        "only the macOS sub-boxes are ticked; the rest is proposed as RC4b-desktop-file-safety-linux-windows.",
        "The Android sub-boxes of B210, B244, B447, B475 and B480 stay open: this piece checked the desktop only.",
        "B514 had no regression test; `cached_waveform_is_refused_after_the_recording_becomes_a_pipe` (ffi) is new here.",
        "",
        "Counts: " + ", ".join(f"{k} {v}" for k, v in sorted(counts.items())),
        "",
        "| Entry | Tracker line | Verdict | Proof |",
        "|---|---|---|---|",
        *rows,
        "",
    ]
    open(DOC, "w").write("\n".join(out))
    print(counts)


if __name__ == "__main__":
    main()
