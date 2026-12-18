#!/bin/sh
# Builds hrx-core for the Android app: the hrx-ffi library for arm64 phones (cargo-ndk) and its Kotlin bindings
# (UniFFI), into android/app/build/core/. The bindings take the version from scripts/version.sh (ffi/build.rs), as
# Gradle does for the APK, so the two match. Run by Gradle before every build.
set -eu
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
. scripts/android/env.sh
OUT="$ROOT/android/app/build/core"
mkdir -p "$OUT/jniLibs/arm64-v8a" "$OUT/kotlin"
# Symbols kept: UniFFI reads its metadata from them. The Android build strips the library it packs.
# No home paths in the shipped library (macos/build.sh does the same).
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=/builder"
CARGO_PROFILE_RELEASE_STRIP=none cargo ndk -t arm64-v8a --platform 26 build --quiet --release -p hrx-ffi
# CARGO_TARGET_DIR: scripts/check.sh builds into a folder kept between check runs on the Linux worker.
LIB="${CARGO_TARGET_DIR:-target}/aarch64-linux-android/release/libhrx_ffi.so"
cmp -s "$LIB" "$OUT/jniLibs/arm64-v8a/libhrx_ffi.so" || cp "$LIB" "$OUT/jniLibs/arm64-v8a/libhrx_ffi.so"
cargo run --quiet --release -p uniffi-bindgen -- generate --library "$LIB" --language kotlin \
    --out-dir "$OUT/kotlin" --no-format >/dev/null
