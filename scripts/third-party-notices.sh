#!/bin/sh
# Writes desktop/assets/THIRD-PARTY-NOTICES.txt: every Rust crate built into the desktop app on the Mac, Linux and
# Windows, grouped by licence, with each licence's full text. About shows it (views.rs), so the licences ship inside
# the app on every system. Run it after any change to Cargo.lock: the desktop test
# `third_party_notices_match_the_lockfile` fails until it has run. Needs cargo-about (`cargo install cargo-about`);
# works offline from the crates already downloaded.
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cat > "$tmp/about.toml" <<'TOML'
accepted = ["MIT", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib",
  "Unicode-3.0", "MPL-2.0", "BSL-1.0", "OFL-1.1", "CC0-1.0", "Unlicense", "0BSD", "MIT-0", "Ubuntu-font-1.0",
  "CDLA-Permissive-2.0", "bzip2-1.0.6", "NCSA", "LGPL-2.1", "LGPL-2.1-or-later"]
targets = ["aarch64-apple-darwin", "x86_64-apple-darwin", "x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu",
  "x86_64-pc-windows-msvc"]
ignore-build-dependencies = true
ignore-dev-dependencies = true
TOML
# Triple braces: plain text, not HTML-escaped.
cat > "$tmp/notices.hbs" <<'HBS'
{{#each licenses}}@@LICENCE {{{name}}}
{{#each used_by}}@@CRATE {{{crate.name}}} {{{crate.version}}}
{{/each}}@@TEXT
{{{text}}}
@@END
{{/each}}
HBS
cargo about generate --offline -c "$tmp/about.toml" -m desktop/Cargo.toml "$tmp/notices.hbs" -o "$tmp/raw.txt" 2>"$tmp/log" \
  || { cat "$tmp/log" >&2; exit 1; }
python3 - "$tmp/raw.txt" desktop/assets/THIRD-PARTY-NOTICES.txt <<'PY'
import hashlib, sys, textwrap
raw, out = sys.argv[1], sys.argv[2]
lock = open("Cargo.lock", "rb").read().replace(b"\r\n", b"\n")
lines = [
    "Third-party licences",
    "",
    "Herb's Remixer is built with these open-source parts. Each group lists the parts under one licence, then its text.",
    f"Cargo.lock {hashlib.sha256(lock).hexdigest()}",
    "",
]
own = {"herbs-remixer", "hrx-core", "hrx-ffi"}
crates, text, in_text, name = [], [], False, ""
for line in open(raw, encoding="utf-8").read().splitlines():
    if line.startswith("@@LICENCE "):
        name, crates, text, in_text = line[10:], [], [], False
    elif line.startswith("@@CRATE "):
        if line.split()[1] not in own:
            crates.append(line[8:])
    elif line == "@@TEXT":
        in_text = True
    elif line == "@@END":
        if crates:
            lines += ["=" * 72, name, *textwrap.wrap("Used by: " + ", ".join(crates), 88, break_on_hyphens=False), "=" * 72, ""]
            for t in "\n".join(text).strip("\n").splitlines():
                t = t.rstrip().replace("\t", "    ")
                indent = t[: len(t) - len(t.lstrip())]
                lines += textwrap.wrap(t, 88, subsequent_indent=indent, break_long_words=True, break_on_hyphens=False) or [""]
            lines.append("")
    elif in_text:
        text.append(line)
open(out, "w", encoding="utf-8", newline="\n").write("\n".join(lines).rstrip("\n") + "\n")
PY
echo "wrote desktop/assets/THIRD-PARTY-NOTICES.txt ($(wc -l < desktop/assets/THIRD-PARTY-NOTICES.txt | tr -d ' ') lines)"
