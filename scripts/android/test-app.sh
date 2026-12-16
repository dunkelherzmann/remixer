#!/bin/sh
# Runs the app's instrumented tests (connectedDebugAndroidTest) on dunkelherzmann's Pixel, or on the emulator hdm-test when
# the phone is busy, unplugged, hot or locked (slot-lane.sh), and prints each failure's first lines. Arguments go to
# Gradle: `test-app.sh -Pandroid.testInstrumentationRunnerArguments.class=…VersionTest`.
# On the phone it touches only Herb's Remixer: with a copy already installed (dunkelherzmann's own, with his jobs) the run goes
# to the emulator, and the app and its tests are uninstalled when the run ends, however it ends.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
[ -n "${SLOT_HELD:-}" ] || exec sh "$here/slot-lane.sh" wrap test-app.sh "$here/test-app.sh" "$@"
cd "$here/../../android"
. ../scripts/android/env.sh
hrx_on_phone || sh ../scripts/android/emulator.sh >/dev/null || exit 2
hrx_device
app=com.dnklhrzmnn.herbsremixer
if hrx_on_phone; then
    hrx_phone_unlocked || { echo "test-app: the phone is locked (its PIN is never entered)" >&2; exit 3; }
    if ! hrx_phone_clear "$app"; then
        echo "test-app: cannot confirm the phone is free of Remixer. Leaving it alone." >&2
        exit 3
    fi
    # The traps act only on this run's device (ANDROID_SERIAL): plain adb would pick whatever device is attached.
    trap 'adb shell am force-stop $app.test </dev/null >/dev/null 2>&1; adb uninstall $app.test >/dev/null 2>&1; adb uninstall $app >/dev/null 2>&1' EXIT
    trap 'exit 143' TERM INT
fi
mkdir -p build
rm -rf app/build/outputs/androidTest-results/connected
# 1 hour at most: a device that stops answering must not hold its slot for good.
timeout "${HRX_GRADLE_LIMIT:-3600}" ./gradlew -q :app:connectedDebugAndroidTest "$@" >build/test-app.log 2>&1
status=$?
[ $status != 124 ] || echo "test-app: Gradle didn't finish in ${HRX_GRADLE_LIMIT:-3600} s: stopped" >&2
refused="$(grep -o -E 'INSTALL(_PARSE)?_FAILED_[A-Z_]+' build/test-app.log | sort -u | tr '\n' ' ')"
if [ -n "$refused" ]; then
    echo "test-app: the device refused the install (${refused% }): no test ran" >&2
    [ $status = 0 ] && status=1
fi
python3 "$here/test-results.py" app/build/outputs/androidTest-results/connected || { [ $status = 0 ] && status=1; }
echo "test-app: on $(adb shell getprop ro.product.model </dev/null 2>/dev/null | tr -d '\r')"
[ $status = 0 ] || { tail -5 build/test-app.log; echo "test-app: FAILED (android/build/test-app.log)" >&2; }
exit $status
