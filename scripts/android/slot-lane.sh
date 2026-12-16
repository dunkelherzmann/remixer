#!/bin/sh
# Runs a test script on a device, through slot.py (RX1, from Herb's Download Manager's phone lane): dunkelherzmann's Pixel on
# the Mac's USB first, the Mac's emulator hdm-test when the phone is busy, unplugged or hot (slot.py's android-any) or
# locked (the script exits 3; this runs it again on the emulator). HRX_DEVICE=emulator or phone asks for one lane.
#   slot-lane.sh lane                      the slot.py resource to wait in
#   slot-lane.sh wrap WHO SCRIPT ARGS...   runs `sh SCRIPT ARGS...` holding that resource (what the test scripts call)
#   slot-lane.sh run COMMAND...            (what slot.py runs) COMMAND, then stops an emulator the run fell back to
# A run that fell back to the emulator stops it afterwards when no other run waits for it: it holds about 6 GB.
# Without slot.py (another machine) SCRIPT runs at once, on the emulator.
here="$(cd "$(dirname "$0")" && pwd)"
SLOT="${SLOT_PY:-$HOME/.agents/library/owner-preferences/scripts/slot.py}"
lane() {
    case "${HRX_DEVICE:-}" in
        emulator) echo emulator ;;
        '') if [ "$(uname -s)" = Darwin ]; then echo android-any; else echo emulator; fi ;;
        *) echo phone ;;
    esac
}
case "${1:-}" in
lane) lane ;;
wrap)
    who=$2 script=$3
    shift 3
    if [ ! -f "$SLOT" ]; then SLOT_HELD=1 exec sh "$script" "$@"; fi
    who="$who $(git -C "$here" branch --show-current 2>/dev/null)"
    res=$(lane)
    SLOT_HELD=1 python3 "$SLOT" run "$res" --gb 6 --who "$who" -- sh "$here/slot-lane.sh" run sh "$script" "$@"
    status=$?
    if [ "$status" = 3 ] && [ "$res" = android-any ]; then
        echo "slot-lane: the phone was locked or unavailable: the run goes to the emulator" >&2
        SLOT_HELD=1 HRX_FELL_BACK=1 python3 "$SLOT" run emulator --gb 6 --who "$who" -- sh "$here/slot-lane.sh" run sh "$script" "$@"
        status=$?
    fi
    exit "$status" ;;
run)
    shift
    "$@"
    status=$?
    if [ "${SLOT_LANE:-}" = emulator ] && { [ -z "${HRX_DEVICE:-}" ] || [ -n "${HRX_FELL_BACK:-}" ]; } && [ "$(uname -s)" = Darwin ]; then
        waiting=$(python3 "$SLOT" status --json 2>/dev/null | python3 -c 'import json,sys; print(len(json.load(sys.stdin)["slots"].get("emulator", {}).get("waiting", [])))' 2>/dev/null)
        if [ "$waiting" = 0 ]; then
            echo "slot-lane: the run fell back to the Mac's emulator and no run waits for it: stopping it" >&2
            sh "$here/emulator.sh" stop || true
        fi
    fi
    exit "$status" ;;
*) echo "usage: slot-lane.sh lane | wrap WHO SCRIPT ARGS... | run COMMAND..." >&2; exit 2 ;;
esac
