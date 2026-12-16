#!/bin/sh
# Runs scripts/check.sh's check on a worker machine through Master Control (mc-exec), then removes the run's check
# folder there, passed or failed, and exits with the check's status. scripts/check.sh runs it inside the machine's
# slot, so the folder is gone before the next run of the same branch makes it again. Taken from Herb's Download
# Manager, where each of these cases happened.
#
# A run on the machine goes on when its mc-exec is killed. Stopped with TERM, INT or HUP, this stops its run on the
# machine before it ends (and frees the slot), looking a second time when the run's job isn't listed yet. A run killed
# outright can't, so with --alone (this run holds the machine's slot) it first stops every check run of this project
# left there, and runs nothing when it can't.
#
# With --send SHA REF it first sends the commit under test to the machine's clone as REF (scripts/send-commit.sh, over
# the local network), and runs nothing when it can't. CLEAN_COMMAND deletes REF there.
#   scripts/check-worker.sh MACHINE RUN_COMMAND CLEAN_COMMAND [--alone] [--send SHA REF]
set -u
machine=$1 run=$2 clean=$3
shift 3
alone="" send_sha="" send_ref=""
while [ $# -gt 0 ]; do
    case "$1" in
    --alone) alone=--alone ;;
    --send) send_sha=$2 send_ref=$3; shift 2 ;;
    *) echo "check-worker: unknown option $1" >&2; exit 2 ;;
    esac
    shift
done
jobs="$(dirname "$0")/stop-check-jobs.py"
status=0
pid="" sent=""

cleanup() {
    mc-exec "$machine" "$clean" || echo "check-worker: the check folder wasn't removed on $machine (a run a day from now sweeps it)"
}
# A TERM just after mc-exec started can come before Master Control lists the run's job: the first look finds nothing,
# and the mctl call still on its way then starts the run (HDM #149's Reviewer, 2026-12-06). So when nothing was stopped,
# look a second time after a moment (HRX_STOP_RECHECK seconds).
stop_run() {
    said=$(python3 "$jobs" "$machine" --command "$run") || { [ -n "$said" ] && echo "$said"; echo "check-worker: the run may still be going on $machine"; return; }
    if [ -n "$said" ]; then echo "$said"; return; fi
    sleep "${HRX_STOP_RECHECK:-3}"
    python3 "$jobs" "$machine" --command "$run" || echo "check-worker: the run may still be going on $machine"
}
stopped() {
    trap '' TERM INT HUP
    if [ -n "$pid" ]; then
        # Ours first, so that nothing more is written to the check's log.
        kill "$pid" 2>/dev/null
        wait "$pid" 2>/dev/null
        stop_run
    fi
    if [ -n "$pid" ] || [ -n "$sent" ]; then cleanup; fi
    exit 143
}
trap stopped TERM INT HUP

if [ "$alone" = --alone ]; then
    python3 "$jobs" "$machine" --all || { echo "check-worker: not building beside a check that may still be running on $machine"; exit 1; }
fi
if [ -n "$send_sha" ]; then
    # From here a stop runs the clean step, which deletes the ref the send may have made.
    sent=1
    sh "$(dirname "$0")/send-commit.sh" "$machine" "$send_sha" "$send_ref" \
        || { echo "check-worker: the commit under test couldn't be sent to $machine"; exit 1; }
fi
# In the background: sh runs a trap only once a foreground command has ended.
mc-exec "$machine" "$run" &
pid=$!
wait "$pid" || status=$?
cleanup
exit "$status"
