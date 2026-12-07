#!/usr/bin/env python3
"""Stops check runs still going on a worker machine, through Master Control (its jobs and kill tools; kill ends the
job's whole process tree). scripts/check-worker.sh uses it: killing a check on the Mac leaves its run going there.
Taken from Herb's Download Manager.

    scripts/stop-check-jobs.py MACHINE --command TEXT   only the running job whose command is exactly TEXT
    scripts/stop-check-jobs.py MACHINE --all            every running check of this project (scripts/check.sh's runs
                                                        of scripts/check-here.sh in /tmp/hrx-check-*), other sessions'
                                                        too: only for scripts/check-worker.sh --alone, which holds the
                                                        machine's slot

Prints a line per job stopped. Exits 1 when Master Control doesn't answer or a job is still running afterwards, 2 on
wrong arguments.
"""
import json
import os
import shutil
import subprocess
import sys

MCTL = next((p for p in (os.environ.get("MCTL"), os.path.expanduser("~/.local/opt/master-control/mctl"),
                         shutil.which("mctl")) if p and os.path.isfile(p)), None)


def call(machine, tool, args):
    if not MCTL:
        sys.exit("stop-check-jobs: Master Control (mctl) isn't installed here")
    out = subprocess.run([MCTL, "call", machine, tool, json.dumps(args)], capture_output=True, text=True,
                         encoding="utf-8", errors="replace", timeout=60)
    try:
        if out.returncode == 0:
            return json.loads(out.stdout)
    except ValueError:
        pass
    sys.exit(f"stop-check-jobs: {machine}: {tool} failed: {(out.stderr or out.stdout).strip()[:300]}")


def is_check(command):
    # scripts/check.sh's runs: scripts/check-here.sh in a check folder of this project. Herb's Download Manager's
    # checks share the machine and are left alone.
    return "/tmp/hrx-check-" in command and "scripts/check-here.sh" in command


def usage():
    print(__doc__.strip(), file=sys.stderr)
    sys.exit(2)


def main(argv):
    if len(argv) == 2 and argv[1] == "--all":
        wanted = is_check
    elif len(argv) == 3 and argv[1] == "--command" and argv[2]:
        wanted = lambda command: command == argv[2]
    else:
        usage()
    machine = argv[0]
    for job in call(machine, "jobs", {})["jobs"]:
        if job["state"] == "running" and wanted(job["command"]):
            if call(machine, "kill", {"id": job["id"]})["state"] == "running":
                sys.exit(f"stop-check-jobs: job {job['id']} on {machine} is still running")
            print(f"stop-check-jobs: stopped job {job['id']} on {machine}, a check run that was left going", flush=True)


if __name__ == "__main__":
    main(sys.argv[1:])
