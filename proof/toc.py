#!/usr/bin/env python3
"""Does MusicBrainz's fuzzy TOC lookup (discid "-", media-format=all) find a release from a list of track durations?

Cases: The Slip with the durations of the archive.org files themselves (what the app would measure after a good split),
and four other albums with the track lengths MusicBrainz holds for one of their releases, each list sent exact and
with every duration moved by a random error of up to 1, 2, 3 and 5 s, plus the list with one track left out.
A case passes when a release of the right release group comes back; the table also shows how many releases came back.
At most one request a second, with a User-Agent naming the proof. Answers are cached in .cache/mb.
"""
import hashlib, json, os, random, sys, time, urllib.parse, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
CACHE = os.path.join(HERE, ".cache", "mb")
UA = "HerbsRemixerProof/0.1 ( local test of a non-commercial app )"
_last = [0.0]


def mb(path, **q):
    os.makedirs(CACHE, exist_ok=True)
    url = f"https://musicbrainz.org/ws/2/{path}?" + urllib.parse.urlencode({**q, "fmt": "json"})
    f = os.path.join(CACHE, hashlib.sha1(url.encode()).hexdigest() + ".json")
    if os.path.exists(f):
        return json.load(open(f))
    for attempt in range(5):
        wait = 1.1 - (time.time() - _last[0])
        if wait > 0:
            time.sleep(wait)
        _last[0] = time.time()
        try:
            ans = json.load(urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": UA}), timeout=30))
            break
        except urllib.error.HTTPError as e:
            if e.code == 503:
                time.sleep(2 ** attempt)
                continue
            ans = {"error": e.code}
            break
    json.dump(ans, open(f, "w"))
    return ans


def toc(durations):
    offs, o = [], 150
    for d in durations:
        offs.append(o)
        o += round(d * 75)
    return " ".join(str(x) for x in [1, len(durations), o] + offs)


def lookup(durations):
    ans = mb("discid/-", toc=toc(durations), **{"media-format": "all", "inc": "release-groups"})
    return ans.get("releases", [])


# Albums (name, release group MBID or None for the first official release found) whose MusicBrainz track lengths are sent
OTHERS = [
    ("Radiohead - OK Computer", None),
    ("Daft Punk - Discovery", None),
    ("Brad Sucks - Out of It", None),
    ("Nine Inch Nails - Ghosts I-IV", None),
]


def release_lengths(rg_query):
    """Track lengths (s) of the first official release with all lengths known, found by a release search."""
    name, rgid = rg_query
    artist, title = name.split(" - ", 1)
    res = mb("release", query=f'release:"{title}" AND artist:"{artist}" AND status:official', limit="10")
    for r in res.get("releases", []):
        if rgid and r.get("release-group", {}).get("id") != rgid:
            continue
        full = mb(f"release/{r['id']}", inc="recordings")
        media = full.get("media", [])
        if len(media) != 1:
            continue
        lens = [t.get("length") for t in media[0].get("tracks", [])]
        if lens and all(lens):
            return r["release-group"]["id"], r["id"], [x / 1000 for x in lens]
    return None


def main():
    random.seed(7)
    cases = []
    slip = [float(l.split("\t")[2]) for l in open(os.path.join(HERE, ".cache/in/bounds.tsv"))]
    slip_rg = None
    for r in mb("release", query='release:"The Slip" AND artist:"Nine Inch Nails"', limit="5").get("releases", []):
        slip_rg = r["release-group"]["id"]
        break
    cases.append(("Nine Inch Nails - The Slip (archive.org files)", slip_rg, slip))
    for o in OTHERS:
        got = release_lengths(o)
        if got:
            cases.append((o[0], got[0], got[2]))
    rows = ["| album | tracks | exact | ±1 s | ±2 s | ±3 s | ±5 s | one track missing |", "|---|---|---|---|---|---|---|---|"]
    for name, rg, lens in cases:
        cells = []
        for err in (0, 1, 2, 3, 5):
            d = [x + random.uniform(-err, err) for x in lens]
            rels = lookup(d)
            ok = any(r.get("release-group", {}).get("id") == rg for r in rels)
            cells.append(f"{'found' if ok else 'not found'} ({len(rels)})")
        rels = lookup(lens[:len(lens) // 2] + lens[len(lens) // 2 + 1:])
        ok = any(r.get("release-group", {}).get("id") == rg for r in rels)
        cells.append(f"{'found' if ok else 'not found'} ({len(rels)})")
        rows.append(f"| {name} | {len(lens)} | " + " | ".join(cells) + " |")
    print("\n".join(rows))


def extra():
    """What else comes back: per album and error, the releases of the right group and the other groups' titles."""
    random.seed(11)
    print("| album | error | releases back | of the right release group | other groups |")
    print("|---|---|---|---|---|")
    slip = [float(l.split("\t")[2]) for l in open(os.path.join(HERE, ".cache/in/bounds.tsv"))]
    rg = mb("release", query='release:"The Slip" AND artist:"Nine Inch Nails"', limit="5")["releases"][0]["release-group"]["id"]
    cases = [("The Slip (archive.org files)", rg, slip)]
    for o in OTHERS[:3]:
        g = release_lengths(o)
        cases.append((o[0], g[0], g[2]))
    for name, rg, lens in cases:
        for err in (0, 5, 10, 15):
            rels = lookup([x + random.uniform(-err, err) for x in lens])
            right = sum(r.get("release-group", {}).get("id") == rg for r in rels)
            others = sorted({r.get("release-group", {}).get("title", "?") for r in rels
                             if r.get("release-group", {}).get("id") != rg})
            print(f"| {name} | ±{err} s | {len(rels)} | {right} | {', '.join(others) or '-'} |")


if __name__ == "__main__":
    extra() if sys.argv[1:] == ["--extra"] else main()
