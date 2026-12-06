#!/bin/sh
# Fingerprints .cache/in on the shared test emulator (hdm-test, arm64, Android 16) with the proof app's instrumented
# test, holding the machine-wide `emulator` slot, and saves the results to results/device-fingerprints.jsonl.
# The app and its test APK must be built first (android/: ./gradlew assembleDebug assembleDebugAndroidTest).
set -eu
cd "$(dirname "$0")"
SLOT="$HOME/.agents/library/herberts-preferences/scripts/slot.py"
if [ -z "${SLOT_HELD:-}" ]; then
    SLOT_HELD=1 exec python3 "$SLOT" run emulator --who "herbs-remixer proof run-device.sh" -- sh "$0" "$@"
fi
. ./env.sh
find_serial() {
    for d in $(adb devices | awk 'NR > 1 && $2 == "device" { print $1 }'); do
        [ "$(adb -s "$d" emu avd name 2>/dev/null | head -1 | tr -d '\r')" = hdm-test ] && echo "$d"
    done; true
}
serial=$(find_serial)
if [ -z "$serial" ]; then
    nohup emulator -avd hdm-test -no-window -no-audio -no-boot-anim -no-snapshot > .cache/emulator.log 2>&1 &
    tries=0
    while [ -z "$serial" ] || [ "$(adb -s "$serial" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" != 1 ]; do
        tries=$((tries + 1)); [ $tries -lt 90 ] || { echo "run-device: hdm-test didn't boot" >&2; exit 1; }
        sleep 2; serial=$(find_serial)
    done
fi
export ANDROID_SERIAL=$serial
pkg=proof.remixer tmp=/data/local/tmp/remixer-in
adb install -r -t android/build/outputs/apk/debug/remixer-proof-debug.apk >/dev/null
adb install -r -t android/build/outputs/apk/androidTest/debug/remixer-proof-debug-androidTest.apk >/dev/null
# The app can't list what adb pushes into its external folder (Android 16), so the inputs go to /data/local/tmp and
# run-as copies them into the app's own files folder.
# A folder at a time, so the emulator's 10 GB never holds two copies of all 2.2 GB.
adb shell run-as $pkg sh -c "'rm -rf files/in files/out; mkdir -p files/in'"
for sub in whole window album split shifted; do
    adb shell rm -rf "$tmp"; adb push ".cache/in/$sub" "$tmp" >/dev/null; adb shell chmod -R a+rX "$tmp"
    adb shell run-as $pkg sh -c "'cp -r $tmp files/in/$sub'"
done
adb shell rm -rf "$tmp"
adb shell am instrument -w -e class proof.FingerprintTest "$pkg.test/androidx.test.runner.AndroidJUnitRunner" | tee .cache/instrument.log | tail -3
mkdir -p results
adb exec-out run-as $pkg cat files/out/fingerprints.jsonl > results/device-fingerprints.jsonl
adb uninstall "$pkg.test" >/dev/null; adb uninstall "$pkg" >/dev/null
echo "run-device: $(wc -l < results/device-fingerprints.jsonl | tr -d ' ') fingerprints on $(adb shell getprop ro.product.model | tr -d '\r'), Android $(adb shell getprop ro.build.version.release | tr -d '\r')"
