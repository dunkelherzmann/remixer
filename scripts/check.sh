#!/bin/sh
# Checks this checkout on the Mac: security, the Rust core, and the Android app (unit tests, Roborazzi screenshots,
# a debug build). Herb's Remixer is an Android app, so there are no other machines.
#
#   scripts/check.sh
#
# Security: `gitleaks detect` scans the git history for secrets (a false positive goes in .gitleaksignore, with a
# comment) and `cargo audit` checks Cargo.lock against the RustSec advisories. Rust: `cargo fmt --check`, the tests
# and clippy (deny-level lints only, so no `-D warnings`). Android: `testDebugUnitTest`, `verifyRoborazziDebug` (the
# pictures in android/app/src/test/screenshots/ must still match) and `assembleDebug`. The Rust and Android phases
# take the Mac's slot through slot.py when it is there, so parallel sessions queue instead of thrashing the Mac.
#
# Prints a security, a rust and an android line, passed or FAILED, and exits non-zero on any failure. The logs go to
# .build/check/<phase>.log, which the next run overwrites; a failed one is also copied to .build/check/failed/ (the
# newest ten each, scripts/keep-failed-log.sh), and its failure line names the copy.
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT" || exit 2
LOGS="$ROOT/.build/check"
mkdir -p "$LOGS"
COMMIT="$(git rev-parse --short HEAD 2>/dev/null || echo unknown)"
[ -n "$(git status --porcelain 2>/dev/null)" ] && COMMIT="$COMMIT+changes"
BRANCH="$(git rev-parse --abbrev-ref HEAD 2>/dev/null || echo unknown)"

SLOT="$HOME/.agents/library/herberts-preferences/scripts/slot.py"
in_slot() {
    gb=$1; shift
    if [ -f "$SLOT" ]; then python3 "$SLOT" run mac --gb "$gb" --who "remixer check.sh $BRANCH" -- "$@"; else "$@"; fi
}
kept() { sh "$ROOT/scripts/keep-failed-log.sh" "$LOGS/$1.log" "$1" "$COMMIT" || echo "$LOGS/$1.log"; }
failed=0
report() { # NAME STATUS SUMMARY PATTERN
    if [ "$2" = 0 ]; then
        echo "$1: passed ($3) at $COMMIT"
    else
        failed=1
        echo "$1: FAILED (exit $2) at $COMMIT; see $(kept "$1")"
        grep -E "$4" "$LOGS/$1.log" | head -12 | sed 's/^/    /'
    fi
}

(PATH="$HOME/.local/bin:$PATH"; gitleaks detect --no-banner --no-color --redact 2>&1 \
    && cargo audit 2>&1) >"$LOGS/security.log" 2>&1
report security $? "gitleaks, cargo audit" 'leaks found|^(RuleID|File|Commit|Crate|ID):|^error|not found'

in_slot 4 sh -c 'cargo fmt --all --check 2>&1 && cargo test --workspace 2>&1 && cargo clippy --workspace --all-targets 2>&1' \
    >"$LOGS/rust.log" 2>&1
code=$?
passed="$(grep -E 'test result: ok' "$LOGS/rust.log" | sed -E 's/.* ([0-9]+) passed.*/\1/' | paste -sd+ - | bc 2>/dev/null)"
if [ "$code" = 0 ] && [ "${passed:-0}" -eq 0 ]; then
    code=1
    echo "rust: no test ran" >>"$LOGS/rust.log"
fi
report rust $code "${passed:-0} tests, fmt, clippy clean of errors" 'panicked|FAILED|^error|^Diff in|no test ran'

in_slot 6 sh -c '. scripts/android/env.sh && cd android && ./gradlew --console=plain \
    :app:testDebugUnitTest :app:verifyRoborazziDebug :app:assembleDebug 2>&1' >"$LOGS/android.log" 2>&1
report android $? "unit tests, Roborazzi pictures, debug APK" 'FAILED|^e: |error:|What went wrong|differ'
exit $failed
