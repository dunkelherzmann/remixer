//! Cover search across editions (docs/studies/manual-tagging.md, "Pick a cover separately"; build order step 4).
//!
//! The Cover Art Archive has no keyword index, so the editions come from a MusicBrainz search by artist and album
//! ([`super::MusicBrainz::search_page`]); [`MusicBrainz::cover_images`] lists one edition's pictures when the user
//! opens it, [`MusicBrainz::cover_thumbnail`] loads a 250 px thumbnail on demand, and [`MusicBrainz::fetch_cover`]
//! fetches the chosen picture once, at the chosen size. Every address is built here from checked IDs, never taken from
//! an answer. A 404 means no art; a busy service is retried by the queue (503s back off). A fetched picture must be a
//! JPEG or PNG of at most [`MAX_COVER_BYTES`] whose header reads and whose pixels stay under [`MAX_COVER_PIXELS`];
//! anything else is refused and the draft's cover stays as it was.

use lofty::picture::PictureInformation;
use serde::Deserialize;

use crate::model::CoverSize;
use crate::net::NetError;

use super::search::{Searches, Ticket};
use super::{check_id, parse, MusicBrainz, MusicBrainzError};

/// The largest picture file taken (as a picked cover: `jobs::manual`'s limit).
pub const MAX_COVER_BYTES: usize = 20 * 1024 * 1024;
/// The most pixels a taken picture may have (about 8000 × 5000): decoding it needs four bytes a pixel.
pub const MAX_COVER_PIXELS: u64 = 40_000_000;

/// One picture of an edition in the Cover Art Archive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoverImage {
    /// The archive's picture ID (digits).
    pub id: String,
    pub front: bool,
    /// "Front", "Back", "Booklet"…
    pub types: Vec<String>,
    pub comment: Option<String>,
    /// The original's file type from its name: "jpg" or "png"; `None` for any other, which can't be taken whole.
    pub extension: Option<String>,
}

/// A picture fetched for the draft, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FetchedCover {
    pub bytes: Vec<u8>,
    /// "jpg" or "png".
    pub kind: &'static str,
    pub width: u32,
    pub height: u32,
}

impl MusicBrainz {
    /// The pictures of one edition, front ones first; empty when the archive has none (404). Kept in the cache.
    pub fn cover_images(
        &self,
        release_id: &str,
        searches: &Searches,
        ticket: Ticket,
    ) -> Result<Vec<CoverImage>, MusicBrainzError> {
        check_id(release_id)?;
        searches.check(ticket)?;
        let url = format!("{}/release/{release_id}", self.cover_art_url);
        let body = match self.net.get_cached(&url) {
            Ok(body) => body,
            Err(NetError::Status { status: 404 }) => return Ok(Vec::new()),
            Err(e) => return Err(e.into()),
        };
        searches.check(ticket)?;
        let raw: RawListing = parse(&body)?;
        let mut images: Vec<CoverImage> = raw
            .images
            .into_iter()
            .filter_map(|i| {
                let id = match i.id {
                    serde_json::Value::Number(n) => n.to_string(),
                    serde_json::Value::String(s) => s,
                    _ => return None,
                };
                if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                let extension = i
                    .image
                    .as_deref()
                    .and_then(|u| u.rsplit_once('.'))
                    .map(|(_, e)| e.to_ascii_lowercase())
                    .and_then(|e| match e.as_str() {
                        "jpg" | "jpeg" => Some("jpg".to_string()),
                        "png" => Some("png".to_string()),
                        _ => None,
                    });
                Some(CoverImage {
                    id,
                    front: i.front,
                    types: i.types,
                    comment: i.comment.filter(|c| !c.trim().is_empty()),
                    extension,
                })
            })
            .collect();
        images.sort_by_key(|i| !i.front);
        Ok(images)
    }

    /// A 250 px thumbnail of one picture (`image` `None`: the edition's front), loaded when it comes into view;
    /// `None` when the archive has none. Kept in the cache, unchecked: it is only shown.
    pub fn cover_thumbnail(
        &self,
        release_id: &str,
        image: Option<&CoverImage>,
        searches: &Searches,
        ticket: Ticket,
    ) -> Result<Option<Vec<u8>>, MusicBrainzError> {
        searches.check(ticket)?;
        let got = self.cover_bytes(release_id, image, CoverSize::Px250)?;
        searches.check(ticket)?;
        Ok(got)
    }

    /// The chosen picture at `size` (`image` `None`: the edition's front), fetched once and checked. `None` when the
    /// archive has none: the draft's cover stays as it was.
    pub fn fetch_cover(
        &self,
        release_id: &str,
        image: Option<&CoverImage>,
        size: CoverSize,
        searches: &Searches,
        ticket: Ticket,
    ) -> Result<Option<FetchedCover>, MusicBrainzError> {
        searches.check(ticket)?;
        let Some(bytes) = self.cover_bytes(release_id, image, size)? else {
            return Ok(None);
        };
        searches.check(ticket)?;
        check_cover(bytes).map(Some)
    }

    fn cover_bytes(
        &self,
        release_id: &str,
        image: Option<&CoverImage>,
        size: CoverSize,
    ) -> Result<Option<Vec<u8>>, MusicBrainzError> {
        check_id(release_id)?;
        let name = match (image, size.px()) {
            (None, Some(px)) => format!("front-{px}"),
            (None, None) => "front".to_string(),
            (Some(i), px) => {
                if i.id.is_empty() || !i.id.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(MusicBrainzError::BadId { id: i.id.clone() });
                }
                match (px, &i.extension) {
                    (Some(px), _) => format!("{}-{px}.jpg", i.id),
                    (None, Some(ext)) => format!("{}.{ext}", i.id),
                    (None, None) => return Err(MusicBrainzError::BadCover),
                }
            }
        };
        let url = format!("{}/release/{release_id}/{name}", self.cover_art_url);
        match self.net.get_cached(&url) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(NetError::Status { status: 404 }) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}

/// A picture is taken only if it is a JPEG or PNG within the size limits whose header reads.
pub fn check_cover(bytes: Vec<u8>) -> Result<FetchedCover, MusicBrainzError> {
    if bytes.len() > MAX_COVER_BYTES {
        return Err(MusicBrainzError::CoverTooLarge {
            reason: format!("{} bytes, more than 20 MB", bytes.len()),
        });
    }
    let (kind, info) = if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        ("jpg", PictureInformation::from_jpeg(&bytes))
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        ("png", PictureInformation::from_png(&bytes))
    } else {
        return Err(MusicBrainzError::BadCover);
    };
    let info = info.map_err(|_| MusicBrainzError::BadCover)?;
    if info.width == 0 || info.height == 0 {
        return Err(MusicBrainzError::BadCover);
    }
    let pixels = info.width as u64 * info.height as u64;
    if pixels > MAX_COVER_PIXELS {
        return Err(MusicBrainzError::CoverTooLarge {
            reason: format!("{} × {} pixels", info.width, info.height),
        });
    }
    Ok(FetchedCover {
        bytes,
        kind,
        width: info.width,
        height: info.height,
    })
}

#[derive(Deserialize)]
struct RawListing {
    #[serde(default)]
    images: Vec<RawImage>,
}

#[derive(Deserialize)]
struct RawImage {
    id: serde_json::Value,
    #[serde(default)]
    front: bool,
    #[serde(default)]
    types: Vec<String>,
    comment: Option<String>,
    image: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PNG header of `w` × `h` (signature and IHDR; enough for the header check).
    pub(crate) fn png(w: u32, h: u32) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR".to_vec();
        b.extend(w.to_be_bytes());
        b.extend(h.to_be_bytes());
        b.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
        b
    }

    #[test]
    fn a_cover_must_be_a_readable_jpeg_or_png_within_the_limits() {
        let ok = check_cover(png(1200, 1200)).unwrap();
        assert_eq!((ok.kind, ok.width, ok.height), ("png", 1200, 1200));
        assert!(matches!(
            check_cover(png(10_000, 10_000)),
            Err(MusicBrainzError::CoverTooLarge { .. })
        ));
        assert_eq!(check_cover(png(0, 10)), Err(MusicBrainzError::BadCover));
        assert_eq!(
            check_cover(b"GIF89a....".to_vec()),
            Err(MusicBrainzError::BadCover)
        );
        assert_eq!(
            check_cover(b"\xFF\xD8\xFF".to_vec()),
            Err(MusicBrainzError::BadCover)
        );
        let mut big = png(10, 10);
        big.resize(MAX_COVER_BYTES + 1, 0);
        assert!(matches!(
            check_cover(big),
            Err(MusicBrainzError::CoverTooLarge { .. })
        ));
    }
}
