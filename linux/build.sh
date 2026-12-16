#!/bin/sh
# Local bundle. Requires matching org.freedesktop.Sdk and Platform branches.
set -eu
unset ACOUSTID_CLIENT_KEY
cd "$(dirname "$0")/.."
id=org.herbsremixer.app
branch=${HRX_RUNTIME:-25.08}
target=${CARGO_TARGET_DIR:-target}
case "$target" in /*) ;; *) target=$PWD/$target ;; esac
mkdir -p "$target"
# Build against the runtime's libc. A newer host can link missing symbols.
toolchain=$(rustc --print sysroot)
registry=${CARGO_HOME:-$HOME/.cargo}/registry
mkdir -p "$target/sdk-cargo"
cargo fetch --locked --target "$(rustc -vV | sed -n 's/^host: //p')"
flatpak run --command=sh --filesystem="$PWD" --filesystem="$target" \
    --filesystem="$toolchain:ro" --filesystem="$registry:ro" \
    --unset-env=ACOUSTID_CLIENT_KEY \
    --env="CARGO_ENCODED_RUSTFLAGS=--remap-path-prefix=$HOME=/builder$(printf '\037')--remap-path-prefix=$PWD=/source" \
    --env=CARGO_HOME="$target/sdk-cargo" --env=CARGO_TARGET_DIR="$target/sdk" \
    --env=HRX_TOOLCHAIN="$toolchain" --env=HRX_REGISTRY="$registry" \
    "org.freedesktop.Sdk//$branch" -ec '
    export PATH="$HRX_TOOLCHAIN/bin:$PATH"
    if [ ! -e "$CARGO_HOME/registry" ]; then ln -s "$HRX_REGISTRY" "$CARGO_HOME/registry"; fi
    cargo build --offline --locked --release -p herbs-remixer'
mkdir -p "$target/release"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
flatpak build-init "$stage/app" "$id" org.freedesktop.Sdk org.freedesktop.Platform "$branch"
files=$stage/app/files
install -Dm755 "$target/sdk/release/herbs-remixer" "$files/bin/herbs-remixer"
install -Dm644 icon/icon.svg "$files/share/icons/hicolor/scalable/apps/$id.svg"
install -Dm644 linux/"$id.desktop" "$files/share/applications/$id.desktop"

# Catch a host toolchain that linked against newer libraries than the runtime ships.
flatpak build --runtime "$stage/app" ldd /app/bin/herbs-remixer >"$stage/libs" 2>&1 || {
    cat "$stage/libs" >&2
    exit 1
}
if grep 'not found' "$stage/libs" >&2; then
    echo "Build against a compatible runtime before bundling." >&2
    exit 1
fi

# Native file pickers grant access to selected inputs through the document portal.
flatpak build-finish --command=herbs-remixer --socket=wayland --socket=fallback-x11 \
    --share=ipc --device=dri --share=network --socket=pulseaudio \
    --filesystem=xdg-music:create '--filesystem=~/Music:create' "$stage/app"
flatpak build-export "$stage/repo" "$stage/app" stable
flatpak build-bundle "$stage/repo" "$stage/Remixer.flatpak" "$id" stable
mv "$stage/Remixer.flatpak" "$target/release/Remixer.flatpak"
