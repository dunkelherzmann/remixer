"""scripts/check.sh and the scripts it runs, on a throwaway repository with stand-ins for slot.py, mc-exec, mctl,
gitleaks and cargo: no worker, Gradle or Rust build is needed. Run with `python3 -m unittest discover -s scripts/tests`
(scripts/check.sh runs them first).

check.sh runs the Rust and Android checks (scripts/check-here.sh) on the Linux worker in its `linux` slot, on the
pushed branch, and on the Mac in the `mac` slot only when linux is marked down (`slot.py down`).
"""
import os
import shutil
import signal
import subprocess
import tempfile
import time
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent.parent

# slot.py: `run` notes its resource and runs the command; `down` answers from $DOWN.
SLOT = """import os, subprocess, sys
a = sys.argv[1:]
if a[0] == "run":
    open(os.environ["LOG"], "a").write("slot %s\\n" % a[1])
    sys.exit(subprocess.call(a[a.index("--") + 1:]))
if a[0] == "down":
    sys.exit(0 if a[1] in os.environ.get("DOWN", "").split() else 1)
sys.exit(2)
"""
# mc-exec: notes the machine and whether it is the run or the clean-up, prints $WORKER_SAYS for the run and exits
# $WORKER_EXIT; the command itself goes to $LOG.cmd.
MC_EXEC = """#!/bin/sh
case "$2" in *check-here.sh*) kind=run;; *"worktree remove"*) kind=clean;; *) kind=other;; esac
echo "mc-exec $1 $kind" >>"$LOG"
printf '%s\\n' "$2" >>"$LOG.cmd"
if [ "$kind" = run ]; then printf '%b' "${WORKER_SAYS:-}"; exit "${WORKER_EXIT:-0}"; fi
exit 0
"""
# mctl: no check job is running there.
MCTL = """#!/bin/sh
echo "mctl $2 $3" >>"$LOG"
echo '{"jobs":[]}'
"""
# check-here.sh on the Mac: notes the run, prints a line per phase.
HERE = """#!/bin/sh
echo "check-here mac" >>"$LOG"
echo "rust: passed (3 tests, fmt, clippy clean of errors) on mac at x"
echo "android: passed (unit tests, Roborazzi pictures, debug APK) on mac at x"
"""
OK = "#!/bin/sh\nexit 0\n"


class Repo:
    def __init__(self):
        self.dir = Path(tempfile.mkdtemp(prefix="hrx-check-test-"))
        self.repo, self.home, self.bin = self.dir / "repo", self.dir / "home", self.dir / "bin"
        self.log = self.dir / "log"
        for name in ("check.sh", "check-worker.sh", "stop-check-jobs.py", "keep-failed-log.sh"):
            self.write(self.repo / "scripts" / name, (SCRIPTS / name).read_text())
        self.write(self.repo / "scripts" / "check-here.sh", HERE)
        self.write(self.repo / ".gitignore", ".build/\n")
        self.write(self.repo / "scripts/tests/test_nothing.py", "import unittest\nclass T(unittest.TestCase):\n    def test(self): pass\n")
        for name in ("gitleaks", "cargo"):
            self.write(self.bin / name, OK)
        self.write(self.bin / "mc-exec", MC_EXEC)
        self.write(self.bin / "mctl", MCTL)
        self.write(self.home / ".agents/library/herberts-preferences/scripts/slot.py", SLOT)
        origin = self.dir / "origin.git"
        self.git("init", "-q", "--bare", str(origin))
        self.git("init", "-q", "-b", "main", str(self.repo))
        self.git("-C", str(self.repo), "add", ".")
        self.git("-C", str(self.repo), "commit", "-qm", "base")
        self.git("-C", str(self.repo), "remote", "add", "origin", str(origin))
        self.git("-C", str(self.repo), "checkout", "-qb", "feat/x")
        self.git("-C", str(self.repo), "push", "-q", "origin", "feat/x")

    @staticmethod
    def write(path, text):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        path.chmod(0o755)

    @staticmethod
    def git(*args):
        subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *args], check=True, capture_output=True)

    def env(self, **extra):
        env = {**os.environ, "HOME": str(self.home), "PATH": f"{self.bin}:{os.environ['PATH']}", "LOG": str(self.log),
               "MCTL": str(self.bin / "mctl"), **extra}
        env.pop("HRX_LINUX_HOST", None)
        return env

    def check(self, **extra):
        run = subprocess.run(["sh", str(self.repo / "scripts/check.sh")], capture_output=True, text=True,
                             env=self.env(**extra), timeout=60)
        return run.returncode, run.stdout + run.stderr

    def calls(self):
        return self.log.read_text().split("\n")[:-1] if self.log.exists() else []

    def commands(self):
        return Path(f"{self.log}.cmd").read_text() if Path(f"{self.log}.cmd").exists() else ""

    def close(self):
        shutil.rmtree(self.dir, ignore_errors=True)


PASSED = ("rust: passed (412 tests, fmt, clippy clean of errors) on linux at abc\\n"
          "android: passed (unit tests, Roborazzi pictures, debug APK) on linux at abc\\n")


class CheckTest(unittest.TestCase):
    def setUp(self):
        self.r = Repo()
        self.addCleanup(self.r.close)

    def test_runs_on_linux_in_its_slot_and_not_on_the_mac(self):
        code, out = self.r.check(WORKER_SAYS=PASSED)
        self.assertEqual(code, 0, out)
        self.assertRegex(out, r"(?m)^security: passed")
        self.assertRegex(out, r"(?m)^rust: passed \(412 tests.*on linux")
        self.assertRegex(out, r"(?m)^android: passed .*on linux")
        calls = self.r.calls()
        self.assertIn("slot linux", calls)
        self.assertNotIn("slot mac", calls)
        self.assertNotIn("check-here mac", calls)
        # The run, then its folder removed; --alone first looked for runs left going.
        self.assertEqual([c for c in calls if c.startswith("mc-exec")], ["mc-exec linux run", "mc-exec linux clean"])
        self.assertIn("mctl linux jobs", calls)

    def test_the_worker_checks_the_pushed_commit_in_a_folder_of_its_own(self):
        self.r.check(WORKER_SAYS=PASSED)
        cmd = self.r.commands()
        self.assertIn("git fetch -q origin 'feat/x'", cmd)
        # The commit checked here, not whatever the branch holds once the slot is free.
        head = subprocess.run(["git", "-C", str(self.r.repo), "rev-parse", "HEAD"], capture_output=True,
                              text=True).stdout.strip()
        self.assertIn(f"git worktree add -q --detach /tmp/hrx-check-feat-x {head}", cmd)
        self.assertIn("cd /tmp/hrx-check-feat-x && ", cmd)
        self.assertIn("git worktree remove --force /tmp/hrx-check-feat-x", cmd)
        # Logs kept on the worker past the folder's removal; builds cached across runs.
        self.assertIn("HRX_CHECK_LOGS=$HOME/.cache/hrx-check-logs/hrx-check-feat-x", cmd)
        self.assertIn("CARGO_TARGET_DIR=$HOME/.cache/hrx-check-target", cmd)

    def test_linux_down_falls_back_to_the_mac_slot(self):
        code, out = self.r.check(DOWN="linux")
        self.assertEqual(code, 0, out)
        self.assertRegex(out, r"(?m)^linux: down, so the checks run on the Mac")
        self.assertRegex(out, r"(?m)^rust: passed .*on mac")
        calls = self.r.calls()
        self.assertIn("slot mac", calls)
        self.assertIn("check-here mac", calls)
        self.assertFalse([c for c in calls if c.startswith("mc-exec")], calls)

    def test_a_failed_phase_fails_the_check_and_names_the_kept_log(self):
        says = ("rust: passed (412 tests, fmt, clippy clean of errors) on linux at abc\\n"
                "android: FAILED (exit 1) on linux at abc; full log on linux: /home/h/.cache/x/android.log\\n"
                "    > Task :app:verifyRoborazziDebug FAILED\\n")
        code, out = self.r.check(WORKER_SAYS=says, WORKER_EXIT="1")
        self.assertEqual(code, 1, out)
        self.assertRegex(out, r"(?m)^android: FAILED")
        self.assertRegex(out, r"(?m)^    > Task :app:verifyRoborazziDebug FAILED")
        self.assertRegex(out, r"(?m)^linux: FAILED \(exit 1\) at \w+; see .*\.build/check/failed/linux-")

    def test_a_worker_that_does_not_answer_fails_without_running_on_the_mac(self):
        code, out = self.r.check(WORKER_SAYS="mc-exec: linux: can't reach it\\n", WORKER_EXIT="255")
        self.assertEqual(code, 1, out)
        self.assertRegex(out, r"(?m)^linux: FAILED \(exit 255\)")
        self.assertRegex(out, r"(?m)^    mc-exec: linux: can't reach it")
        self.assertNotIn("check-here mac", self.r.calls())

    def test_a_run_that_says_it_passed_but_exits_non_zero_fails(self):
        code, out = self.r.check(WORKER_SAYS=PASSED, WORKER_EXIT="1")
        self.assertEqual(code, 1, out)
        self.assertRegex(out, r"(?m)^linux: FAILED \(exit 1\)")

    def test_a_run_that_exits_zero_without_both_phase_lines_fails(self):
        code, out = self.r.check(WORKER_SAYS="rust: passed (1 tests) on linux at abc\\n")
        self.assertEqual(code, 1, out)
        self.assertRegex(out, r"(?m)^linux: FAILED \(no android line\)")

    def test_a_branch_name_the_worker_command_cannot_quote_is_refused(self):
        self.r.git("-C", str(self.r.repo), "checkout", "-qb", "feat/it's")
        self.r.git("-C", str(self.r.repo), "push", "-q", "origin", "feat/it's")
        code, out = self.r.check(WORKER_SAYS=PASSED)
        self.assertEqual(code, 2, out)
        self.assertIn("feat/it's", out)
        self.assertFalse([c for c in self.r.calls() if c.startswith(("mc-exec", "slot"))])

    def test_an_unpushed_commit_is_refused_while_linux_is_up(self):
        (self.r.repo / "new.txt").write_text("x")
        self.r.git("-C", str(self.r.repo), "add", ".")
        self.r.git("-C", str(self.r.repo), "commit", "-qm", "local only")
        code, out = self.r.check(WORKER_SAYS=PASSED)
        self.assertEqual(code, 2, out)
        self.assertIn("push feat/x first", out)
        self.assertFalse([c for c in self.r.calls() if c.startswith(("mc-exec", "slot"))])

    def test_an_unpushed_commit_is_checked_on_the_mac_when_linux_is_down(self):
        (self.r.repo / "new.txt").write_text("x")
        code, out = self.r.check(DOWN="linux")
        self.assertEqual(code, 0, out)
        self.assertIn("check-here mac", self.r.calls())


class CheckWorkerTest(unittest.TestCase):
    """scripts/check-worker.sh: the folder goes when the run ends, the run's status is kept, a stopped run is stopped
    on the machine too."""

    def run_worker(self, run, clean, **extra):
        with tempfile.TemporaryDirectory() as d:
            calls = Path(d) / "calls"
            mc = Path(d) / "mc-exec"
            mc.write_text('#!/bin/sh\necho "$1 $2" >>"$CALLS"\nexit "${2##*:}"\n')
            mc.chmod(0o755)
            out = subprocess.run(["sh", str(SCRIPTS / "check-worker.sh"), "linux", run, clean], capture_output=True,
                                 text=True, env={**os.environ, "PATH": f"{d}:{os.environ['PATH']}", "CALLS": str(calls)})
            return out.returncode, out.stdout, calls.read_text().split("\n")[:-1]

    def test_the_folder_goes_and_the_status_stays(self):
        for status in (0, 101):
            code, _, calls = self.run_worker(f"run:{status}", "clean:0")
            self.assertEqual(code, status)
            self.assertEqual(calls, [f"linux run:{status}", "linux clean:0"])

    def test_a_folder_that_cannot_be_removed_is_said(self):
        code, said, _ = self.run_worker("run:0", "clean:1")
        self.assertEqual(code, 0)
        self.assertIn("check folder wasn't removed on linux", said)

    def test_a_stopped_run_is_stopped_on_the_machine(self):
        with tempfile.TemporaryDirectory() as d:
            calls = Path(d) / "calls"
            for name, text in {
                "mc-exec": '#!/bin/sh\necho "mc-exec $1 $2" >>"$CALLS"\ncase "$2" in run*) exec sleep 30;; esac\nexit 0\n',
                "mctl": """#!/bin/sh
echo "mctl $2 $3" >>"$CALLS"
case "$3" in
jobs) echo '{"jobs":[{"id":"j1","state":"running","command":"run:0"}]}';;
kill) echo '{"state":"killed"}';;
esac
"""}.items():
                (Path(d) / name).write_text(text)
                (Path(d) / name).chmod(0o755)
            child = subprocess.Popen(["sh", str(SCRIPTS / "check-worker.sh"), "linux", "run:0", "clean:0"],
                                     stdout=subprocess.PIPE, text=True,
                                     env={**os.environ, "PATH": f"{d}:{os.environ['PATH']}", "CALLS": str(calls),
                                          "MCTL": str(Path(d) / "mctl"), "HRX_STOP_RECHECK": "0.2"})
            deadline = time.time() + 10
            while not (calls.exists() and "mc-exec linux run:0" in calls.read_text()):
                self.assertLess(time.time(), deadline, "the run never started")
                time.sleep(0.02)
            child.send_signal(signal.SIGTERM)
            said, _ = child.communicate(timeout=20)
            self.assertEqual(child.returncode, 143)
            self.assertEqual(calls.read_text().split("\n")[:-1],
                             ["mc-exec linux run:0", "mctl linux jobs", "mctl linux kill", "mc-exec linux clean:0"])
            self.assertIn("stopped job j1 on linux", said)


class StopCheckJobsTest(unittest.TestCase):
    def test_all_stops_only_this_projects_checks(self):
        import importlib.util
        spec = importlib.util.spec_from_file_location("stop", SCRIPTS / "stop-check-jobs.py")
        stop = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(stop)
        self.assertTrue(stop.is_check("cd /tmp/hrx-check-feat-x && HRX_CHECK_LOGS=x sh scripts/check-here.sh"))
        self.assertFalse(stop.is_check("cd /tmp/hdm-check-feat-x && cargo test --workspace"))
        self.assertFalse(stop.is_check("sh scripts/check-here.sh"))


if __name__ == "__main__":
    unittest.main()
