//! Hands the bindings the app's version: VERSION plus the commits since it changed (scripts/version.sh), as Gradle
//! takes it for the APK, so About's core line matches the APK.
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=../VERSION");
    if std::path::Path::new("../VERSION.patch").is_file() {
        println!("cargo:rerun-if-changed=../VERSION.patch");
    }
    println!("cargo:rerun-if-changed=../.git/logs/HEAD");
    let version = Command::new("sh")
        .arg("../scripts/version.sh")
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| {
            format!(
                "{}.0",
                std::fs::read_to_string("../VERSION")
                    .unwrap_or_default()
                    .trim()
            )
        });
    println!("cargo:rustc-env=HRX_VERSION={version}");
}
