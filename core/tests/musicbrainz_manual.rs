//! Searching by hand (core/src/musicbrainz/search.rs and cover.rs) against recorded answers served by a local test
//! server: every query route, paging, a leading-zero barcode, a late reply after a hand edit, the network settings,
//! and cover search with missing art, a busy archive and a picture that isn't one.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use hrx_core::model::CoverSize;
use hrx_core::musicbrainz::cover::CoverImage;
use hrx_core::musicbrainz::search::{Query, Searches};
use hrx_core::musicbrainz::{MusicBrainz, MusicBrainzError};
use hrx_core::net::{Connectivity, Net, NetConfig, NetError, Network};

const SEARCH: &str = include_str!("../src/musicbrainz/fixtures/search-outofit.json");
const BARCODE: &str = include_str!("../src/musicbrainz/fixtures/search-barcode-nevermind.json");
const SONG: &str = include_str!("../src/musicbrainz/fixtures/recording-making-me-nervous.json");
const OUT_OF_IT: &str = include_str!("../src/musicbrainz/fixtures/rel-outofit.json");
const COVERS: &str = include_str!("../src/musicbrainz/fixtures/caa-nevermind-vinyl.json");

const OUT_OF_IT_ID: &str = "49f17519-45ae-4ad9-bc7a-28afd7e97141";
const NEVERMIND_ID: &str = "0fb1bdd3-1443-4569-943f-fc69c6424f99";

type Reply = (u16, String, Vec<u8>);

/// A local server answering every GET with `answer(path and query)`, recording each request's target.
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
                targets2.lock().unwrap().push(target.clone());
                let (status, headers, body) = answer(&target);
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

fn status(code: u16) -> Reply {
    (code, String::new(), b"<html>no</html>".to_vec())
}

struct Fixed(Network);

impl Connectivity for Fixed {
    fn network(&self) -> Network {
        self.0
    }
}

struct TestNet {
    net: Arc<Net>,
    dir: PathBuf,
}

impl Drop for TestNet {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn test_net(name: &str, network: Network, wifi_only: bool) -> TestNet {
    let dir = std::env::temp_dir().join(format!("hrx-mbm-{name}-{}", std::process::id()));
    let mut c = NetConfig::new("0.1.7", dir.clone());
    c.limits.clear();
    c.first_retry_wait = Duration::from_millis(10);
    c.max_retries = 1;
    c.timeout = Duration::from_secs(5);
    c.wifi_only = wifi_only;
    TestNet {
        net: Arc::new(Net::new(c, Arc::new(Fixed(network)))),
        dir,
    }
}

fn client(net: &TestNet, server: &Server) -> MusicBrainz {
    MusicBrainz::new(net.net.clone()).with_urls(&format!("{}/ws/2", server.url), &server.url)
}

fn query(f: impl FnOnce(&mut Query)) -> Query {
    let mut q = Query::default();
    f(&mut q);
    q
}

/// A PNG header of `w` × `h`.
fn png(w: u32, h: u32) -> Vec<u8> {
    let mut b = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR".to_vec();
    b.extend(w.to_be_bytes());
    b.extend(h.to_be_bytes());
    b.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
    b
}

#[test]
fn a_barcode_search_keeps_the_leading_zero_and_shows_each_editions_facts() {
    let server = Server::start(|_| json(BARCODE));
    let net = test_net("barcode", Network::Wifi, false);
    let s = Searches::new();
    let page = client(&net, &server)
        .search_page(
            &query(|q| q.barcode = " 0 93624-969556 ".into()),
            0,
            &s,
            s.begin(),
        )
        .unwrap();
    assert_eq!(
        server.targets(),
        ["/ws/2/release?query=barcode%3A%22093624969556%22&limit=25&offset=0&fmt=json"]
    );
    assert_eq!((page.total, page.offset, page.editions.len()), (2, 0, 2));
    let e = &page.editions[0];
    assert_eq!(e.id, NEVERMIND_ID);
    assert_eq!(
        (e.title.as_str(), e.artist.as_str()),
        ("Nevermind", "Nirvana")
    );
    assert_eq!(e.barcode.as_deref(), Some("093624969556"));
    assert_eq!((e.year, e.country.as_deref()), (Some(2009), Some("US")));
    assert_eq!(e.format.as_deref(), Some("12\" Vinyl"));
    assert_eq!(
        e.label.as_deref(),
        Some("Universal Music Special Markets / Org Music")
    );
    assert_eq!(e.catalog_number.as_deref(), Some("B0012766-01 / ORG 032"));
    assert_eq!((e.discs, e.tracks), (1, 12));
    assert!(page.songs.is_empty());
}

#[test]
fn artist_and_album_list_editions_page_by_page_and_artist_alone_lists_that_artists() {
    let server = Server::start(|_| json(SEARCH));
    let net = test_net("editions", Network::Wifi, false);
    let mb = client(&net, &server);
    let s = Searches::new();
    let page = mb
        .search_page(
            &query(|q| {
                q.artist = "Brad Sucks".into();
                q.album = "Out of It".into();
            }),
            25,
            &s,
            s.begin(),
        )
        .unwrap();
    assert_eq!(page.offset, 25);
    assert!(!page.editions.is_empty());
    assert!(page.editions.iter().all(|e| e.title == "Out of It"));
    mb.search_page(&query(|q| q.artist = "Brad Sucks".into()), 0, &s, s.begin())
        .unwrap();
    // Nothing filled: nothing sent.
    let empty = mb
        .search_page(&query(|q| q.artist = "  ".into()), 0, &s, s.begin())
        .unwrap();
    assert!(empty.editions.is_empty() && empty.total == 0);
    assert_eq!(
        server.targets(),
        [
            "/ws/2/release?query=release%3A%22Out%20of%20It%22%20AND%20artist%3A%22Brad%20Sucks%22&limit=25&offset=25&fmt=json",
            "/ws/2/release?query=artist%3A%22Brad%20Sucks%22&limit=25&offset=0&fmt=json",
        ]
    );
}

#[test]
fn a_song_search_finds_recordings_and_where_each_sits_on_its_editions() {
    let server = Server::start(|_| json(SONG));
    let net = test_net("song", Network::Wifi, false);
    let s = Searches::new();
    let page = client(&net, &server)
        .search_page(
            &query(|q| {
                q.song = "Making Me Nervous".into();
                q.artist = "Brad Sucks".into();
            }),
            0,
            &s,
            s.begin(),
        )
        .unwrap();
    assert_eq!(
        server.targets(),
        ["/ws/2/recording?query=recording%3A%22Making%20Me%20Nervous%22%20AND%20artist%3A%22Brad%20Sucks%22&limit=25&offset=0&fmt=json"]
    );
    assert_eq!(page.total, 15);
    assert!(page.editions.is_empty());
    let song = page
        .songs
        .iter()
        .find(|s| s.recording_id == "49f5ac57-f1c7-4677-b9aa-ffcdb5b595f8")
        .unwrap();
    assert_eq!(
        (song.title.as_str(), song.artist.as_str()),
        ("Making Me Nervous", "Brad Sucks")
    );
    let a = &song.appearances[0];
    assert_eq!(a.release_title, "WSIC: Soft Rock");
    // The 11th track: the medium's track offset is 10.
    assert_eq!(
        (a.disc, a.track, a.number.as_str(), a.tracks_on_disc),
        (1, 11, "11", 14)
    );
    assert_eq!(a.discs, 1);
    assert_eq!(a.kind.as_deref(), Some("Album"));
    let six = page
        .songs
        .iter()
        .find(|s| s.recording_id == "d8ce325b-688d-42c8-8adc-cb2fc697344e")
        .unwrap();
    assert_eq!(six.appearances.len(), 6);
}

#[test]
fn a_pasted_link_goes_straight_to_the_edition_and_a_bad_one_sends_nothing() {
    let server = Server::start(|_| json(OUT_OF_IT));
    let net = test_net("link", Network::Wifi, false);
    let mb = client(&net, &server);
    let s = Searches::new();
    let link = format!("https://musicbrainz.org/release/{OUT_OF_IT_ID}?tab=cover");
    let page = mb
        .search_page(
            &query(|q| {
                q.link = link;
                q.artist = "ignored".into();
            }),
            0,
            &s,
            s.begin(),
        )
        .unwrap();
    assert_eq!((page.total, page.editions[0].tracks), (1, 10));
    // The tracklist on selection comes from the cache: no second request.
    let r = mb.edition(OUT_OF_IT_ID, &s, s.begin()).unwrap();
    assert_eq!(r.media[0].tracks.len(), 10);
    assert_eq!(server.targets().len(), 1);

    for bad in [
        query(|q| q.link = "https://example.com/release/x".into()),
        query(|q| q.barcode = "09x".into()),
    ] {
        assert!(matches!(
            mb.search_page(&bad, 0, &s, s.begin()),
            Err(MusicBrainzError::BadLink { .. } | MusicBrainzError::BadBarcode { .. })
        ));
    }
    assert_eq!(server.targets().len(), 1);
}

#[test]
fn a_reply_arriving_after_a_hand_edit_or_a_newer_search_is_dropped() {
    let searches = Arc::new(Searches::new());
    let edit = searches.clone();
    // The user edits the draft while the answer is on its way.
    let server = Server::start(move |_| {
        edit.hand_edit();
        json(BARCODE)
    });
    let net = test_net("late", Network::Wifi, false);
    let mb = client(&net, &server);
    let q = query(|q| q.barcode = "093624969556".into());
    assert_eq!(
        mb.search_page(&q, 0, &searches, searches.begin()),
        Err(MusicBrainzError::Superseded)
    );
    // A ticket already stale sends nothing at all.
    let old = searches.begin();
    let _newer = searches.begin();
    assert_eq!(
        mb.search_page(&q, 0, &searches, old),
        Err(MusicBrainzError::Superseded)
    );
    assert_eq!(
        mb.edition(OUT_OF_IT_ID, &searches, old),
        Err(MusicBrainzError::Superseded)
    );
    assert_eq!(server.targets().len(), 1);
}

#[test]
fn searches_follow_the_network_settings() {
    let server = Server::start(|_| json(BARCODE));
    let q = query(|q| q.barcode = "093624969556".into());
    let s = Searches::new();
    let offline = test_net("offline", Network::None, false);
    assert_eq!(
        client(&offline, &server).search_page(&q, 0, &s, s.begin()),
        Err(MusicBrainzError::Net(NetError::Offline))
    );
    let mobile = test_net("mobile", Network::Other, true);
    assert_eq!(
        client(&mobile, &server).search_page(&q, 0, &s, s.begin()),
        Err(MusicBrainzError::Net(NetError::WaitingForWifi))
    );
    assert!(server.targets().is_empty());
}

#[test]
fn cover_search_lists_an_editions_pictures_and_fetches_the_chosen_one_once() {
    let server = Server::start(|t| match t {
        t if t == format!("/release/{NEVERMIND_ID}") => json(COVERS),
        t if t.ends_with("-250.jpg") => (200, String::new(), png(250, 250)),
        t if t.ends_with("-1200.jpg") => (200, String::new(), png(1200, 1200)),
        t if t.ends_with("/front-500") => (200, String::new(), png(500, 500)),
        _ => status(404),
    });
    let net = test_net("covers", Network::Wifi, false);
    let mb = client(&net, &server);
    let s = Searches::new();
    let images = mb.cover_images(NEVERMIND_ID, &s, s.begin()).unwrap();
    assert!(images.len() >= 2);
    assert_eq!(
        images[0],
        CoverImage {
            id: "45224054828".into(),
            front: true,
            types: vec!["Front".into()],
            comment: None,
            extension: Some("jpg".into()),
        }
    );
    assert!(images[1..].iter().all(|i| !i.front));

    let thumb = mb
        .cover_thumbnail(NEVERMIND_ID, Some(&images[1]), &s, s.begin())
        .unwrap()
        .unwrap();
    assert_eq!(thumb, png(250, 250));
    let cover = mb
        .fetch_cover(
            NEVERMIND_ID,
            Some(&images[0]),
            CoverSize::Px1200,
            &s,
            s.begin(),
        )
        .unwrap()
        .unwrap();
    assert_eq!((cover.kind, cover.width, cover.height), ("png", 1200, 1200));
    // Fetched once: the second time comes from the cache.
    mb.fetch_cover(
        NEVERMIND_ID,
        Some(&images[0]),
        CoverSize::Px1200,
        &s,
        s.begin(),
    )
    .unwrap();
    let front = mb
        .fetch_cover(NEVERMIND_ID, None, CoverSize::Px500, &s, s.begin())
        .unwrap()
        .unwrap();
    assert_eq!(front.width, 500);
    assert_eq!(
        server.targets(),
        [
            format!("/release/{NEVERMIND_ID}"),
            format!("/release/{NEVERMIND_ID}/{}-250.jpg", images[1].id),
            format!("/release/{NEVERMIND_ID}/45224054828-1200.jpg"),
            format!("/release/{NEVERMIND_ID}/front-500"),
        ]
    );
}

#[test]
fn missing_art_a_busy_archive_and_a_non_picture_leave_the_cover_alone() {
    let server = Server::start(|t| match t {
        t if t.ends_with("/front-500") => {
            (200, String::new(), b"<html>not a picture</html>".to_vec())
        }
        t if t.contains("/busy")
            || t.starts_with("/release/0fb1bdd3-1443-4569-943f-fc69c6424f99/front") =>
        {
            status(503)
        }
        _ => status(404),
    });
    let net = test_net("no-art", Network::Wifi, false);
    let mb = client(&net, &server);
    let s = Searches::new();
    assert_eq!(mb.cover_images(OUT_OF_IT_ID, &s, s.begin()), Ok(Vec::new()));
    assert_eq!(
        mb.fetch_cover(OUT_OF_IT_ID, None, CoverSize::Px250, &s, s.begin()),
        Ok(None)
    );
    assert_eq!(
        mb.fetch_cover(OUT_OF_IT_ID, None, CoverSize::Px500, &s, s.begin()),
        Err(MusicBrainzError::BadCover)
    );
    // 503: the queue retries, then reports the archive busy; the caller keeps the draft's cover.
    let busy = mb.fetch_cover(NEVERMIND_ID, None, CoverSize::Original, &s, s.begin());
    assert!(matches!(busy, Err(ref e) if e.retries()), "{busy:?}");
    let original_unknown = CoverImage {
        id: "1".into(),
        front: true,
        types: Vec::new(),
        comment: None,
        extension: None,
    };
    assert_eq!(
        mb.fetch_cover(
            NEVERMIND_ID,
            Some(&original_unknown),
            CoverSize::Original,
            &s,
            s.begin()
        ),
        Err(MusicBrainzError::BadCover)
    );
    let bad_id = CoverImage {
        id: "../x".into(),
        ..original_unknown
    };
    assert!(matches!(
        mb.fetch_cover(NEVERMIND_ID, Some(&bad_id), CoverSize::Px250, &s, s.begin()),
        Err(MusicBrainzError::BadId { .. })
    ));
}
