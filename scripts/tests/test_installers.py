"""Exercise the piped installer without touching an installed app."""
import hashlib
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]


class InstallerTests(unittest.TestCase):
    def test_linux_quit_confirmation(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            release = root / "latest/download"
            release.mkdir(parents=True)
            package = release / "Herbs-Remixer-1.2.3-Linux-x86_64.flatpak"
            package.write_bytes(b"fixture")
            digest = hashlib.sha256(package.read_bytes()).hexdigest()
            (release / "SHA256SUMS.txt").write_text(f"{digest}  {package.name}\n")

            def command(name, body):
                path = root / name
                path.write_text("#!/bin/sh\n" + body + "\n")
                path.chmod(0o755)

            command("uname", "echo Linux x86_64")
            command("id", "echo 501")
            command("sha256sum", "shasum -a 256")
            command("flatpak", """case "$1" in
                ps) echo "org.herbsremixer.app $fixture_pid" ;;
                install) echo installed > installed ;;
                run) echo reopened > reopened ;;
            esac""")
            command("wmctrl", """case "$1" in
                -lp) echo "0x1234 0 $fixture_pid title" ;;
                -ic) echo "$2" > requested ;;
            esac""")
            script = (ROOT / "linux/install-linux.sh").read_text().replace(
                "https://github.com/dunkelherzmann/remixer/releases", root.as_uri()
            ).replace("-lt 60", "-lt 1")

            def install(pid):
                env = dict(os.environ, PATH=f"{root}:{os.environ['PATH']}", fixture_pid=str(pid))
                return subprocess.run(["sh"], cwd=root, env=env, input=script,
                                      text=True, capture_output=True, timeout=10)

            with subprocess.Popen(["sleep", "20"]) as busy:
                try:
                    result = install(busy.pid)
                    self.assertIsNone(busy.poll())
                    self.assertIn("Close Remixer", result.stderr)
                    self.assertEqual((root / "requested").read_text().strip(), "0x1234")
                    self.assertFalse((root / "installed").exists())
                finally:
                    busy.terminate()
            package.write_bytes(b"corrupt")
            self.assertIn("Checksum mismatch", install(busy.pid).stderr)
            self.assertFalse((root / "installed").exists())
            package.write_bytes(b"fixture")
            result = install(busy.pid)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertTrue((root / "installed").exists())
            self.assertIn("Reopening", result.stdout)
