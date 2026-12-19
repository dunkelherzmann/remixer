#!/bin/sh
# Checks the current branch before merging: security and the scripts' own tests on the Mac, then the Rust core and the
# Android app (scripts/check-here.sh) on the Linux worker, so the Mac's slot stays free for the work only the Mac can
# do. Herb's Remixer is an Android app: Linux builds the same APK and draws the same Roborazzi pictures.
#
#   scripts/check.sh    (the current branch, committed: Linux checks the commit, sent over the local network)
#
# - Security (Mac): `gitleaks detect` scans the git history for secrets (a false positive goes in .gitleaksignore, with
#   a comment) and `cargo audit` checks Cargo.lock against the RustSec advisories.
# - Scripts (Mac): `python3 -m unittest discover -s scripts/tests`, this script's own tests, and
#   `node --test scripts/mutants-test.mjs`, scripts/mutants.sh's.
# - Rust and Android (Linux, through Master Control's mc-exec, in slot.py's `linux` slot): scripts/check-here.sh in a
#   throwaway worktree of this commit (/tmp/hrx-check-BRANCH) of the Linux clone (~/Projects/herbs-remixer), so that
#   clone stays on main. The Mac sends the commit there over the local network (scripts/send-commit.sh, which makes the
#   clone when it's missing); nothing goes through GitHub. scripts/check-worker.sh removes the
#   folder and the commit's ref when the run ends and stops the run there when this one is stopped. Cargo builds into
#   ~/.cache/hrx-check-target, kept between runs; the full logs stay in ~/.cache/hrx-check-logs/hrx-check-BRANCH/ there
#   until the branch's next run. Linux has no AcoustID key file, so its APK is built with lookups off; the check needs
#   none.
# - Linux marked down (`slot.py down linux`, from the agent queue's crew-slots.json: when a machine
#   stops answering, reroute and don't hold work for it): scripts/check-here.sh runs here in the Mac's slot instead,
#   on the checkout as it is. A Linux that isn't marked down but doesn't answer fails the check: no fallback.
#
# Prints a security, a scripts, a rust and an android line, passed or FAILED, and exits non-zero on any failure (2 when
# the branch has uncommitted changes). This run's logs go to .build/check/, which the next run overwrites; a failed one is also
# copied to .build/check/failed/ (the newest ten each, scripts/keep-failed-log.sh), and its failure line names the copy.
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT" || exit 2
LOGS="$ROOT/.build/check"
mkdir -p "$LOGS"
LINUX_MACHINE="${HRX_LINUX_HOST:-linux}"
BRANCH="$(git rev-parse --abbrev-ref HEAD 2>/dev/null || echo unknown)"
COMMIT="$(git rev-parse --short HEAD 2>/dev/null || echo unknown)"
[ -n "$(git status --porcelain 2>/dev/null)" ] && COMMIT="$COMMIT+changes"

SLOT="$HOME/.agents/library/owner-preferences/scripts/slot.py"
in_slot() {
    res=$1 gb=$2; shift 2
    if [ -f "$SLOT" ]; then python3 "$SLOT" run "$res" --gb "$gb" --who "remixer check.sh $BRANCH" -- "$@"; else "$@"; fi
}
is_down() { [ -f "$SLOT" ] && python3 "$SLOT" down "$1"; }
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

# Linux checks a commit, so everything here must be in it, before any slot is taken. The branch's name goes
# into the worker's command in single quotes, so only names that need no quoting are taken.
LINUX=1
is_down "$LINUX_MACHINE" && LINUX=0
if [ "$LINUX" = 1 ]; then
    case "$BRANCH" in
    *[!A-Za-z0-9/._-]*)
        echo "check.sh: can't check $BRANCH on Linux: a branch name there takes only letters, digits and / . _ -" >&2
        exit 2 ;;
    esac
    if [ -n "$(git status --porcelain 2>/dev/null)" ]; then
        echo "check.sh: commit $BRANCH first; Linux checks the commit" >&2
        exit 2
    fi
fi

(PATH="$HOME/.local/bin:$PATH"; gitleaks detect --no-banner --no-color --redact 2>&1 \
    && cargo audit 2>&1) >"$LOGS/security.log" 2>&1
report security $? "gitleaks, cargo audit" 'leaks found|^(RuleID|File|Commit|Crate|ID):|^error|not found'

(python3 -m unittest discover -s scripts/tests 2>&1 && node --test --test-reporter=tap scripts/mutants-test.mjs 2>&1) >"$LOGS/scripts.log" 2>&1
report scripts $? "scripts/tests, mutants-test.mjs" '^(FAIL|ERROR):|Error|Ran |^not ok|^# fail '

if [ "$LINUX" = 1 ]; then
    MACHINE=linux
    # The branch's own folder: sessions check their branches at the same time.
    DIR="hrx-check-$(printf '%s' "$BRANCH" | tr -c 'A-Za-z0-9' '-')"
    # This commit, by its full id: the branch may move on while the run waits for the slot.
    SHA="$(git rev-parse HEAD)"
    # What holds it in the Linux clone while the run goes on; the pid keeps two runs of one commit apart.
    RUN_REF="refs/checks/run/$SHA-$$"
    # Folders a killed run left behind go once they are a day old (any branch's; a day leaves runs going now alone).
    RUN="cd ~/Projects/herbs-remixer \
&& (find /tmp -maxdepth 1 -name 'hrx-check-*' -mmin +1440 -exec rm -rf {} + || true) && rm -rf /tmp/$DIR \
&& git worktree prune && git worktree add -q --detach /tmp/$DIR $SHA \
&& cd /tmp/$DIR && HRX_CHECK_LOGS=\$HOME/.cache/hrx-check-logs/$DIR CARGO_TARGET_DIR=\$HOME/.cache/hrx-check-target sh scripts/check-here.sh"
    CLEAN="cd ~/Projects/herbs-remixer && { git worktree remove --force /tmp/$DIR; gone=\$?; git update-ref -d $RUN_REF && exit \$gone; }"
    ALONE=""
    [ -f "$SLOT" ] && ALONE=--alone
    in_slot linux 0 sh "$ROOT/scripts/check-worker.sh" "$LINUX_MACHINE" "$RUN" "$CLEAN" $ALONE \
        --send "$SHA" "$RUN_REF" >"$LOGS/linux.log" 2>&1
    code=$?
else
    MACHINE=mac
    echo "linux: down, so the checks run on the Mac"
    in_slot mac 6 sh "$ROOT/scripts/check-here.sh" >"$LOGS/mac.log" 2>&1
    code=$?
fi

# A log cut while another writer still held it further on comes back with a hole of NUL bytes before its next line;
# grep would take it for a binary file and miss the phase lines.
tr -d '\000' <"$LOGS/$MACHINE.log" >"$LOGS/$MACHINE.log.txt" && mv "$LOGS/$MACHINE.log.txt" "$LOGS/$MACHINE.log"
# The phase lines check-here.sh printed, with the failing lines under them.
grep -E '^(rust|android): |^    ' "$LOGS/$MACHINE.log"
missing=""
for phase in rust android; do
    grep -qE "^$phase: (passed|FAILED)" "$LOGS/$MACHINE.log" || missing="$missing $phase"
done
if [ "$code" != 0 ] || [ -n "$missing" ]; then
    failed=1
    if [ "$code" = 0 ]; then why="no${missing} line"; else why="exit $code"; fi
    echo "$MACHINE: FAILED ($why) at $COMMIT; see $(kept "$MACHINE")"
    # A run that never got to its phases (Master Control unreachable, the commit couldn't be sent) says why here.
    [ -n "$missing" ] && grep -vE '^(rust|android): |^    ' "$LOGS/$MACHINE.log" | tail -8 | sed 's/^/    /'
fi
exit $failed
