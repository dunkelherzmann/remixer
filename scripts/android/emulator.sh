#!/bin/sh
# Starts the headless test emulator hdm-test (Android 16, Pixel 8; shared with Herb's DM and Cash Flow, no window
# on the Mac's screen), creating it the first time, and waits until Android has booted. `emulator.sh stop` shuts it
# down. Runs that use it take the `emulator` slot first (scripts/check.sh, scripts/android/shots.sh).
set -eu
cd "$(dirname "$0")/../.."
. scripts/android/env.sh
avd=hdm-test image="system-images;android-36;google_apis;arm64-v8a"
if [ "${1:-}" = stop ]; then [ -z "${ANDROID_SERIAL:-}" ] || adb emu kill >/dev/null 2>&1 || true; exit 0; fi
# slot.py's emulator lane names the serial (emulator-5554) before the emulator runs: it counts once adb lists it.
if [ -n "${ANDROID_SERIAL:-}" ]; then
    [ "$(adb -s "$ANDROID_SERIAL" get-state 2>/dev/null)" != device ] || { echo "emulator: already running ($ANDROID_SERIAL)"; exit 0; }
    unset ANDROID_SERIAL
fi
[ -d "$ANDROID_HOME/system-images/android-36" ] || sdkmanager "$image"
avdmanager list avd -c | grep -qx "$avd" || echo no | avdmanager create avd -n "$avd" -k "$image" -d pixel_8
mkdir -p .build
nohup emulator -avd "$avd" -no-window -no-audio -no-boot-anim -no-snapshot > .build/emulator.log 2>&1 &
# Gives up after about 3 minutes, with the emulator's last words.
tries=0
give_up() { tries=$((tries + 1)); [ $tries -lt 90 ] || { tail -5 .build/emulator.log >&2; echo "emulator: $avd didn't $1" >&2; exit 1; }; sleep 2; }
until . scripts/android/env.sh && [ -n "${ANDROID_SERIAL:-}" ]; do give_up start; done
until [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; do give_up boot; done
echo "emulator: ready (Android $(adb shell getprop ro.build.version.release | tr -d '\r'))"
