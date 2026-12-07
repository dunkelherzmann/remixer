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
