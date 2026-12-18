"""scripts/acoustid-key.sh: the desktop builds take the AcoustID app key from the key file, never printing it."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
FAKE = "fakeAppKey123"


def source(env, keyfile_text=None):
    """Source the helper in sh; return (exit code, exported key or None, output)."""
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        full = {"PATH": os.environ["PATH"], "HOME": str(tmp)}
        if keyfile_text is not None:
            (tmp / "acoustid.env").write_text(keyfile_text)
            full["HRX_ACOUSTID_ENV"] = str(tmp / "acoustid.env")
        else:
            full["HRX_ACOUSTID_ENV"] = str(tmp / "missing.env")
        full.update(env)
        out = tmp / "key"
        script = f'. "{ROOT}/scripts/acoustid-key.sh"; sh -c \'printf %s "${{ACOUSTID_CLIENT_KEY-UNSET}}"\' > "{out}"'
        run = subprocess.run(["sh", "-c", script], env=full, capture_output=True, text=True)
        key = out.read_text() if out.exists() else None
        return run.returncode, key, run.stdout + run.stderr


class AcoustidKeyTests(unittest.TestCase):
    def test_key_file_is_built_in_and_never_printed(self):
        code, key, output = source({}, f"# app key\nACOUSTID_CLIENT_KEY={FAKE}\n")
        self.assertEqual(code, 0, output)
        self.assertEqual(key, FAKE)
        self.assertIn("built in", output)
        self.assertNotIn(FAKE, output)

    def test_quotes_spaces_and_crlf_are_stripped(self):
        for text in (f'ACOUSTID_CLIENT_KEY="{FAKE}"\r\n', f"ACOUSTID_CLIENT_KEY= '{FAKE}' \n"):
            code, key, output = source({}, text)
            self.assertEqual((code, key), (0, FAKE), output)

    def test_environment_wins_over_the_file(self):
        code, key, _ = source({"ACOUSTID_CLIENT_KEY": "fromSecret"}, f"ACOUSTID_CLIENT_KEY={FAKE}\n")
        self.assertEqual((code, key), (0, "fromSecret"))

    def test_missing_key_stops_the_build(self):
        code, key, output = source({})
        self.assertEqual(code, 1)
        self.assertIn("HRX_KEYLESS=1", output)
        code, key, output = source({}, "OTHER=1\n")
        self.assertEqual(code, 1, output)

    def test_keyless_build_leaves_the_key_out(self):
        code, key, output = source({"HRX_KEYLESS": "1", "ACOUSTID_CLIENT_KEY": FAKE}, f"ACOUSTID_CLIENT_KEY={FAKE}\n")
        self.assertEqual((code, key), (0, "UNSET"), output)
        self.assertIn("left out", output)

    def test_build_scripts_source_the_helper(self):
        for script in ("macos/build.sh", "linux/build.sh"):
            text = (ROOT / script).read_text()
            self.assertIn(". scripts/acoustid-key.sh", text, script)
            self.assertNotIn("unset ACOUSTID_CLIENT_KEY", text, script)
        self.assertNotIn("--unset-env=ACOUSTID_CLIENT_KEY", (ROOT / "linux/build.sh").read_text())
        self.assertNotIn("ACOUSTID_CLIENT_KEY = $null\n    $env:CARGO", (ROOT / "windows/package.ps1").read_text())
        self.assertIn("HRX_KEYLESS", (ROOT / "windows/build.ps1").read_text())


if __name__ == "__main__":
    unittest.main()
