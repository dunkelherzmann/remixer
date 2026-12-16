#!/bin/sh
# Takes pictures of Android's Files app (DocumentsUI) on the shared test emulator (hdm-test: Pixel 8, Android 16),
# light and dark, so the mockups' colours come from the real app (dunkelherzmann's rule: a platform's own colours, from
# pictures of its apps, never from memory). Holds the machine-wide `emulator` slot. The pictures are Google's and stay
# out of git: they go to .investigation/files-app/. Night mode is put back afterwards, and an emulator this script
# started is shut down again.
# From anywhere: sh design/files-app.sh
set -eu
cd "$(dirname "$0")/.."
SLOT="$HOME/.agents/library/owner-preferences/scripts/slot.py"
if [ -z "${SLOT_HELD:-}" ]; then
    SLOT_HELD=1 exec python3 "$SLOT" run emulator --who "herbs-remixer design/files-app.sh" -- sh "$0" "$@"
fi
. proof/env.sh
OUT=.investigation/files-app
mkdir -p "$OUT"
find_serial() {
    for d in $(adb devices | awk 'NR > 1 && $2 == "device" { print $1 }'); do
        [ "$(adb -s "$d" emu avd name 2>/dev/null | head -1 | tr -d '\r')" = hdm-test ] && echo "$d"
    done; true
}
serial=$(find_serial) started=
if [ -z "$serial" ]; then
    nohup emulator -avd hdm-test -no-audio -no-boot-anim -no-snapshot-save > "$OUT/emulator.log" 2>&1 &
    started=1 tries=0
    while [ -z "$serial" ] || [ "$(adb -s "$serial" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" != 1 ]; do
        tries=$((tries + 1)); [ $tries -lt 120 ] || { echo "files-app: hdm-test didn't boot" >&2; exit 1; }
        sleep 2; serial=$(find_serial)
    done
    sleep 8
fi
export ANDROID_SERIAL=$serial
night=$(adb shell cmd uimode night | sed 's/.*: //' | tr -d '\r')
finish() {
    adb shell cmd uimode night "$night" >/dev/null 2>&1 || true
    adb shell am force-stop com.google.android.documentsui >/dev/null 2>&1 || true
    [ -z "$started" ] || adb emu kill >/dev/null 2>&1 || true
}
trap finish EXIT
size=$(adb shell wm size | sed -n 's/.*: //p' | tail -1 | tr -d '\r')
W=${size%x*} H=${size#*x}
shot() { adb exec-out screencap -p > "$OUT/$1.png"; }
tap() {   # taps the control whose accessibility label is $1
    adb shell uiautomator dump /sdcard/ui.xml >/dev/null
    xy=$(adb exec-out cat /sdcard/ui.xml | python3 -c '
import re, sys
m = re.search(r"content-desc=\"" + re.escape(sys.argv[1]) + r"\"[^>]*bounds=\"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", sys.stdin.read())
print((int(m[1]) + int(m[3])) // 2, (int(m[2]) + int(m[4])) // 2) if m else sys.exit("files-app: no control labelled " + sys.argv[1])
' "$1")
    adb shell input tap $xy
}
for mode in no yes; do
    name=light; [ "$mode" = yes ] && name=dark
    adb shell cmd uimode night "$mode" >/dev/null
    adb shell am force-stop com.google.android.documentsui
    sleep 2
    adb shell am start -a android.intent.action.MAIN -n com.google.android.documentsui/com.android.documentsui.files.FilesActivity >/dev/null
    sleep 4
    shot "files-$name"
    tap "Show roots"; sleep 2; shot "drawer-$name"                      # the drawer (☰)
    adb shell input keyevent KEYCODE_BACK; sleep 1
    tap "More options"; sleep 2; shot "menu-$name"                      # the overflow menu (⋮)
    adb shell input keyevent KEYCODE_BACK; sleep 1
    adb shell input swipe $((W / 2)) $((H * 6 / 10)) $((W / 2)) $((H * 6 / 10)) 900; sleep 2   # long press: selection
    shot "select-$name"
    adb shell input keyevent KEYCODE_BACK
done
adb shell dumpsys package com.google.android.documentsui | grep -m1 versionName | tr -d ' \r' > "$OUT/version.txt"
adb shell getprop ro.build.version.release | tr -d '\r' >> "$OUT/version.txt"
ls "$OUT"
