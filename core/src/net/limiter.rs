//! Per-host request limits: requests to a limited host take turns in the order they ask, and each goes at least the
//! host's interval after the one before it really went. Counting from the real start, not from a slot booked ahead,
//! keeps the pace when a thread wakes late (under load a sleep can overrun by tens of milliseconds): with slots
//! booked ahead, a late request and an on-time one after it went closer together than the limit.

use std::collections::HashMap;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub(super) struct Limiter {
    limits: Vec<(String, Duration)>,
    hosts: Mutex<HashMap<String, Host>>,
    /// Signalled whenever a request goes, so the next in line can start its wait.
    went: Condvar,
}

/// One limited host's queue.
#[derive(Default)]
struct Host {
    /// When the last request went.
    last: Option<Instant>,
    /// Turns handed out so far; the next request asking gets this number.
    issued: u64,
    /// The turn that may go next.
    serving: u64,
    /// Every time a request went, for the tests: the exact times the queue kept, which no clock outside its lock sees.
    #[cfg(test)]
    went: Vec<Instant>,
}

/// What a request holding a turn should do at a given time.
#[derive(Debug, PartialEq, Eq)]
enum Next {
    Go,
    /// Its turn, but the host's interval hasn't passed: wait this long.
    Wait(Duration),
    /// Not its turn yet: wait until a request goes.
    Queued,
}

impl Limiter {
    pub(super) fn new(limits: Vec<(String, Duration)>) -> Limiter {
        Limiter {
            limits,
            hosts: Mutex::new(HashMap::new()),
            went: Condvar::new(),
        }
    }

    /// Blocks until `host` may take another request, and records that it went.
    pub(super) fn wait_turn(&self, host: &str) {
        let Some(interval) = self.interval(host) else {
            return;
        };
        let key = host.to_ascii_lowercase();
        let mut hosts = self.lock();
        let turn = take_turn(&mut hosts, &key);
        loop {
            match try_go(&mut hosts, &key, turn, interval, Instant::now()) {
                Next::Go => {
                    self.went.notify_all();
                    return;
                }
                Next::Wait(d) => {
                    hosts = self
                        .went
                        .wait_timeout(hosts, d)
                        .unwrap_or_else(|e| e.into_inner())
                        .0;
                }
                Next::Queued => hosts = self.went.wait(hosts).unwrap_or_else(|e| e.into_inner()),
            }
        }
    }

    fn interval(&self, host: &str) -> Option<Duration> {
        self.limits
            .iter()
            .find(|(h, _)| h.eq_ignore_ascii_case(host))
            .map(|(_, d)| *d)
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Host>> {
        self.hosts.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Hands out the next turn at `key`.
fn take_turn(hosts: &mut HashMap<String, Host>, key: &str) -> u64 {
    let h = hosts.entry(key.to_string()).or_default();
    h.issued += 1;
    h.issued - 1
}

/// Whether `turn` may go at `now`; if it does, records that it went then.
fn try_go(
    hosts: &mut HashMap<String, Host>,
    key: &str,
    turn: u64,
    interval: Duration,
    now: Instant,
) -> Next {
    let h = hosts.entry(key.to_string()).or_default();
    if h.serving != turn {
        return Next::Queued;
    }
    if let Some(free) = h.last.map(|t| t + interval).filter(|&free| free > now) {
        return Next::Wait(free - now);
    }
    h.last = Some(now);
    h.serving += 1;
    #[cfg(test)]
    h.went.push(now);
    Next::Go
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEC: Duration = Duration::from_secs(1);

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn turns_follow_each_hosts_pace() {
        let mut hosts = HashMap::new();
        let t = Instant::now();
        let a1 = take_turn(&mut hosts, "a");
        let a2 = take_turn(&mut hosts, "a");
        // The second waits for the first to go, then for the interval.
        assert_eq!(try_go(&mut hosts, "a", a2, SEC, t), Next::Queued);
        assert_eq!(try_go(&mut hosts, "a", a1, SEC, t), Next::Go);
        assert_eq!(
            try_go(&mut hosts, "a", a2, SEC, t + ms(400)),
            Next::Wait(ms(600))
        );
        // Another host keeps its own pace.
        let b1 = take_turn(&mut hosts, "b");
        assert_eq!(try_go(&mut hosts, "b", b1, ms(334), t + ms(400)), Next::Go);
        assert_eq!(try_go(&mut hosts, "a", a2, SEC, t + SEC), Next::Go);
        // After a quiet spell the next request goes at once.
        let a3 = take_turn(&mut hosts, "a");
        assert_eq!(try_go(&mut hosts, "a", a3, SEC, t + 10 * SEC), Next::Go);
    }

    #[test]
    fn a_late_request_pushes_the_next_one_back() {
        let mut hosts = HashMap::new();
        let t = Instant::now();
        let turns: Vec<_> = (0..3).map(|_| take_turn(&mut hosts, "a")).collect();
        assert_eq!(try_go(&mut hosts, "a", turns[0], ms(100), t), Next::Go);
        // The second was due at 100 ms but its thread only woke at 116 ms.
        assert_eq!(
            try_go(&mut hosts, "a", turns[1], ms(100), t + ms(116)),
            Next::Go
        );
        // The third, on time at 200 ms, still keeps 100 ms from the second.
        assert_eq!(
            try_go(&mut hosts, "a", turns[2], ms(100), t + ms(200)),
            Next::Wait(ms(16))
        );
        assert_eq!(
            try_go(&mut hosts, "a", turns[2], ms(100), t + ms(216)),
            Next::Go
        );
    }

    #[test]
    fn a_burst_from_many_threads_keeps_the_interval() {
        let l = std::sync::Arc::new(Limiter::new(vec![("a".into(), ms(30))]));
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let l = l.clone();
                std::thread::spawn(move || l.wait_turn("a"))
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        let went = l.lock()["a"].went.clone();
        let gaps: Vec<_> = went.windows(2).map(|p| p[1] - p[0]).collect();
        assert_eq!(went.len(), 8);
        assert!(gaps.iter().all(|&g| g >= ms(30)), "gaps: {gaps:?}");
    }

    #[test]
    fn an_unlimited_host_never_waits() {
        let l = Limiter::new(vec![("a".into(), SEC)]);
        let t = Instant::now();
        for _ in 0..5 {
            l.wait_turn("c");
        }
        assert!(t.elapsed() < ms(100));
    }

    #[test]
    fn host_names_ignore_case() {
        let l = Limiter::new(vec![("a".into(), ms(50))]);
        let t = Instant::now();
        l.wait_turn("a");
        l.wait_turn("A");
        assert!(t.elapsed() >= ms(50));
    }
}
