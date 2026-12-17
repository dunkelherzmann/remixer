#!/usr/bin/env python3
"""Writes docs/recheck/RC4b-desktop-file-safety-linux-windows.md from the proof runs in linux/ and windows/.

An entry is met on a platform when every one of its tests passes at HEAD there and each also failed there in at
least one run without its fix: the fix commit's parent with the test applied (rc4/prove.py parent), or a mutation at
HEAD that undoes the fix (rc4/mutate.py with rc4/mutants.json, or with rc4b/mutants.json through MUTANTS).
"""
import json
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))
RC4 = os.path.join(HERE, "..", "rc4")
DOC = os.path.join(HERE, "..", "RC4b-desktop-file-safety-linux-windows.md")
FAIL = ("FAILED", "timeout (blocked)")
PLATFORMS = ("Linux", "Windows")
# M-B126 flips the B136 recovery branch, not d062b13's checks (RC4's review); M-B210 can't reach the copy fallback.
NOT_PROOF = {"M-B126", "M-B210"}
# Entries RC4b adds tests for: (fix commit, tests).
NEW = {
    "B41": ["07fe55c", ["hrx-core:journal_and_staged_track_are_flushed_through_writable_handles"]],
    "B134": ["d062b13", ["hrx-core:a_replacement_under_the_staged_name_is_not_the_staged_file",
                         "hrx-core:planned_paths_use_only_the_platforms_separator"]],
    "B208": ["3c09ef2", ["hrx-core:undo_lets_go_of_its_temporary_file_before_replacing_the_recording"]],
    "B210": ["293f5ca", ["hrx-core:queued_tagged_copy_is_private", "hrx-core:queued_copy_fallback_is_private"]],
    "B514": ["-", ["hrx-ffi:cached_waveform_is_refused_after_the_recording_becomes_a_pipe"]],
}
# Each clause of a compound line needs its own failing run.
CLAUSES = {
    "B57": [("linked folders and pipes", ["M-B57"]), ("names that display alike", ["M-B57b", "M-B57c"])],
    "B41": [("recovery journal", ["M-B41a"]), ("staged file", ["M-B41b"])],
    "B134": [("replacement taken for the published file", ["M-B134a"]), ("slash styles", ["M-B134b"])],
}
SUPERSEDED = {"B102": "superseded by E124 (2026-12-16, 8252aa0): finished jobs leave the queue and no removal offers "
                      "to delete files any more; the old test went with it (RC4)."}


def load(*p):
    p = os.path.join(*p)
    return json.load(open(p)) if os.path.exists(p) else {}


def entries():
    """(id, platforms, line) for RC4's entries, from the README's RC4 list and rc4/entries.txt."""
    text = open(os.path.join(HERE, "..", "README.md")).read()
    sec = text.split("### RC4-desktop-file-safety", 1)[1].split("\n### ", 1)[0]
    plats = {m[0]: m[1].split(",") for m in re.findall(r"^- (B\d+) \(([^)]*)\)", sec, re.M)}
    lines = dict(l.split(": ", 1) for l in open(os.path.join(RC4, "entries.txt")).read().strip().split("\n"))
    return [(b, plats[b], lines[b]) for b in plats]


def results(plat):
    d = os.path.join(HERE, plat.lower())
    head = load(d, "head.json")
    muts = {}
    for f in sorted(os.listdir(d)) if os.path.isdir(d) else []:
        if f.startswith("mut") and f.endswith(".json"):
            muts.update(json.load(open(os.path.join(d, f))))  # a later run of the same mutant wins
    return head.get("head", "?"), head.get("results", {}), load(d, "parent.json"), muts


def verdict(bid, commit, tests, head, parent, muts):
    proofs, ok = [], True
    for t in tests:
        at_head = head.get(t) or next((r["at_head"][t] for r in muts.values() if t in r.get("at_head", {})), None)
        fails = []
        if parent.get(f"{commit} {t}") in FAIL:
            fails.append(f"fails at {commit}^ with the test applied")
        for mid, r in muts.items():
            if mid not in NOT_PROOF and bid in r.get("entries", []) and r.get("mutated", {}).get(t) in FAIL:
                fails.append(f"fails under {mid}")
        good = at_head == "ok" and bool(fails)
        ok = ok and good
        proofs.append(f"`{t.split(':')[1]}`: {at_head or 'not run'} at HEAD; " + ("; ".join(fails) or "NO failing run"))
    for clause, ids in CLAUSES.get(bid, []):
        if not any(any(v in FAIL for v in muts.get(i, {}).get("mutated", {}).values()) for i in ids):
            ok = False
            proofs.append(f"{clause}: NO failing run ({', '.join(ids)})")
    return ok, "<br>".join(proofs)


def main():
    m = load(RC4, "map.json")
    m.update(NEW)
    runs = {p: results(p) for p in PLATFORMS}
    rows, counts = [], {}
    for bid, plats, line in entries():
        cells = []
        for p in PLATFORMS:
            if p not in plats:
                cells.append("–")
                continue
            if bid in SUPERSEDED:
                v, proof = "superseded", SUPERSEDED[bid]
            else:
                commit, tests = m[bid]
                _, head, parent, muts = runs[p]
                ok, proof = verdict(bid, commit, tests, head, parent, muts)
                v = "met" if ok else "not proved"
            counts[(p, v)] = counts.get((p, v), 0) + 1
            cells.append(f"**{v}**: {proof}")
        rows.append(f"| {bid} | {line.replace('|', '/')} | {' | '.join(cells)} |")
    out = [
        "# RC4b-desktop-file-safety-linux-windows: proof",
        "",
        f"RC4's entries again, on the Linux worker at `{runs['Linux'][0][:9]}` and the Windows worker at "
        f"`{runs['Windows'][0][:9]}` (2026-12-17), by RC4's method: each entry's regression test passes at HEAD on the "
        "platform and fails there without its fix. New here: tests for the Windows-only B41, B134 and B208, a test "
        "hook that reaches B210's copy fallback, and mutants for them and for B57's names that aren't UTF-8 "
        "(`rc4b/mutants.json`). Raw results: `rc4b/linux/`, `rc4b/windows/`. A dash: the entry has no sub-box for "
        "that platform.",
        "",
        *NOTES,
        "",
        "Counts: " + ", ".join(f"{p} {v} {n}" for (p, v), n in sorted(counts.items())),
        "",
        "| Entry | Tracker line | Linux | Windows |",
        "|---|---|---|---|",
        *rows,
        "",
    ]
    open(DOC, "w").write("\n".join(out))
    print(counts)


NOTES = [
    "Windows ran `prove.py head` and both mutant sets at `7b92b38`; B208's test then moved onto the desktop Undo path "
    "(plain `tags::undo` renames and never reaches ReplaceFileW, so M-B208 survived there), and M-B208 and "
    "`prove.py parent` (whose patches Windows had refused as CRLF) ran again at `b599cec` (`windows/mut-rc4b2.json`, "
    "`windows/parent.json`). The tests and the code they check are the same at both.",
    "",
    "Not proved on Windows: B57, B126, B172, B204 and B244. Each has a clause whose only test is Unix-only (a symbolic "
    "link and a pipe, a hard link, an extended attribute, a file mode, a read-only folder); proposed as "
    "RC4c-desktop-file-safety-windows-tests. Their Windows sub-boxes stay open.",
    "",
    "B210's copy fallback is now reached (`queued_copy_fallback_is_private`, through a test-only switch in "
    "`jobs/publication.rs`), and it fails under M-B210b on the Mac too (`macos/mut-rc4b.json`), so B210's macOS "
    "sub-box, left open by RC4, is ticked as well. Android sub-boxes stay open: this piece checked the desktop only.",
]

if __name__ == "__main__":
    main()
