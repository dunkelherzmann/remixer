# Proof: lyrics from LRCLIB (E145)

What each platform ran, against the live lrclib.net, with the output quoted as printed. The live tests are
`core/tests/lyrics_live.rs` (ignored by default): `the_studys_checklist_against_live_lrclib` makes six files with
ffmpeg, runs them through the jobs pipeline with Look up lyrics on, writes, and reads the written tags back with
ffprobe; `lookups_answer_live` asks LRCLIB the same questions without ffmpeg, for a device.

## Mac (2026-12-19 22:00, commit 3e5d5a8)

`cargo test -p hrx-core --lib lyrics` and `cargo test -p hrx-core --test lyrics_live -- --ignored --nocapture`:

```
test lyrics::tests::titles_match_by_letters_and_digits_only ... ok
test lyrics::tests::editions_that_disagree_are_offered_closest_first ... ok
test lyrics::tests::one_fitting_song_is_found_and_a_shifted_one_is_offered ... ok
test lyrics::tests::other_songs_and_instrumentals ... ok
test lyrics::tests::editions_with_the_same_words_are_one_song ... ok
test lyrics::tests::timed_lyrics_lose_their_marks_and_headers ... ok
test lyrics::tests::control_characters_go_and_long_text_stops_at_a_line ... ok
test jobs::tests::lyrics_wait_for_lrclib_when_it_cant_be_reached ... ok
test jobs::tests::lyrics_off_asks_nothing_and_writes_none ... ok
test jobs::tests::found_lyrics_are_looked_up_before_write_and_written_once ... ok
test jobs::tests::lyrics_a_file_has_are_kept_and_not_asked_for ... ok
test jobs::tests::unsure_lyrics_are_written_only_once_chosen ... ok
test jobs::tests::a_track_unsettled_at_write_gets_only_certain_lyrics ... ok
test jobs::tests::unsure_lyrics_left_unchosen_or_refused_write_nothing ... ok
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 198 filtered out; finished in 1.61s
running 2 tests
live lookups: studio and live found, shifted to choose, instrumental
test lookups_answer_live ... ok
studio.mp3         Found ["The Beatles / Here Comes the Sun / Some(\"Abbey Road\") / 186s"]
live.flac          Found ["George Harrison / Here Comes the Sun / Some(\"Live in Japan\") / 211s"]
shifted.m4a        Choose ["The Beatles / Here Comes The Sun / Some(\"Blue Album 1967-1970\") / 186s", "The Beatles / Here Comes The Sun / Some(\"Abbey Road (2019 Stereo Mix)\") / 186s", "The Beatles / Here Comes The Sun / Some(\"Abbey Road (MFSL SuperVinyl 24/96)\") / 186s", "The Beatles / Here Comes the Sun / Some(\"The Beatles Collection\") / 186s", "The Beatles / Here Comes the Sun / Some(\"Abbey Road [Toshiba Black Triangle]\") / 186s", "The Beatles / Here Comes The Sun / Some(\"The Beatles' Ballads\") / 186s", "The Beatles / Here Comes The Sun / Some(\"1967-1970 (Blue Album) (Vinyl)\") / 186s", "The Beatles / Here Comes The Sun / Some(\"Abbey Road 2019\") / 186s"]
instrumental.flac  Instrumental []
own.mp3            Kept []
…/out/Music/George Harrison/Live in Japan/Here Comes the Sun.flac → Some("Here comes the sun, doo 'n' doo doo.")
…/out/Music/The Beatles/Abbey Road/Here Comes the Sun.mp3 → Some("Here comes the sun, doo-doo-doo-doo")
…/out/Music/The Beatles/Abbey Road 2019/Here Comes the Sun.mp3 → Some("My own words")
…/out/Music/The Beatles/Here Comes the Sun.m4a → None
…/out/Music/The Beatles/Magical Mystery Tour/Flying.flac → None
…/out/Music/The Beatles/Magical Mystery Tour/Flying.flac → None
second pass …/out/Music/The Beatles/Abbey Road/Here Comes the Sun (2).mp3 kept its words
test the_studys_checklist_against_live_lrclib ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 23.26s
```

Read: the studio and live takes are found (Abbey Road 186 s, Live in Japan 211 s); the shifted cut offers 8 songs
to choose and gets no lyrics until chosen; Flying is instrumental and gets none; the file with its own words keeps
them; a second pass over the written file keeps its words.

## Pixel 10 (2026-12-19)

`sh scripts/android/test-core.sh lookups_answer_live --ignored`: passed ("live lookups: studio and live found,
shifted to choose, instrumental").

## Linux (2026-12-19, commit 9f75849)

`cargo test -p hrx-core --test lyrics_live -- --ignored --nocapture` on the Linux worker, in a worktree of the
commit, with its ffmpeg 9:

```
Linux 7.3.0-15-generic
9f75849
ffmpeg version n9.1-12-g79619c55e3-20261206 Copyright (c) 2000-2026 the FFmpeg developers
running 2 tests
live lookups: studio and live found, shifted to choose, instrumental
test lookups_answer_live ... ok
studio.mp3         Found ["The Beatles / Here Comes the Sun / Some(\"Abbey Road\") / 186s"]
live.flac          Found ["George Harrison / Here Comes the Sun / Some(\"Live in Japan\") / 211s"]
shifted.m4a        Choose ["The Beatles / Here Comes The Sun / Some(\"Blue Album 1967-1970\") / 186s", "The Beatles / Here Comes The Sun / Some(\"Abbey Road (2019 Stereo Mix)\") / 186s", "The Beatles / Here Comes The Sun / Some(\"Abbey Road (MFSL SuperVinyl 24/96)\") / 186s", "The Beatles / Here Comes the Sun / Some(\"The Beatles Collection\") / 186s", "The Beatles / Here Comes the Sun / Some(\"Abbey Road [Toshiba Black Triangle]\") / 186s", "The Beatles / Here Comes The Sun / Some(\"The Beatles' Ballads\") / 186s", "The Beatles / Here Comes The Sun / Some(\"1967-1970 (Blue Album) (Vinyl)\") / 186s", "The Beatles / Here Comes The Sun / Some(\"Abbey Road 2019\") / 186s"]
instrumental.flac  Instrumental []
own.mp3            Kept []
…/out/Music/George Harrison/Live in Japan/Here Comes the Sun.flac → Some("Here comes the sun, doo 'n' doo doo.")
…/out/Music/The Beatles/Abbey Road/Here Comes the Sun.mp3 → Some("Here comes the sun, doo-doo-doo-doo")
…/out/Music/The Beatles/Abbey Road 2019/Here Comes the Sun.mp3 → Some("My own words")
…/out/Music/The Beatles/Here Comes the Sun.m4a → None
…/out/Music/The Beatles/Magical Mystery Tour/Flying.flac → None
…/out/Music/The Beatles/Magical Mystery Tour/Flying.flac → None
second pass …/out/Music/The Beatles/Abbey Road/Here Comes the Sun (2).mp3 kept its words
test the_studys_checklist_against_live_lrclib ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 24.13s
```

Same answers and written tags as the Mac.

## Windows (2026-12-19, commit 6fe7f8e)

The same command on the Windows worker (Windows 10.0.28000, ffmpeg from WinGet). The first run, at 9f75849, gave
the same answers and tags but its second pass looked for the written song by "Abbey Road/", which a Windows path
never contains; 6fe7f8e finds it by the folder's name:

```
running 2 tests
live lookups: studio and live found, shifted to choose, instrumental
test lookups_answer_live ... ok
studio.mp3         Found ["The Beatles / Here Comes the Sun / Some(\"Abbey Road\") / 186s"]
live.flac          Found ["George Harrison / Here Comes the Sun / Some(\"Live in Japan\") / 211s"]
shifted.m4a        Choose ["The Beatles / Here Comes The Sun / Some(\"Blue Album 1967-1970\") / 186s", "The Beatles / Here Comes The Sun / Some(\"Abbey Road (2019 Stereo Mix)\") / 186s", "The Beatles / Here Comes The Sun / Some(\"Abbey Road (MFSL SuperVinyl 24/96)\") / 186s", "The Beatles / Here Comes the Sun / Some(\"The Beatles Collection\") / 186s", "The Beatles / Here Comes the Sun / Some(\"Abbey Road [Toshiba Black Triangle]\") / 186s", "The Beatles / Here Comes The Sun / Some(\"The Beatles' Ballads\") / 186s", "The Beatles / Here Comes The Sun / Some(\"1967-1970 (Blue Album) (Vinyl)\") / 186s", "The Beatles / Here Comes The Sun / Some(\"Abbey Road 2019\") / 186s"]
instrumental.flac  Instrumental []
own.mp3            Kept []
…\out\Music\George Harrison\Live in Japan\Here Comes the Sun.flac → Some("Here comes the sun, doo 'n' doo doo.")
…\out\Music\The Beatles\Abbey Road\Here Comes the Sun.mp3 → Some("Here comes the sun, doo-doo-doo-doo")
…\out\Music\The Beatles\Abbey Road 2019\Here Comes the Sun.mp3 → Some("My own words")
…\out\Music\The Beatles\Here Comes the Sun.m4a → None
…\out\Music\The Beatles\Magical Mystery Tour\Flying.flac → None
…\out\Music\The Beatles\Magical Mystery Tour\Flying.flac → None
second pass …\out\Music\The Beatles\Abbey Road\Here Comes the Sun (2).mp3 kept its words
test the_studys_checklist_against_live_lrclib ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 28.46s
```

## Rerun at 31d3e86 (2026-12-19), after the Write path's last change (480046c)

`cargo test -p hrx-core --test lyrics_live -- --ignored --nocapture` at commit 31d3e86 on each desktop system.
1c0390a, which follows, changes only the desktop and Android screens, not `core/`. All three printed the same
lookups and written tags as the Mac run above (studio and live found, shifted to choose with no lyrics written,
Flying instrumental, own words kept, a second pass keeps its words), ending:

```
Mac      test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 23.17s
Linux    test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 28.90s
Windows  test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 29.02s
```

Android's pictures at 31d3e86: `./gradlew :app:verifyRoborazziDebug` passed (Roborazzi on the JVM, Robolectric, no
device), so every committed picture matched that head's rendering; 1c0390a re-recorded them the same way. At a94af09, after that re-record, `verifyRoborazziDebug` passed again.
