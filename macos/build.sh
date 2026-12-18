#!/bin/sh
# Build and ad-hoc sign a local bundle. This does not install or notarize it.
set -eu
cd "$(dirname "$0")/.."
. scripts/acoustid-key.sh
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=/builder"
cargo build --locked --release -p herbs-remixer
out=${CARGO_TARGET_DIR:-target}/release
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
app=$stage/Remixer.app
contents=$app/Contents
icons=$stage/Remixer.iconset
mkdir -p "$contents/MacOS" "$contents/Resources" "$icons"
install -m755 "$out/herbs-remixer" "$contents/MacOS/herbs-remixer"
for size in 16 32 128 256 512; do
    for scale in 1 2; do
        px=$((size * scale))
        suffix=''
        if [ "$scale" = 2 ]; then suffix=@2x; fi
        src=icon/preview/icon-1024.png
        if [ "$px" -le 32 ]; then src=icon/preview/icon-$px.png; fi
        sips -z "$px" "$px" "$src" --out "$icons/icon_${size}x$size$suffix.png" >/dev/null
    done
done
iconutil -c icns "$icons" -o "$contents/Resources/Remixer.icns"
version=$(sh scripts/version.sh)
cat > "$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>herbs-remixer</string>
<key>CFBundleIconFile</key><string>Remixer.icns</string>
<key>CFBundleIdentifier</key><string>com.dnklhrzmnn.herbsremixer</string>
<key>CFBundleName</key><string>Herb's Remixer</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
ditto "$app" "$out/Remixer.app"
codesign --verify --strict "$out/Remixer.app"
