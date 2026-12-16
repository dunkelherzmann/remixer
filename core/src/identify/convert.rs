//! A MusicBrainz release as the app's model holds it, and the bits of it scoring needs.

use crate::model::{self, MediaHint};
use crate::musicbrainz::{Release, Track, COVER_ART_URL};

/// Every medium's tracks in order.
pub(super) fn flat_tracks(r: &Release) -> Vec<&Track> {
    r.media.iter().flat_map(|m| &m.tracks).collect()
}

/// The tracks' lengths in order (0 when unknown).
pub(super) fn lengths(r: &Release) -> Vec<u64> {
    flat_tracks(r)
        .iter()
        .map(|t| t.length_ms.unwrap_or(0))
        .collect()
}

/// The same split points would come from both: as many tracks, each within a second.
pub(super) fn same_lengths(a: &[u64], b: &[u64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.abs_diff(*y) <= 1000)
}

/// True when one of the release's media is of the kind the name hinted.
pub(super) fn media_matches(r: &Release, hint: MediaHint) -> bool {
    let word = match hint {
        MediaHint::Vinyl => "Vinyl",
        MediaHint::Cd => "CD",
        MediaHint::Cassette => "Cassette",
        MediaHint::Digital => "Digital",
    };
    r.media
        .iter()
        .any(|m| m.format.as_deref().is_some_and(|f| f.contains(word)))
}

/// "12″ Vinyl", "2 CD", "CD + DVD": runs of the same format counted, joined by " + ".
fn media(r: &Release) -> String {
    let mut runs: Vec<(String, u32)> = Vec::new();
    for m in &r.media {
        let f = m.format.as_deref().unwrap_or("Unknown").replace('"', "″");
        match runs.last_mut() {
            Some((last, n)) if *last == f => *n += 1,
            _ => runs.push((f, 1)),
        }
    }
    runs.iter()
        .map(|(f, n)| {
            if *n > 1 {
                format!("{n} {f}")
            } else {
                f.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

/// The release as the screens and the store hold it.
pub fn to_model(r: &Release) -> model::Release {
    let label = r.labels.iter().find(|l| l.name.is_some());
    model::Release {
        id: r.id.clone(),
        release_group_id: r.release_group.id.clone(),
        title: r.title.clone(),
        artist: r.artist.clone(),
        year: r.year,
        date: r.date.clone(),
        country: r.country.clone(),
        label: label.and_then(|l| l.name.clone()),
        catalog_number: r.labels.iter().find_map(|l| l.catalog_number.clone()),
        barcode: r.barcode.clone().filter(|b| !b.is_empty()),
        media: media(r),
        tracks: r
            .media
            .iter()
            .flat_map(|m| {
                m.tracks.iter().map(move |t| model::Track {
                    id: t.id.clone(),
                    recording_id: t.recording_id.clone(),
                    number: t.number.clone(),
                    title: t.title.clone(),
                    artist: t.artist.clone(),
                    length_ms: t.length_ms.unwrap_or(0),
                    disc: m.position,
                })
            })
            .collect(),
        cover_url: (r.has_front_cover != Some(false))
            .then(|| format!("{COVER_ART_URL}/release/{}/front-250", r.id)),
    }
}
