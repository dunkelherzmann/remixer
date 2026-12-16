# Herb's Remixer: app icon

![The icon at 192 px](preview/icon-192.png)

## What the glyph means

One waveform cut straight through in two places, so it becomes three pieces. The outline carries on across both
cuts, so the eye sees **one long recording made into separate tracks**, which is what the app does (SPECIFICATION.md
§1). The middle piece is the longest and loudest, as in an album's middle. The cuts fall where the outline is at
mid-height, not at its peak, so no piece looks like a flat block. The glyph is white on a teal rounded tile, with
nothing else on it.

## Files

| File | What it is |
|---|---|
| `icon.svg` | The master, 1024 × 1024: an 824-unit rounded tile (rx 185) centred on the canvas, as in dunkelherzmann's other apps. Used above 48 px and in the About dialog. |
| `icon-small.svg` | 48 px and under: the same three pieces as solid stepped shapes, with every edge on the 64-unit grid (whole pixels at 16, 32 and 48 px). The curves of the master blur at these sizes. |
| `adaptive-background.svg` | Android adaptive icon, background layer: the teal, full bleed, 108 dp. |
| `adaptive-foreground.svg` | Foreground layer: the master's glyph, its 824-unit tile mapped onto the 72 dp the launcher shows. Its farthest point is 25.6 dp from the centre, inside the 66 dp safe circle, so no launcher mask cuts it. |
| `adaptive-monochrome.svg` | Themed-icon layer for Android 13 and later: the same glyph in one colour. The launcher uses only its alpha and paints it in the wallpaper's tones. |
| `draw.py` | Draws all five SVGs from one set of numbers, so they always match. It checks the glyph stays inside the safe circle. |
| `preview.py`, `render.sh` | Build the preview pages and render them (see below). |
| `options/` | The three sketches the design was picked from, and `options.png` comparing them. |
| `preview/` | `icon-1024.png`, `icon-192.png` (master), `icon-48.png`, `icon-32.png` (small drawing); `launcher-light.png` and `launcher-dark.png` (a phone home screen with themed icons off and on); `masks.png` (the layers, the safe circle, the monochrome layer, and the icon under circle, squircle, rounded-square and teardrop masks). |

For the build, the three adaptive SVGs become VectorDrawables (Android Studio's Vector Asset import, or by hand as
Herb's Download Manager did) in `res/drawable/`, with `res/mipmap-anydpi-v26/ic_launcher.xml` naming the
background, foreground and monochrome layers. The launcher pictures in `preview/` are HTML stand-ins: once the app
is built, screenshot the home screen on the test emulator (Android 13 or later), themed icons off and on, and
have the Designer compare it with them.

## How the pick was made

`options/options.png` shows the three sketches at 220, 96, 48 and 32 px:

- **A, bars with split markers.** A bar waveform in three groups, with a marker above each gap like the waveform
  editor's split points. Left: at 32 px the bars and markers run together, and bars with a marker resemble Kwave's
  icon and the Hyper Dark recorder's.
- **B, one waveform cut in three. Picked:** it is the only sketch whose cuts still read at 32 px, and it isn't a bar
  waveform like Kwave's icon and the Hyper Dark recorder's.
- **C, three track blocks.** Three white cards, each holding a piece of the waveform. Left: it reads as three files
  or dominoes, not as one recording.

While finishing B: the first cuts fell at the loudest points and made the middle piece a flat-sided pillar. The
outer pieces tapered to points, which read as ◀ ▶ media buttons. Both were fixed. A finer, spikier outline was tried
and read as fur at launcher size, so the outline was made broader.

## Sources studied (ideas only, nothing copied)

- **dunkelherzmann's references** (`owner-preferences/references/app-icons/`): *squircle-flat* gave the style: one
  flat white glyph on one saturated tile, with no gradients, rims or shadows. *Hyper Dark* and *iPeach Black* show the
  same single-glyph rule on dark tiles. The Hyper Dark recorder (a bar waveform with a red playhead) is a look to
  stay clear of.
- **Papirus** (github.com/PapirusDevelopmentTeam/papirus-icon-theme, GPL-3.0; only looked at, no file used): the
  audio apps Audacity, Tenacity, Kwave, ocenaudio, mp3splt-gtk, Sound Juicer, and the taggers Kid3, EasyTAG and
  MusicBrainz Picard. Taken: flat shapes, few colours, small details dropped at small sizes. Avoided: Kwave's white bar
  waveform on a tile, Picard's purple, and a tag shape like Kid3's and EasyTAG's (it would make a second glyph).
- **His own icons:** Gallery Syncer's `icon.svg` and `icon-small.svg` (the same flat style, and a separate small
  drawing on the 64-unit grid). Herb's Download Manager's Android `res/` (adaptive icon with a monochrome layer, the
  824-unit tile mapped onto 72 dp). Herb's Cash Flow (the tile grid).
- **Colour:** teal (#00897B), because the other hues are taken by his apps or nearby ones: blue (his Download
  Manager and Gallery Syncer, Kwave), green (his Cash Flow, Spotify), purple (Picard), and orange (a white waveform
  on orange is SoundCloud's logo). White on this teal has a contrast of about 4.5 : 1.

## Rendering the PNGs

    sh icon/render.sh

This runs `draw.py` (the SVGs), then `preview.py` (the preview pages), then screenshots each page with headless
Microsoft Edge into `icon/preview/`, as `design/render.sh` does. On this Mac, ImageMagick has no SVG delegate, so
`magick` only crops and checks the shots. Each icon PNG comes from an `<img>` drawn at its true size, not shrunk from
a larger picture, so 48 and 32 px show exactly what a launcher draws. Edge sometimes leaves part of a page
unpainted, so each shot is retaken until two in a row match. The launcher pictures take the neighbouring icons from
dunkelherzmann's other repos when they sit beside this one (`~/Projects/gallery-syncer`, `herbs-download-manager`,
`herbs-cash-flow`). Apps without a monochrome layer keep their colours on a themed home screen, as Android shows them.

To render one size by hand:

    E="/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge"
    "$E" --headless --disable-gpu --hide-scrollbars --force-device-scale-factor=1 --window-size=1024,1024 \
        --default-background-color=00000000 --screenshot=out.png "file://$PWD/icon/icon.svg"
