# Finding and saving lyrics after a split

**E97 · Repeat study, 17 December 2026.** I recommend a single optional source, LRCLIB, for missing plain lyrics. Leave lookup off by default. [E145](../../enhancements.md) still needs approval before anyone builds it.

The distinction that matters for Remixer is where a song starts. Start the exported file three seconds before the live song begins and the words may still fit while every timed line appears three seconds early. A title match alone can also pair a radio edit with the longer album version.

## What other apps do

| Tool | How it gets and saves lyrics | What Remixer could use for free |
| --- | --- | --- |
| [beets lyrics plugin](https://beets.readthedocs.io/en/stable/plugins/lyrics.html) | On import it skips songs that already have lyrics. It can try several sources including LRCLIB, store the result in its library and write tags when `import.write` is on. It records instrumentals separately. | Check for existing lyrics first. Keep a failed search distinct from a confirmed instrumental. Skip the Google search option, which needs a separate API key. |
| [OpenLyrics for foobar2000](https://www.foobar2000.org/components/view/foo_openlyrics) | Finds missing lyrics online, automatically or by hand. The player displays timed and untimed text and lets listeners edit and save it. | Borrow manual selection for uncertain matches. A scrolling playback panel would do little for someone tagging a folder. |
| [Kid3](https://apps.kde.org/kid3/) | The tag editor can import, edit and export synchronized lyrics as LRC files. | A local LRC file avoids a network request. It takes a matching file per song and its timestamps must fit the cut. Defer this option. |

## How a lookup would work

1. After the user settles the cuts and tags, check each output track for plain or timed lyrics. Keep either kind. Never copy a whole recording's lyrics into every split.
2. With permission, send the artist, title, album when known and finished track length in seconds (1 to 3600) to [LRCLIB](https://lrclib.net/docs.txt) via `GET /api/get`. Keep audio and file paths local. Access is free without a key. Identify Remixer by name, version and project link. Send one request at a time, pause 200–500 ms between requests and wait at least as long as `Retry-After` specifies on a 429 response.
3. LRCLIB allows a two-second duration difference either way. Treat that as a filter. If editions disagree or a wider `/api/search` query yields several plausible songs, show the artist, title, album, duration and a text preview for review. Leave the file alone unless the user chooses one. On an instrumental, missing text, outage or no match, finish tagging without adding lyrics.
4. LRCLIB can return plain text, timestamped LRC or both. Save only plain text inside the audio file so it travels with the song. Following [Picard's field mapping](https://picard-docs.musicbrainz.org/en/latest/appendices/tag_mapping.html) and [Remixer's formats in §7](../../SPECIFICATION.md), use ID3 `USLT` for MP3, Vorbis `LYRICS` for FLAC and Ogg, and MP4 `©lyr` for M4A. WAV needs a separate check because RIFF INFO has no equivalent and players may ignore the ID3 chunk.

This comparison uses published documentation. It measures neither catalogue coverage nor playback support. Before shipping, test a studio song and its live version, an instrumental, a shifted cut and a file with existing lyrics. Reopen exported copies in another tag editor and a player. Check that a second pass leaves the original words and timing intact.
