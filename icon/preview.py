"""Writes the HTML pages that render.sh screenshots into icon/preview/. Run by render.sh; argument: the output folder.

launcher-light / launcher-dark: a phone home screen (360 dp wide), the plain icon beside the themed one (Android 13+,
monochrome layer in the wallpaper's tones), next to Herbert's other apps' icons when their repos are beside this one.
masks: the adaptive layers, the 66 dp safe circle, and the icon under the common launcher masks.
"""
import os, re, sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = sys.argv[1]
PROJECTS = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(HERE))))) \
    if "/.claude/worktrees/" in HERE else os.path.dirname(os.path.dirname(HERE))
url = lambda p: "file://" + p

# Neighbours: his other apps, cropped to their tile (their SVGs carry the desktop margin). Apps without a monochrome
# layer keep their colours on a themed home screen, as Android does.
def neighbour(repos, name, mono_xml=None):
    repo = next((r for r in repos.split("|") if os.path.exists(os.path.join(PROJECTS, r, "icon", "icon.svg"))), None)
    if not repo:
        return None
    svg = os.path.join(PROJECTS, repo, "icon", "icon.svg")
    src = open(svg).read().replace('viewBox="0 0 1024 1024"', 'viewBox="100 100 824 824"')
    path = os.path.join(OUT, f"_{repo}.svg")
    open(path, "w").write(src)
    mono = None
    if mono_xml and os.path.exists(os.path.join(PROJECTS, repo, mono_xml)):
        x = open(os.path.join(PROJECTS, repo, mono_xml)).read()
        clip = re.search(r'<clip-path android:pathData="([^"]+)"', x).group(1)
        paths = re.findall(r'<path android:pathData="([^"]+)"', x)
        tx = re.findall(r'android:translate[XY]="([-\d.]+)"', x)
        sc = re.search(r'android:scaleX="([\d.]+)"', x).group(1)
        body = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 108 108"><defs><clipPath id="c">'
                f'<path d="{clip}"/></clipPath></defs><g transform="translate({tx[0]} {tx[1]}) scale({sc}) '
                f'translate({tx[2]} {tx[3]})"><g clip-path="url(#c)">'
                + "".join(f'<path d="{p}"/>' for p in paths[:-1]) + f'</g><path d="{paths[-1]}"/></g></svg>')
        mono = os.path.join(OUT, f"_{repo}-mono.svg")
        open(mono, "w").write(body)
    return dict(name=name, svg=path, mono=mono)

NEIGHBOURS = [n for n in (
    neighbour("gallery-syncer|gallery-syncher", "Gallery Syncer"),
    neighbour("herbs-download-manager", "Herb's DM", "android/app/src/main/res/drawable/ic_launcher_monochrome.xml"),
    neighbour("herbs-cash-flow", "Herb's Cash Flow"),
) if n]

FG, BG, MONO = (os.path.join(HERE, f"adaptive-{k}.svg") for k in ("foreground", "background", "monochrome"))

# Themed-icon tones: Material 3's baseline (tonal palette of the default seed), as a Pixel with a blue wallpaper.
THEMES = {
    "light": dict(wall="linear-gradient(160deg,#dfe7f2,#c4d1e3)", text="#1b1b1f", tbg="#d8e2ff", tfg="#001a41"),
    "dark": dict(wall="linear-gradient(160deg,#1a2230,#0e1218)", text="#e3e2e6", tbg="#2b3a55", tfg="#d8e2ff"),
}

CSS = """
body{margin:0;font-family:Roboto,'Google Sans','Helvetica Neue',Arial,sans-serif}
.row{display:flex;gap:24px;padding:24px;align-items:flex-start}
.phone{width:360px;height:300px;border-radius:28px;position:relative;overflow:hidden}
.time{position:absolute;left:24px;top:14px;font-size:14px;font-weight:500}
.cap{font-size:13px;margin:0 0 8px 4px}
.grid{position:absolute;left:0;right:0;top:64px;display:grid;grid-template-columns:repeat(4,90px);row-gap:22px}
.app{display:flex;flex-direction:column;align-items:center}
.lbl{font-size:12px;margin-top:6px;width:88px;text-align:center;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.ico{width:56px;height:56px;border-radius:50%;overflow:hidden;position:relative}
.ico img{position:absolute;left:-14px;top:-14px;width:84px;height:84px}
.ico img.tile{left:0;top:0;width:56px;height:56px}
.mono{position:absolute;inset:0;-webkit-mask-size:84px 84px;-webkit-mask-position:-14px -14px;-webkit-mask-repeat:no-repeat}
"""

def ours(themed, t):
    if themed:
        return (f'<div class="ico" style="background:{t["tbg"]}"><div class="mono" style="background:{t["tfg"]};'
                f'-webkit-mask-image:url({url(MONO)})"></div></div>')
    return f'<div class="ico"><img src="{url(BG)}"><img src="{url(FG)}"></div>'

def theirs(n, themed, t):
    if themed and n["mono"]:
        return (f'<div class="ico" style="background:{t["tbg"]}"><div class="mono" style="background:{t["tfg"]};'
                f'-webkit-mask-image:url({url(n["mono"])})"></div></div>')
    return f'<div class="ico"><img class="tile" src="{url(n["svg"])}"></div>'

def phone(mode, themed):
    t = THEMES[mode]
    apps = [("Herb's Remixer", ours(themed, t))] + [(n["name"], theirs(n, themed, t)) for n in NEIGHBOURS]
    cells = "".join(f'<div class="app">{i}<div class="lbl" style="color:{t["text"]}">{a}</div></div>' for a, i in apps)
    cap = ("Themed icons on (Android 13+)" if themed else "Themed icons off") + f", {mode}"
    capc = "#333" if mode == "light" else "#ccc"
    return (f'<div><p class="cap" style="color:{capc}">{cap}</p><div class="phone" style="background:{t["wall"]}">'
            f'<div class="time" style="color:{t["text"]}">9:41</div><div class="grid">{cells}</div></div></div>')

for mode, page in (("light", "#f4f4f4"), ("dark", "#202020")):
    html = (f'<html><head><style>{CSS}</style></head><body style="background:{page}"><div class="row">'
            + phone(mode, False) + phone(mode, True) + "</div></body></html>")
    open(os.path.join(OUT, f"_launcher-{mode}.html"), "w").write(html)

# Masks: the two layers, the safe circle, then circle, squircle, rounded square, teardrop, at 96 px.
MASKS = [("Circle (Pixel)", "50%"), ("Squircle", "38%"), ("Rounded square", "22%"), ("Teardrop", "50% 50% 50% 14%")]
cells = []
cells.append(f'<div class="app"><div style="position:relative;width:162px;height:162px;background:#fff;outline:1px solid #ccc">'
             f'<img src="{url(BG)}" style="position:absolute;inset:0;width:162px;height:162px;opacity:.35">'
             f'<img src="{url(FG)}" style="position:absolute;inset:0;width:162px;height:162px;filter:drop-shadow(0 0 0 #000)">'
             f'<div style="position:absolute;left:27px;top:27px;width:108px;height:108px;outline:1.5px dashed #c00"></div>'
             f'<div style="position:absolute;left:31.5px;top:31.5px;width:99px;height:99px;border-radius:50%;border:1.5px solid #c00;box-sizing:border-box"></div>'
             f'</div><div class="lbl" style="width:170px;color:#333;white-space:normal">Layers: 108 dp, 72 dp shown (dashed), 66 dp safe (circle)</div></div>')
cells.append(f'<div class="app"><div style="position:relative;width:162px;height:162px;background:#fff;outline:1px solid #ccc">'
             f'<div class="mono" style="background:#222;-webkit-mask-image:url({url(MONO)});-webkit-mask-size:162px 162px;-webkit-mask-position:0 0"></div>'
             f'</div><div class="lbl" style="width:170px;color:#333">Monochrome layer</div></div>')
for name, r in MASKS:
    cells.append(f'<div class="app"><div style="width:96px;height:96px;border-radius:{r};overflow:hidden;position:relative">'
                 f'<img src="{url(BG)}" style="position:absolute;left:-24px;top:-24px;width:144px;height:144px">'
                 f'<img src="{url(FG)}" style="position:absolute;left:-24px;top:-24px;width:144px;height:144px"></div>'
                 f'<div class="lbl" style="width:110px;color:#333">{name}</div></div>')
html = (f'<html><head><style>{CSS}</style></head><body style="background:#f4f4f4"><div class="row" style="align-items:center">'
        + "".join(cells) + "</div></body></html>")
open(os.path.join(OUT, "_masks.html"), "w").write(html)

# Plain pages for the icon PNGs: one image at its true size, so Edge draws the SVG at that size (no downscaling).
for name, svg, size in (("icon-1024", "icon.svg", 1024), ("icon-192", "icon.svg", 192),
                        ("icon-48", "icon-small.svg", 48), ("icon-32", "icon-small.svg", 32), ("icon-16", "icon-small.svg", 16)):
    open(os.path.join(OUT, f"_{name}.html"), "w").write(
        f'<html><body style="margin:0;background:transparent"><img src="{url(os.path.join(HERE, svg))}" '
        f'width="{size}" height="{size}" style="display:block"></body></html>')
