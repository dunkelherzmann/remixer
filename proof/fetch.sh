#!/bin/sh
# Fetches what the proof needs and doesn't commit: cy745/fpcalc at a pinned commit (with its Chromaprint and FFmpeg
# submodules) and the test audio, Nine Inch Nails' "The Slip" (CC BY-NC-SA 3.0 US, the band's own free release, from
# archive.org item nine_inch_nails_the_slip) and two tracks of Brad Sucks' "Out Of It" (CC BY-SA 3.0, item
# Out_Of_It-3406). Files are renamed test-*.mp3.
set -eu
cd "$(dirname "$0")"
mkdir -p .cache
if [ ! -d .cache/fpcalc ]; then
    git clone -q https://github.com/cy745/fpcalc.git .cache/fpcalc
    git -C .cache/fpcalc checkout -q 75daa4514f20c0d003a809a7a217da1219caa6bc
    git -C .cache/fpcalc submodule update -q --init --recursive
fi
get() { # item file dest
    [ -s "$3" ] || curl -sfL -A 'HerbsRemixerProof/0.1' -o "$3" "https://archive.org/download/$1/$2"
}
mkdir -p .cache/audio/slip .cache/audio/bradsucks
for f in 01_999999 02_1000000 03_letting_you 04_discipline 05_echoplex 06_head_down 07_lights_in_the_sky \
    08_corona_radiata 09_the_four_of_us_are_dying 10_demon_seed; do
    get nine_inch_nails_the_slip "$f.mp3" ".cache/audio/slip/test-slip-$f.mp3"
done
for f in Brad_Sucks_-_04_-_Bad_Sign Brad_Sucks_-_07_-_Total_Breakdown; do
    get Out_Of_It-3406 "$f.mp3" ".cache/audio/bradsucks/test-bradsucks-$f.mp3"
done
echo "fetch: ok"
