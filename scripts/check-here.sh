#!/bin/sh
# The Rust and Android checks of scripts/check.sh, on the machine it runs on: the Linux worker, in a check folder of
# the branch's commit, or the Mac when Linux is marked down. Run it through scripts/check.sh, which takes the machine's
# slot first.
#
#   scripts/check-here.sh
#
# Rust: `cargo fmt --check`, the tests (every test binary, so one failing doesn't hide the others' failures) and
# clippy (deny-level lints only, so no `-D warnings`). Android: `testDebugUnitTest`, `verifyRoborazziDebug` (the
# pictures in android/app/src/test/screenshots/ must still match) and `assembleDebug`. Prints a rust and an android
# line, passed or FAILED, with the failing lines under a failed one, and exits non-zero on any failure. The full logs
# go to $HRX_CHECK_LOGS (default .build/check)/<phase>.log, which the next run overwrites; on the worker check.sh
# points it outside the check folder, so they outlive it.
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT" || exit 2
LOGS="${HRX_CHECK_LOGS:-$ROOT/.build/check}"
mkdir -p "$LOGS"
COMMIT="$(git rev-parse --short HEAD 2>/dev/null || echo unknown)"
[ -n "$(git status --porcelain 2>/dev/null)" ] && COMMIT="$COMMIT+changes"
case "$(uname -s)" in Linux) MACHINE=linux ;; Darwin) MACHINE=mac ;; *) MACHINE="$(uname -s)" ;; esac
failed=0
report() { # NAME STATUS SUMMARY PATTERN
    if [ "$2" = 0 ]; then
        echo "$1: passed ($3) on $MACHINE at $COMMIT"
    else
        failed=1
        echo "$1: FAILED (exit $2) on $MACHINE at $COMMIT; full log on $MACHINE: $LOGS/$1.log"
        grep -E "$4" "$LOGS/$1.log" | head -12 | sed 's/^/    /'
    fi
}

# On Linux the toolchains are in the user's own folders (scripts/android/env.sh), which Master Control's sh doesn't
# put on PATH. The audio tests compare with ffmpeg's decode: Ubuntu's ffmpeg 8.1 keeps an M4A's end padding, so Linux
# has ffmpeg 9 in ~/.local/opt/ffmpeg (FFmpeg-Builds' static build, 2026-12-07), as the Mac has from Homebrew.
[ -d "$HOME/.cargo/bin" ] && PATH="$HOME/.cargo/bin:$PATH"
[ -d "$HOME/.local/opt/ffmpeg/bin" ] && PATH="$HOME/.local/opt/ffmpeg/bin:$PATH"
sh -c 'cargo fmt --all --check 2>&1 && cargo test --workspace --no-fail-fast 2>&1 && cargo clippy --workspace --all-targets 2>&1' \
    >"$LOGS/rust.log" 2>&1
code=$?
passed="$(grep -E 'test result: ok' "$LOGS/rust.log" | sed -E 's/.* ([0-9]+) passed.*/\1/' | paste -sd+ - | bc 2>/dev/null)"
if [ "$code" = 0 ] && [ "${passed:-0}" -eq 0 ]; then
    code=1
    echo "rust: no test ran" >>"$LOGS/rust.log"
fi
report rust $code "${passed:-0} tests, fmt, clippy clean of errors" 'panicked|FAILED|^error|^Diff in|no test ran'

sh -c '. scripts/android/env.sh && cd android && ./gradlew --console=plain \
    :app:testDebugUnitTest :app:verifyRoborazziDebug :app:assembleDebug 2>&1' >"$LOGS/android.log" 2>&1
report android $? "unit tests, Roborazzi pictures, debug APK" 'FAILED|^e: |error:|What went wrong|differ'
exit $failed
