//! Hands the bindings the app's version, as the desktop apps do does: `version.txt` when a build script wrote one
//! (scripts/android/build-core.sh does, so About's core line matches the APK), else VERSION plus the commits
//! since it changed (scripts/version.sh).
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=../VERSION");
    println!("cargo:rerun-if-changed=../version.txt");
    println!("cargo:rerun-if-changed=../.git/logs/HEAD");
    let written = std::fs::read_to_string("../version.txt")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());
    let counted = || {
        Command::new("sh")
            .arg("../scripts/version.sh")
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
            .filter(|v| !v.is_empty())
    };
    let version = written.or_else(counted).unwrap_or_else(|| {
        format!(
            "{}.0",
            std::fs::read_to_string("../VERSION")
                .unwrap_or_default()
                .trim()
        )
    });
    println!("cargo:rustc-env=HRX_VERSION={version}");
}
