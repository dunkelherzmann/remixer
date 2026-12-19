//! Tags from the file name, folder and existing tags (core/src/hints, spec §2): table-driven over real-looking names.

use hrx_core::hints::{batch_artists, closeness, rank, read, similarity, ExistingTags};
use hrx_core::model::{FileKind, Guess, HintSource, Hints, MediaHint};

use FileKind::{LongFile as L, Track as T};
use HintSource::{FileName, FolderName, Tags};
use MediaHint::{Cd, Vinyl};

/// What one row expects: artist, album, year, media, side, source.
type Expect = (
    Option<&'static str>,
    Option<&'static str>,
    Option<u16>,
    Option<MediaHint>,
    Option<&'static str>,
    HintSource,
);

fn check(kind: FileKind, path: &str, tags: &ExistingTags, want: Expect) -> Hints {
    let h = read(kind, path, tags);
    let got: Expect = (
        h.artist.as_ref().map(|g| leak(&g.text)),
        h.album.as_ref().map(|g| leak(&g.text)),
        h.year,
        h.media,
        h.side.as_deref().map(leak),
        h.source.expect("a source is always given"),
    );
    assert_eq!(got, want, "{path} ({kind:?}, {tags:?})");
    h
}

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

fn none() -> ExistingTags {
    ExistingTags::default()
}

/// Long files: the name reads "Artist - Album", the folders above it fill in what it lacks.
#[test]
fn long_file_names() {
    let rows: &[(&str, Expect)] = &[
        // Spec §2's own example, in a generic folder and in none.
        (
            "Music/Pink Floyd - The Wall (1979) [Full Album].mp3",
            (Some("Pink Floyd"), Some("The Wall"), Some(1979), None, None, FileName),
        ),
        (
            "Pink Floyd - The Wall (1979) [Full Album].mp3",
            (Some("Pink Floyd"), Some("The Wall"), Some(1979), None, None, FileName),
        ),
        // Spec §2's other example: "01 Side A.mp3" in a folder named after the album, inside the artist's.
        (
            "Music/Pink Floyd/The Wall/01 Side A.mp3",
            (Some("Pink Floyd"), Some("The Wall"), None, Some(Vinyl), Some("A"), FolderName),
        ),
        (
            "Radiohead - OK Computer [Vinyl Rip] 320kbps.mp3",
            (Some("Radiohead"), Some("OK Computer"), None, Some(Vinyl), None, FileName),
        ),
        // Underscores for spaces, the way downloads name files.
        (
            "Radiohead_-_OK_Computer_(1997)_[HQ].mp3",
            (Some("Radiohead"), Some("OK Computer"), Some(1997), None, None, FileName),
        ),
        (
            "Pink_Floyd-The_Wall-2LP-1979.mp3",
            (Some("Pink Floyd"), Some("The Wall"), Some(1979), Some(Vinyl), None, FileName),
        ),
        // A remaster's year isn't the album's.
        (
            "The Beatles – Abbey Road (2019 Remaster) [Full Album].mp3",
            (Some("The Beatles"), Some("Abbey Road"), None, None, None, FileName),
        ),
        (
            "Fleetwood Mac — Rumours (Remastered) [HD].m4a",
            (Some("Fleetwood Mac"), Some("Rumours"), None, None, None, FileName),
        ),
        (
            "Led Zeppelin - IV - Side B.flac",
            (Some("Led Zeppelin"), Some("IV"), None, Some(Vinyl), Some("B"), FileName),
        ),
        (
            "Soda Stereo - Canción Animal (1990) Álbum Completo.mp3",
            (Some("Soda Stereo"), Some("Canción Animal"), Some(1990), None, None, FileName),
        ),
        (
            "Héroes del Silencio - Senderos de traición (Disco Completo) [Vinilo].mp3",
            (Some("Héroes del Silencio"), Some("Senderos de traición"), None, Some(Vinyl), None, FileName),
        ),
        (
            "Daft Punk | Discovery | Full Album | 2001.mp3",
            (Some("Daft Punk"), Some("Discovery"), Some(2001), None, None, FileName),
        ),
        // A bracket that opens the title is part of it.
        (
            "Oasis - (What's the Story) Morning Glory.mp3",
            (Some("Oasis"), Some("What's the Story Morning Glory"), None, None, None, FileName),
        ),
        // A number that ends the name is an album, not a track number.
        ("Adele - 21.mp3", (Some("Adele"), Some("21"), None, None, None, FileName)),
        // Other brackets (an edition, a subtitle) are dropped; hyphens inside names stay.
        (
            "Wu-Tang Clan - Enter the Wu-Tang (36 Chambers) [1993].mp3",
            (Some("Wu-Tang Clan"), Some("Enter the Wu-Tang"), Some(1993), None, None, FileName),
        ),
        (
            "Michael Jackson - Thriller (Deluxe Edition) 1080p Official Audio.mp3",
            (Some("Michael Jackson"), Some("Thriller"), None, None, None, FileName),
        ),
        // Albums named like a year or a disc.
        ("Taylor Swift - 1989.mp3", (Some("Taylor Swift"), Some("1989"), None, None, None, FileName)),
        ("Van Halen - 1984 (1984).mp3", (Some("Van Halen"), Some("1984"), Some(1984), None, None, FileName)),
        ("Pet Shop Boys - Disco 2.mp3", (Some("Pet Shop Boys"), Some("Disco 2"), None, None, None, FileName)),
        ("Music/Queen/Greatest Hits/Disc 2/Side A.mp3", (Some("Queen"), Some("Greatest Hits"), None, Some(Vinyl), Some("A"), FolderName)),
        // One piece in the artist's folder: the album, by that artist.
        ("Music/Pink Floyd/The Wall (Full Album).mp3", (Some("Pink Floyd"), Some("The Wall"), None, None, None, FileName)),
        // One piece: probably the album.
        ("Downloads/The Wall.mp3", (None, Some("The Wall"), None, None, None, FileName)),
        // Only the side: nothing to search with, but the media and side still help.
        ("Downloads/Side A.mp3", (None, None, None, Some(Vinyl), Some("A"), FileName)),
        ("Lado B.mp3", (None, None, None, Some(Vinyl), Some("B"), FileName)),
        // A disc folder is skipped on the way up; the name's side wins over it, the folder's year is used.
        (
            "Music/Pink Floyd - The Wall (1979)/CD1/Side C.mp3",
            (Some("Pink Floyd"), Some("The Wall"), Some(1979), Some(Vinyl), Some("C"), FolderName),
        ),
        (
            "Music/Nirvana/Nevermind/Track 01.mp3",
            (Some("Nirvana"), Some("Nevermind"), None, None, None, FolderName),
        ),
        // Android's content URIs.
        (
            "content://com.android.externalstorage.documents/document/primary%3AMusic%2FMetallica%2FMaster%20of%20Puppets%20(1986)%2FSide%20A.mp3",
            (Some("Metallica"), Some("Master of Puppets"), Some(1986), Some(Vinyl), Some("A"), FolderName),
        ),
        (
            "content://com.android.externalstorage.documents/tree/primary%3AMusic/document/primary%3AMusic%2FBj%C3%B6rk%20-%20Homogenic.mp3",
            (Some("Björk"), Some("Homogenic"), None, None, None, FileName),
        ),
        ("file:///sdcard/Download/Portishead%20-%20Dummy.mp3", (Some("Portishead"), Some("Dummy"), None, None, None, FileName)),
        ("Music\\Portishead\\Dummy\\Side 2.mp3", (Some("Portishead"), Some("Dummy"), None, Some(Vinyl), Some("B"), FolderName)),
        // Three pieces: artist and album first.
        (
            "Pink Floyd - Animals - Vinyl LP - 33 RPM - Needle Drop.wav",
            (Some("Pink Floyd"), Some("Animals"), None, Some(Vinyl), None, FileName),
        ),
        (
            "Massive Attack - Mezzanine - CD 2 - Bonus.mp3",
            (Some("Massive Attack"), Some("Mezzanine"), None, Some(Cd), Some("Disc 2"), FileName),
        ),
        // Edge cases of the reading, each pinned (cargo mutants).
        ("Downloads/Wu-Tang Clan.mp3", (None, Some("Wu-Tang Clan"), None, None, None, FileName)),
        ("Pink Floyd - 1979 - The Wall.mp3", (Some("Pink Floyd"), Some("The Wall"), Some(1979), None, None, FileName)),
        ("Pink Floyd - 2 - The Wall.mp3", (Some("Pink Floyd"), Some("The Wall"), None, None, None, FileName)),
        ("Downloads/7.mp3", (None, None, None, None, None, HintSource::None)),
        ("Downloads/.Wall", (None, Some("Wall"), None, None, None, FileName)),
        ("Mötley Crüe - Dr.Feelgood", (Some("Mötley Crüe"), Some("Dr.Feelgood"), None, None, None, FileName)),
        ("Pink Floyd - The Wall {Bonus}.mp3", (Some("Pink Floyd"), Some("The Wall"), None, None, None, FileName)),
        ("Massive Attack - Mezzanine CD2.mp3", (Some("Massive Attack"), Some("Mezzanine"), None, Some(Cd), Some("Disc 2"), FileName)),
        ("Blink 182 - Enema of the State.mp3", (Some("Blink 182"), Some("Enema of the State"), None, None, None, FileName)),
        ("Downloads/Track Two.mp3", (None, Some("Track Two"), None, None, None, FileName)),
        ("The Beatles - Help!.mp3", (Some("The Beatles"), Some("Help!"), None, None, None, FileName)),
        ("Radiohead - Amnesiac 320 kbps HQ.mp3", (Some("Radiohead"), Some("Amnesiac"), None, None, None, FileName)),
        ("1. Pink Floyd - The Wall.mp3", (Some("Pink Floyd"), Some("The Wall"), None, None, None, FileName)),
        ("01 Pink Floyd - The Wall.mp3", (Some("Pink Floyd"), Some("The Wall"), None, None, None, FileName)),
        ("10 Years - The Autumn Effect.mp3", (Some("10 Years"), Some("The Autumn Effect"), None, None, None, FileName)),
        ("Pink Floyd - The Wall -.mp3", (Some("Pink Floyd"), Some("The Wall"), None, None, None, FileName)),
        ("Pink Floyd - Ummagumma - Side 3.mp3", (Some("Pink Floyd"), Some("Ummagumma"), None, Some(Vinyl), Some("C"), FileName)),
        ("Downloads/Jay-Z.mp3", (None, Some("Jay-Z"), None, None, None, FileName)),
        ("Queen - Greatest Hits - Disc 2 Bonus.mp3", (Some("Queen"), Some("Greatest Hits"), None, None, Some("Disc 2"), FileName)),
        // A folder's "Album - Year" and "Album Disc 2" give the year and the disc.
        ("Music/The Dark Side of the Moon - 1973/Side A.mp3", (None, Some("The Dark Side of the Moon"), Some(1973), Some(Vinyl), Some("A"), FolderName)),
        ("Music/Abbey Road Disc 2/Side C.mp3", (None, Some("Abbey Road"), None, Some(Vinyl), Some("C"), FolderName)),
        ("Music/The Wall - Disc 2/Side C.mp3", (None, Some("The Wall"), None, Some(Vinyl), Some("C"), FolderName)),
        ("Queen - Greatest Hits - Disco 2.mp3", (Some("Queen"), Some("Greatest Hits"), None, None, Some("Disc 2"), FileName)),
        ("Pet Shop Boys - Disc2.mp3", (Some("Pet Shop Boys"), Some("Disc2"), None, None, None, FileName)),
        // "CD 2" is never an album: the one piece left is.
        ("Massive Attack - CD2.mp3", (None, Some("Massive Attack"), None, Some(Cd), Some("Disc 2"), FileName)),
        ("Massive Attack - CD 2.mp3", (None, Some("Massive Attack"), None, Some(Cd), Some("Disc 2"), FileName)),
        // Nothing at all.
        ("Downloads/recording.mp3", (None, Some("recording"), None, None, None, FileName)),
        ("Downloads/01.mp3", (None, None, None, None, None, HintSource::None)),
    ];
    for (path, want) in rows {
        check(L, path, &none(), *want);
    }
}

/// Tracks: the name reads "Artist - Title", so only its artist counts; the album comes from tags or folders.
#[test]
fn track_names() {
    let rows: &[(&str, Expect)] = &[
        (
            "Music/Pink Floyd/The Wall/03 - Another Brick in the Wall.mp3",
            (
                Some("Pink Floyd"),
                Some("The Wall"),
                None,
                None,
                None,
                FolderName,
            ),
        ),
        (
            "Downloads/Queen - Bohemian Rhapsody (Official Video).mp3",
            (Some("Queen"), None, None, None, None, FileName),
        ),
        (
            "Pink Floyd - The Wall - 03 - Another Brick in the Wall.mp3",
            (
                Some("Pink Floyd"),
                Some("The Wall"),
                None,
                None,
                None,
                FileName,
            ),
        ),
        (
            "Music/Pink Floyd/The Dark Side of the Moon (1973)/A1 Speak to Me.mp3",
            (
                Some("Pink Floyd"),
                Some("The Dark Side of the Moon"),
                Some(1973),
                Some(Vinyl),
                Some("A"),
                FolderName,
            ),
        ),
        // The files sit right in the artist's folder: it isn't the album.
        (
            "Music/Nirvana/Nirvana - Smells Like Teen Spirit.mp3",
            (Some("Nirvana"), None, None, None, None, FileName),
        ),
        (
            "Music/Abbey Road/CD 2/05 Something.mp3",
            (
                None,
                Some("Abbey Road"),
                None,
                Some(Cd),
                Some("Disc 2"),
                FolderName,
            ),
        ),
        // A second track number doesn't move the first.
        (
            "Pink Floyd - The Wall - 05 - Mother - 06 - Goodbye.mp3",
            (
                Some("Pink Floyd"),
                Some("The Wall"),
                None,
                None,
                None,
                FileName,
            ),
        ),
        (
            "01 - Pink Floyd - The Wall - 05 - Mother.mp3",
            (
                Some("Pink Floyd"),
                Some("The Wall"),
                None,
                None,
                None,
                FileName,
            ),
        ),
        // A band named like a vinyl track ("A1") keeps its name when it's a piece of its own.
        (
            "A1 - Caught in the Middle.mp3",
            (Some("A1"), None, None, None, None, FileName),
        ),
        (
            "Downloads/07. Karma Police.mp3",
            (None, None, None, None, None, HintSource::None),
        ),
    ];
    for (path, want) in rows {
        check(T, path, &none(), *want);
    }
}

fn tags(
    artist: &str,
    album_artist: &str,
    album: &str,
    title: &str,
    year: Option<u16>,
) -> ExistingTags {
    let some = |s: &str| (!s.is_empty()).then(|| s.to_string());
    ExistingTags {
        artist: some(artist),
        album_artist: some(album_artist),
        album: some(album),
        title: some(title),
        year,
        ..ExistingTags::default()
    }
}

/// Existing tags come first; empty and placeholder ones are ignored.
#[test]
fn existing_tags() {
    let rows: &[(FileKind, &str, ExistingTags, Expect)] = &[
        (
            L,
            "Downloads/rec_2024-05-01.mp3",
            tags("Pink Floyd", "", "The Wall", "", Some(1979)),
            (
                Some("Pink Floyd"),
                Some("The Wall"),
                Some(1979),
                None,
                None,
                Tags,
            ),
        ),
        // "Various Artists" as album artist: the track's artist instead.
        (
            T,
            "Downloads/track.mp3",
            tags(
                "Queen",
                "Various Artists",
                "Greatest Hits",
                "Bohemian Rhapsody",
                None,
            ),
            (Some("Queen"), Some("Greatest Hits"), None, None, None, Tags),
        ),
        // The album artist names the album.
        (
            T,
            "x.mp3",
            tags(
                "Queen & David Bowie",
                "Queen",
                "Hot Space",
                "Under Pressure",
                Some(1982),
            ),
            (
                Some("Queen"),
                Some("Hot Space"),
                Some(1982),
                None,
                None,
                Tags,
            ),
        ),
        // Placeholders fall back to the name.
        (
            L,
            "Radiohead - Kid A.mp3",
            tags("Unknown Artist", "", "Track 01", "", None),
            (Some("Radiohead"), Some("Kid A"), None, None, None, FileName),
        ),
        (
            L,
            "Radiohead - Kid A.mp3",
            tags("<unknown>", "", "Álbum desconocido", "", None),
            (Some("Radiohead"), Some("Kid A"), None, None, None, FileName),
        ),
        // Noise in a tag is cleaned like in a name.
        (
            T,
            "x.mp3",
            tags("Pink Floyd", "", "The Wall (Remastered) [Vinyl]", "", None),
            (
                Some("Pink Floyd"),
                Some("The Wall"),
                None,
                Some(Vinyl),
                None,
                Tags,
            ),
        ),
        // A long file's title often reads like its name.
        (
            L,
            "Downloads/videoplayback.mp3",
            tags("", "", "", "Pink Floyd - Animals (1977) [Full Album]", None),
            (
                Some("Pink Floyd"),
                Some("Animals"),
                Some(1977),
                None,
                None,
                Tags,
            ),
        ),
        // The album tag is known: the track's folder is the artist's.
        (
            T,
            "Music/Pink Floyd/03 Mother.mp3",
            tags("", "", "The Wall", "", None),
            (Some("Pink Floyd"), Some("The Wall"), None, None, None, Tags),
        ),
        (
            L,
            "Radiohead - Kid A.mp3",
            tags("", "", "Pista 03", "", None),
            (Some("Radiohead"), Some("Kid A"), None, None, None, FileName),
        ),
        // Equally sure readings: the first place read (the tags) wins.
        (
            L,
            "Pink Floyd - The Wall.mp3",
            tags("", "", "", "Pink Floyd - Animals", None),
            (Some("Pink Floyd"), Some("Animals"), None, None, None, Tags),
        ),
        // Read like the file name, ambiguity included.
        (
            L,
            "Downloads/videoplayback.mp3",
            tags("", "", "", "Taylor Swift - 1989", None),
            (Some("Taylor Swift"), Some("1989"), None, None, None, Tags),
        ),
        // A track's title isn't the album.
        (
            T,
            "Downloads/videoplayback.mp3",
            tags("", "", "", "Pink Floyd - Dogs", None),
            (None, None, None, None, None, HintSource::None),
        ),
        // A year outside any album's is ignored.
        (
            L,
            "x.mp3",
            tags("", "", "", "", Some(0)),
            (None, Some("x"), None, None, None, FileName),
        ),
        // The tags' year beats the name's.
        (
            L,
            "Pink Floyd - The Wall (2011).mp3",
            tags("", "", "", "", Some(1979)),
            (
                Some("Pink Floyd"),
                Some("The Wall"),
                Some(1979),
                None,
                None,
                FileName,
            ),
        ),
    ];
    for (kind, path, tags, want) in rows {
        check(*kind, path, tags, *want);
    }
}

/// The disc tag gives the side only when the set has several discs.
#[test]
fn disc_tags() {
    let disc = |disc, total| ExistingTags {
        disc,
        disc_total: total,
        ..ExistingTags::default()
    };
    let side = |t: ExistingTags| read(T, "x.mp3", &t).side;
    assert_eq!(side(disc(Some(2), None)), Some("Disc 2".into()));
    assert_eq!(side(disc(Some(1), Some(2))), Some("Disc 1".into()));
    assert_eq!(side(disc(Some(1), Some(1))), None);
    assert_eq!(side(disc(Some(1), None)), None);
    assert_eq!(side(disc(Some(0), Some(2))), None);
    // The name's own side wins.
    assert_eq!(
        read(T, "B2 Money.mp3", &disc(Some(2), None)).side,
        Some("B".into())
    );
}

/// Each guess's confidence: tags 90, a name's pair 75, more pieces 65, one piece 45, a folder's album 55 and
/// artist 45, a track's artist 60 and album 55; each other place that agrees adds 10.
#[test]
fn confidence() {
    let conf = |kind, path: &str, t: &ExistingTags| {
        let h = read(kind, path, t);
        (
            h.artist.map(|g| g.confidence),
            h.album.map(|g| g.confidence),
        )
    };
    assert_eq!(
        conf(L, "Pink Floyd - The Wall.mp3", &none()),
        (Some(75), Some(75))
    );
    assert_eq!(
        conf(L, "Pink Floyd - The Wall - Live.mp3", &none()),
        (Some(65), Some(65))
    );
    assert_eq!(conf(L, "The Wall.mp3", &none()), (None, Some(45)));
    // "Artist - 1989" might be "Album - Year": both guesses are unsure.
    assert_eq!(
        conf(L, "Taylor Swift - 1989.mp3", &none()),
        (Some(45), Some(45))
    );
    assert_eq!(
        conf(L, "Pet Shop Boys - Disco 2.mp3", &none()),
        (Some(45), Some(45))
    );
    assert_eq!(
        conf(L, "Nirvana - Nevermind - Track 01.mp3", &none()),
        (Some(75), Some(75))
    );
    assert_eq!(
        conf(L, "Pink Floyd - The Wall/x.mp3", &none()),
        (Some(70), Some(70))
    );
    assert_eq!(
        conf(T, "Pink Floyd/The Wall/03 x.mp3", &none()),
        (Some(45), Some(55))
    );
    assert_eq!(
        conf(T, "Pink Floyd - Mother.mp3", &none()),
        (Some(60), None)
    );
    assert_eq!(
        conf(T, "Pink Floyd - The Wall - 05 - Mother.mp3", &none()),
        (Some(60), Some(55))
    );
    let wall = tags("Pink Floyd", "", "The Wall", "", None);
    assert_eq!(conf(T, "x.mp3", &wall), (Some(90), Some(90)));
    // Name and folder agree.
    assert_eq!(
        conf(
            L,
            "Music/Queen/A Night at the Opera [1975]/Queen - A Night at the Opera.mp3",
            &none()
        ),
        (Some(85), Some(85))
    );
    // Tags, name and folder agree, however they're spelled; capped at 100.
    assert_eq!(
        conf(
            L,
            "Music/PINK FLOYD - the wall/Pink Floyd - The Wall.mp3",
            &wall
        ),
        (Some(100), Some(100))
    );
    // A disagreeing name doesn't lower the tags' guess, and the more confident guess wins.
    let h = read(L, "Pink Floyd - Animals.mp3", &wall);
    assert_eq!(
        h.album,
        Some(Guess {
            text: "The Wall".into(),
            confidence: 90
        })
    );
}

#[test]
fn batch_artists_most_frequent_first() {
    let a = |artist: &str, album_artist: &str| tags(artist, album_artist, "", "", None);
    let files = [
        a("Queen", ""),
        a("The Beatles", ""),
        a("QUEEN", ""),
        a("ABBA", "Various Artists"),
        a("Unknown Artist", ""),
        a("Paul McCartney", "The Beatles"),
        a("", ""),
        a("Pista 1", ""),
        a("Track 2", ""),
    ];
    assert_eq!(batch_artists(&files), ["Queen", "The Beatles", "ABBA"]);
    let more_abba = [&files[..], &[a("ABBA", ""), a("Abba", "")]].concat();
    assert_eq!(batch_artists(&more_abba), ["ABBA", "Queen", "The Beatles"]);
    assert!(batch_artists(&[]).is_empty());
}

#[test]
fn similarity_of_names() {
    let rows: &[(&str, &str, u8)] = &[
        ("The Wall", "the wall", 100),
        ("Beyoncé", "Beyonce", 100),
        ("Simon & Garfunkel", "Simon and Garfunkel", 100),
        ("The Beatles", "Beatles", 100),
        ("Guns N' Roses", "Guns N Roses", 100),
        ("AC/DC", "AC DC", 100),
        ("", "The Wall", 0),
        ("The Wall", "", 0),
        ("A", "B", 0),
    ];
    for (a, b, want) in rows {
        assert_eq!(similarity(a, b), *want, "{a} / {b}");
    }
    assert!(similarity("The Wall", "The Wall (Live)") >= 80);
    // A spelling slip: 6 of 8 letter pairs shared each way.
    assert_eq!(similarity("Pink Floyd", "Pink Floid"), 75);
    // An apostrophe joins its word; a name that is only "The" keeps it.
    assert_eq!(similarity("Don't Stop", "Dont Stop"), 100);
    assert_eq!(similarity("The", "the"), 100);
    // The apostrophe, straight or curly, splits no word: "Don't" is not the word "Don" (30, not the 80 of a held word).
    assert_eq!(similarity("Don't Look Back", "Don"), 30);
    assert_eq!(similarity("Don’t Look Back", "Don"), 30);
    assert!(similarity("Out of It", "Out Of It!") == 100);
    assert!(similarity("Out of It", "Inguz") < 30);
    assert!(similarity("Brad Sucks", "Normandie") < 30);
    assert!(similarity("Senderos de traición", "Senderos de traicion") == 100);
    assert!(similarity("Dark Side of the Moon", "The Dark Side of the Moon") >= 80);
}

#[test]
fn closeness_weighs_each_guess() {
    assert_eq!(closeness(&Hints::default(), "Pink Floyd", "The Wall"), None);
    let h = read(L, "Pink Floyd - The Wall.mp3", &none());
    assert_eq!(closeness(&h, "Pink Floyd", "The Wall"), Some(100));
    // The right artist with another album: about halfway.
    assert!((50..70).contains(&closeness(&h, "Pink Floyd", "Animals").unwrap()));
    assert!(closeness(&h, "Roger Waters", "Amused to Death").unwrap() < 30);
    // A sure tag outweighs an unsure folder.
    let mixed = Hints {
        artist: Some(Guess {
            text: "Pink Floyd".into(),
            confidence: 90,
        }),
        album: Some(Guess {
            text: "Zzz".into(),
            confidence: 10,
        }),
        ..Hints::default()
    };
    assert!(closeness(&mixed, "Pink Floyd", "The Wall").unwrap() >= 85);
    // A batch's artists stand in for a missing artist.
    let batch = Hints {
        artists_in_batch: vec!["Queen".into(), "ABBA".into()],
        ..Hints::default()
    };
    assert_eq!(closeness(&batch, "ABBA", "Arrival"), Some(100));
    assert_eq!(closeness(&batch, "Zz Top", "Eliminator"), Some(0));
}

/// R07's finding: MusicBrainz's TOC lookup for Out of It gave 19 releases, only some of the right group. The
/// hints from the file name put the right group's releases first, keeping the lookup's order among them.
#[test]
fn rank_puts_the_named_release_first() {
    let toc: serde_json::Value =
        serde_json::from_str(include_str!("../src/musicbrainz/fixtures/toc-outofit.json")).unwrap();
    let mut releases: Vec<(String, String, String)> = toc["releases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let artist: String = r["artist-credit"]
                .as_array()
                .map(|cs| {
                    cs.iter()
                        .map(|c| {
                            format!(
                                "{}{}",
                                c["name"].as_str().unwrap_or(""),
                                c["joinphrase"].as_str().unwrap_or("")
                            )
                        })
                        .collect()
                })
                .unwrap_or_default();
            (
                artist,
                r["title"].as_str().unwrap().to_string(),
                r["id"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let right: Vec<String> = releases
        .iter()
        .filter(|(a, t, _)| a == "Brad Sucks" && t == "Out of It")
        .map(|(_, _, id)| id.clone())
        .collect();
    assert_eq!(right.len(), 5);
    assert_ne!(
        releases[2].1, "Out of It",
        "the fixture mixes the right group with others"
    );

    let hints = read(
        L,
        "Music/Brad Sucks - Out of It (2008) [Full Album].mp3",
        &none(),
    );
    rank(&hints, &mut releases, |(a, t, _)| (a.as_str(), t.as_str()));
    let first: Vec<&String> = releases.iter().take(5).map(|(_, _, id)| id).collect();
    assert_eq!(first, right.iter().collect::<Vec<_>>());

    // Without hints nothing moves.
    let before = releases.clone();
    releases.reverse();
    let reversed = releases.clone();
    rank(&Hints::default(), &mut releases, |(a, t, _)| {
        (a.as_str(), t.as_str())
    });
    assert_eq!(releases, reversed);
    assert_ne!(releases, before);
}
