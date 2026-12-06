# AcoustID answers for the tests

Captured once from api.acoustid.org/v2/lookup (2026-12-06) with the app's key, which isn't in them. They answer
the fingerprint of Brad Sucks' "Bad Sign" (proof/results/mac-rust-fingerprints.jsonl):

- `match.json`: its real length (232 s), `meta=recordings releases releasegroups compress`.
- `no-result.json`: the same fingerprint sent with 600 s.
- `bad-key.json`: the answer to an invalid application key (HTTP 400).

AcoustID's data is CC BY-SA 3.0 (acoustid.org); the MusicBrainz data in it is CC0.
