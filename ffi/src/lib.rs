//! The Kotlin-facing API of hrx-core for the Android app, generated into Kotlin by UniFFI
//! (scripts/android/build-core.sh). The contract and its fake backend are R02's (api.rs, fake.rs); the real backend
//! behind it is R20's (real.rs).

uniffi::setup_scaffolding!();

pub mod api;
mod fake;
pub mod real;

/// The app's version as the core sees it: About shows it, and the instrumented test checks it equals the APK's.
#[uniffi::export]
pub fn core_version() -> String {
    env!("HRX_VERSION").to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn core_version_matches_version_sh() {
        let out = std::process::Command::new("sh")
            .arg("../scripts/version.sh")
            .output()
            .unwrap();
        assert_eq!(
            super::core_version(),
            String::from_utf8_lossy(&out.stdout).trim()
        );
    }
}
