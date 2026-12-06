# MusicBrainz answers for the tests

Captured once from musicbrainz.org/ws/2 (2026-12-06), compacted (whitespace only):

- `rel-outofit.json`: Brad Sucks, *Out of It* (CD, Canada), `release/49f17519-…?inc=recordings+artist-credits+labels+release-groups+isrcs+genres+tags`.
- `rel-okc-vinyl.json`: Radiohead, *OK Computer* (2 × 12" vinyl, GB 1997), the same includes: sides A1…D2, two records.
- `search-outofit.json`: `release?query=release:"Out of It" AND artist:"Brad Sucks"&limit=10`.
- `toc-outofit.json`: `discid/-?toc=…&media-format=all&inc=artist-credits+release-groups` with *Out of It*'s track
  lengths each moved by up to 5 s.
- `toc-none.json`: a 41-track TOC that matches nothing: HTTP 200 with no releases (not a 404).
- `rel-missing.json`: the 404 answer for an id MusicBrainz doesn't have.

MusicBrainz's core data is CC0 (musicbrainz.org/doc/About/Data_License).
