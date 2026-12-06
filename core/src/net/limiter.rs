//! Per-host request limits: each request takes the host's next free slot, so a burst from many threads is spread
//! out at the host's pace however the threads interleave.

use std::collections::HashMap;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

pub(super) struct Limiter {
    limits: Vec<(String, Duration)>,
    /// The earliest time each host's next request may go.
    next: Mutex<HashMap<String, Instant>>,
}

impl Limiter {
    pub(super) fn new(limits: Vec<(String, Duration)>) -> Limiter {
        Limiter {
            limits,
            next: Mutex::new(HashMap::new()),
        }
    }

    /// Blocks until `host` may take another request, and books it.
    pub(super) fn wait_turn(&self, host: &str) {
        let at = self.book(host, Instant::now());
        let now = Instant::now();
        if at > now {
            thread::sleep(at - now);
        }
    }

    /// The slot a request asked for at `now` gets.
    fn book(&self, host: &str, now: Instant) -> Instant {
        let Some((_, interval)) = self
            .limits
            .iter()
            .find(|(h, _)| h.eq_ignore_ascii_case(host))
        else {
            return now;
        };
        let mut next = self.next.lock().unwrap_or_else(|e| e.into_inner());
        let key = host.to_ascii_lowercase();
        let slot = next.get(&key).map_or(now, |&t| t.max(now));
        next.insert(key, slot + *interval);
        slot
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_follow_each_hosts_pace() {
        let l = Limiter::new(vec![
            ("a".into(), Duration::from_secs(1)),
            ("b".into(), Duration::from_millis(334)),
        ]);
        let t = Instant::now();
        assert_eq!(l.book("a", t), t);
        assert_eq!(l.book("a", t), t + Duration::from_secs(1));
        assert_eq!(l.book("A", t), t + Duration::from_secs(2));
        // Another host keeps its own pace.
        assert_eq!(l.book("b", t), t);
        assert_eq!(l.book("b", t), t + Duration::from_millis(334));
        // A host with no limit always goes now.
        assert_eq!(l.book("c", t), t);
        assert_eq!(l.book("c", t), t);
        // After a quiet spell the next request goes at once.
        let later = t + Duration::from_secs(10);
        assert_eq!(l.book("a", later), later);
    }
}
