#!/bin/sh
# Runs the Rust leg (rust/: Symphonia + rusty-chromaprint, built for arm64 Android with cargo-ndk) over .cache/in on
# the shared test emulator, holding the `emulator` slot, and saves results/device-rust-fingerprints.jsonl.
set -eu
cd "$(dirname "$0")"
SLOT="$HOME/.agents/library/herberts-preferences/scripts/slot.py"
if [ -z "${SLOT_HELD:-}" ]; then
    SLOT_HELD=1 exec python3 "$SLOT" run emulator --who "herbs-remixer proof run-device-rust.sh" -- sh "$0" "$@"
fi
. ./env.sh
(cd rust && cargo ndk -t arm64-v8a --platform 26 build --release -q)
serial=""
for d in $(adb devices | awk 'NR > 1 && $2 == "device" { print $1 }'); do
    [ "$(adb -s "$d" emu avd name 2>/dev/null | head -1 | tr -d '\r')" = hdm-test ] && serial=$d
done
[ -n "$serial" ] || { echo "run-device-rust: hdm-test isn't running (run-device.sh starts it)" >&2; exit 1; }
export ANDROID_SERIAL=$serial
tmp=/data/local/tmp/remixer-rust
adb shell rm -rf "$tmp"; adb shell mkdir -p "$tmp"
adb push rust/target/aarch64-linux-android/release/remixer-proof "$tmp/" >/dev/null
adb push .cache/in "$tmp/in" >/dev/null
mkdir -p results
adb shell "cd $tmp/in && find whole window album split shifted -type f | sort | xargs ../remixer-proof" > results/device-rust-fingerprints.jsonl
adb shell rm -rf "$tmp"
echo "run-device-rust: $(wc -l < results/device-rust-fingerprints.jsonl | tr -d ' ') fingerprints"
