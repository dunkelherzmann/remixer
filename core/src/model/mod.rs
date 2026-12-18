//! The app's data model and its defaults (R02): what the screens show and the core works on, in one place
//! (SPECIFICATION.md). Plain data with serde, so the store (R15) can save it; the FFI (hrx-ffi's api.rs) hands the
//! same types to Kotlin. Times are milliseconds, scores are out of 100.

mod files;
mod job;
mod library;
mod manual;
mod release;
mod settings;

pub use files::*;
pub use job::*;
pub use library::*;
pub use manual::*;
pub use release::*;
pub use settings::*;

/// An id the app gives to anything the screens point at (an added item, a job, a split point, a History entry, a
/// Trash item). Unique for the app's whole life, never reused.
pub type Id = u64;

#[cfg(test)]
mod tests;
