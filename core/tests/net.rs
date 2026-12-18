//! The request queue (core/src/net) against a local test server: per-host limits under a burst, retries with growing
//! waits, timeouts, no network, Wi-Fi only, the User-Agent and the answer cache. No live calls.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use hrx_core::net::{Answer, Connectivity, Net, NetConfig, NetError, Network};

/// One request as the server saw it.
#[derive(Clone, Debug)]
struct Seen {
    at: Instant,
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: String,
}

impl Seen {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// What the server answers: status, extra headers, body, and how long it waits first.
struct Reply {
    status: u16,
    headers: Vec<(&'static str, String)>,
    body: Vec<u8>,
    delay: Duration,
}

fn ok(body: &str) -> Reply {
    Reply {
        status: 200,
        headers: vec![],
        body: body.as_bytes().to_vec(),
        delay: Duration::ZERO,
    }
}

fn status(code: u16) -> Reply {
    Reply {
        status: code,
        headers: vec![],
        body: vec![],
        delay: Duration::ZERO,
    }
}

type Handler = Arc<dyn Fn(usize, &Seen) -> Reply + Send + Sync>;

/// A one-thread-per-connection HTTP/1.1 server on 127.0.0.1 that records every request.
struct Server {
    port: u16,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl Server {
    fn start(handler: impl Fn(usize, &Seen) -> Reply + Send + Sync + 'static) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let count = Arc::new(AtomicUsize::new(0));
        let handler: Handler = Arc::new(handler);
        let seen2 = seen.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                // Stamped here, before a thread is spawned: under load a new thread can start late, and that wait
                // would show as two requests closer together than they were sent.
                let at = Instant::now();
                let Ok(stream) = stream else { continue };
                let (seen, count, handler) = (seen2.clone(), count.clone(), handler.clone());
                thread::spawn(move || serve(stream, at, &seen, &count, &handler));
            }
        });
        Server { port, seen }
    }

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{}", self.port, path)
    }

    fn seen(&self) -> Vec<Seen> {
        let mut seen = self.seen.lock().unwrap().clone();
        seen.sort_by_key(|s| s.at);
        seen
    }
}

fn serve(
    stream: TcpStream,
    at: Instant,
    seen: &Mutex<Vec<Seen>>,
    count: &AtomicUsize,
    handler: &Handler,
) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    if reader.read_line(&mut line).unwrap_or(0) == 0 {
        return;
    }
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();
    let mut headers = Vec::new();
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
            break;
        }
        if let Some((k, v)) = h.trim_end().split_once(':') {
            headers.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    let len: usize = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; len];
    reader.read_exact(&mut body).unwrap();
    let req = Seen {
        at,
        method,
        path,
        headers,
        body: String::from_utf8_lossy(&body).into_owned(),
    };
    seen.lock().unwrap().push(req.clone());
    let n = count.fetch_add(1, Ordering::SeqCst);
    let reply = handler(n, &req);
    thread::sleep(reply.delay);
    let mut out = stream;
    let mut head = format!(
        "HTTP/1.1 {} X\r\nContent-Length: {}\r\nConnection: close\r\n",
        reply.status,
        reply.body.len()
    );
    for (k, v) in &reply.headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    let _ = out.write_all(head.as_bytes());
    let _ = out.write_all(&reply.body);
}

/// A network the test switches.
struct Switch(Mutex<Network>);

impl Connectivity for Switch {
    fn network(&self) -> Network {
        *self.0.lock().unwrap()
    }
}

fn switch(n: Network) -> Arc<Switch> {
    Arc::new(Switch(Mutex::new(n)))
}

/// A fresh cache folder for one test.
fn cache_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("hrx-net-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// A config with short waits so the tests run fast; 127.0.0.1 limited to one request per `interval`.
fn config(name: &str, interval: Duration) -> NetConfig {
    let mut c = NetConfig::new("0.1.7", cache_dir(name));
    c.limits = vec![("127.0.0.1".into(), interval)];
    c.timeout = Duration::from_millis(500);
    c.first_retry_wait = Duration::from_millis(40);
    c.max_retries = 3;
    c
}

/// A queue whose cache folder goes when the test ends, passed or failed.
struct TestNet {
    net: Net,
    dir: PathBuf,
}

impl std::ops::Deref for TestNet {
    type Target = Net;
    fn deref(&self) -> &Net {
        &self.net
    }
}

impl Drop for TestNet {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn net_on(c: NetConfig, link: Arc<dyn Connectivity>) -> TestNet {
    TestNet {
        dir: c.cache_dir.clone(),
        net: Net::new(c, link),
    }
}

fn net(c: NetConfig) -> TestNet {
    net_on(c, switch(Network::Wifi))
}

#[test]
fn a_burst_keeps_the_host_limit() {
    let server = Server::start(|_, _| ok("{}"));
    let interval = Duration::from_millis(100);
    let net = Arc::new(net(config("burst", interval)));
    let threads: Vec<_> = (0..8)
        .map(|i| {
            let (net, url) = (net.clone(), server.url(&format!("/r/{i}")));
            thread::spawn(move || net.get(&url).unwrap())
        })
        .collect();
    for t in threads {
        assert_eq!(t.join().unwrap(), b"{}");
    }
    let seen = server.seen();
    assert_eq!(seen.len(), 8);
    let gaps: Vec<_> = seen.windows(2).map(|p| p[1].at - p[0].at).collect();
    // The queue keeps 100 ms between the times requests go (the limiter's own tests check that exactly). Between going
    // and reaching this server a request can be held up: under a parallel compile one arrived 38 ms late and the next
    // 77 ms after it. So arrivals show the pace, not each gap: none came together, and the burst took its 700 ms.
    assert!(
        gaps.iter().all(|&g| g >= Duration::from_millis(50)),
        "gaps between requests: {gaps:?}"
    );
    let span = seen[7].at - seen[0].at;
    assert!(
        span >= Duration::from_millis(650),
        "the burst took {span:?}"
    );
}

#[test]
fn the_default_limits_follow_the_services() {
    let c = NetConfig::new("0.1.7", cache_dir("defaults"));
    let limit = |host: &str| c.limits.iter().find(|(h, _)| h == host).map(|(_, d)| *d);
    // AcoustID: 3 a second; MusicBrainz: 1 a second; the Cover Art Archive: none (§5.4).
    assert!(limit("api.acoustid.org").unwrap() >= Duration::from_millis(334));
    assert!(limit("musicbrainz.org").unwrap() >= Duration::from_secs(1));
    assert_eq!(limit("coverartarchive.org"), None);
}

#[test]
fn a_503_is_retried_with_growing_waits() {
    let server = Server::start(|n, _| if n < 3 { status(503) } else { ok("fine") });
    let net = net(config("retry503", Duration::ZERO));
    assert_eq!(net.get(&server.url("/x")).unwrap(), b"fine");
    let seen = server.seen();
    assert_eq!(seen.len(), 4);
    let gaps: Vec<_> = seen.windows(2).map(|p| p[1].at - p[0].at).collect();
    // Scheduling delays on a busy phone can make an earlier request arrive late.
    // Each gap must still include its full configured exponential backoff.
    for (gap, minimum) in gaps.iter().zip([40, 80, 160]) {
        assert!(*gap >= Duration::from_millis(minimum), "{gaps:?}");
    }
}

#[test]
fn retry_after_is_kept_when_longer() {
    let server = Server::start(|n, _| {
        if n == 0 {
            Reply {
                headers: vec![("Retry-After", "1".into())],
                ..status(503)
            }
        } else {
            ok("fine")
        }
    });
    let net = net(config("retryafter", Duration::ZERO));
    assert_eq!(net.get(&server.url("/x")).unwrap(), b"fine");
    let seen = server.seen();
    assert!(seen[1].at - seen[0].at >= Duration::from_secs(1));
}

#[test]
fn a_timeout_is_retried() {
    let server = Server::start(|n, _| Reply {
        delay: if n == 0 { HELD } else { Duration::ZERO },
        ..ok("late")
    });
    let net = net(config("timeout", Duration::ZERO));
    assert_eq!(net.get(&server.url("/slow")).unwrap(), b"late");
    // The first answer is held 30 s; the queue's 500 ms timeout must give up on it and try again. Without the timeout
    // the first try gets "late" after 30 s and the server sees one request. No bound on the clock: a busy worker can
    // stretch the 500 ms, never past the held answer.
    let seen = server.seen();
    assert_eq!(seen.len(), 2);
    assert!(
        seen[1].at - seen[0].at < HELD,
        "{:?}",
        seen[1].at - seen[0].at
    );
}

/// How long a test server holds an answer: far longer than any wait the tests allow, so a bound under it needs no
/// slack for a busy machine.
const HELD: Duration = Duration::from_secs(30);

#[test]
fn it_gives_up_after_the_last_retry() {
    // The last 503 asks for a 30 s Retry-After: a wait after the last try would then take 30 s at least, however busy
    // the machine. So the error must come back sooner than that after the server saw the last request.
    let server = Server::start(|n, _| {
        if n == 3 {
            Reply {
                headers: vec![("Retry-After", HELD.as_secs().to_string())],
                ..status(503)
            }
        } else {
            status(503)
        }
    });
    let net = net(config("giveup", Duration::ZERO));
    let err = net.get(&server.url("/down")).unwrap_err();
    let returned = Instant::now();
    let last = server.seen().last().unwrap().at;
    assert!(returned - last < HELD, "{:?}", returned - last);
    assert!(matches!(err, NetError::Unavailable { .. }), "{err:?}");
    assert!(err.retries());
    assert_eq!(server.seen().len(), 4);
}

#[test]
fn other_statuses_are_not_retried() {
    let server = Server::start(|_, _| status(404));
    let net = net(config("notfound", Duration::ZERO));
    let err = net.get(&server.url("/missing")).unwrap_err();
    assert!(matches!(err, NetError::Status { status: 404 }), "{err:?}");
    assert!(!err.retries());
    assert_eq!(server.seen().len(), 1);
}

#[test]
fn no_network_waits_without_sending() {
    let server = Server::start(|_, _| ok("x"));
    let link = switch(Network::None);
    let net = net_on(config("offline", Duration::ZERO), link.clone());
    let err = net.get(&server.url("/x")).unwrap_err();
    assert_eq!(err, NetError::Offline);
    assert!(err.retries());
    assert_eq!(err.to_string(), "No network: waiting to retry");
    assert!(server.seen().is_empty());
    *link.0.lock().unwrap() = Network::Wifi;
    assert_eq!(net.get(&server.url("/x")).unwrap(), b"x");
}

#[test]
fn wifi_only_waits_on_mobile_data() {
    let server = Server::start(|_, _| ok("x"));
    let mut c = config("wifionly", Duration::ZERO);
    c.wifi_only = true;
    let net = net_on(c, switch(Network::Other));
    let err = net.get(&server.url("/x")).unwrap_err();
    assert_eq!(err, NetError::WaitingForWifi);
    assert!(err.retries());
    assert!(server.seen().is_empty());
    // The setting follows live.
    net.set_wifi_only(false);
    assert_eq!(net.get(&server.url("/x")).unwrap(), b"x");
}

#[test]
fn a_closed_port_reports_the_host() {
    let port = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let net = net(config("refused", Duration::ZERO));
    let err = net.get(&format!("http://127.0.0.1:{port}/x")).unwrap_err();
    assert!(
        matches!(&err, NetError::Unavailable { host } if host == "127.0.0.1"),
        "{err:?}"
    );
}

#[test]
fn the_user_agent_names_the_app_and_version() {
    let server = Server::start(|_, _| ok("x"));
    let net = net(config("agent", Duration::ZERO));
    net.get(&server.url("/x")).unwrap();
    assert_eq!(
        server.seen()[0].header("user-agent"),
        Some("HerbsRemixer/0.1.7 ( https://github.com/dunkelherzmann/remixer )")
    );
}

#[test]
fn cached_answers_are_fetched_once_and_kept_on_disk() {
    let server = Server::start(|n, _| ok(&format!("answer {n}")));
    let c = config("cache", Duration::ZERO);
    // Gone at the end even if the test fails before the second start owns the folder.
    let _folder = net_on(
        NetConfig::new("0", c.cache_dir.clone()),
        switch(Network::None),
    );
    let url = server.url("/ws/2/release/abc?fmt=json");
    {
        // Dropping this one keeps the folder: the next start reads it.
        let net = Net::new(c.clone(), switch(Network::Wifi));
        assert_eq!(net.get_cached(&url).unwrap(), b"answer 0");
        assert_eq!(net.get_cached(&url).unwrap(), b"answer 0");
    }
    // A new start reads the same cache, even with no network.
    let net = net_on(c, switch(Network::None));
    assert_eq!(net.get_cached(&url).unwrap(), b"answer 0");
    assert_eq!(server.seen().len(), 1);
    assert!(net.cache_size() > 0);
    net.clear_cache().unwrap();
    assert_eq!(net.cache_size(), 0);
    assert_eq!(net.get_cached(&url).unwrap_err(), NetError::Offline);
}

#[test]
fn only_successful_cached_gets_are_kept() {
    let server = Server::start(|n, req| match req.path.as_str() {
        "/missing" => status(404),
        _ => ok(&format!("answer {n}")),
    });
    let net = net(config("cacheonly", Duration::ZERO));
    assert!(net.get_cached(&server.url("/missing")).is_err());
    assert!(net.get_cached(&server.url("/missing")).is_err());
    // Plain gets aren't cached.
    net.get(&server.url("/plain")).unwrap();
    net.get(&server.url("/plain")).unwrap();
    assert_eq!(server.seen().len(), 4);
    assert_eq!(net.cache_size(), 0);
}

#[test]
fn different_urls_have_different_entries() {
    let server = Server::start(|_, req| ok(&req.path.clone()));
    let net = net(config("keys", Duration::ZERO));
    for i in 0..50 {
        let path = format!("/r/{i}");
        assert_eq!(net.get_cached(&server.url(&path)).unwrap(), path.as_bytes());
    }
    for i in 0..50 {
        let path = format!("/r/{i}");
        assert_eq!(net.get_cached(&server.url(&path)).unwrap(), path.as_bytes());
    }
    assert_eq!(server.seen().len(), 50);
}

#[test]
fn a_damaged_cache_entry_is_fetched_again() {
    let server = Server::start(|n, _| ok(&format!("answer {n}")));
    let net = net(config("damaged", Duration::ZERO));
    let url = server.url("/r");
    net.get_cached(&url).unwrap();
    for entry in std::fs::read_dir(&net.dir).unwrap() {
        std::fs::write(entry.unwrap().path(), b"\xff").unwrap();
    }
    assert_eq!(net.get_cached(&url).unwrap(), b"answer 1");
    assert_eq!(net.get_cached(&url).unwrap(), b"answer 1");
}

#[test]
fn a_form_post_sends_its_fields_and_is_not_cached() {
    let server = Server::start(|_, _| ok("posted"));
    let net = net(config("post", Duration::ZERO));
    let url = server.url("/v2/lookup");
    let fields = [
        ("client", "k"),
        ("duration", "241"),
        ("fingerprint", "AQ A+/="),
    ];
    assert_eq!(net.post_form(&url, &fields).unwrap(), b"posted");
    assert_eq!(net.post_form(&url, &fields).unwrap(), b"posted");
    let seen = server.seen();
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[0].method, "POST");
    assert_eq!(
        seen[0].body,
        "client=k&duration=241&fingerprint=AQ+A%2B%2F%3D"
    );
}

#[test]
fn a_large_answer_comes_whole() {
    // An original-size cover runs to megabytes.
    let server = Server::start(|_, _| Reply {
        body: vec![7; 3 * 1024 * 1024],
        ..ok("")
    });
    let net = net(config("large", Duration::ZERO));
    assert_eq!(
        net.get_cached(&server.url("/cover.jpg")).unwrap().len(),
        3 * 1024 * 1024
    );
    assert_eq!(
        net.get_cached(&server.url("/cover.jpg")).unwrap().len(),
        3 * 1024 * 1024
    );
    assert_eq!(server.seen().len(), 1);
}

#[test]
fn gateway_errors_are_retried() {
    for code in [502, 504, 429] {
        let server = Server::start(move |n, _| if n == 0 { status(code) } else { ok("fine") });
        let net = net(config(&format!("gateway{code}"), Duration::ZERO));
        assert_eq!(net.get(&server.url("/x")).unwrap(), b"fine", "{code}");
        assert_eq!(server.seen().len(), 2, "{code}");
    }
}

#[test]
fn a_refusal_can_come_back_with_its_body() {
    let server = Server::start(|_, _| Reply {
        body: br#"{"status": "error"}"#.to_vec(),
        ..status(400)
    });
    let net = net(config("answer", Duration::ZERO));
    let url = server.url("/v2/lookup");
    assert_eq!(
        net.post_form_answer(&url, &[("a", "b")]).unwrap(),
        Answer {
            status: 400,
            body: br#"{"status": "error"}"#.to_vec()
        }
    );
    assert_eq!(
        net.post_form(&url, &[("a", "b")]).unwrap_err(),
        NetError::Status { status: 400 }
    );
    // Busy answers are still retried first.
    let busy = Server::start(|n, _| if n == 0 { status(503) } else { ok("fine") });
    let answer = net.post_form_answer(&busy.url("/x"), &[]).unwrap();
    assert_eq!((answer.status, answer.body), (200, b"fine".to_vec()));
}
