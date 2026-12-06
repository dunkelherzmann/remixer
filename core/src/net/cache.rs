//! Answers kept on disk, one file per URL. A file holds a marker, the URL and the answer, so a damaged file or two
//! URLs sharing a name read as a miss, never as the wrong answer. Files are written whole, then renamed into place.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

const MARKER: &[u8; 4] = b"HRX1";
const EXTENSION: &str = "answer";

pub(super) struct Cache {
    dir: PathBuf,
}

/// Makes temporary names unique between threads.
static WRITES: AtomicU64 = AtomicU64::new(0);

impl Cache {
    pub(super) fn new(dir: PathBuf) -> Cache {
        Cache { dir }
    }

    fn path(&self, url: &str) -> PathBuf {
        self.dir
            .join(format!("{:016x}.{EXTENSION}", fnv1a(url.as_bytes())))
    }

    pub(super) fn read(&self, url: &str) -> Option<Vec<u8>> {
        let data = fs::read(self.path(url)).ok()?;
        let rest = data.strip_prefix(MARKER)?;
        let (len, rest) = rest.split_first_chunk::<4>()?;
        let len = u32::from_le_bytes(*len) as usize;
        if rest.len() < len || &rest[..len] != url.as_bytes() {
            return None;
        }
        Some(rest[len..].to_vec())
    }

    pub(super) fn write(&self, url: &str, body: &[u8]) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let len = u32::try_from(url.len()).map_err(|_| io::ErrorKind::InvalidInput)?;
        let mut data = Vec::with_capacity(8 + url.len() + body.len());
        data.extend_from_slice(MARKER);
        data.extend_from_slice(&len.to_le_bytes());
        data.extend_from_slice(url.as_bytes());
        data.extend_from_slice(body);
        let tmp = self.dir.join(format!(
            ".{}-{}.tmp",
            std::process::id(),
            WRITES.fetch_add(1, Ordering::Relaxed)
        ));
        fs::write(&tmp, &data)?;
        fs::rename(&tmp, self.path(url)).inspect_err(|_| {
            let _ = fs::remove_file(&tmp);
        })
    }

    fn answers(&self) -> impl Iterator<Item = fs::DirEntry> {
        fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == EXTENSION))
    }

    pub(super) fn size(&self) -> u64 {
        self.answers()
            .filter_map(|e| e.metadata().ok())
            .map(|m| m.len())
            .sum()
    }

    /// Removes every answer, and any half-written one a crash left behind.
    pub(super) fn clear(&self) -> io::Result<()> {
        for e in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let path = e.path();
            if path
                .extension()
                .is_some_and(|x| x == EXTENSION || x == "tmp")
            {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }
}

/// FNV-1a, 64 bits: a stable file name for a URL (collisions are caught by the URL kept in the file).
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cache whose folder goes when the test ends, passed or failed.
    struct TestCache(Cache);

    impl std::ops::Deref for TestCache {
        type Target = Cache;
        fn deref(&self) -> &Cache {
            &self.0
        }
    }

    impl Drop for TestCache {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0.dir);
        }
    }

    fn cache(name: &str) -> TestCache {
        let dir = std::env::temp_dir().join(format!("hrx-cache-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        TestCache(Cache::new(dir))
    }

    #[test]
    fn fnv1a_matches_the_reference() {
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
    }

    #[test]
    fn an_entry_reads_back_and_only_for_its_url() {
        let c = cache("roundtrip");
        assert_eq!(c.read("u"), None);
        assert_eq!(c.size(), 0);
        c.write("u", b"body").unwrap();
        assert_eq!(c.read("u").as_deref(), Some(&b"body"[..]));
        assert_eq!(c.size(), 4 + 4 + 1 + 4);
        // Another URL landing on the same file reads as a miss.
        fs::copy(c.path("u"), c.path("v")).unwrap();
        assert_eq!(c.read("v"), None);
        // An empty answer is an answer too.
        c.write("e", b"").unwrap();
        assert_eq!(c.read("e").as_deref(), Some(&b""[..]));
        c.clear().unwrap();
        assert_eq!(c.read("u"), None);
        assert_eq!(c.size(), 0);
    }

    #[test]
    fn damaged_entries_are_misses() {
        let c = cache("damaged");
        c.write("u", b"body").unwrap();
        for bad in [
            &b""[..],
            b"HRX1",
            b"HRX1\x09\0\0\0u",
            b"XXXX\x01\0\0\0ubody",
        ] {
            fs::write(c.path("u"), bad).unwrap();
            assert_eq!(c.read("u"), None, "{bad:?}");
        }
    }

    #[test]
    fn clear_leaves_other_files() {
        let c = cache("other");
        c.write("u", b"body").unwrap();
        fs::write(c.dir.join("keep.txt"), b"x").unwrap();
        // Left by a crash between writing and renaming.
        fs::write(c.dir.join(".1-0.tmp"), b"half").unwrap();
        c.clear().unwrap();
        assert!(c.dir.join("keep.txt").exists());
        assert!(!c.dir.join(".1-0.tmp").exists());
        assert_eq!(c.read("u"), None);
    }
}
