# RC8c desktop About on Linux and Windows

I took fresh picture tours of b4b1327 on all three systems, at 1040 × 660 and 760 × 520, light and dark: 42 pictures per size on the Mac and 44 on Linux (under xvfb-run) and Windows (through Master Control). Linux and Windows add `about-licence`, which shows About with the licence open. The Designer failed round 1 because Close was out of view in compact with the licence open and the Mac pictures came from an older build. Round 2 passed all 20 About pictures. cd8bc7b changes only the link's hover text, which no picture shows.

| Line | Verdict | Proof |
| --- | --- | --- |
| The licence has one centred place | met | On Linux and Windows, About has one centred "Inter font licence" link under the credits. It opens the licence in a centred box with a scroll bar, at most 520 wide and up to 180 tall, sized so Close stays in view at 760 × 520 and the page never scrolls (`about-licence-*-compact`). The old left-aligned collapsing row is gone. |
| The same on every system | met, with one recorded difference | Linux and Windows use the same layout. The Mac uses its system font, ships no Inter and so has no link. `design/linux/layout.md` records this difference. |
| Windows shows the real version | met | Windows has no `sh` on its PATH (`where sh` finds nothing), so `ffi/build.rs` running `sh scripts/version.sh` fell back to `.0`. It now works the version out with git in Rust, and the Windows exe contains 0.1.549 at d564d03. About reads "Version 0.1.550" on all three systems at b4b1327. `core_version_matches_version_sh` still compares the result with version.sh. |

Limits: the desktop tour writes no `controls.json`, so the Designer judged the spacing by eye. No picture shows the native window frame or the link's hover state. A Licences link for every third-party part on all three systems would remove the Mac difference. All of these are proposed as RC8e.

E62 and E112: RC8c is met for their Linux and Windows boxes; ticking them is left to RC8's landing.
