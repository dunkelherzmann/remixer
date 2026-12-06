//! Herb's Remixer's core: everything but the screens (SPECIFICATION.md; stack in docs/proof.md). The Android app
//! calls it through hrx-ffi (UniFFI). Each module is one piece of the crew plan and is filled in by that piece;
//! the skeleton declares them all so no piece edits this file.

/// The AcoustID client (R06).
pub mod acoustid;
/// Decoding, probing and waveform peaks (R03).
pub mod audio;
/// CUE sheet import and export (R14).
pub mod cue;
/// Cutting without re-encoding (R10).
pub mod cut;
/// Optional vinyl click removal (R11).
pub mod declick;
/// Chromaprint fingerprints (R04).
pub mod fingerprint;
/// Tags from the file name, folder and existing tags (R08).
pub mod hints;
/// Identifying the release and each track, grouping by album (R12).
pub mod identify;
/// The job runner (R16).
pub mod jobs;
/// The app's data model and its defaults (R02).
pub mod model;
/// The MusicBrainz and Cover Art Archive clients (R07).
pub mod musicbrainz;
/// The rate-limited request queue and answer cache (R05).
pub mod net;
/// Split points: silence, snapping, sides, trim (R09).
pub mod split;
/// The app's data: settings, queue, History, Trash, backups (R15).
pub mod store;
/// Tag writing, cover art, file naming (R13).
pub mod tags;
/// The timestamped tracklist (R14).
pub mod tracklist;

/// The app's version, as scripts/version.sh gives it (passed in by the build).
pub fn version() -> &'static str {
    option_env!("HRX_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert!(!super::version().is_empty());
    }
}
