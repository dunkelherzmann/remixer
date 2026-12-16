#!/bin/sh
# Runs hrx-core's tests on dunkelherzmann's Pixel, or on the emulator hdm-test when the phone is busy, unplugged or hot
# (slot-lane.sh; a locked phone is fine: no screen is used). Builds them for arm64 (cargo-ndk), copies each test program
# and the test files the Mac has cached (~/Library/Caches/herbs-remixer: test-audio, test-tags) into /data/local/tmp/hrx, runs
# them, and exits 1 if any failed. Arguments go to every test program (a name filter, --exact, ...).
# The tests that need the Mac itself (ffmpeg, the repo's files by path) are skipped as core-host-only.txt lists them.
# Everything it copies leaves the device when the run ends, however it ends.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
[ -n "${SLOT_HELD:-}" ] || exec sh "$here/slot-lane.sh" wrap test-core.sh "$here/test-core.sh" "$@"
cd "$here/../.."
. scripts/android/env.sh
hrx_on_phone || sh scripts/android/emulator.sh >/dev/null || exit 2
hrx_device
mkdir -p .build
# API 26, as build-core.sh builds the app's library.
cargo ndk -t arm64-v8a --platform 26 test -p hrx-core --no-run > .build/android-build.log 2>&1 \
  || { tail -20 .build/android-build.log >&2; echo "test-core: the tests didn't build (.build/android-build.log)" >&2; exit 2; }
# cargo-ndk drops cargo's JSON output: the newest build of each test program (the library's and core/tests/*), and a
# stop if any is missing rather than run fewer.
deps="${CARGO_TARGET_DIR:-target}/aarch64-linux-android/debug/deps"
: > .build/android-tests.txt
for name in hrx_core $(cd core/tests && /bin/ls *.rs | sed 's/\.rs$//'); do
  exe=$(/bin/ls -t "$deps/$name"-* 2>/dev/null | grep -E -- "-[0-9a-f]{16}$" | head -1)
  [ -n "$exe" ] || { echo "test-core: no test program for $name" >&2; exit 2; }
  echo "$exe" >> .build/android-tests.txt
done
dev=/data/local/tmp/hrx
# Only on this run's device (ANDROID_SERIAL): plain adb would pick whatever device is attached.
trap 'adb -s "$ANDROID_SERIAL" shell "rm -rf $dev" </dev/null >/dev/null 2>&1' EXIT
trap 'exit 143' TERM INT
cache="$HOME/Library/Caches/herbs-remixer"
adb shell "rm -rf $dev && mkdir -p $dev/bin $dev/home/.cache $dev/tmp" </dev/null
# test-tags' files only: its mutagen folder is a Python the device can't run (and its links can't be copied there).
adb shell "mkdir -p $dev/home/.cache/herbs-remixer/test-tags" </dev/null
[ ! -d "$cache/test-audio" ] || adb push -q "$cache/test-audio" "$dev/home/.cache/herbs-remixer/" </dev/null
find "$cache/test-tags" -maxdepth 1 -type f 2>/dev/null | while read -r f; do
  adb push -q "$f" "$dev/home/.cache/herbs-remixer/test-tags/" </dev/null
done
failed=0
while read -r exe; do
  name=$(basename "$exe")
  prog=${name%-*}
  skips=$(sed 's/#.*//' scripts/android/core-host-only.txt | awk -v p="$prog" '$1 == p { printf " --skip %s", $2 }')
  adb push -q "$exe" "$dev/bin/" </dev/null
  # Each program leaves the device once it has run; one hung for 10 minutes is killed and fails.
  out=$(adb shell "chmod 755 $dev/bin/$name && cd $dev/tmp && HOME=$dev/home TMPDIR=$dev/tmp timeout 600 $dev/bin/$name$skips $* 2>&1; s=\$?; rm -f $dev/bin/$name; echo; echo hrx-exit=\$s" </dev/null | tr -d '\r')
  echo "$out" | grep -E '^test result|^test .* FAILED$|^---- .* stdout ----$' | sed "s/^/$prog: /"
  [ "$(echo "$out" | tail -1)" = hrx-exit=0 ] || { echo "$out" > ".build/android-$prog.log"; echo "$prog: $(echo "$out" | tail -1) (.build/android-$prog.log)" >&2; failed=1; }
done < .build/android-tests.txt
model=$(adb shell getprop ro.product.model </dev/null | tr -d '\r')
[ "$failed" = 0 ] && echo "test-core: passed on $model" || { echo "test-core: FAILED on $model" >&2; exit 1; }
