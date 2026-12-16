//! The MusicBrainz and Cover Art Archive client (core/src/musicbrainz) against recorded answers served by a local test
//! server, and one opt-in live test: `cargo test -p hrx-core --test musicbrainz -- --ignored` (about a minute at
//! MusicBrainz's 1 request a second).

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use hrx_core::model::CoverSize;
use hrx_core::musicbrainz::{MusicBrainz, MusicBrainzError};
use hrx_core::net::{Connectivity, Net, NetConfig, NetError, Network};

const SEARCH: &str = include_str!("../src/musicbrainz/fixtures/search-outofit.json");
const OUT_OF_IT: &str = include_str!("../src/musicbrainz/fixtures/rel-outofit.json");
const OK_COMPUTER_VINYL: &str = include_str!("../src/musicbrainz/fixtures/rel-okc-vinyl.json");
const TOC: &str = include_str!("../src/musicbrainz/fixtures/toc-outofit.json");
const TOC_NONE: &str = include_str!("../src/musicbrainz/fixtures/toc-none.json");
const MISSING: &str = include_str!("../src/musicbrainz/fixtures/rel-missing.json");

const OUT_OF_IT_ID: &str = "49f17519-45ae-4ad9-bc7a-28afd7e97141";
const OK_COMPUTER_VINYL_ID: &str = "541a0976-ca45-3c0f-89e5-26bc376f58d1";

/// One answer: status, extra header lines, body.
type Reply = (u16, String, Vec<u8>);

/// A local server answering every GET with `answer(path and query)`. It records each request's target.
struct Server {
    url: String,
    targets: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn start(answer: impl Fn(&str) -> Reply + Send + Sync + 'static) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let targets = Arc::new(Mutex::new(Vec::new()));
        let (targets2, answer) = (targets.clone(), Arc::new(answer));
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut first = String::new();
                reader.read_line(&mut first).unwrap();
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                        break;
                    }
                }
                let target = first.split(' ').nth(1).unwrap_or("").to_string();
                let (status, headers, body) = answer(&target);
                targets2.lock().unwrap().push(target);
                let mut out = stream;
                let _ = write!(
                    out,
                    "HTTP/1.1 {status} X\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = out.write_all(&body);
            }
        });
        Server { url, targets }
    }

    fn targets(&self) -> Vec<String> {
        self.targets.lock().unwrap().clone()
    }
}

fn json(body: &str) -> Reply {
    (200, String::new(), body.as_bytes().to_vec())
}

struct Fixed(Network);

impl Connectivity for Fixed {
    fn network(&self) -> Network {
        self.0
    }
}

/// A queue with no limit on the test server and a cache folder that goes when the test ends.
struct TestNet {
    net: Arc<Net>,
    dir: PathBuf,
}

impl Drop for TestNet {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn test_net(name: &str, network: Network) -> TestNet {
    let dir = std::env::temp_dir().join(format!("hrx-mb-{name}-{}", std::process::id()));
    let mut c = NetConfig::new("0.1.7", dir.clone());
    c.limits.clear();
    c.first_retry_wait = Duration::from_millis(10);
    c.max_retries = 1;
    c.timeout = Duration::from_secs(5);
    TestNet {
        net: Arc::new(Net::new(c, Arc::new(Fixed(network)))),
        dir,
    }
}

fn client(net: &TestNet, server: &Server) -> MusicBrainz {
    MusicBrainz::new(net.net.clone()).with_urls(&format!("{}/ws/2", server.url), &server.url)
}

#[test]
fn a_release_comes_with_its_tracks_label_barcode_and_genres() {
    let server = Server::start(|_| json(OUT_OF_IT));
    let net = test_net("release", Network::Wifi);
    let r = client(&net, &server).release(OUT_OF_IT_ID).unwrap();

    assert_eq!(
        server.targets(),
        [format!(
            "/ws/2/release/{OUT_OF_IT_ID}?inc=recordings+artist-credits+labels+release-groups+isrcs+genres+tags&fmt=json"
        )]
    );
    assert_eq!(r.id, OUT_OF_IT_ID);
    assert_eq!(
        (r.title.as_str(), r.artist.as_str()),
        ("Out of It", "Brad Sucks")
    );
    assert_eq!(r.artists[0].id, "9c070e4f-28c1-4b98-b371-d8514c31ba55");
    assert_eq!(r.date.as_deref(), Some("2008-09-08"));
    assert_eq!(r.year, Some(2008));
    assert_eq!(r.country.as_deref(), Some("CA"));
    assert_eq!(r.status.as_deref(), Some("Official"));
    assert_eq!(r.barcode.as_deref(), Some("625989600623"));
    assert_eq!(r.labels.len(), 1);
    assert_eq!(r.labels[0].name.as_deref(), Some("Magnatune"));
    assert_eq!(r.labels[0].catalog_number, None);
    assert_eq!(r.release_group.id, "16f30346-886a-3144-9377-cbfceb32fd34");
    assert_eq!(r.release_group.kind.as_deref(), Some("Album"));
    assert_eq!(
        r.release_group.first_release_date.as_deref(),
        Some("2008-09-08")
    );
    // The release has no genres of its own: its group's, most voted first.
    assert_eq!(r.genres[0], "rock");
    assert!(r.genres.contains(&"indie rock".to_string()));
    assert_eq!(r.tags, ["creativecommons"]);
    // This CD has no cover on the Cover Art Archive (its digital releases do).
    assert_eq!(r.has_front_cover, Some(false));
    assert_eq!(r.score, None);

    assert_eq!(r.media.len(), 1);
    let m = &r.media[0];
    assert_eq!(
        (m.position, m.format.as_deref(), m.track_count),
        (1, Some("CD"), 10)
    );
    assert_eq!(m.tracks.len(), 10);
    let t = &m.tracks[0];
    assert_eq!(t.id, "82bb1433-4fff-34c7-b688-a79a68fdd0d5");
    assert_eq!(t.recording_id, "4aa9c056-0ef6-494e-8291-bf4706d56561");
    assert_eq!((t.position, t.number.as_str()), (1, "1"));
    assert_eq!(t.title, "Dropping Out of School");
    assert_eq!(t.artist, "Brad Sucks");
    assert_eq!(t.length_ms, Some(225_040));
    assert_eq!(t.isrcs, ["USHM80845977"]);
    assert!(m.tracks.iter().all(|t| t.length_ms.is_some()));
}

#[test]
fn a_vinyl_release_keeps_its_sides_and_records() {
    let server = Server::start(|_| json(OK_COMPUTER_VINYL));
    let net = test_net("vinyl", Network::Wifi);
    let r = client(&net, &server).release(OK_COMPUTER_VINYL_ID).unwrap();

    assert_eq!(r.media.len(), 2);
    assert!(r
        .media
        .iter()
        .all(|m| m.format.as_deref() == Some("12\" Vinyl")));
    let numbers: Vec<&str> = r
        .media
        .iter()
        .flat_map(|m| m.tracks.iter().map(|t| t.number.as_str()))
        .collect();
    assert_eq!(
        numbers,
        ["A1", "A2", "A3", "B1", "B2", "B3", "C1", "C2", "C3", "C4", "D1", "D2"]
    );
    assert_eq!(r.media[1].position, 2);
    let airbag = &r.media[0].tracks[0];
    assert_eq!(
        (airbag.title.as_str(), airbag.length_ms),
        ("Airbag", Some(284_000))
    );
    assert_eq!(airbag.isrcs, ["GBAYE9701274", "GBBKS1700107"]);
    assert_eq!(r.labels[0].name.as_deref(), Some("Parlophone"));
    assert_eq!(r.labels[0].catalog_number.as_deref(), Some("NODATA 02"));
    assert_eq!(r.barcode.as_deref(), Some("724385522918"));
    assert_eq!(
        r.release_group.first_release_date.as_deref(),
        Some("1997-05-21")
    );
    assert!(r.genres.contains(&"art rock".to_string()));
}

#[test]
fn a_release_is_fetched_once_then_kept() {
    let server = Server::start(|_| json(OUT_OF_IT));
    let net = test_net("cached", Network::Wifi);
    let mb = client(&net, &server);
    assert!(mb.cached_release(OUT_OF_IT_ID).is_err());
    assert!(server.targets().is_empty());
    let first = mb.release(OUT_OF_IT_ID).unwrap();
    assert_eq!(mb.cached_release(OUT_OF_IT_ID).unwrap(), first);
    assert_eq!(mb.release(OUT_OF_IT_ID).unwrap(), first);
    assert_eq!(server.targets().len(), 1);
}

#[test]
fn an_unknown_release_is_not_found() {
    let server = Server::start(|_| (404, String::new(), MISSING.as_bytes().to_vec()));
    let net = test_net("missing", Network::Wifi);
    let id = "5d3a6f0e-1b2c-4d5e-8f90-123456789abc";
    assert_eq!(
        client(&net, &server).release(id),
        Err(MusicBrainzError::NotFound { id: id.into() })
    );
}

#[test]
fn a_bad_id_sends_nothing() {
    let server = Server::start(|_| json(OUT_OF_IT));
    let net = test_net("bad-id", Network::Wifi);
    let mb = client(&net, &server);
    assert!(matches!(
        mb.release("../search?query=x"),
        Err(MusicBrainzError::BadId { .. })
    ));
    assert!(matches!(
        mb.front_cover("nope", CoverSize::Px500),
        Err(MusicBrainzError::BadId { .. })
    ));
    assert!(server.targets().is_empty());
}

#[test]
fn an_unreadable_answer_says_so() {
    let server = Server::start(|_| json("<html>busy</html>"));
    let net = test_net("unreadable", Network::Wifi);
    assert!(matches!(
        client(&net, &server).release(OUT_OF_IT_ID),
        Err(MusicBrainzError::BadAnswer { .. })
    ));
}

#[test]
fn a_busy_musicbrainz_waits_in_the_queue() {
    let server = Server::start(|_| {
        (
            503,
            String::new(),
            br#"{"error": "The MusicBrainz web server is currently busy."}"#.to_vec(),
        )
    });
    let net = test_net("busy", Network::Wifi);
    let e = client(&net, &server).release(OUT_OF_IT_ID).unwrap_err();
    assert!(e.retries(), "{e:?}");
    assert_eq!(server.targets().len(), 2, "the first try and one retry");
}

#[test]
fn offline_nothing_is_sent() {
    let server = Server::start(|_| json(SEARCH));
    let net = test_net("offline", Network::None);
    assert_eq!(
        client(&net, &server).search(Some("Brad Sucks"), Some("Out of It")),
        Err(MusicBrainzError::Net(NetError::Offline))
    );
    assert!(server.targets().is_empty());
}

#[test]
fn a_search_quotes_both_hints_and_keeps_the_scores() {
    let server = Server::start(|_| json(SEARCH));
    let net = test_net("search", Network::Wifi);
    let found = client(&net, &server)
        .search(Some(" Brad Sucks "), Some("Out of It"))
        .unwrap();

    assert_eq!(
        server.targets(),
        ["/ws/2/release?query=release%3A%22Out%20of%20It%22%20AND%20artist%3A%22Brad%20Sucks%22&limit=25&fmt=json"]
    );
    assert_eq!(found.len(), 5);
    assert!(found.iter().all(|r| r.score == Some(100)));
    let cd = found.iter().find(|r| r.id == OUT_OF_IT_ID).unwrap();
    assert_eq!(cd.media[0].format.as_deref(), Some("CD"));
    assert_eq!(cd.media[0].track_count, 10);
    assert!(cd.media[0].tracks.is_empty());
    assert_eq!(cd.release_group.id, "16f30346-886a-3144-9377-cbfceb32fd34");
    assert_eq!(cd.labels[0].name.as_deref(), Some("Magnatune"));
    assert_eq!(cd.has_front_cover, None);
}

#[test]
fn a_search_orders_by_score_and_escapes_quotes() {
    let body = r#"{"releases": [
        {"id": "a", "title": "Low", "score": 60},
        {"id": "b", "title": "High", "score": 95},
        {"id": "c", "title": "None"}]}"#;
    let server = Server::start(move |_| json(body));
    let net = test_net("order", Network::Wifi);
    let found = client(&net, &server)
        .search(None, Some(r#"The "Best" \ Of"#))
        .unwrap();
    let ids: Vec<&str> = found.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["b", "a", "c"]);
    assert_eq!(
        server.targets(),
        ["/ws/2/release?query=release%3A%22The%20%5C%22Best%5C%22%20%5C%5C%20Of%22&limit=25&fmt=json"]
    );
}

#[test]
fn a_search_without_hints_sends_nothing() {
    let server = Server::start(|_| json(SEARCH));
    let net = test_net("no-hints", Network::Wifi);
    let mb = client(&net, &server);
    assert_eq!(mb.search(None, None), Ok(Vec::new()));
    assert_eq!(mb.search(Some("  "), Some("")), Ok(Vec::new()));
    assert!(server.targets().is_empty());
}

#[test]
fn a_toc_lookup_sends_the_lengths_as_sectors_for_any_media() {
    let server = Server::start(|_| json(TOC));
    let net = test_net("toc", Network::Wifi);
    let found = client(&net, &server)
        .toc_lookup(&[10_000, 20_000, 30_000])
        .unwrap();

    assert_eq!(
        server.targets(),
        ["/ws/2/discid/-?toc=1+3+4650+150+900+2400&media-format=all&inc=artist-credits+release-groups&fmt=json"]
    );
    assert_eq!(found.len(), 14);
    assert!(found
        .iter()
        .any(|r| r.release_group.id == "16f30346-886a-3144-9377-cbfceb32fd34"));
    let digital = found
        .iter()
        .find(|r| r.id == "064dbf15-3ef8-3fe2-8b56-3b9287c61e17")
        .unwrap();
    assert_eq!(digital.artist, "Brad Sucks");
    assert_eq!(digital.media[0].format.as_deref(), Some("Digital Media"));
    assert_eq!(digital.media[0].track_count, 10);
    assert_eq!(digital.has_front_cover, Some(true));
    assert_eq!(digital.country.as_deref(), Some("XW"));
}

#[test]
fn a_toc_lookup_that_matches_nothing_finds_no_releases() {
    // MusicBrainz answers a miss with 200 and an empty list (recorded), not a 404.
    let server = Server::start(|_| json(TOC_NONE));
    let net = test_net("toc-none", Network::Wifi);
    assert_eq!(
        client(&net, &server).toc_lookup(&[200_000; 41]),
        Ok(Vec::new())
    );
}

#[test]
fn a_toc_lookup_needs_one_to_99_lengths() {
    let server = Server::start(|_| json(TOC));
    let net = test_net("toc-count", Network::Wifi);
    let mb = client(&net, &server);
    assert_eq!(
        mb.toc_lookup(&[]),
        Err(MusicBrainzError::BadTrackCount { count: 0 })
    );
    assert_eq!(
        mb.toc_lookup(&[60_000; 100]),
        Err(MusicBrainzError::BadTrackCount { count: 100 })
    );
    assert!(server.targets().is_empty());
}

#[test]
fn a_front_cover_follows_the_archive_redirect_at_each_size() {
    let server = Server::start(|target| {
        if let Some(rest) = target.strip_prefix("/release/") {
            let name = rest.rsplit('/').next().unwrap();
            (307, format!("Location: /images/{name}.jpg\r\n"), Vec::new())
        } else {
            (
                200,
                "Content-Type: image/jpeg\r\n".into(),
                target.as_bytes().to_vec(),
            )
        }
    });
    let net = test_net("cover", Network::Wifi);
    let mb = client(&net, &server);
    for (size, name) in [
        (CoverSize::Px250, "front-250"),
        (CoverSize::Px500, "front-500"),
        (CoverSize::Px1200, "front-1200"),
        (CoverSize::Original, "front"),
    ] {
        let image = mb.front_cover(OUT_OF_IT_ID, size).unwrap().unwrap();
        assert_eq!(image, format!("/images/{name}.jpg").into_bytes());
    }
    // Asked again: from the cache.
    let before = server.targets().len();
    mb.front_cover(OUT_OF_IT_ID, CoverSize::Px500).unwrap();
    assert_eq!(server.targets().len(), before);
    assert!(server
        .targets()
        .contains(&format!("/release/{OUT_OF_IT_ID}/front-1200")));
}

#[test]
fn a_release_without_a_cover_has_none() {
    let server = Server::start(|_| (404, String::new(), b"Not Found".to_vec()));
    let net = test_net("no-cover", Network::Wifi);
    assert_eq!(
        client(&net, &server).front_cover(OUT_OF_IT_ID, CoverSize::Px500),
        Ok(None)
    );
}

/// The proof's five albums (proof/toc.py, docs/proof.md): each is searched by artist and album, the first official
/// single-medium release with every length known is fetched, and its lengths, each moved by up to 5 s, must bring
/// back a release of the same release group from the TOC lookup. The Slip's archive.org files aren't kept, so it
/// uses MusicBrainz's lengths like the others.
#[test]
#[ignore = "live: calls musicbrainz.org and coverartarchive.org"]
fn live_the_proofs_albums_are_found_from_their_lengths() {
    let dir = std::env::temp_dir().join(format!("hrx-mb-live-{}", std::process::id()));
    let net = TestNet {
        net: Arc::new(Net::new(
            NetConfig::new("0.1.7", dir.clone()),
            Arc::new(Fixed(Network::Wifi)),
        )),
        dir,
    };
    let mb = MusicBrainz::new(net.net.clone());
    // A fixed series in place of random errors, so a failure repeats: -5, -3.75 … +5 s.
    let errors_ms: Vec<i64> = (0..9).map(|i| -5_000 + i * 1_250).collect();
    let mut missed = Vec::new();
    for (artist, album) in [
        ("Nine Inch Nails", "The Slip"),
        ("Radiohead", "OK Computer"),
        ("Daft Punk", "Discovery"),
        ("Brad Sucks", "Out of It"),
        ("Nine Inch Nails", "Ghosts I-IV"),
    ] {
        let hits = mb.search(Some(artist), Some(album)).unwrap();
        let release = hits
            .iter()
            .filter(|r| r.status.as_deref() == Some("Official") && r.media.len() == 1)
            .take(5)
            .map(|r| mb.release(&r.id).unwrap())
            .find(|r| r.media[0].tracks.iter().all(|t| t.length_ms.is_some()))
            .unwrap_or_else(|| panic!("{artist} - {album}: no release with every length"));
        let lengths: Vec<u64> = release.media[0]
            .tracks
            .iter()
            .zip(errors_ms.iter().cycle())
            .map(|(t, e)| (t.length_ms.unwrap() as i64 + e).max(1_000) as u64)
            .collect();
        let found = mb.toc_lookup(&lengths).unwrap();
        let right = found
            .iter()
            .filter(|r| r.release_group.id == release.release_group.id)
            .count();
        println!(
            "{artist} - {album}: {} tracks, {} releases back, {right} of the right release group",
            lengths.len(),
            found.len()
        );
        if right == 0 {
            missed.push(format!("{artist} - {album}"));
        }
        if release.has_front_cover == Some(true) {
            let cover = mb
                .front_cover(&release.id, CoverSize::Px250)
                .unwrap()
                .expect("the release says it has a front cover");
            assert!(
                cover.starts_with(&[0xFF, 0xD8]) || cover.starts_with(b"\x89PNG"),
                "{artist} - {album}: the cover isn't a JPEG or PNG"
            );
        }
    }
    assert!(
        missed.is_empty(),
        "not found from their lengths: {missed:?}"
    );
}
