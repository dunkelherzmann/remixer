#!/bin/sh
# Makes the device's test inputs from the fetched test audio, in .cache/in (pushed by run-device.sh):
#   whole/    the twelve MP3s as downloaded (one per track: the "already split" case)
#   window/   a 30 s and a 60 s window of each track starting at 25 %, 50 % and 75 % of it (moved back to fit), FLAC
#   album/    The Slip's ten tracks joined into one MP3 (320 kb/s), the "album as one long file" case
#   split/    that album cut where ffmpeg's silencedetect finds silence (-45 dB, 1 s), FLAC
#   shifted/  each Slip track cut from the album 2 s late and 2 s early (a split that misses), FLAC
# Cut points of window/ and split/ are listed in .cache/in/*.tsv for lookup.py.
set -eu
cd "$(dirname "$0")"
A=.cache/audio IN=.cache/in
rm -rf "$IN"; mkdir -p "$IN/whole" "$IN/window" "$IN/album" "$IN/split" "$IN/shifted"
dur() { ffprobe -v error -show_entries format=duration -of csv=p=0 "$1"; }
cp "$A"/slip/*.mp3 "$A"/bradsucks/*.mp3 "$IN/whole/"

: > "$IN/window.tsv"
for f in "$IN"/whole/*.mp3; do
    b=$(basename "$f" .mp3) d=$(dur "$f")
    for len in 30 60; do for pct in 25 50 75; do
        s=$(python3 -c "d=$d;l=$len;print(round(max(0,min(d*$pct/100,d-l)),2))")
        o="$IN/window/$b-w${len}-at${pct}.flac"
        ffmpeg -nostdin -v error -y -ss "$s" -t "$len" -i "$f" -c:a flac "$o"
        printf '%s\t%s\t%s\t%s\n' "window/$(basename "$o")" "$b" "$s" "$len" >> "$IN/window.tsv"
    done; done
done

# The album: decoded and joined, then one MP3, as a ripped album would come.
ls "$A"/slip/*.mp3 | sed "s|^|file '$PWD/|; s|$|'|" > "$IN/album/list.txt"
ffmpeg -nostdin -v error -y -f concat -safe 0 -i "$IN/album/list.txt" -c:a libmp3lame -b:a 320k "$IN/album/test-slip-album.mp3"
rm "$IN/album/list.txt"
: > "$IN/album/bounds.tsv"; t=0
for f in "$A"/slip/*.mp3; do d=$(dur "$f"); printf '%s\t%s\t%s\n' "$(basename "$f" .mp3)" "$t" "$d" >> "$IN/album/bounds.tsv"; t=$(python3 -c "print($t+$d)"); done
mv "$IN/album/bounds.tsv" "$IN/bounds.tsv"

# Silence split.
ffmpeg -nostdin -v info -i "$IN/album/test-slip-album.mp3" -af silencedetect=noise=-45dB:d=1 -f null - 2>&1 |
    python3 -c '
import re,sys
ends=[]; starts=[]
for l in sys.stdin:
    m=re.search(r"silence_start: ([\d.]+)",l)
    if m: starts.append(float(m.group(1)))
    m=re.search(r"silence_end: ([\d.]+)",l)
    if m: ends.append(float(m.group(1)))
cuts=[(s+e)/2 for s,e in zip(starts,ends)]
print("\n".join(f"{c:.2f}" for c in cuts))' > "$IN/silences.txt"
total=$(dur "$IN/album/test-slip-album.mp3")
: > "$IN/split.tsv"; prev=0; n=1
for c in $(cat "$IN/silences.txt") "$total"; do
    len=$(python3 -c "print(round($c-$prev,2))")
    if python3 -c "import sys; sys.exit(0 if $len >= 20 else 1)"; then
        o=$(printf 'split/test-slip-split-%02d.flac' "$n")
        ffmpeg -nostdin -v error -y -ss "$prev" -t "$len" -i "$IN/album/test-slip-album.mp3" -c:a flac "$IN/$o"
        printf '%s\t%s\t%s\n' "$o" "$prev" "$len" >> "$IN/split.tsv"; n=$((n+1))
    fi
    prev=$c
done

# Splits that miss by 2 s either way.
: > "$IN/shifted.tsv"
while IFS="$(printf '\t')" read -r b s d; do
    for sh in -2 2; do
        o="shifted/$b-shift${sh}.flac"
        ss=$(python3 -c "print(max(0,$s+($sh)))")
        ffmpeg -nostdin -v error -y -ss "$ss" -t "$d" -i "$IN/album/test-slip-album.mp3" -c:a flac "$IN/$o"
        printf '%s\t%s\t%s\t%s\n' "$o" "$b" "$ss" "$d" >> "$IN/shifted.tsv"
    done
done < "$IN/bounds.tsv"
echo "inputs: $(find "$IN" -type f \( -name '*.mp3' -o -name '*.flac' \) | wc -l | tr -d ' ') files; silences: $(wc -l < "$IN/silences.txt" | tr -d ' ')"
