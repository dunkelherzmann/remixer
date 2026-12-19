//! The rate-limited request queue and answer cache (R05; SPECIFICATION.md §5.4). Every lookup (AcoustID,
//! MusicBrainz, the Cover Art Archive, LRCLIB) goes through one [`Net`]: it keeps each host's limit, times out every
//! request, retries a timeout, a 503 or a lost connection with growing waits, waits when there is no network (or no
//! Wi-Fi with Wi-Fi only on), names the app and its version in the User-Agent, and keeps answers on disk so the same
//! release is never fetched twice.

mod cache;
mod limiter;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use cache::Cache;
use limiter::Limiter;

/// The most a single answer may hold (an original-size cover is the biggest).
const MAX_ANSWER_BYTES: u64 = 64 * 1024 * 1024;
/// The longest wait a server's Retry-After can ask for.
const MAX_RETRY_AFTER: Duration = Duration::from_secs(120);

/// What the phone is connected to, as Android reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Network {
    None,
    Wifi,
    /// Mobile data, Ethernet or anything else that isn't Wi-Fi.
    Other,
}

/// Tells the queue what the phone is connected to; the app implements it over Android's ConnectivityManager.
pub trait Connectivity: Send + Sync {
    fn network(&self) -> Network;
    /// Platforms that need an expensive route check can skip it for unrestricted lookups.
    fn for_lookup(&self, _wifi_only: bool) -> Network {
        self.network()
    }
}

/// Why a request didn't bring an answer. [`NetError::retries`] says whether the job waits in the queue and tries again.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NetError {
    #[error("No network: waiting to retry")]
    Offline,
    #[error("No Wi-Fi: lookups are set to Wi-Fi only, waiting to retry")]
    WaitingForWifi,
    /// No answer after every retry (timeouts, 503s, refused or dropped connections).
    #[error("{host} isn't answering: waiting to retry")]
    Unavailable { host: String },
    /// The server answered with a status that retrying won't change (404 for an unknown release).
    #[error("The server answered {status}")]
    Status { status: u16 },
    #[error("Not a web address: {url}")]
    BadUrl { url: String },
    /// Anything else (a TLS failure, an answer too big); `reason` is the HTTP library's own words.
    #[error("The request failed: {reason}")]
    Failed { reason: String },
}

impl NetError {
    /// True when the queue should try again later by itself.
    pub fn retries(&self) -> bool {
        matches!(
            self,
            NetError::Offline | NetError::WaitingForWifi | NetError::Unavailable { .. }
        )
    }
}

/// How the queue behaves. [`NetConfig::new`] gives the services' limits and the app's defaults.
#[derive(Clone, Debug)]
pub struct NetConfig {
    /// The app's version for the User-Agent (scripts/version.sh, as hrx-ffi gets it).
    pub app_version: String,
    /// Where answers are kept.
    pub cache_dir: PathBuf,
    /// The shortest time between two requests to a host; hosts not listed have no limit.
    pub limits: Vec<(String, Duration)>,
    /// The longest a request may take, from connecting to the last byte.
    pub timeout: Duration,
    /// The wait before the first retry; each later one waits twice as long.
    pub first_retry_wait: Duration,
    pub max_retries: u32,
    /// Lookups only on Wi-Fi (Settings); [`Net::set_wifi_only`] changes it live.
    pub wifi_only: bool,
}

impl NetConfig {
    pub fn new(app_version: &str, cache_dir: PathBuf) -> NetConfig {
        NetConfig {
            app_version: app_version.to_string(),
            cache_dir,
            limits: vec![
                // 3 a second (§5.4), rounded up so a burst never makes four.
                ("api.acoustid.org".into(), Duration::from_millis(334)),
                ("musicbrainz.org".into(), Duration::from_secs(1)),
                // LRCLIB asks for no limit; the lyrics study keeps 200-500 ms between lookups (E145).
                ("lrclib.net".into(), Duration::from_millis(300)),
            ],
            timeout: Duration::from_secs(30),
            first_retry_wait: Duration::from_secs(1),
            max_retries: 4,
            wifi_only: false,
        }
    }
}

/// The request queue. Shared between threads; each request blocks until its turn and its answer.
pub struct Net {
    agent: ureq::Agent,
    limiter: Limiter,
    cache: Cache,
    connectivity: Arc<dyn Connectivity>,
    wifi_only: AtomicBool,
    first_retry_wait: Duration,
    max_retries: u32,
}

/// An answer with its HTTP status, for a service that explains a refusal in the body (AcoustID's 400s).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub body: Vec<u8>,
}

/// What one attempt came to.
enum Attempt {
    Answer(Answer),
    /// Worth another try, after at least this long.
    Again(Duration),
    Stop(NetError),
}

impl Net {
    pub fn new(config: NetConfig, connectivity: Arc<dyn Connectivity>) -> Net {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(config.timeout))
            .user_agent(format!(
                "HerbsRemixer/{} ( https://github.com/dunkelherzmann/remixer )",
                config.app_version
            ))
            .build()
            .into();
        Net {
            agent,
            limiter: Limiter::new(config.limits),
            cache: Cache::new(config.cache_dir),
            connectivity,
            wifi_only: AtomicBool::new(config.wifi_only),
            first_retry_wait: config.first_retry_wait,
            max_retries: config.max_retries,
        }
    }

    /// Follows the Wi-Fi only setting from now on.
    pub fn set_wifi_only(&self, on: bool) {
        self.wifi_only.store(on, Ordering::Relaxed);
    }

    /// Fetches `url` without keeping the answer.
    pub fn get(&self, url: &str) -> Result<Vec<u8>, NetError> {
        self.send(url, None)
    }

    /// Read a previously fetched answer without permission to contact the host.
    pub(crate) fn cache_only(&self, url: &str) -> Result<Vec<u8>, NetError> {
        self.cache.read(url).ok_or(NetError::Offline)
    }

    /// Answers from the cache when it holds `url`, even with no network; otherwise fetches it and keeps a
    /// successful answer.
    pub fn get_cached(&self, url: &str) -> Result<Vec<u8>, NetError> {
        if let Some(body) = self.cache.read(url) {
            return Ok(body);
        }
        let body = self.send(url, None)?;
        // A full disk only costs a second fetch later; the answer still goes back.
        let _ = self.cache.write(url, &body);
        Ok(body)
    }

    /// Posts `fields` as a form (AcoustID lookups, whose fingerprints are too long for a URL); never cached.
    pub fn post_form(&self, url: &str, fields: &[(&str, &str)]) -> Result<Vec<u8>, NetError> {
        self.send(url, Some(form_body(fields)))
    }

    /// Like [`Net::post_form`], but a status that retrying won't change comes back as an [`Answer`] with its body
    /// instead of [`NetError::Status`].
    pub fn post_form_answer(&self, url: &str, fields: &[(&str, &str)]) -> Result<Answer, NetError> {
        self.fetch(url, Some(form_body(fields)))
    }

    /// The bytes the cache holds.
    pub fn cache_size(&self) -> u64 {
        self.cache.size()
    }

    /// Empties the cache (Settings ▸ Clear Cache).
    pub fn clear_cache(&self) -> std::io::Result<()> {
        self.cache.clear()
    }

    fn send(&self, url: &str, form: Option<Vec<u8>>) -> Result<Vec<u8>, NetError> {
        let answer = self.fetch(url, form)?;
        if (200..300).contains(&answer.status) {
            Ok(answer.body)
        } else {
            Err(NetError::Status {
                status: answer.status,
            })
        }
    }

    fn fetch(&self, url: &str, form: Option<Vec<u8>>) -> Result<Answer, NetError> {
        let uri: ureq::http::Uri = url
            .parse()
            .map_err(|_| NetError::BadUrl { url: url.into() })?;
        let host = uri
            .host()
            .ok_or_else(|| NetError::BadUrl { url: url.into() })?
            .to_string();
        let mut wait = self.first_retry_wait;
        for attempt in 0..=self.max_retries {
            self.check_network()?;
            self.limiter.wait_turn(&host);
            match self.attempt(url, form.as_deref()) {
                Attempt::Answer(answer) => return Ok(answer),
                Attempt::Stop(e) => return Err(e),
                Attempt::Again(at_least) if attempt < self.max_retries => {
                    thread::sleep(wait.max(at_least));
                    wait *= 2;
                }
                Attempt::Again(_) => {}
            }
        }
        // The connection may have gone while retrying: that is the cause to show.
        self.check_network()?;
        Err(NetError::Unavailable { host })
    }

    fn check_network(&self) -> Result<(), NetError> {
        let wifi_only = self.wifi_only.load(Ordering::Relaxed);
        match self.connectivity.for_lookup(wifi_only) {
            Network::None => Err(NetError::Offline),
            Network::Other if wifi_only => Err(NetError::WaitingForWifi),
            _ => Ok(()),
        }
    }

    fn attempt(&self, url: &str, form: Option<&[u8]>) -> Attempt {
        let sent = match form {
            Some(body) => self
                .agent
                .post(url)
                .header("Content-Type", "application/x-www-form-urlencoded")
                .send(body),
            None => self.agent.get(url).call(),
        };
        let response = match sent {
            Ok(r) => r,
            Err(e) => return failure(e),
        };
        let status = response.status().as_u16();
        // Busy or overloaded (MusicBrainz answers 503 past its limit; proxies 502 and 504).
        if matches!(status, 429 | 502 | 503 | 504) {
            let asked = response
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.trim().parse::<u64>().ok())
                .map(Duration::from_secs)
                .unwrap_or(Duration::ZERO);
            return Attempt::Again(asked.min(MAX_RETRY_AFTER));
        }
        match response
            .into_body()
            .with_config()
            .limit(MAX_ANSWER_BYTES)
            .read_to_vec()
        {
            Ok(body) => Attempt::Answer(Answer { status, body }),
            Err(e) => failure(e),
        }
    }
}

/// Sorts an HTTP library error into worth retrying (the network's fault) or not.
fn failure(e: ureq::Error) -> Attempt {
    match e {
        ureq::Error::Timeout(_)
        | ureq::Error::Io(_)
        | ureq::Error::HostNotFound
        | ureq::Error::ConnectionFailed
        | ureq::Error::BodyStalled => Attempt::Again(Duration::ZERO),
        e => Attempt::Stop(NetError::Failed {
            reason: e.to_string(),
        }),
    }
}

fn form_body(fields: &[(&str, &str)]) -> Vec<u8> {
    fields
        .iter()
        .map(|(k, v)| format!("{}={}", form_encode(k), form_encode(v)))
        .collect::<Vec<_>>()
        .join("&")
        .into_bytes()
}

/// A URL's query from `fields`, encoded as a form is (LRCLIB's lookups).
pub(crate) fn query(fields: &[(&str, &str)]) -> String {
    String::from_utf8(form_body(fields)).expect("form encoding is ASCII")
}

/// application/x-www-form-urlencoded: letters, digits and `*-._` stay, a space becomes `+`, the rest `%XX`.
fn form_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form_encoding_keeps_only_the_safe_characters() {
        assert_eq!(form_encode("aZ09*-._"), "aZ09*-._");
        assert_eq!(form_encode("a b+c/=&é"), "a+b%2Bc%2F%3D%26%C3%A9");
    }

    #[test]
    fn only_network_causes_retry() {
        assert!(NetError::Offline.retries());
        assert!(NetError::WaitingForWifi.retries());
        assert!(NetError::Unavailable { host: "x".into() }.retries());
        assert!(!NetError::Status { status: 404 }.retries());
        assert!(!NetError::BadUrl { url: "x".into() }.retries());
        assert!(!NetError::Failed { reason: "x".into() }.retries());
    }
}
