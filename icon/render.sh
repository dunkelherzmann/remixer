#!/bin/sh
# Draws the icon SVGs (draw.py) and renders the previews in icon/preview/ with headless Microsoft Edge, as
# design/render.sh does (ImageMagick has no SVG delegate here). From anywhere: sh icon/render.sh
cd "$(dirname "$0")" || exit 1
E="/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge"
T=$(mktemp -d)
mkdir -p preview
PYTHONDONTWRITEBYTECODE=1 python3 draw.py || exit 1
PYTHONDONTWRITEBYTECODE=1 python3 preview.py "$T" || exit 1

# shot PAGE OUT WIDTH HEIGHT SCALE [transparent]: the first picture painted the same twice (Edge now and then leaves
# part unpainted), cropped to WIDTH x HEIGHT at SCALE.
shot() {
    bg=; [ -n "$6" ] && bg=--default-background-color=00000000
    last=
    for try in 1 2 3 4 5; do
        "$E" --headless --disable-gpu --user-data-dir="$T/profile" --hide-scrollbars --virtual-time-budget=3000 --force-device-scale-factor="$5" $bg \
            --allow-file-access-from-files --window-size="$(( $3 < 500 ? 500 : $3 )),$(( $4 < 500 ? 500 : $4 ))" \
            --screenshot="$T/shot.png" "file://$T/$1" >/dev/null 2>&1
        sum=$(magick "$T/shot.png" rgba:- | cksum)
        [ "$sum" = "$last" ] && break
        last=$sum
    done
    magick "$T/shot.png" -crop "$(( $3 * $5 ))x$(( $4 * $5 ))+0+0" +repage "$2"
}

for s in 1024 192 48 32 16; do shot "_icon-$s.html" "preview/icon-$s.png" $s $s 1 transparent; done
shot _launcher-light.html preview/launcher-light.png 816 370 2
shot _launcher-dark.html preview/launcher-dark.png 816 370 2
shot _masks.html preview/masks.png 1020 240 2
rm -rf "$T"
echo "Previews written to icon/preview/."
