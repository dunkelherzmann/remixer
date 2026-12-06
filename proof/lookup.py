#!/usr/bin/env python3
"""Looks up fingerprints (JSON lines from run-device.sh or the Rust leg) on AcoustID and scores them.

    lookup.py FINGERPRINTS.jsonl > results/NAME.tsv     one row per file: kind, file, expected, best match, score
    lookup.py --summary results/NAME.tsv                  match rates per kind, as a Markdown table

AcoustID: at most 3 requests a second (we keep 2.5), the documentation's trial application key unless ACOUSTID_KEY is
set (an app needs its own key, and from 2027-01-01 a user key per person). Answers are cached in .cache/acoustid so a
rerun asks nothing again. A file counts as matched when a result with a score of at least 0.5 holds a recording
with the track's exact title (a result often holds several recordings, an instrumental version beside the song).
"""
import gzip, hashlib, json, os, re, sys, time, urllib.parse, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
CACHE = os.path.join(HERE, ".cache", "acoustid")
KEY = os.environ.get("ACOUSTID_KEY", "tHhnWqVWQA8")
UA = "HerbsRemixerProof/0.1 (local test; no contact)"
TITLES = {
    "01_999999": "999,999", "02_1000000": "1,000,000", "03_letting_you": "Letting You",
    "04_discipline": "Discipline", "05_echoplex": "Echoplex", "06_head_down": "Head Down",
    "07_lights_in_the_sky": "Lights in the Sky", "08_corona_radiata": "Corona Radiata",
    "09_the_four_of_us_are_dying": "The Four of Us Are Dying", "10_demon_seed": "Demon Seed",
    "Brad_Sucks_-_04_-_Bad_Sign": "Bad Sign", "Brad_Sucks_-_07_-_Total_Breakdown": "Total Breakdown",
}
_last = [0.0]


def norm(t):
    return re.sub(r"[^a-z0-9]", "", t.lower())


def acoustid(fp, duration):
    os.makedirs(CACHE, exist_ok=True)
    path = os.path.join(CACHE, hashlib.sha1(f"{duration}:{fp}".encode()).hexdigest() + ".json")
    if os.path.exists(path):
        return json.load(open(path))
    body = urllib.parse.urlencode({"duration": duration, "fingerprint": fp,
                                   "meta": "recordings releasegroups compress", "format": "json"}).encode()
    for attempt in range(5):
        wait = 0.4 - (time.time() - _last[0])
        if wait > 0:
            time.sleep(wait)
        _last[0] = time.time()
        req = urllib.request.Request("https://api.acoustid.org/v2/lookup", data=gzip.compress(body), headers={
            "Content-Encoding": "gzip", "Content-Type": "application/x-www-form-urlencoded",
            "Acoustid-App-Key": KEY, "User-Agent": UA})
        try:
            ans = json.load(urllib.request.urlopen(req, timeout=30))
            break
        except urllib.error.HTTPError as e:
            ans = json.load(e)
            if e.code in (429, 503):
                time.sleep(2 ** attempt)
                continue
            break
    json.dump(ans, open(path, "w"))
    return ans


def expected(file, tables):
    """The track a file holds (or, for a silence-split piece, the tracks it overlaps)."""
    base = os.path.basename(file)
    for k in TITLES:
        if k in base:
            return [TITLES[k]]
    if base in tables.get("split", {}):
        s, l = tables["split"][base]
        return [TITLES[k] for k, (ts, td) in tables["bounds"].items() if ts < s + l and ts + td > s]
    if "album" in base:
        return [TITLES["01_999999"], TITLES["02_1000000"]]
    return []


def tables():
    t = {"bounds": {}, "split": {}}
    d = os.path.join(HERE, ".cache", "in")
    for l in open(os.path.join(d, "bounds.tsv")):
        b, s, dur = l.rstrip("\n").split("\t")
        t["bounds"][b.replace("test-slip-", "")] = (float(s), float(dur))
    for l in open(os.path.join(d, "split.tsv")):
        f, s, dur = l.rstrip("\n").split("\t")
        t["split"][os.path.basename(f)] = (float(s), float(dur))
    return t


def kind(file):
    m = re.search(r"(?:^|/)(whole|window|album|split|shifted)/", file)
    k = m.group(1) if m else "file"
    w = re.search(r"-w(\d+)-at(\d+)", file)
    return f"window {w.group(1)} s" if w else k


def run(path):
    t = tables()
    print("kind\tfile\texpected\tmatched\tbest_title\tbest_score\trecordings\trelease_groups")
    for line in open(path):
        r = json.loads(line)
        f = r["file"]
        exp = expected(f, t)
        if not r.get("fingerprint"):
            print(f"{kind(f)}\t{f}\t{'|'.join(exp)}\terror\t{r.get('error','')}\t0\t0\t0")
            continue
        ans = acoustid(r["fingerprint"], max(1, round(r["duration_ms"] / 1000)))
        if ans.get("status") != "ok":
            print(f"{kind(f)}\t{f}\t{'|'.join(exp)}\terror\t{ans.get('error',{}).get('message','')}\t0\t0\t0")
            continue
        best = None
        for res in ans.get("results", []):
            for rec in res.get("recordings", []) or []:
                if rec.get("title") and (best is None or res["score"] > best[1]):
                    best = (rec["title"], res["score"], res)
        if best is None:
            print(f"{kind(f)}\t{f}\t{'|'.join(exp)}\tno\t\t0\t0\t0")
            continue
        recs = best[2].get("recordings", [])
        rgs = {rg["id"] for rec in recs for rg in rec.get("releasegroups", []) or []}
        want = {norm(e) for e in exp}
        hit = [(res["score"], rec["title"]) for res in ans.get("results", []) if res["score"] >= 0.5
               for rec in res.get("recordings", []) or [] if norm(rec.get("title", "")) in want]
        ok = bool(hit)
        if hit:
            best = (max(hit)[1], max(hit)[0], best[2])
        print(f"{kind(f)}\t{f}\t{'|'.join(exp)}\t{'yes' if ok else 'no'}\t{best[0]}\t{best[1]:.3f}\t{len(recs)}\t{len(rgs)}")


def summary(path):
    rows = [l.rstrip("\n").split("\t") for l in open(path)][1:]
    kinds = {}
    for r in rows:
        kinds.setdefault(r[0], []).append(r)
    print("| input | files | matched | rate | median score of matches |")
    print("|---|---|---|---|---|")
    for k in ["whole", "split", "shifted", "album", "window 60 s", "window 30 s"]:
        rs = kinds.get(k, [])
        if not rs:
            continue
        ok = [r for r in rs if r[3] == "yes"]
        sc = sorted(float(r[5]) for r in ok)
        med = f"{sc[len(sc) // 2]:.2f}" if sc else "-"
        print(f"| {k} | {len(rs)} | {len(ok)} | {100 * len(ok) // len(rs)} % | {med} |")


if __name__ == "__main__":
    if sys.argv[1] == "--summary":
        summary(sys.argv[2])
    else:
        run(sys.argv[1])
