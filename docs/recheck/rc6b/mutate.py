#!/usr/bin/env python3
"""RC6b mutation proofs (a copy of rc6/mutate.py; every mutant is in mutants.json): undo one fix at HEAD, run its tests, expect a failure, restore.

    mutate.py OUT.json
For tests that sit beside the code they test (no clean before-fix run). Each run is
bounded (a blocked open on a pipe would hang), and a timeout counts as a failure.
"""
import json
import os
import re
import subprocess
import sys

REPO = subprocess.run(["git", "rev-parse", "--show-toplevel"], cwd=os.path.dirname(os.path.abspath(__file__)),
                      capture_output=True, text=True).stdout.strip()
LINE = re.compile(r"^test (\S+) \.\.\. (ok|FAILED)", re.M)

# (id, entries, file, old, new, crate, tests)
MUTANTS = []


EXTRA = os.path.join(os.path.dirname(os.path.abspath(__file__)), "mutants.json")
if os.path.exists(EXTRA):
    for m in json.load(open(EXTRA)):
        MUTANTS.append((m["id"], m["entries"], m["file"], m["old"], m["new"], None, m["tests"]))
ONLY = os.environ.get("ONLY", "").split(",") if os.environ.get("ONLY") else None


def run(crate, names, log):
    cmd = ["timeout", "900", "cargo", "test", "--no-fail-fast", "-p", crate, "--", *names]
    r = subprocess.run(cmd, cwd=REPO, capture_output=True, text=True,
                       env=dict(os.environ, CARGO_TERM_COLOR="never"))
    out = r.stdout + r.stderr
    with open(log, "a") as f:
        f.write(f"$ {' '.join(cmd)}  (exit {r.returncode})\n{out}\n")
    if r.returncode == 124:
        return {n: "timeout (blocked)" for n in names}
    if "could not compile" in out:
        return {n: "compile-error" for n in names}
    seen = {p.rsplit("::", 1)[-1]: v for p, v in LINE.findall(out)}
    return {n: seen.get(n, "not-run") for n in names}


def main(out):
    log = out[:-5] + ".log"
    open(log, "w").close()
    res = {}
    for mid, entries, path, old, new, _, tests in MUTANTS:
        if ONLY and mid not in ONLY:
            continue
        full = os.path.join(REPO, path)
        src = open(full).read()
        assert src.count(old) == 1, f"{mid}: target not found once in {path}"
        crates = {}
        for t in tests:
            c, n = t.split(":")
            crates.setdefault(c, []).append(n)
        base = {}
        for c, names in crates.items():
            base.update({f"{c}:{n}": v for n, v in run(c, names, log).items()})
        open(full, "w").write(src.replace(old, new))
        try:
            got = {}
            for c, names in crates.items():
                got.update({f"{c}:{n}": v for n, v in run(c, names, log).items()})
        finally:
            open(full, "w").write(src)
        res[mid] = {"entries": entries, "file": path, "at_head": base, "mutated": got}
        print(mid, "head", base, "mutated", got, flush=True)
    json.dump(res, open(out, "w"), indent=1)


if __name__ == "__main__":
    main(sys.argv[1])
