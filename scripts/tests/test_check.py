"""scripts/check.sh and the scripts it runs, on a throwaway repository with stand-ins for slot.py, mc-exec, mctl,
gitleaks and cargo: no worker, Gradle or Rust build is needed. Run with `python3 -m unittest discover -s scripts/tests`
(scripts/check.sh runs them first).

check.sh runs the Rust and Android checks (scripts/check-here.sh) on the Linux worker in its `linux` slot, on the
commit scripts/send-commit.sh sent there over the local network, and on the Mac in the `mac` slot only when linux is marked down (`slot.py down`).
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
# mc-exec: the worker is a home folder here ($WORKER_HOME). It notes the machine and what it was asked: `put` copies a
# file there, `run` prints $WORKER_SAYS, notes the commit the run's ref names and exits $WORKER_EXIT, and the clean-up
# and the send's own commands really run there. The commands themselves go to $LOG.cmd. $FAIL fails the one it names.
# On windows it stands for cmd: it refuses `~` and `test`, as cmd fails on them, and turns the cmd forms send-commit.sh
# uses (%USERPROFILE%, backslashes, `if not exist`, `del /q`) into sh.
MC_EXEC = """#!/bin/sh
case "$2" in --put) kind=put;; *check-here.sh*) kind=run;; *"worktree remove"*) kind=clean;; *) kind=send;; esac
echo "mc-exec $1 $kind" >>"$LOG"
printf '%s\\n' "$2" >>"$LOG.cmd"
cmd=$2
if [ "$1" = windows ] && [ "$kind" != put ]; then
    case "$2" in *'~'*|*'test '*) echo "'test' is not recognized as an internal or external command" >&2; exit 1;; esac
    cmd=$(printf '%s' "$2" | sed -e 's/%USERPROFILE%/$HOME/g' -e 's|\\\\|/|g' \\
        -e 's/if not exist \\("[^"]*"\\)/test -e \\1 ||/' -e 's|^del /q|rm -f|')
fi
if [ "$kind" = run ]; then
    git -C "$WORKER_HOME/Projects/herbs-remixer" for-each-ref '--format=ref %(refname) %(objectname)' refs/checks >>"$LOG"
    printf '%b' "${WORKER_SAYS:-}"; exit "${WORKER_EXIT:-0}"
fi
if [ "${FAIL:-}" = unreachable ]; then echo "mc-exec: $1: can't reach it" >&2; exit 255; fi
if [ "$kind" = put ]; then
    to="$WORKER_HOME/${4#\\~/}"
    if [ "${FAIL:-}" = put ]; then : >"$to"; exit 1; fi
    cp "$3" "$to"; exit
fi
cd "$WORKER_HOME" && HOME="$WORKER_HOME" exec sh -c "$cmd"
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


# A stand-in for scripts/mutants-test.mjs, mutants.sh's node tests: passes with "1", fails with "2".
NODE_TEST = 'import test from "node:test";\nimport assert from "node:assert";\ntest("adds", () => assert.equal(1 + 1, %s + 1));\n'


class Repo:
    def __init__(self):
        self.dir = Path(tempfile.mkdtemp(prefix="hrx-check-test-"))
        self.repo, self.home, self.bin = self.dir / "repo", self.dir / "home", self.dir / "bin"
        self.log = self.dir / "log"
        self.worker = self.dir / "worker"
        self.clone = self.worker / "Projects/herbs-remixer"
        (self.dir / "tmp").mkdir()
        for name in ("check.sh", "check-worker.sh", "send-commit.sh", "stop-check-jobs.py", "keep-failed-log.sh"):
            self.write(self.repo / "scripts" / name, (SCRIPTS / name).read_text())
        self.write(self.repo / "scripts" / "check-here.sh", HERE)
        self.write(self.repo / ".gitignore", ".build/\n")
        self.write(self.repo / "scripts/tests/test_nothing.py", "import unittest\nclass T(unittest.TestCase):\n    def test(self): pass\n")
        self.write(self.repo / "scripts/mutants-test.mjs", NODE_TEST % "1")
        for name in ("gitleaks", "cargo"):
            self.write(self.bin / name, OK)
        self.write(self.bin / "mc-exec", MC_EXEC)
        self.write(self.bin / "mctl", MCTL)
        self.write(self.home / ".agents/library/owner-preferences/scripts/slot.py", SLOT)
        self.git("init", "-q", "-b", "main", str(self.repo))
        self.git("-C", str(self.repo), "add", ".")
        self.git("-C", str(self.repo), "commit", "-qm", "base")
        # The worker's clone holds main; its origin stands for GitHub, and so does the Mac's: neither can be reached.
        self.clone.parent.mkdir(parents=True)
        self.git("clone", "-q", str(self.repo), str(self.clone))
        self.git("-C", str(self.clone), "remote", "set-url", "origin", str(self.dir / "no-github.git"))
        self.git("-C", str(self.repo), "remote", "add", "origin", str(self.dir / "no-github.git"))
        self.git("-C", str(self.repo), "checkout", "-qb", "feat/x")
        self.commit("local only")

    def commit(self, message):
        self.write(self.repo / "new.txt", message)
        self.git("-C", str(self.repo), "add", ".")
        self.git("-C", str(self.repo), "commit", "-qm", message)

    @staticmethod
    def write(path, text):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        path.chmod(0o755)

    @staticmethod
    def git(*args):
        return subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *args], check=True,
                              capture_output=True, text=True).stdout.strip()

    def head(self):
        return self.git("-C", str(self.repo), "rev-parse", "HEAD")

    def left(self):
        """What a run left behind: refs/checks here and on the worker, and bundles in either place."""
        refs = [self.git("-C", str(r), "for-each-ref", "--format=%(refname)", "refs/checks")
                for r in (self.repo, self.clone) if r.exists()]
        return [r for r in refs if r] + [str(f) for f in self.dir.rglob("*.bundle")]

    def env(self, **extra):
        env = {**os.environ, "HOME": str(self.home), "PATH": f"{self.bin}:{os.environ['PATH']}", "LOG": str(self.log),
               "MCTL": str(self.bin / "mctl"), "WORKER_HOME": str(self.worker), "TMPDIR": str(self.dir / "tmp"), **extra}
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
        # The commit sent inside the slot, the run, then its folder removed; --alone first looked for runs left going.
        self.assertEqual([c for c in calls if c.startswith("mc-exec")],
                         ["mc-exec linux send", "mc-exec linux put", "mc-exec linux send", "mc-exec linux send",
                          "mc-exec linux run", "mc-exec linux clean"])
        self.assertLess(calls.index("slot linux"), calls.index("mc-exec linux send"))
        self.assertIn("mctl linux jobs", calls)

    def test_the_worker_checks_the_commit_sent_there_in_a_folder_of_its_own(self):
        code, out = self.r.check(WORKER_SAYS=PASSED)
        self.assertEqual(code, 0, out)
        cmd = self.r.commands()
        # The commit checked here, not whatever the branch holds once the slot is free.
        head = self.r.head()
        self.assertIn(f"git worktree add -q --detach /tmp/hrx-check-feat-x {head}", cmd)
        # A ref of its own held the commit there while it ran, and nothing is left once it's over.
        refs = [c for c in self.r.calls() if c.startswith("ref ")]
        self.assertEqual(len(refs), 1, refs)
        self.assertRegex(refs[0], rf"^ref refs/checks/run/{head}-\d+ {head}$")
        self.assertEqual(self.r.left(), [])
        # Neither machine asks its origin (GitHub on the worker) for anything.
        for word in ("github", "origin", "git clone"):
            self.assertNotIn(word, cmd)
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

    def test_a_failing_mutants_node_test_fails_the_scripts_line(self):
        self.r.write(self.r.repo / "scripts/mutants-test.mjs", NODE_TEST % "2")
        self.r.commit("mutants test broken")
        code, out = self.r.check(WORKER_SAYS=PASSED)
        self.assertEqual(code, 1, out)
        self.assertRegex(out, r"(?m)^scripts: FAILED \(exit 1\) at \w+; see .*\.build/check/failed/scripts-")
        self.assertRegex(out, r"(?m)^    not ok 1 - adds")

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

    def test_nul_bytes_before_a_phase_line_still_count_it(self):
        # The worker's log can come back with a run of NUL bytes before "rust:" (a hole left when the file was cut
        # while another writer still held it further on); the line is still there and the run passed.
        code, out = self.r.check(WORKER_SAYS="slot linux: held\\n" + "\\0000" * 120 + PASSED)
        self.assertEqual(code, 0, out)
        self.assertRegex(out, r"(?m)^rust: passed")

    def test_a_run_that_exits_zero_without_both_phase_lines_fails(self):
        code, out = self.r.check(WORKER_SAYS="rust: passed (1 tests) on linux at abc\\n")
        self.assertEqual(code, 1, out)
        self.assertRegex(out, r"(?m)^linux: FAILED \(no android line\)")

    def test_a_branch_name_the_worker_command_cannot_quote_is_refused(self):
        self.r.git("-C", str(self.r.repo), "checkout", "-qb", "feat/it's")
        code, out = self.r.check(WORKER_SAYS=PASSED)
        self.assertEqual(code, 2, out)
        self.assertIn("feat/it's", out)
        self.assertFalse([c for c in self.r.calls() if c.startswith(("mc-exec", "slot"))])

    def test_uncommitted_changes_are_refused_while_linux_is_up(self):
        (self.r.repo / "other.txt").write_text("x")
        code, out = self.r.check(WORKER_SAYS=PASSED)
        self.assertEqual(code, 2, out)
        self.assertIn("commit feat/x first", out)
        self.assertNotIn("GitHub", out)
        self.assertFalse([c for c in self.r.calls() if c.startswith(("mc-exec", "slot"))])

    def test_uncommitted_changes_are_checked_on_the_mac_when_linux_is_down(self):
        (self.r.repo / "other.txt").write_text("x")
        code, out = self.r.check(DOWN="linux")
        self.assertEqual(code, 0, out)
        self.assertIn("check-here mac", self.r.calls())

    def test_a_commit_that_cannot_be_sent_fails_the_check_and_runs_nothing_there(self):
        code, out = self.r.check(WORKER_SAYS=PASSED, FAIL="unreachable")
        self.assertEqual(code, 1, out)
        self.assertRegex(out, r"(?m)^    check-worker: the commit under test couldn't be sent to linux")
        self.assertNotIn("mc-exec linux run", self.r.calls())
        self.assertNotIn("check-here mac", self.r.calls())


class SendCommitTest(unittest.TestCase):
    """scripts/send-commit.sh: a commit reaches the worker's clone as a git bundle of what it lacks, over the local
    network, and no bundle or ref of the send's own stays behind."""

    REF = "refs/checks/run/x-1"

    def setUp(self):
        self.r = Repo()
        self.addCleanup(self.r.close)

    def send(self, sha, machine="linux", **extra):
        run = subprocess.run(["sh", str(self.r.repo / "scripts/send-commit.sh"), machine, sha, self.REF],
                             capture_output=True, text=True, env=self.r.env(**extra), timeout=60)
        return run.returncode, run.stdout + run.stderr

    def there(self):
        return self.r.git("-C", str(self.r.clone), "rev-parse", self.REF)

    def test_a_commit_the_clone_lacks_arrives(self):
        code, out = self.send(self.r.head())
        self.assertEqual(code, 0, out)
        self.assertEqual(self.there(), self.r.head())
        self.assertEqual(self.r.left(), [self.REF])

    def test_a_commit_the_clone_holds_only_gets_its_ref(self):
        base = self.r.git("-C", str(self.r.repo), "rev-parse", "main")
        code, out = self.send(base)
        self.assertEqual(code, 0, out)
        self.assertEqual(self.there(), base)
        self.assertNotIn("mc-exec linux put", self.r.calls())

    def test_a_missing_clone_is_made_from_the_whole_history(self):
        shutil.rmtree(self.r.clone)
        code, out = self.send(self.r.head())
        self.assertEqual(code, 0, out)
        self.assertEqual(self.there(), self.r.head())
        self.assertEqual(self.r.git("-C", str(self.r.clone), "rev-list", "--count", self.REF), "2")
        self.assertEqual(self.r.git("-C", str(self.r.clone), "remote"), "")
        # What check.sh does there next works in a clone with no branch yet.
        tree = self.r.dir / "tree"
        self.r.git("-C", str(self.r.clone), "worktree", "add", "-q", "--detach", str(tree), self.r.head())
        self.assertTrue((tree / "new.txt").exists())

    def test_on_windows_the_clone_is_made_in_the_home_folder_with_cmd_commands(self):
        # cmd has no `test` and leaves `~` as is: a send there once made the clone in a folder named ~ (2026-12-18).
        shutil.rmtree(self.r.clone)
        code, out = self.send(self.r.head(), machine="windows")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.there(), self.r.head())
        self.assertIn("%USERPROFILE%\\Projects\\herbs-remixer", self.r.commands())
        self.assertEqual(self.r.left(), [self.REF])
        self.assertFalse((self.r.worker / "~").exists())

    def test_on_windows_a_clone_holding_the_commit_only_gets_its_ref(self):
        base = self.r.git("-C", str(self.r.repo), "rev-parse", "main")
        code, out = self.send(base, machine="windows")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.there(), base)
        self.assertNotIn("mc-exec windows put", self.r.calls())

    def test_a_copy_cut_short_is_removed_there(self):
        code, out = self.send(self.r.head(), FAIL="put")
        self.assertEqual(code, 1, out)
        self.assertIn("can't copy the bundle to linux", out)
        self.assertEqual(self.r.left(), [])

    def test_an_unreachable_machine_is_said(self):
        code, out = self.send(self.r.head(), FAIL="unreachable")
        self.assertEqual(code, 1, out)
        self.assertIn("can't read the clone's commits on linux", out)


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


    def test_a_run_stopped_while_sending_runs_nothing_and_still_cleans_up(self):
        with tempfile.TemporaryDirectory() as d:
            calls = Path(d) / "calls"
            shutil.copy(SCRIPTS / "check-worker.sh", d)
            for name, text in {
                "send-commit.sh": '#!/bin/sh\necho "send $*" >>"$CALLS"\nsleep 1\n',
                "mc-exec": '#!/bin/sh\necho "mc-exec $1 $2" >>"$CALLS"\n',
            }.items():
                (Path(d) / name).write_text(text)
                (Path(d) / name).chmod(0o755)
            child = subprocess.Popen(["sh", f"{d}/check-worker.sh", "linux", "run", "clean", "--send", "abc", "refs/x"],
                                     env={**os.environ, "PATH": f"{d}:{os.environ['PATH']}", "CALLS": str(calls)})
            deadline = time.time() + 10
            while not (calls.exists() and calls.read_text()):
                self.assertLess(time.time(), deadline, "the send never started")
                time.sleep(0.02)
            child.send_signal(signal.SIGTERM)
            self.assertEqual(child.wait(timeout=20), 143)
            self.assertEqual(calls.read_text().split("\n")[:-1], ["send linux abc refs/x", "mc-exec linux clean"])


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
