//! Crash reports: kept on the phone and offered at the next start (§12).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use super::file::write_atomic;

/// A crash report kept from an earlier run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrashReport {
    /// When it happened (milliseconds since 1970).
    pub when_ms: u64,
    /// What happened and where, as the app can send it on.
    pub text: String,
    /// Its file's name, so Dismiss removes only the reports shown.
    pub name: String,
}

pub(super) fn dir(root: &Path) -> PathBuf {
    root.join("crashes")
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Keeps one report under `root` (the store's folder), without needing the store open.
pub(super) fn record(root: &Path, text: &str) -> io::Result<PathBuf> {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let dir = dir(root);
    fs::create_dir_all(&dir)?;
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    let path = dir.join(format!("{}-{}-{n}.txt", now_ms(), std::process::id()));
    write_atomic(&path, text.as_bytes())?;
    Ok(path)
}

/// The reports kept, oldest first.
pub(super) fn list(root: &Path) -> Vec<CrashReport> {
    let Ok(entries) = fs::read_dir(dir(root)) else {
        return vec![];
    };
    let mut reports: Vec<CrashReport> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let stem = name.strip_suffix(".txt")?;
            let when_ms = stem.split('-').next()?.parse().ok()?;
            let text = fs::read_to_string(entry.path()).ok()?;
            Some(CrashReport {
                when_ms,
                text,
                name: name.clone(),
            })
        })
        .collect();
    reports.sort_by_key(|r| r.when_ms);
    reports
}

/// Makes a panic anywhere in the core leave a report under `root` (with where it happened and the backtrace),
/// then goes on as before (the earlier hook still runs).
pub(super) fn install_hook(root: PathBuf) {
    let earlier = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let backtrace = std::backtrace::Backtrace::force_capture();
        let _ = record(&root, &format!("{info}\n\n{backtrace}"));
        earlier(info);
    }));
}
