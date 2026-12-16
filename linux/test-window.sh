#!/bin/sh
# A private X server and DBus session keep test clicks, files and portal
# settings separate from the desktop. Run from the repository root.
set -eu
binary=$(realpath "${1:-target/debug/herbs-remixer}")
test -x "$binary"
tmp=$(mktemp -d)
cleanup() {
    # D-Bus helpers unmount asynchronously after the session exits.
    # Don't race GVfs or the document portal when removing the fixture.
    for mount in "$tmp/runtime/gvfs" "$tmp/runtime/doc"; do
        timeout 5 sh -c 'while mountpoint -q "$1"; do sleep .05; done' sh "$mount" || return 1
    done
    rm -rf "$tmp"
}
trap cleanup EXIT
cd "$tmp"
export binary XDG_RUNTIME_DIR="$tmp/runtime"
mkdir -m 700 "$XDG_RUNTIME_DIR"
timeout 90 xvfb-run -a -s '-screen 0 1152x720x24' dbus-run-session -- sh -eu <<'SESSION'
export ACOUSTID_CLIENT_KEY=
export XDG_CURRENT_DESKTOP=Test GDK_BACKEND=x11
export HOME=$PWD/fixture XDG_DATA_HOME=$PWD/fixture/data XDG_CONFIG_HOME=$PWD/fixture/config XDG_CACHE_HOME=$PWD/fixture/cache
unset WAYLAND_DISPLAY
mkdir -p "$HOME"
python3 - <<'PY'
import os,wave,math,struct
os.chdir(os.getenv('HOME'))
with wave.open('Mix.wav','wb') as w:
 w.setparams((1,2,11025,0,'NONE',''))
 w.writeframes(b''.join(struct.pack('<h',int(math.sin(i*440*math.tau/11025)*16000)) for i in range(42*11025)))
open('Mix.cue','w').write('FILE "Mix.wav" WAVE\n  TRACK 01 AUDIO\n    TITLE "Opening"\n    INDEX 01 00:00:00\n  TRACK 02 AUDIO\n    TITLE "Finale"\n    INDEX 01 00:20:15\n')
PY
mkdir -p "$XDG_CONFIG_HOME/xdg-desktop-portal"
printf '[preferred]\ndefault=gtk\n' > "$XDG_CONFIG_HOME/xdg-desktop-portal/portals.conf"
dbus-update-activation-environment DISPLAY XAUTHORITY HOME XDG_DATA_HOME XDG_CONFIG_HOME XDG_CACHE_HOME XDG_CURRENT_DESKTOP GDK_BACKEND
/usr/libexec/xdg-desktop-portal-gtk >gtk.log 2>&1 &
/usr/libexec/xdg-desktop-portal >portal.log 2>&1 &
sleep 2
sha256sum "$HOME/Mix.cue" "$HOME/Mix.wav" > inputs
"$binary" &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
focus() { xdotool search --sync --onlyvisible --name "$1" windowfocus; }
click() { xdotool mousemove "$1" "$2" sleep .25 click 1 sleep .65; }
check_queue() {
    python3 - "$XDG_DATA_HOME/herbs-remixer/data/queue.json" "$1" <<'PYTHON'
import json, sys
from pathlib import Path
queue = Path(sys.argv[1])
with queue.open() as f:
    jobs = json.load(f)["data"]
if not isinstance(jobs, list) or len(jobs) != int(sys.argv[2]):
    sys.exit(f"Expected {sys.argv[2]} queued jobs, found {len(jobs)}")
history = queue.with_name("history.json")
if history.exists() and json.loads(history.read_text())["data"] != []:
    sys.exit("Unexpected history after processing a job")
PYTHON
}
import_cue() {
    focus Remixer
    sleep 1
    click 840 278 # Split One Long File
    focus "Split One"
    xdotool key ctrl+l sleep .3 type --delay 12 "$HOME/Mix.cue"
    sleep .5
    xdotool key Return
    sleep 2
    focus Remixer
    click 959 580 # Next: analyze
    sleep 2
    check_queue 1
}
file="$HOME/Music/Mix tracklist.txt"
import_cue
click 270 65  # Queue from Find album
click 261 96  # Select all
click 360 96  # Deselect all
click 261 96
click 486 96  # Remove selected
click 618 150 # Cancel
check_queue 1
click 486 96
click 695 150 # Remove
check_queue 0
test ! -e "$file"
sha256sum -c inputs
click 70 66 # Import
import_cue
click 950 415 # Next: check cuts
click 797 583 # Back to album
click 950 415
click 943 583 # Next: review tracklist
click 837 208 # Back to cuts
click 943 583
click 958 208 # Write Tracklist
click 407 356 # Confirm
sleep 1
check_queue 0
printf '00:00 Opening\n00:20 Finale\n' | cmp - "$file"
sha256sum -c inputs
SESSION
