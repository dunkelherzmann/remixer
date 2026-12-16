#!/bin/sh
# Run as your regular user after downloading the Mac zip and SHA256SUMS.txt
# from the same official release. Review this script first. It removes only
# this app's quarantine attribute. It does not change Gatekeeper settings.
set -eu
export PATH=/usr/bin:/bin:/usr/sbin:/sbin
fail() { echo "$*" >&2; exit 1; }
[ "$(id -u)" != 0 ] || fail "Run without sudo."
[ "$(uname -m)" = arm64 ] || fail "Use an Apple silicon Mac."
cd "$(dirname "$0")"
set -- Herbs-Remixer-*-macOS-arm64.zip
[ "$#" = 1 ] && [ -f "$1" ] || fail "Put one Remixer Mac zip beside this script."
[ -f SHA256SUMS.txt ] || fail "Download SHA256SUMS.txt from the same release."
expected=$(awk -v file="$1" '$2 == file && NF == 2 {print $1}' SHA256SUMS.txt)
[ -n "$expected" ] || fail "The checksum list does not include that zip."
dest=$HOME/Applications/Remixer.app
mkdir -p "$HOME/Applications"
[ ! -e "$dest" ] && [ ! -L "$dest" ] || fail "Move the existing Remixer.app aside first."
stage=$(mktemp -d "$HOME/Applications/.remixer.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
cp "$1" "$stage/app.zip"
actual=$(shasum -a 256 "$stage/app.zip" | cut -d ' ' -f1)
[ "$actual" = "$expected" ] || fail "Checksum mismatch. Download the files again."
ditto -x -k "$stage/app.zip" "$stage"
app=$stage/Remixer.app
[ -d "$app" ] && [ ! -L "$app" ] || fail "Missing application."
[ -z "$(find "$app" -type l -print -quit)" ] || fail "Unexpected link in the application."
codesign --verify --strict "$app"
[ "$(plutil -extract CFBundleIdentifier raw "$app/Contents/Info.plist")" = org.herbsremixer.app ] || fail "Unexpected application."
if xattr -p com.apple.quarantine "$app" >/dev/null 2>&1; then
    xattr -dr com.apple.quarantine "$app"
fi
mv -n "$app" "$HOME/Applications/"
[ ! -d "$app" ] || fail "The destination already exists."
echo "Open $dest to start Remixer."
