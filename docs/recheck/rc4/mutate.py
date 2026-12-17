#!/usr/bin/env python3
"""RC4 mutation proofs: undo one fix at HEAD, run its tests, expect a failure, restore.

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
MUTANTS = [
    ("M1-pipe-handle", ["B90", "B93"], "core/src/audio/mod.rs",
     "    let file = options.open(path)?;\n    // Inspect the opened handle. A metadata check on the path alone races replacement.\n    #[cfg(any(target_os = \"linux\", target_os = \"macos\"))]\n    if !file.metadata()?.is_file() {",
     "    let file = options.open(path)?;\n    if false {",
     None, ["herbs-remixer:preview_rejects_an_unwritten_pipe",
            "herbs-remixer:unwritten_pipes_cannot_block_import_waveform_or_write",
            "herbs-remixer:refuses_to_remove_an_original_when_another_input_becomes_a_pipe",
            "hrx-core:matched_tag_preview_rejects_replaced_source_without_waiting_for_a_writer"]),
    ("M6-blocking-open", ["B93"], "core/src/audio/mod.rs",
     "        options.custom_flags((OFlags::NONBLOCK | OFlags::NOCTTY).bits() as i32);",
     "        options.custom_flags(OFlags::NOCTTY.bits() as i32);",
     None, ["hrx-core:matched_tag_preview_rejects_replaced_source_without_waiting_for_a_writer"]),
    ("M2-waveform-recheck", ["B514"], "ffi/src/real.rs",
     "        hrx_core::audio::open_regular(&path_of(&job.files[0].uri)?).map_err(|e| {",
     "        Ok::<(), std::io::Error>(()).map_err(|e| {",
     None, ["hrx-ffi:cached_waveform_is_refused_after_the_recording_becomes_a_pipe"]),
    ("M3-outputs-last", ["B176"], "desktop/src/original.rs",
     "        verify_input()\n            && outputs_intact()",
     "        ({ let intact = outputs_intact(); verify_input() && intact })",
     None, ["herbs-remixer:losing_an_output_while_verifying_the_input_keeps_the_original"]),
    ("M4-no-ctime", ["B183"], "desktop/src/original.rs",
     "            (meta.ctime(), meta.ctime_nsec())",
     "            { let _ = meta.ctime(); (0, 0) }",
     None, ["herbs-remixer:restored_modification_time_does_not_hide_an_edit"]),
    ("M5-keep-mode", ["B214"], "desktop/src/main.rs",
     "        dir.set_permissions(std::fs::Permissions::from_mode(0o700))?;",
     "        let _ = std::fs::Permissions::from_mode(0o700);",
     None, ["herbs-remixer:settings_and_intermediate_audio_stay_in_a_private_directory"]),
]


EXTRA = os.environ.get("MUTANTS") or os.path.join(os.path.dirname(os.path.abspath(__file__)), "mutants.json")
if os.path.exists(EXTRA):
    for m in json.load(open(EXTRA)):
        MUTANTS.append((m["id"], m["entries"], m["file"], m["old"], m["new"], None, m["tests"]))
ONLY = os.environ.get("ONLY", "").split(",") if os.environ.get("ONLY") else None


def run(crate, names, log):
    # A subprocess timeout, not timeout(1): Windows has no such command.
    cmd = ["cargo", "test", "--no-fail-fast", "-p", crate, "--", *names]
    try:
        r = subprocess.run(cmd, cwd=REPO, capture_output=True, text=True, timeout=900,
                           env=dict(os.environ, CARGO_TERM_COLOR="never"))
    except subprocess.TimeoutExpired:
        with open(log, "a") as f:
            f.write(f"$ {' '.join(cmd)}  (timed out)\n")
        return {n: "timeout (blocked)" for n in names}
    out = r.stdout + r.stderr
    with open(log, "a") as f:
        f.write(f"$ {' '.join(cmd)}  (exit {r.returncode})\n{out}\n")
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
        # newline="": keep LF on Windows, where text mode would write CRLF.
        src = open(full, newline="").read()
        assert src.count(old) == 1, f"{mid}: target not found once in {path}"
        crates = {}
        for t in tests:
            c, n = t.split(":")
            crates.setdefault(c, []).append(n)
        base = {}
        for c, names in crates.items():
            base.update({f"{c}:{n}": v for n, v in run(c, names, log).items()})
        open(full, "w", newline="").write(src.replace(old, new))
        try:
            got = {}
            for c, names in crates.items():
                got.update({f"{c}:{n}": v for n, v in run(c, names, log).items()})
        finally:
            open(full, "w", newline="").write(src)
        res[mid] = {"entries": entries, "file": path, "at_head": base, "mutated": got}
        print(mid, "head", base, "mutated", got, flush=True)
    json.dump(res, open(out, "w"), indent=1)


if __name__ == "__main__":
    main(sys.argv[1])
