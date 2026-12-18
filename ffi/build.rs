//! Hands the bindings the app's version: VERSION plus the commits since it changed, as scripts/version.sh prints it
//! and Gradle takes it for the APK, so About's core line matches the APK. Done here in Rust with git, not through
//! `sh`, because Windows has no `sh` on its PATH and its builds lost the commit count (0.1.0 instead of 0.1.510).
use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg("..")
        .args(args)
        .output()
        .ok()
        .filter(|out| out.status.success())?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!text.is_empty()).then_some(text)
}

fn main() {
    println!("cargo:rerun-if-changed=../VERSION");
    if std::path::Path::new("../VERSION.patch").is_file() {
        println!("cargo:rerun-if-changed=../VERSION.patch");
    }
    if let Some(head) = git(&["rev-parse", "--git-path", "logs/HEAD"]) {
        let head = std::path::Path::new(&head);
        let head = if head.is_absolute() {
            head.to_path_buf()
        } else {
            std::path::Path::new("..").join(head)
        };
        println!("cargo:rerun-if-changed={}", head.display());
    }
    let base: String = std::fs::read_to_string("../VERSION")
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    // linux/build.sh counts on the host and passes the count in: its Flatpak SDK sandbox sees only the source folder,
    // and in a git worktree .git points outside it, so git can't run there.
    println!("cargo:rerun-if-env-changed=HRX_VERSION_PATCH");
    let digits = |p: String| {
        let p = p.trim().to_string();
        (!p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())).then_some(p)
    };
    let patch = std::env::var("HRX_VERSION_PATCH")
        .ok()
        .and_then(digits)
        .or_else(
            || match git(&["log", "-1", "--format=%H", "--", "VERSION"]) {
                Some(since) => git(&["rev-list", "--count", &format!("{since}..HEAD")]),
                None => std::fs::read_to_string("../VERSION.patch")
                    .ok()
                    .and_then(digits),
            },
        )
        .unwrap_or_else(|| "0".into());
    println!("cargo:rustc-env=HRX_VERSION={base}.{patch}");
}
