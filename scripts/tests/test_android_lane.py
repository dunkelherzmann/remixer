"""The phone lane (RX1): scripts/android/slot-lane.sh, env.sh's device functions and test-results.py, with stand-ins
for slot.py, adb and emulator.sh: no phone, emulator or Gradle is needed. Run with
`python3 -m unittest discover -s scripts/tests`.
"""
import os
import shutil
import subprocess
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path

ANDROID = Path(__file__).resolve().parent.parent / "android"

# slot.py: `run RES ... -- CMD` notes RES and runs CMD with SLOT_LANE (android-any gives $ANY_GIVES, else RES);
# `status --json` says $WAITING runs wait for the emulator.
SLOT = """import json, os, subprocess, sys
a = sys.argv[1:]
if a[0] == "run":
    res = a[1]
    open(os.environ["LOG"], "a").write("slot %s\\n" % res)
    lane = os.environ.get("ANY_GIVES", "phone") if res == "android-any" else res
    sys.exit(subprocess.call(a[a.index("--") + 1:], env=dict(os.environ, SLOT_LANE=lane)))
if a[:2] == ["status", "--json"]:
    print(json.dumps({"slots": {"emulator": {"waiting": [1] * int(os.environ.get("WAITING", "0"))}}}))
    sys.exit(0)
sys.exit(2)
"""


class Lane(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp)
        self.d = self.tmp / "android"
        shutil.copytree(ANDROID, self.d)
        (self.d / "emulator.sh").write_text('echo "emulator $1" >> "$LOG"\n')
        (self.tmp / "slot.py").write_text(SLOT)
        self.log = self.tmp / "log"
        self.log.write_text("")
        # the script slot-lane.sh wraps: notes its lane, exits $EXITS (one code per run, in turn)
        (self.tmp / "job.sh").write_text(textwrap.dedent("""\
            n=$(grep -c '^job' "$LOG")
            echo "job $SLOT_LANE ${HRX_DEVICE:-} $*" >> "$LOG"
            set -- $EXITS
            shift $n
            exit ${1:-0}
            """))

    def run_lane(self, *args, **env):
        e = dict(os.environ, SLOT_PY=str(self.tmp / "slot.py"), LOG=str(self.log))
        for k in ("HRX_DEVICE", "SLOT_HELD", "SLOT_LANE", "HRX_FELL_BACK"):
            e.pop(k, None)
        e.update(env)
        return subprocess.run(["sh", str(self.d / "slot-lane.sh"), *args], env=e, capture_output=True, text=True)

    def lines(self):
        return self.log.read_text().splitlines()

    def test_lane_is_the_phone_first_and_one_lane_when_asked(self):
        if sys.platform == "darwin":
            self.assertEqual(self.run_lane("lane").stdout.strip(), "android-any")
        self.assertEqual(self.run_lane("lane", HRX_DEVICE="emulator").stdout.strip(), "emulator")
        self.assertEqual(self.run_lane("lane", HRX_DEVICE="phone").stdout.strip(), "phone")
        self.assertEqual(self.run_lane("lane", HRX_DEVICE="ABC123").stdout.strip(), "phone")

    @unittest.skipUnless(sys.platform == "darwin", "android-any is the Mac's")
    def test_a_phone_run_passes_its_status_and_keeps_the_emulator(self):
        r = self.run_lane("wrap", "t", str(self.tmp / "job.sh"), "x", EXITS="1")
        self.assertEqual(r.returncode, 1)
        self.assertEqual(self.lines(), ["slot android-any", "job phone  x"])

    @unittest.skipUnless(sys.platform == "darwin", "android-any is the Mac's")
    def test_a_locked_phone_sends_the_run_to_the_emulator_which_stops_after(self):
        r = self.run_lane("wrap", "t", str(self.tmp / "job.sh"), "x", EXITS="3 0")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("phone was locked", r.stderr)
        self.assertEqual(self.lines(), ["slot android-any", "job phone  x", "slot emulator", "job emulator  x",
                                        "emulator stop"])

    @unittest.skipUnless(sys.platform == "darwin", "android-any is the Mac's")
    def test_the_fallback_emulator_stays_while_another_run_waits_for_it(self):
        r = self.run_lane("wrap", "t", str(self.tmp / "job.sh"), EXITS="0", ANY_GIVES="emulator", WAITING="1")
        self.assertEqual(r.returncode, 0)
        self.assertEqual(self.lines(), ["slot android-any", "job emulator  "])
        self.log.write_text("")
        self.run_lane("wrap", "t", str(self.tmp / "job.sh"), EXITS="0", ANY_GIVES="emulator")
        self.assertEqual(self.lines(), ["slot android-any", "job emulator  ", "emulator stop"])

    def test_an_emulator_asked_for_is_left_running_and_exit_3_is_not_retried(self):
        r = self.run_lane("wrap", "t", str(self.tmp / "job.sh"), EXITS="3", HRX_DEVICE="emulator")
        self.assertEqual(r.returncode, 3)
        self.assertEqual(self.lines(), ["slot emulator", "job emulator emulator "])

    def test_without_slot_py_the_script_runs_at_once(self):
        r = self.run_lane("wrap", "t", str(self.tmp / "job.sh"), "y", EXITS="0", SLOT_PY=str(self.tmp / "none.py"),
                          SLOT_LANE="")
        self.assertEqual(r.returncode, 0)
        self.assertEqual(self.lines(), ["job   y"])


class Device(unittest.TestCase):
    """env.sh's functions, with adb a shell function that answers from $KEYGUARD and notes its calls."""

    def sh(self, body, **env):
        e = dict(os.environ, ANDROID_SERIAL="S1")
        for k in ("HRX_DEVICE", "SLOT_LANE"):
            e.pop(k, None)
        e["ADBLOG"] = self.adblog = tempfile.mktemp()
        self.addCleanup(lambda: os.path.exists(self.adblog) and os.remove(self.adblog))
        e.update(env)
        # The fake adb comes before env.sh, which looks for a running hdm-test as it loads: the real one would find it.
        script = f"""adb() {{ echo "adb $*" >> "$ADBLOG"; case "$*" in *dumpsys*) echo "    isKeyguardShowing=$KEYGUARD" ;; esac; }}
. "{ANDROID}/env.sh"
sleep() {{ :; }}
{body}"""
        return subprocess.run(["sh", "-c", script], env=e, capture_output=True, text=True)

    def test_install_requires_a_complete_package_list_without_either_app(self):
        guard = 'adb() { printf "%s" "$LIST"; return "$STATUS"; }; hrx_phone_clear example.app'
        for packages in ["", "Error", "package:android\r\npackage:example.app\r\n",
                         "package:android\npackage:example.app.test"]:
            self.assertNotEqual(self.sh(guard, LIST=packages, STATUS="0").returncode, 0)
        self.assertNotEqual(self.sh(guard, LIST="package:android", STATUS="1").returncode, 0)
        self.assertEqual(self.sh(guard, LIST="package:android", STATUS="0").returncode, 0)

        self.assertEqual(self.sh(guard, LIST="package:android\r\npackage:example.app2\r\n", STATUS="0").returncode, 0)

    def test_an_unlocked_phone_is_usable_and_no_pin_is_typed(self):
        r = self.sh("hrx_phone_unlocked", KEYGUARD="false")
        self.assertEqual(r.returncode, 0)
        calls = Path(self.adblog).read_text()
        self.assertNotIn("input text", calls)
        self.assertIn("wm dismiss-keyguard", calls)

    def test_a_locked_phone_is_not_usable(self):
        r = self.sh("hrx_phone_unlocked", KEYGUARD="true")
        self.assertEqual(r.returncode, 1)
        self.assertNotIn("input text", Path(self.adblog).read_text())

    def test_which_lane_is_a_phone(self):
        on = "hrx_on_phone && echo yes || echo no"
        self.assertEqual(self.sh(on, SLOT_LANE="phone").stdout.strip(), "yes")
        self.assertEqual(self.sh(on, SLOT_LANE="emulator").stdout.strip(), "no")
        self.assertEqual(self.sh(on, HRX_DEVICE="emulator").stdout.strip(), "no")
        self.assertEqual(self.sh(on, HRX_DEVICE="ABC").stdout.strip(), "yes")
        self.assertEqual(self.sh("echo $ANDROID_SERIAL", HRX_DEVICE="ABC").stdout.strip(), "ABC")

    def test_no_device_stops_the_run_saying_why(self):
        r = self.sh("hrx_device; echo went on", ANDROID_SERIAL="", PATH="/usr/bin:/bin")
        self.assertEqual(r.returncode, 2)
        self.assertNotIn("went on", r.stdout)
        self.assertIn("isn't running", r.stderr)


class Results(unittest.TestCase):
    def write(self, xml):
        d = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, d)
        (d / "x").mkdir()
        (d / "x" / "TEST-a.xml").write_text(xml)
        return subprocess.run([sys.executable, str(ANDROID / "test-results.py"), str(d)], capture_output=True,
                              text=True)

    def test_passes_fails_and_none(self):
        props = '<properties><property name="device" value="Pixel 10 - 17" /></properties>'
        ok = self.write(f'<testsuite>{props}<testcase classname="a.B" name="c"/></testsuite>')
        self.assertEqual(ok.returncode, 0)
        self.assertIn("1 tests, 0 failed", ok.stdout)
        self.assertNotIn("Pixel", ok.stdout)
        bad = self.write('<testsuite><testcase classname="a.B" name="c"><failure>boom\nat x</failure></testcase>'
                         '</testsuite>')
        self.assertEqual(bad.returncode, 1)
        self.assertIn("FAIL B.c", bad.stdout)
        none = self.write("<testsuite></testsuite>")
        self.assertEqual(none.returncode, 1)
        self.assertIn("no test ran", none.stderr)


if __name__ == "__main__":
    unittest.main()
