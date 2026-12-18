#!/bin/sh
# Read the entire installer before starting a piped installation.
(
set -eu
fail() { echo "$*" >&2; exit 1; }
[ "$(id -u)" != 0 ] || fail "Run without sudo."
base=https://github.com/dunkelherzmann/remixer/releases
version=
case $# in
    0) url=$base/latest/download ;;
    2) [ "$1" = --version ] || fail "Expected --version X.Y.Z"
       version=${2#v}
       case $version in *[!0-9.]*) fail "Invalid version" ;; esac
       echo "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' || fail "Expected X.Y.Z"
       url=$base/download/v$version ;;
    *) fail "Expected --version X.Y.Z" ;;
esac
export PATH=/usr/bin:/bin:/usr/sbin:/sbin
[ "$(uname -sm)" = "Darwin arm64" ] || fail "Requires an Apple silicon Mac."
dir=/Applications
if [ -d "$HOME/Applications/Remixer.app" ] && [ ! -e "$dir/Remixer.app" ]; then
    dir=$HOME/Applications
elif [ ! -w "$dir" ] && [ ! -e "$dir/Remixer.app" ]; then
    dir=$HOME/Applications
fi
mkdir -p "$dir"
dest=$dir/Remixer.app
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
suffix='macOS-arm64[.]zip'
checksum() { shasum -a 256; }
curl -fsSL "$url/SHA256SUMS.txt" -o "$stage/sums"
name=$(awk -v suffix="$suffix" '
    { sub(/\r$/, ""); sub(/^\*/, "", $2) }
    NF == 2 && $2 ~ ("^Herbs-Remixer-[0-9]+[.][0-9]+[.][0-9]+-" suffix "$") { print $2; n++ }
    END { if (n != 1) exit 1 }
' "$stage/sums") || fail "Expected one $suffix package in SHA256SUMS.txt."
if [ -n "$version" ]; then
    case $name in Herbs-Remixer-"$version"-*) ;; *) fail "Wrong version" ;; esac
fi
expected=$(awk -v file="$name" '{ sub(/\r$/, ""); sub(/^\*/, "", $2) } $2 == file { print tolower($1) }' "$stage/sums")
echo "Downloading $name"
curl -fsSL "$url/$name" -o "$stage/$name"
actual=$(checksum < "$stage/$name")
[ "${actual%% *}" = "$expected" ] || fail "Checksum mismatch for $name."
echo "Verified $name"
ditto -x -k "$stage/$name" "$stage"
app=$stage/Remixer.app
validate() {
    [ -d "$1" ] && [ ! -L "$1" ] || fail "Invalid app at $1"
    case $(plutil -extract CFBundleIdentifier raw "$1/Contents/Info.plist") in
        com.dnklhrzmnn.herbsremixer) ;;
        # Releases up to v0.2.2 used this ID; only an installed copy may carry it.
        org.herbsremixer.app) [ "$1" = "$dest" ] || fail "Unexpected app at $1" ;;
        *) fail "Unexpected app at $1" ;;
    esac
}
validate "$app"
[ -z "$(find "$app" -type l -print -quit)" ] || fail "Unexpected link."
codesign --verify --strict "$app"
if xattr -lr "$app" | grep -q com.apple.quarantine; then
    xattr -dr com.apple.quarantine "$app"
fi
privileged() { (exec < /dev/tty; sudo "$@"); }
move() {
    if [ -w "$dir" ]; then mv "$@"; else privileged mv "$@"; fi
}
# Serialize the final check and replacement across concurrent installs.
lock=$dir/.remixer-install.lock
lock_op() {
    if [ -w "$dir" ]; then "$@" "$lock"; else privileged "$@" "$lock"; fi
}
lock_op mkdir || fail "Another installer may be running. Check $lock before retrying."
trap 'lock_op rmdir; rm -rf "$stage"' EXIT
running=no
if [ -e "$dest" ] || [ -L "$dest" ]; then
    validate "$dest"
    [ -w "$dir" ] || privileged -v
    running=$(osascript -l JavaScript - "$dest" <<'JS'
ObjC.import('AppKit')
function run(argv) {
    let pids = []
    for (const id of ['com.dnklhrzmnn.herbsremixer', 'org.herbsremixer.app']) {
        const apps = $.NSRunningApplication.runningApplicationsWithBundleIdentifier(id)
        for (let i = 0; i < apps.count; ++i) {
            const app = apps.objectAtIndex(i)
            if (ObjC.unwrap(app.bundleURL.path) !== argv[0]) continue
            pids.push(app.processIdentifier)
            app.terminate
        }
    }
    return pids.join(' ') || 'no'
}
JS
)
    if [ "$running" != no ]; then
        echo "Confirm closing Remixer to continue."
        for pid in $running; do
            count=0
            while kill -0 "$pid" 2>/dev/null; do
                [ "$count" -lt 60 ] || fail "Close Remixer and retry."
                sleep 1
                count=$((count + 1))
            done
        done
    fi
    move "$dest" "$stage/previous.app"
fi
if ! move -n "$app" "$dir/" || [ -d "$app" ]; then
    if [ -d "$stage/previous.app" ]; then
        move -n "$stage/previous.app" "$dest" || :
        if [ -d "$stage/previous.app" ]; then
            trap 'lock_op rmdir' EXIT
            fail "Previous copy saved in $stage"
        fi
    fi
    fail "Could not install Remixer."
fi
echo "Installed $dest"
if [ -d "$stage/previous.app" ]; then
    # Stay in the private staging directory even if its parent is renamed.
    (cd "$stage" && { rm -rf previous.app 2>/dev/null || privileged /bin/rm -rf previous.app; })
fi
if [ "$running" != no ]; then
    echo "Reopening Remixer"
    open "$dest"
fi
)
