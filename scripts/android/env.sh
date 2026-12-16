# Sourced by the Android scripts: the SDK, JDK 21 and NDK on the machine that builds. On the Mac, the one SDK there
# (Homebrew's cmdline-tools look in a folder of their own, so the tools inside the SDK are the ones used); on the Linux
# worker, where scripts/check.sh runs its checks, Android Studio's SDK in ~/Android/Sdk and Ubuntu's JDK 21.
if [ "$(uname -s)" = Linux ]; then
    export JAVA_HOME=/usr/lib/jvm/java-21-openjdk-amd64
    export ANDROID_HOME="$HOME/Android/Sdk"
    export PATH="$HOME/.cargo/bin:$PATH"
else
    export JAVA_HOME=/opt/homebrew/opt/openjdk@21/libexec/openjdk.jdk/Contents/Home
    export ANDROID_HOME="$HOME/Library/Android/sdk"
fi
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/28.2.13676358"
export PATH="$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$PATH"
# The test emulator hdm-test (shared with Herb's Download Manager), when it runs, is the device adb and Gradle use.
if [ -z "${ANDROID_SERIAL:-}" ]; then
    for d in $(adb devices 2>/dev/null | awk 'NR > 1 && $2 == "device" { print $1 }'); do
        if [ "$(adb -s "$d" emu avd name 2>/dev/null | head -1 | tr -d '\r')" = hdm-test ]; then export ANDROID_SERIAL="$d"; fi
    done
fi
# Which device a run uses (RX1, dunkelherzmann's Pixel first): slot.py's android-any lane sets SLOT_LANE (phone or emulator)
# and ANDROID_SERIAL; HRX_DEVICE=emulator or phone asks for one lane, HRX_DEVICE=SERIAL a device by its serial.
# Outside a lane only the emulator hdm-test is taken by itself (above): Gradle's connected tests run on every device
# adb lists when ANDROID_SERIAL is empty, dunkelherzmann's phone among them.
case "${HRX_DEVICE:-}" in ''|emulator|phone) ;; *) export ANDROID_SERIAL="$HRX_DEVICE" ;; esac
if [ "${HRX_DEVICE:-}" = phone ] && [ -z "${SLOT_LANE:-}" ]; then
    _phones=$(adb devices 2>/dev/null | awk 'NR > 1 && $2 == "device" && $1 !~ /^emulator-/ { print $1 }')
    [ "$(printf '%s' "$_phones" | grep -c .)" != 1 ] || export ANDROID_SERIAL="$_phones"
fi
# True when this run is on a phone; it then starts no emulator.
hrx_on_phone() {
    [ "${SLOT_LANE:-}" = phone ] && return 0
    case "${HRX_DEVICE:-}" in ''|emulator) return 1 ;; *) return 0 ;; esac
}
# Stops the run, saying why, when it has no device: a script calls it before it uses one.
hrx_device() {
    [ -z "${ANDROID_SERIAL:-}" ] || return 0
    if hrx_on_phone; then echo "android: no phone, or more than one, on adb: set HRX_DEVICE=SERIAL" >&2
    else echo "android: the test emulator hdm-test isn't running: start it with scripts/android/emulator.sh" >&2; fi
    exit 2
}
# A bare pm path can miss an installed app on a multi-user phone. Require a
# successful package inventory including Android before arming any uninstall.
hrx_phone_clear() {
    packages=$(adb shell pm list packages -u </dev/null 2>/dev/null) || return 1
    packages=$(printf '%s\n' "$packages" | tr -d '\r')
    printf '%s\n' "$packages" | grep -Fxq 'package:android' || return 1
    if printf '%s\n' "$packages" | grep -Fxq -e "package:$1" -e "package:$1.test"; then
        return 1
    fi
    return 0
}

# True when the phone's screen can be used: woken, a swipe-only lock dismissed, and no lock screen left. A PIN is never
# asked for or entered: a phone still locked makes the run go to the emulator (slot-lane.sh, exit 3).
hrx_phone_unlocked() {
    adb shell input keyevent KEYCODE_WAKEUP >/dev/null 2>&1
    adb shell wm dismiss-keyguard >/dev/null 2>&1
    sleep 1
    ! adb shell dumpsys window 2>/dev/null | tr -d '\r' | grep -q 'isKeyguardShowing=true'
}
