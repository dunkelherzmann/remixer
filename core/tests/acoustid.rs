//! The AcoustID client (core/src/acoustid) against recorded answers served by a local test server, and one opt-in
//! live test: `cargo test -p hrx-core --test acoustid -- --ignored` with the key in
//! ~/Library/Application Support/herbs-remixer/acoustid.env.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use hrx_core::acoustid::{AcoustId, AcoustIdError, Keys};
use hrx_core::net::{Connectivity, Net, NetConfig, NetError, Network};

const MATCH: &str = include_str!("../src/acoustid/fixtures/match.json");
const NO_RESULT: &str = include_str!("../src/acoustid/fixtures/no-result.json");
const BAD_KEY: &str = include_str!("../src/acoustid/fixtures/bad-key.json");

/// A request's form fields, decoded.
type Form = Vec<(String, String)>;

fn field<'a>(form: &'a Form, name: &str) -> Option<&'a str> {
    form.iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}

fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' => {
                out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
                i += 2;
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8(out).unwrap()
}

/// A local server answering every POST with `answer(form)`: (status, body). It records each request's form.
struct Server {
    url: String,
    forms: Arc<Mutex<Vec<Form>>>,
}

impl Server {
    fn start(answer: impl Fn(&Form) -> (u16, String) + Send + Sync + 'static) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!(
            "http://127.0.0.1:{}/v2/lookup",
            listener.local_addr().unwrap().port()
        );
        let forms = Arc::new(Mutex::new(Vec::new()));
        let (forms2, answer) = (forms.clone(), Arc::new(answer));
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut len = 0;
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                        break;
                    }
                    if let Some((k, v)) = h.trim_end().split_once(':') {
                        if k.eq_ignore_ascii_case("content-length") {
                            len = v.trim().parse().unwrap();
                        }
                    }
                }
                let mut body = vec![0; len];
                reader.read_exact(&mut body).unwrap();
                let form: Form = String::from_utf8(body)
                    .unwrap()
                    .split('&')
                    .filter(|p| !p.is_empty())
                    .map(|p| {
                        let (k, v) = p.split_once('=').unwrap_or((p, ""));
                        (decode(k), decode(v))
                    })
                    .collect();
                let (status, body) = answer(&form);
                forms2.lock().unwrap().push(form);
                let mut out = stream;
                let _ = write!(
                    out,
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        Server { url, forms }
    }

    fn forms(&self) -> Vec<Form> {
        self.forms.lock().unwrap().clone()
    }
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
    let dir = std::env::temp_dir().join(format!("hrx-acoustid-{name}-{}", std::process::id()));
    let mut c = NetConfig::new("0.1.7", dir.clone());
    c.limits.clear();
    c.first_retry_wait = Duration::from_millis(10);
    c.timeout = Duration::from_secs(5);
    TestNet {
        net: Arc::new(Net::new(c, Arc::new(Fixed(network)))),
        dir,
    }
}

fn client(net: &TestNet, server: &Server, keys: Keys) -> AcoustId {
    AcoustId::new(net.net.clone(), keys).with_url(&server.url)
}

fn app_key() -> Keys {
    Keys::new("appkey1", None)
}

#[test]
fn a_lookup_reads_recordings_and_their_releases() {
    let server = Server::start(|_| (200, MATCH.into()));
    let net = test_net("read", Network::Wifi);
    let matches = client(&net, &server, app_key())
        .lookup("AQAA", 232)
        .unwrap();
    assert_eq!(matches.len(), 2);
    // Best first.
    assert!(matches[0].score > matches[1].score);
    assert!((matches[0].score - 0.973).abs() < 0.001);
    assert_eq!(matches[0].id, "3494e656-e2c4-45b4-a2a0-a392c7ee4713");
    let rec = &matches[0].recordings[0];
    assert_eq!(rec.id, "3a770701-6663-4034-80d3-85577bf5fa88");
    assert_eq!(rec.title.as_deref(), Some("Bad Sign"));
    assert_eq!(rec.duration_ms, Some(234_146));
    assert_eq!(rec.artists[0].name, "Brad Sucks");
    assert_eq!(rec.artists[0].id, "9c070e4f-28c1-4b98-b371-d8514c31ba55");
    let groups: Vec<_> = rec
        .release_groups
        .iter()
        .map(|g| {
            (
                g.title.as_deref(),
                g.kind.as_deref(),
                g.secondary_kinds.clone(),
                g.releases.len(),
            )
        })
        .collect();
    assert_eq!(
        groups,
        vec![
            (Some("Out of It"), Some("Album"), vec![], 5),
            (
                Some("Better Than Nothing"),
                Some("Album"),
                vec!["Compilation".to_string()],
                1
            ),
        ]
    );
    let release = &rec.release_groups[0].releases[0];
    assert_eq!(release.id, "49f17519-45ae-4ad9-bc7a-28afd7e97141");
    assert_eq!(release.country.as_deref(), Some("CA"));
    assert_eq!(release.year, Some(2008));
    assert_eq!(release.track_count, Some(10));
    assert_eq!(release.medium_count, Some(1));
}

#[test]
fn a_lookup_sends_the_fingerprint_length_and_app_key() {
    let server = Server::start(|_| (200, NO_RESULT.into()));
    let net = test_net("send", Network::Wifi);
    let found = client(&net, &server, app_key())
        .lookup("AQAA+/=", 232)
        .unwrap();
    assert!(found.is_empty());
    let forms = server.forms();
    assert_eq!(forms.len(), 1);
    let form = &forms[0];
    assert_eq!(field(form, "client"), Some("appkey1"));
    assert_eq!(field(form, "user"), None);
    assert_eq!(field(form, "duration"), Some("232"));
    assert_eq!(field(form, "fingerprint"), Some("AQAA+/="));
    assert_eq!(
        field(form, "meta"),
        Some("recordings releases releasegroups compress")
    );
    assert_eq!(field(form, "format"), Some("json"));
}

#[test]
fn the_users_own_key_goes_beside_the_app_key() {
    // AcoustID wants both from 2027-01-01: the app's in `client`, the user's in `user`.
    let server = Server::start(|_| (200, NO_RESULT.into()));
    let net = test_net("userkey", Network::Wifi);
    client(&net, &server, Keys::new("appkey1", Some("userkey2")))
        .lookup("AQAA", 200)
        .unwrap();
    let form = &server.forms()[0];
    assert_eq!(field(form, "client"), Some("appkey1"));
    assert_eq!(field(form, "user"), Some("userkey2"));
}

#[test]
fn without_the_app_key_nothing_is_sent() {
    let server = Server::start(|_| (200, NO_RESULT.into()));
    let net = test_net("nokey", Network::Wifi);
    for keys in [Keys::new("", None), Keys::new("  ", Some("userkey2"))] {
        let err = client(&net, &server, keys).lookup("AQAA", 200).unwrap_err();
        assert_eq!(err, AcoustIdError::NoAppKey);
        assert!(!err.retries());
    }
    assert!(server.forms().is_empty());
}

#[test]
fn a_refusal_names_acoustids_reason() {
    let server = Server::start(|_| (400, BAD_KEY.into()));
    let net = test_net("refused", Network::Wifi);
    let err = client(&net, &server, app_key())
        .lookup("AQAA", 200)
        .unwrap_err();
    assert_eq!(
        err,
        AcoustIdError::Refused {
            code: 4,
            message: "invalid API key".into()
        }
    );
    assert!(!err.retries());
    assert_eq!(
        err.to_string(),
        "AcoustID refused the lookup: invalid API key"
    );
}

#[test]
fn an_unreadable_answer_says_so() {
    for (status, body) in [(200, "<html>"), (200, r#"{"status": "ok"}"#), (500, "")] {
        let server = Server::start(move |_| (status, body.into()));
        let net = test_net("unreadable", Network::Wifi);
        let err = client(&net, &server, app_key())
            .lookup("AQAA", 200)
            .unwrap_err();
        assert!(
            matches!(err, AcoustIdError::BadAnswer { .. }),
            "{status} {body}: {err:?}"
        );
        assert!(!err.retries());
    }
}

#[test]
fn no_network_waits_in_the_queue() {
    let server = Server::start(|_| (200, MATCH.into()));
    let net = test_net("offline", Network::None);
    let err = client(&net, &server, app_key())
        .lookup("AQAA", 200)
        .unwrap_err();
    assert_eq!(err, AcoustIdError::Net(NetError::Offline));
    assert!(err.retries());
    assert_eq!(err.to_string(), "No network: waiting to retry");
    assert!(server.forms().is_empty());
}

#[test]
fn the_keys_never_show_in_logs() {
    let keys = Keys::new("appkey1", Some("userkey2"));
    let shown = format!("{keys:?}");
    assert!(
        !shown.contains("appkey1") && !shown.contains("userkey2"),
        "{shown}"
    );
    // It still says which are set.
    assert_eq!(shown, r#"Keys { app: "set", user: "set" }"#);
    assert_eq!(
        format!("{:?}", Keys::new("", None)),
        r#"Keys { app: "none", user: "none" }"#
    );
}

#[test]
fn the_first_track_is_found_by_stepping_its_length() {
    // Only a length of 230 s matches (§3.1 point 1).
    let server = Server::start(|form| {
        if field(form, "duration") == Some("230") {
            (200, MATCH.into())
        } else {
            (200, NO_RESULT.into())
        }
    });
    let net = test_net("first", Network::Wifi);
    let found = client(&net, &server, app_key())
        .find_first_track("AQAA")
        .unwrap()
        .unwrap();
    assert_eq!(found.duration_s, 230);
    assert_eq!(found.matches.len(), 2);
    let sent: Vec<String> = server
        .forms()
        .iter()
        .map(|f| field(f, "duration").unwrap().to_string())
        .collect();
    let want: Vec<String> = (60..=230).step_by(10).map(|d| d.to_string()).collect();
    assert_eq!(sent, want);
    assert!(server
        .forms()
        .iter()
        .all(|f| field(f, "fingerprint") == Some("AQAA")));
}

#[test]
fn the_first_track_search_stops_at_600_s() {
    let server = Server::start(|_| (200, NO_RESULT.into()));
    let net = test_net("notfound", Network::Wifi);
    let found = client(&net, &server, app_key())
        .find_first_track("AQAA")
        .unwrap();
    assert!(found.is_none());
    let forms = server.forms();
    // 60, 70, … 600: 55 requests.
    assert_eq!(forms.len(), 55);
    assert_eq!(field(forms.last().unwrap(), "duration"), Some("600"));
}

#[test]
fn the_first_track_search_stops_at_an_error() {
    let server = Server::start(|form| {
        if field(form, "duration") == Some("80") {
            (400, BAD_KEY.into())
        } else {
            (200, NO_RESULT.into())
        }
    });
    let net = test_net("firsterror", Network::Wifi);
    let err = client(&net, &server, app_key())
        .find_first_track("AQAA")
        .unwrap_err();
    assert!(matches!(err, AcoustIdError::Refused { code: 4, .. }));
    assert_eq!(server.forms().len(), 3);
}

/// The proof's 12 whole tracks (proof/lookup.py), fingerprinted by the Rust leg on the Mac.
const TITLES: [(&str, &str); 12] = [
    ("01_999999", "999,999"),
    ("02_1000000", "1,000,000"),
    ("03_letting_you", "Letting You"),
    ("04_discipline", "Discipline"),
    ("05_echoplex", "Echoplex"),
    ("06_head_down", "Head Down"),
    ("07_lights_in_the_sky", "Lights in the Sky"),
    ("08_corona_radiata", "Corona Radiata"),
    ("09_the_four_of_us_are_dying", "The Four of Us Are Dying"),
    ("10_demon_seed", "Demon Seed"),
    ("Brad_Sucks_-_04_-_Bad_Sign", "Bad Sign"),
    ("Brad_Sucks_-_07_-_Total_Breakdown", "Total Breakdown"),
];

fn norm(t: &str) -> String {
    t.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

#[test]
#[ignore = "live: calls api.acoustid.org with the key from ~/Library/Application Support/herbs-remixer/acoustid.env"]
fn live_the_proofs_twelve_whole_tracks_match() {
    let env =
        std::env::var("HOME").unwrap() + "/Library/Application Support/herbs-remixer/acoustid.env";
    let key = std::fs::read_to_string(&env)
        .expect("the live test needs the AcoustID key file")
        .lines()
        .find_map(|l| {
            l.strip_prefix("ACOUSTID_CLIENT_KEY=")
                .map(|k| k.trim().to_string())
        })
        .expect("ACOUSTID_CLIENT_KEY= in the key file");
    let dir = std::env::temp_dir().join(format!("hrx-acoustid-live-{}", std::process::id()));
    let net = TestNet {
        net: Arc::new(Net::new(
            NetConfig::new("0.1.0", dir.clone()),
            Arc::new(Fixed(Network::Wifi)),
        )),
        dir,
    };
    let acoustid = AcoustId::new(net.net.clone(), Keys::new(&key, None));
    let fingerprints = include_str!("../../proof/results/mac-rust-fingerprints.jsonl");
    let mut matched = Vec::new();
    for line in fingerprints.lines() {
        let row: serde_json::Value = serde_json::from_str(line).unwrap();
        let file = row["file"].as_str().unwrap();
        if !file.starts_with("whole/") {
            continue;
        }
        let (_, title) = TITLES.iter().find(|(k, _)| file.contains(k)).unwrap();
        let seconds = (row["duration_ms"].as_u64().unwrap() as f64 / 1000.0).round() as u32;
        let matches = acoustid
            .lookup(row["fingerprint"].as_str().unwrap(), seconds)
            .unwrap();
        // As proof/lookup.py counts it: a result scoring 0.5 or more holds a recording with the track's title.
        let hit = matches.iter().any(|m| {
            m.score >= 0.5
                && m.recordings
                    .iter()
                    .any(|r| r.title.as_deref().map(norm) == Some(norm(title)))
        });
        assert!(hit, "{title} didn't match: {matches:?}");
        matched.push(*title);
    }
    assert_eq!(matched.len(), 12);
}
