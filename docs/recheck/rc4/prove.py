#!/usr/bin/env python3
"""RC4 proof runner: each entry's regression tests pass at HEAD and fail before the fix.

    prove.py head  OUT.json            run every mapped test in this checkout
    prove.py parent OLD_WORKTREE OUT.json
        for each fix commit H: check out H^ in OLD_WORKTREE, apply H's changes to the
        pure test files only, run its tests there. A test that fails there and passes at
        HEAD would have caught the bug. Tests that live beside the code they test
        (mixed files) are skipped here and proved by a mutation at HEAD instead.
Logs go next to OUT.json (OUT.json without .json, plus -COMMIT.log).
"""
import json
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
TEST_FILES = ["core/src/jobs/tests.rs", "desktop/tests/roundtrip.rs", "ffi/src/real/tests.rs"]
LINE = re.compile(r"^test (\S+) \.\.\. (ok|FAILED|ignored)", re.M)


def load():
    return json.load(open(os.path.join(HERE, "map.json")))


def where(repo, name):
    """The file that holds fn NAME in REPO, or None."""
    r = subprocess.run(["git", "-C", repo, "grep", "-l", f"fn {name}("], capture_output=True, text=True)
    files = r.stdout.split()
    return files[0] if files else None


def run(repo, crate, names, log):
    env = dict(os.environ, CARGO_TERM_COLOR="never")
    cmd = ["cargo", "test", "--no-fail-fast", "-p", crate, "--", *names]
    r = subprocess.run(cmd, cwd=repo, capture_output=True, text=True, env=env)
    out = r.stdout + r.stderr
    with open(log, "a") as f:
        f.write(f"$ {' '.join(cmd)}  (exit {r.returncode})\n{out}\n")
    found = {}
    for path, verdict in LINE.findall(out):
        short = path.rsplit("::", 1)[-1]
        if short in names:
            found[short] = verdict
    if "error[E" in out or "could not compile" in out:
        return {n: found.get(n, "compile-error") for n in names}
    return {n: found.get(n, "not-run") for n in names}


def by_crate(tests):
    crates = {}
    for t in tests:
        crate, name = t.split(":")
        crates.setdefault(crate, []).append(name)
    return crates


def head(out):
    m = load()
    every = sorted({t for _, tests in m.values() for t in tests})
    log = out[:-5] + ".log"
    open(log, "w").close()
    res = {}
    sha = subprocess.run(["git", "rev-parse", "HEAD"], cwd=HERE, capture_output=True, text=True).stdout.strip()
    repo = subprocess.run(["git", "rev-parse", "--show-toplevel"], cwd=HERE, capture_output=True, text=True).stdout.strip()
    for crate, names in by_crate(every).items():
        for n, v in run(repo, crate, names, log).items():
            res[f"{crate}:{n}"] = v
    json.dump({"head": sha, "results": res}, open(out, "w"), indent=1)
    bad = {k: v for k, v in res.items() if v != "ok"}
    print(f"head {sha[:9]}: {len(res) - len(bad)}/{len(res)} ok", bad or "")


def parent(old, out):
    m = load()
    commits = {}
    for entry, (h, tests) in m.items():
        commits.setdefault(h, set()).update(tests)
    res = {}
    for h, tests in sorted(commits.items()):
        log = f"{out[:-5]}-{h}.log"
        open(log, "w").close()
        subprocess.run(["git", "-C", old, "checkout", "-q", "--detach", "--force", f"{h}^"], check=True)
        subprocess.run(["git", "-C", old, "clean", "-qfd", "--", "core", "desktop", "ffi"], check=True)
        # Bytes, not text: on Windows text mode writes the patch with CRLF and git apply refuses it.
        diff = subprocess.run(["git", "-C", old, "show", h, "--", *TEST_FILES], capture_output=True).stdout
        if diff.strip():
            a = subprocess.run(["git", "-C", old, "apply", "-"], input=diff, capture_output=True)
            if a.returncode:
                for t in tests:
                    res[f"{h} {t}"] = "patch-failed"
                continue
        runnable = []
        for t in sorted(tests):
            f = where(old, t.split(":")[1])
            if f is None or f not in TEST_FILES:
                res[f"{h} {t}"] = f"mixed-file ({f})"
            else:
                runnable.append(t)
        for crate, names in by_crate(runnable).items():
            for n, v in run(old, crate, names, log).items():
                res[f"{h} {crate}:{n}"] = v
        print(h, {k.split(' ', 1)[1]: v for k, v in res.items() if k.startswith(h)}, flush=True)
    json.dump(res, open(out, "w"), indent=1)


if __name__ == "__main__":
    if sys.argv[1] == "head":
        head(sys.argv[2])
    else:
        parent(sys.argv[2], sys.argv[3])
