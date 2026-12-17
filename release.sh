#!/bin/sh
# Stage the four packages from a release build in a new directory.
# Only --attach sends files to an existing draft, on a requested release.
set -eu
unset CDPATH
version=${1:?Usage: release.sh X.Y.Z package-directory new-directory [--attach]}
case $version in *[!0-9.]*) exit 2 ;; esac
echo "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$'
[ "$#" = 3 ] || { [ "$#" = 4 ] && [ "$4" = --attach ]; } || exit 2
case $3 in /*) out=$3 ;; *) out=$PWD/$3 ;; esac
root=$(dirname "$0")
stem=Herbs-Remixer-$version
win=$stem-Windows-x64
mkdir "$out"
cp "$2/$stem-Android.apk" "$2/$stem-Linux-x86_64.flatpak" "$2/$stem-macOS-arm64.zip" "$2/$win.zip" \
    "$root/windows/install-windows.ps1" "$root/macos/install-macos.sh" "$root/linux/install-linux.sh" "$out/"
cd "$out"
# The Windows installer verifies the extracted executable too.
# The second argument names a member inside the zip.
# shellcheck disable=SC2094
unzip -p "$win.zip" "$win.exe" > "$win.exe"
test -s "$win.exe"
shasum -a 256 Herbs-Remixer-* install-* > SHA256SUMS.txt
rm "$win.exe"
echo "Staged v$version in $PWD"
if [ "${4-}" = --attach ]; then
    repo=dunkelherzmann/remixer
    [ "$(gh release view "v$version" --repo "$repo" --json isDraft --jq .isDraft)" = true ]
    gh release upload "v$version" --repo "$repo" Herbs-Remixer-* install-* SHA256SUMS.txt
fi
