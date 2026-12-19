//! The LRCLIB client (core/src/lyrics) against a local test server that answers as LRCLIB does
//! (https://lrclib.net/docs.txt). No test reaches the network.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use hrx_core::lyrics::{Lrclib, Outcome, Query};
use hrx_core::net::{Connectivity, Net, NetConfig, Network};

/// One request as the server saw it.
#[derive(Clone, Debug)]
struct Seen {
    path: String,
    query: Vec<(String, String)>,
    user_agent: String,
}

impl Seen {
    fn get(&self, k: &str) -> Option<&str> {
        self.query
            .iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.as_str())
    }
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' => {
                out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
                i += 2;
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8(out).unwrap()
}

/// (status, extra headers, body).
type Reply = (u16, &'static str, String);

struct Server {
    url: String,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl Server {
    fn start(answer: impl Fn(&Seen, usize) -> Reply + Send + Sync + 'static) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let seen2 = seen.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut first = String::new();
                reader.read_line(&mut first).unwrap();
                let mut user_agent = String::new();
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                        break;
                    }
                    if let Some((k, v)) = h.trim_end().split_once(':') {
                        if k.eq_ignore_ascii_case("user-agent") {
                            user_agent = v.trim().to_string();
                        }
                    }
                }
                let target = first.split(' ').nth(1).unwrap_or("");
                let (path, q) = target.split_once('?').unwrap_or((target, ""));
                let req = Seen {
                    path: path.to_string(),
                    query: q
                        .split('&')
                        .filter(|p| !p.is_empty())
                        .map(|p| {
                            let (k, v) = p.split_once('=').unwrap_or((p, ""));
                            (decode(k), decode(v))
                        })
                        .collect(),
                    user_agent,
                };
                let n = {
                    let mut all = seen2.lock().unwrap();
                    all.push(req.clone());
                    all.iter().filter(|s| s.path == req.path).count()
                };
                let (status, headers, body) = answer(&req, n);
                let mut out = stream;
                let _ = write!(
                    out,
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        Server { url, seen }
    }

    fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }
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

fn test_net(name: &str, network: Network) -> TestNet {
    let dir = std::env::temp_dir().join(format!("hrx-lyrics-{name}-{}", std::process::id()));
    let mut c = NetConfig::new("0.2.7", dir.clone());
    c.limits.clear();
    c.first_retry_wait = Duration::from_millis(10);
    c.timeout = Duration::from_secs(5);
    TestNet {
        net: Arc::new(Net::new(c, Arc::new(Fixed(network)))),
        dir,
    }
}

fn record(
    id: u64,
    title: &str,
    duration: f64,
    plain: Option<&str>,
    synced: Option<&str>,
) -> String {
    serde_json::json!({
        "id": id,
        "trackName": title,
        "artistName": "The Beatles",
        "albumName": "Abbey Road",
        "duration": duration,
        "instrumental": false,
        "plainLyrics": plain,
        "syncedLyrics": synced,
    })
    .to_string()
}

const NOT_FOUND: &str =
    r#"{"code":404,"name":"TrackNotFound","message":"Failed to find specified track"}"#;

fn sun(duration_s: u32) -> Query {
    Query {
        artist: "The Beatles".into(),
        title: "Here Comes the Sun".into(),
        album: Some("Abbey Road".into()),
        duration_s,
    }
}

fn client(net: &TestNet, server: &Server) -> Lrclib {
    Lrclib::new(net.net.clone()).with_url(&server.url)
}

#[test]
fn the_exact_song_is_found_with_one_request_naming_remixer() {
    let server = Server::start(|_, _| {
        (
            200,
            "",
            record(
                7,
                "Here Comes the Sun",
                185.0,
                Some("Here comes the sun\r\nLittle darling"),
                None,
            ),
        )
    });
    let net = test_net("exact", Network::Wifi);
    let Outcome::Found(song) = client(&net, &server).look_up(&sun(185)).unwrap() else {
        panic!("should be found");
    };
    assert_eq!(song.plain, "Here comes the sun\nLittle darling");
    let seen = server.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].path, "/api/get");
    assert_eq!(seen[0].get("artist_name"), Some("The Beatles"));
    assert_eq!(seen[0].get("track_name"), Some("Here Comes the Sun"));
    assert_eq!(seen[0].get("album_name"), Some("Abbey Road"));
    assert_eq!(seen[0].get("duration"), Some("185"));
    assert_eq!(
        seen[0].query.len(),
        4,
        "nothing else is sent: {:?}",
        seen[0].query
    );
    assert!(
        seen[0].user_agent.starts_with("HerbsRemixer/0.2.7 "),
        "{}",
        seen[0].user_agent
    );
    assert!(seen[0]
        .user_agent
        .contains("https://github.com/dunkelherzmann/remixer"));
}

#[test]
fn no_album_is_not_sent_and_timed_lyrics_become_plain() {
    let server = Server::start(|_, _| {
        (
            200,
            "",
            record(
                8,
                "Here Comes the Sun",
                185.4,
                None,
                Some("[00:01.00]Here comes the sun\n[00:05.00]Little darling"),
            ),
        )
    });
    let net = test_net("synced", Network::Wifi);
    let mut q = sun(185);
    q.album = None;
    let Outcome::Found(song) = client(&net, &server).look_up(&q).unwrap() else {
        panic!("should be found");
    };
    assert_eq!(song.plain, "Here comes the sun\nLittle darling");
    assert_eq!(server.seen()[0].get("album_name"), None);
}

#[test]
fn a_miss_searches_and_one_fitting_song_is_found() {
    let server = Server::start(|req, _| match req.path.as_str() {
        "/api/get" => (404, "", NOT_FOUND.into()),
        _ => (
            200,
            "",
            format!(
                "[{},{}]",
                record(
                    1,
                    "Here Comes the Sun",
                    186.0,
                    Some("Here comes the sun"),
                    None
                ),
                record(2, "Something", 185.0, Some("Something in the way"), None)
            ),
        ),
    });
    let net = test_net("search-one", Network::Wifi);
    let Outcome::Found(song) = client(&net, &server).look_up(&sun(185)).unwrap() else {
        panic!("should be found");
    };
    assert_eq!(song.id, 1);
    let seen = server.seen();
    assert_eq!(seen[1].path, "/api/search");
    assert_eq!(seen[1].get("track_name"), Some("Here Comes the Sun"));
    assert_eq!(seen[1].get("artist_name"), Some("The Beatles"));
}

#[test]
fn a_shifted_cut_or_disagreeing_editions_are_left_to_choose() {
    // The get answer is three seconds out (a cut starting early): never written by itself.
    let server = Server::start(|req, _| match req.path.as_str() {
        "/api/get" => (404, "", NOT_FOUND.into()),
        _ => (
            200,
            "",
            format!(
                "[{},{}]",
                record(
                    1,
                    "Here Comes the Sun",
                    185.0,
                    Some("Here comes the sun"),
                    None
                ),
                record(
                    2,
                    "Here Comes the Sun",
                    186.0,
                    Some("Here comes the sun (live, 1971)"),
                    None
                )
            ),
        ),
    });
    let net = test_net("choose", Network::Wifi);
    let Outcome::Choose(songs) = client(&net, &server).look_up(&sun(186)).unwrap() else {
        panic!("should ask");
    };
    assert_eq!(songs.iter().map(|s| s.id).collect::<Vec<_>>(), vec![2, 1]);
    assert_eq!(songs[0].album.as_deref(), Some("Abbey Road"));
    assert_eq!(songs[0].preview(2), "Here comes the sun (live, 1971)");
}

#[test]
fn an_instrumental_or_nothing_writes_nothing() {
    let server = Server::start(|_, _| {
        let mut v: serde_json::Value =
            serde_json::from_str(&record(9, "Here Comes the Sun", 185.0, None, None)).unwrap();
        v["instrumental"] = true.into();
        (200, "", v.to_string())
    });
    let net = test_net("instrumental", Network::Wifi);
    assert_eq!(
        client(&net, &server).look_up(&sun(185)).unwrap(),
        Outcome::Instrumental
    );

    let server = Server::start(|req, _| match req.path.as_str() {
        "/api/get" => (404, "", NOT_FOUND.into()),
        _ => (200, "", "[]".into()),
    });
    assert_eq!(
        client(&net, &server).look_up(&sun(185)).unwrap(),
        Outcome::NotFound
    );
}

#[test]
fn a_track_without_a_title_or_a_usable_length_asks_nothing() {
    let server = Server::start(|_, _| (500, "", String::new()));
    let net = test_net("no-ask", Network::Wifi);
    let lrclib = client(&net, &server);
    let mut q = sun(185);
    q.title = "  ".into();
    assert_eq!(lrclib.look_up(&q).unwrap(), Outcome::NotFound);
    assert_eq!(lrclib.look_up(&sun(0)).unwrap(), Outcome::NotFound);
    assert_eq!(lrclib.look_up(&sun(3601)).unwrap(), Outcome::NotFound);
    assert!(server.seen().is_empty());
}

#[test]
fn a_busy_server_is_waited_for_as_it_asks() {
    let server = Server::start(|_, n| {
        if n == 1 {
            (429, "Retry-After: 1\r\n", String::new())
        } else {
            (
                200,
                "",
                record(
                    7,
                    "Here Comes the Sun",
                    185.0,
                    Some("Here comes the sun"),
                    None,
                ),
            )
        }
    });
    let net = test_net("busy", Network::Wifi);
    let start = std::time::Instant::now();
    assert!(matches!(
        client(&net, &server).look_up(&sun(185)).unwrap(),
        Outcome::Found(_)
    ));
    assert!(
        start.elapsed() >= Duration::from_millis(950),
        "waited {:?}",
        start.elapsed()
    );
    assert_eq!(server.seen().len(), 2);
}

#[test]
fn an_outage_or_no_network_waits_to_retry() {
    let server = Server::start(|_, _| (503, "", String::new()));
    let net = test_net("outage", Network::Wifi);
    let err = client(&net, &server).look_up(&sun(185)).unwrap_err();
    assert!(err.retries(), "{err}");

    let offline = test_net("offline", Network::None);
    let server = Server::start(|_, _| (200, "", "{}".into()));
    let err = client(&offline, &server).look_up(&sun(185)).unwrap_err();
    assert!(err.retries(), "{err}");
    assert!(server.seen().is_empty());
}

#[test]
fn an_answer_that_isnt_lrclibs_is_an_error_not_lyrics() {
    let server = Server::start(|_, _| (200, "", "<html>hello</html>".into()));
    let net = test_net("garbage", Network::Wifi);
    let err = client(&net, &server).look_up(&sun(185)).unwrap_err();
    // A proxy's or portal's page in place of LRCLIB's: not lyrics, and asked again later, as an outage is.
    assert!(err.retries(), "{err}");
}

#[test]
fn server_errors_and_foreign_pages_wait_to_retry_and_a_refusal_does_not() {
    for (status, body, retries) in [
        (500, String::new(), true),
        (200, "<html>Gateway</html>".to_string(), true),
        (400, String::new(), false),
    ] {
        let server = Server::start(move |_, _| (status, "", body.clone()));
        let net = test_net(&format!("err-{status}"), Network::Wifi);
        let err = client(&net, &server).look_up(&sun(185)).unwrap_err();
        assert_eq!(err.retries(), retries, "{status}: {err}");
    }
}
