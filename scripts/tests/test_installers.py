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
                info) [ -e old-installed ] ;;
                uninstall) echo "$4" > uninstalled; [ ! -e uninstall-fails ] ;;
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
            self.assertFalse((root / "uninstalled").exists())

            # Moves v0.2.2's queue and settings to the new ID, then removes the old app.
            home = root / "home"
            data = home / ".var/app/org.herbsremixer.app/data/herbs-remixer"
            data.mkdir(parents=True)
            (data / "queue.json").write_text("[1]")
            (root / "old-installed").touch()
            result = subprocess.run(["sh"], cwd=root, input=script, text=True, capture_output=True,
                                    timeout=10, env=dict(os.environ, HOME=str(home),
                                    PATH=f"{root}:{os.environ['PATH']}", fixture_pid="0"))
            self.assertEqual(result.returncode, 0, result.stderr)
            moved = home / ".var/app/com.dnklhrzmnn.herbsremixer/data/herbs-remixer/queue.json"
            self.assertEqual(moved.read_text(), "[1]")
            self.assertEqual((root / "uninstalled").read_text().strip(), "org.herbsremixer.app")

            # Never overwrites data the new app already has.
            data.mkdir()
            (data / "queue.json").write_text("[old]")
            result = subprocess.run(["sh"], cwd=root, input=script, text=True, capture_output=True,
                                    timeout=10, env=dict(os.environ, HOME=str(home),
                                    PATH=f"{root}:{os.environ['PATH']}", fixture_pid="0"))
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(moved.read_text(), "[1]")
            self.assertEqual((data / "queue.json").read_text(), "[old]")

            # Moves a hand-removed install's leftover data; a failed uninstall still finishes.
            import shutil
            shutil.rmtree(moved.parent)
            (root / "old-installed").unlink()
            (root / "uninstalled").unlink()
            result = subprocess.run(["sh"], cwd=root, input=script, text=True, capture_output=True,
                                    timeout=10, env=dict(os.environ, HOME=str(home),
                                    PATH=f"{root}:{os.environ['PATH']}", fixture_pid="0"))
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(moved.read_text(), "[old]")
            self.assertFalse((root / "uninstalled").exists())
            (root / "old-installed").touch()
            (root / "uninstall-fails").touch()
            result = subprocess.run(["sh"], cwd=root, input=script, text=True, capture_output=True,
                                    timeout=10, env=dict(os.environ, HOME=str(home),
                                    PATH=f"{root}:{os.environ['PATH']}", fixture_pid="0"))
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn("Could not remove the old", result.stderr)

    def test_release_ignores_cdpath(self):
        import zipfile
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            old = root / "previous/out"
            old.mkdir(parents=True)
            stem = "Herbs-Remixer-1.2.3-"
            exe = stem + "Windows-x64.exe"
            (old / exe).write_bytes(b"keep")
            for suffix in ("Linux-x86_64.flatpak", "Android.apk", "macOS-arm64.zip"):
                (root / (stem + suffix)).write_bytes(b"package")
            with zipfile.ZipFile(root / (stem + "Windows-x64.zip"), "w") as archive:
                archive.writestr(exe, b"setup")
            result = subprocess.run(
                ["sh", ROOT / "release.sh", "1.2.3", ".", "out"], cwd=root,
                env=dict(os.environ, CDPATH=str(old.parent)), capture_output=True)
            self.assertEqual((old / exe).read_bytes(), b"keep")
            self.assertEqual(result.returncode, 0, result.stderr)
            manifest = (root / "out/SHA256SUMS.txt").read_text()
            self.assertIn(hashlib.sha256(b"setup").hexdigest(), manifest)
            for name in ("install-macos.sh", "install-linux.sh", "install-windows.ps1"):
                self.assertIn(name, manifest)
