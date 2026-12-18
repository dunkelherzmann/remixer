# Sourced by macos/build.sh and linux/build.sh: exports ACOUSTID_CLIENT_KEY, the app's AcoustID application key, for
# option_env! in desktop/src/main.rs. Every build carries it, releases too (AcoustID app keys ship inside apps).
# A key already in the environment wins (a CI secret); otherwise it comes from the key file outside the repo:
# HRX_ACOUSTID_ENV, or ~/Library/Application Support/herbs-remixer/acoustid.env on macOS and
# ${XDG_CONFIG_HOME:-~/.config}/herbs-remixer/acoustid.env on Linux, holding ACOUSTID_CLIENT_KEY=...
# Without a key the build stops, unless HRX_KEYLESS=1 asks for one with lookups off. Never prints the key.
hrx_key_file() {
    if [ -n "${HRX_ACOUSTID_ENV:-}" ]; then echo "$HRX_ACOUSTID_ENV"
    elif [ "$(uname -s)" = Darwin ]; then echo "$HOME/Library/Application Support/herbs-remixer/acoustid.env"
    else echo "${XDG_CONFIG_HOME:-$HOME/.config}/herbs-remixer/acoustid.env"
    fi
}
if [ -z "${ACOUSTID_CLIENT_KEY:-}" ] && [ "${HRX_KEYLESS:-}" != 1 ]; then
    hrx_file=$(hrx_key_file)
    if [ -f "$hrx_file" ]; then
        ACOUSTID_CLIENT_KEY=$(sed -n 's/^ACOUSTID_CLIENT_KEY=//p' "$hrx_file" | head -n 1 | tr -d '\r' |
            sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//' -e 's/^"\(.*\)"$/\1/' -e "s/^'\(.*\)'\$/\1/")
    fi
    if [ -z "${ACOUSTID_CLIENT_KEY:-}" ]; then
        echo "No AcoustID application key in $hrx_file. Add ACOUSTID_CLIENT_KEY=... there, or set HRX_KEYLESS=1 for a build with lookups off." >&2
        exit 1
    fi
    unset hrx_file
fi
if [ "${HRX_KEYLESS:-}" = 1 ]; then
    unset ACOUSTID_CLIENT_KEY
    echo "AcoustID application key: left out (HRX_KEYLESS=1)" >&2
else
    export ACOUSTID_CLIENT_KEY
    echo "AcoustID application key: built in" >&2
fi
