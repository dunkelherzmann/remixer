# Sourced by the proof scripts: the Mac's JDK 21, SDK, NDK and the shared test emulator (same as Herb's DM's android/).
export JAVA_HOME=/opt/homebrew/opt/openjdk@21/libexec/openjdk.jdk/Contents/Home
export ANDROID_HOME="$HOME/Library/Android/sdk"
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/28.2.13676358"
export PATH="$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$ANDROID_HOME/cmdline-tools/latest/bin:$PATH"
PROOF="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" && pwd)"
export PROOF
