//! Settings and their defaults (spec §12; design/layout.md, Settings).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    /// Follow the phone (English or Spanish, else English).
    FollowPhone,
    English,
    Spanish,
}

/// The ID3 version MP3 tags are written in (§7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Id3Version {
    V24,
    /// For older players.
    V23,
}

/// The embedded cover's size (§7): the Cover Art Archive's 250, 500, 1200 px, or the original.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoverSize {
    Px250,
    Px500,
    Px1200,
    Original,
}

impl CoverSize {
    /// The size in pixels, None for the original.
    pub fn px(self) -> Option<u32> {
        match self {
            CoverSize::Px250 => Some(250),
            CoverSize::Px500 => Some(500),
            CoverSize::Px1200 => Some(1200),
            CoverSize::Original => None,
        }
    }
}

/// Every setting of §12, each with its default (`Settings::default()`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: Language,
    /// The output folder: Android's tree URI from its folder picker; the default is the phone's Music folder.
    pub output_folder: String,
    /// The file naming pattern (§7), in the words Settings shows: Artist, Album, Year, NN (track), D (disc), Title.
    pub file_naming: String,
    /// "Tag files in place": off, so single tracks are tagged as copies (my choice) and the originals stay.
    pub tag_in_place: bool,
    pub id3_version: Id3Version,
    pub cover_size: CoverSize,
    /// Also save cover.jpg in the album folder.
    pub save_cover_jpg: bool,
    /// Trim leading and trailing silence from each track down to the padding (§3.3).
    pub trim_silence: bool,
    pub padding_ms: u32,
    /// Detect Silence's threshold, in dBFS (§3.1).
    pub silence_threshold_db: i16,
    pub min_silence_ms: u32,
    /// "Use the best match automatically" (§5.3): above the level and ahead of the next by the lead.
    pub auto_best_match: bool,
    pub best_match_level: u8,
    pub best_match_lead: u8,
    /// Below it a track stays Unmatched (§5.3).
    pub match_threshold: u8,
    /// Vinyl click removal (§4.5): off; turning it on asks first, since it re-encodes.
    pub click_removal: bool,
    /// The user's own AcoustID API key (None: the app's own key).
    pub acoustid_api_key: Option<String>,
    /// Lookups only on Wi-Fi.
    pub wifi_only: bool,
    /// Look up missing plain lyrics on LRCLIB (E145); off until turned on, since song names leave the device.
    pub lyrics_lookup: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: Language::FollowPhone,
            output_folder: "Music".into(),
            file_naming: "Artist/Album (Year)/NN Title".into(),
            tag_in_place: false,
            id3_version: Id3Version::V24,
            cover_size: CoverSize::Px500,
            save_cover_jpg: false,
            trim_silence: true,
            padding_ms: 300,
            silence_threshold_db: -50,
            min_silence_ms: 1500,
            auto_best_match: true,
            best_match_level: 85,
            best_match_lead: 10,
            match_threshold: 60,
            click_removal: false,
            acoustid_api_key: None,
            wifi_only: false,
            lyrics_lookup: false,
        }
    }
}

/// A setting outside what the app accepts, named so the message can say which.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{setting} must be {allowed}")]
pub struct BadSetting {
    pub setting: &'static str,
    pub allowed: &'static str,
}

impl Settings {
    /// Checks every value at the boundary, before it is saved.
    pub fn validate(&self) -> Result<(), BadSetting> {
        let bad = |setting, allowed| Err(BadSetting { setting, allowed });
        if self.output_folder.trim().is_empty() {
            return bad("Output folder", "a folder");
        }
        if !self.file_naming.contains("Title") {
            return bad("File naming", "a pattern with Title in it");
        }
        if self.file_naming.starts_with('/') || self.file_naming.split('/').any(|p| p == "..") {
            return bad("File naming", "a pattern inside the output folder");
        }
        if self.padding_ms > 5_000 {
            return bad("Padding", "between 0 and 5 s");
        }
        if !(-90..=-20).contains(&self.silence_threshold_db) {
            return bad("Silence threshold", "between −90 and −20 dB");
        }
        if !(200..=10_000).contains(&self.min_silence_ms) {
            return bad("Minimum silence duration", "between 0.2 and 10 s");
        }
        if !(50..=99).contains(&self.best_match_level) {
            return bad("Best match level", "between 50 and 99");
        }
        if self.best_match_lead > 50 {
            return bad("Best match lead", "between 0 and 50");
        }
        if self.match_threshold > 100 {
            return bad("Match threshold", "between 0 and 100");
        }
        if let Some(key) = &self.acoustid_api_key {
            if key.trim().is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric()) {
                return bad("AcoustID API key", "letters and digits only");
            }
        }
        Ok(())
    }
}
