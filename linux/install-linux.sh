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
[ "$(uname -sm)" = "Linux x86_64" ] || fail "Requires x86-64 Linux."
command -v flatpak >/dev/null || fail "Install Flatpak and Freedesktop Platform 25.08 first."
id=com.dnklhrzmnn.herbsremixer
# Releases up to v0.2.2 used this ID.
old=org.herbsremixer.app
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
suffix='Linux-x86_64[.]flatpak'
checksum() { sha256sum; }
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
flatpak ps --columns=application,child-pid > "$stage/apps"
pids=$(awk -v app="$id" -v old="$old" '($1 == app || $1 == old) && $2 ~ /^[1-9][0-9]*$/ {print $2}' "$stage/apps")
for pid in $pids; do
    echo "Please close Remixer and confirm quitting. Waiting up to a minute."
    # Wayland may hide the window. Never bypass Remixer's busy check.
    if command -v wmctrl >/dev/null && wmctrl -lp > "$stage/windows" 2>/dev/null; then
        window=$(awk -v pid="$pid" '$3 == pid {print $1; exit}' "$stage/windows")
        if [ -n "$window" ]; then wmctrl -ic "$window" || :; fi
    fi
    count=0
    while kill -0 "$pid" 2>/dev/null; do
        [ "$count" -lt 60 ] || fail "Close Remixer and try again."
        sleep 1
        count=$((count + 1))
    done
done
flatpak install --user --noninteractive --or-update --bundle "$stage/$name"
echo "Installed $id for this user."
from=$HOME/.var/app/$old/data/herbs-remixer
to=$HOME/.var/app/$id/data/herbs-remixer
if [ -d "$from" ] && [ ! -e "$to" ]; then
    mkdir -p "${to%/*}"
    mv "$from" "$to"
    echo "Moved your queue and settings to $id."
elif [ -d "$from" ]; then
    echo "Kept $to; the old data stays in $from."
fi
if flatpak info --user "$old" >/dev/null 2>&1; then
    if flatpak uninstall --user --noninteractive "$old"; then
        echo "Removed the old $old install."
    else
        echo "Could not remove the old $old install; remove it with: flatpak uninstall --user $old" >&2
    fi
fi
if [ -n "$pids" ]; then
    echo "Reopening Remixer"
    nohup flatpak run --user "$id" </dev/null >/dev/null 2>&1 &
fi
)
