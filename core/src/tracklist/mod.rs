//! The timestamped tracklist (R14, §9): Export Tracklist, Copy and Share write `MM:SS Artist – Title` lines
//! (`H:MM:SS` past an hour) from a long file's split points and matched tracks, "Unknown" for a part with no match.
//! [`merge`] first folds what the identify step's windows repeat: the same track twice in a row, and windows that
//! flip between two tracks (as Tracklistify and mix-id do).

/// A window of another track no longer than this between two windows of the same track is taken as a misreading
/// (or the overlap of a mix) and folded into it; a longer one is a track played in between, and stays. Identify's
/// windows run 10–30 s, so a flip is one window (or up to three short ones); a real track, even a short interlude,
/// runs longer.
pub const FLIP_MAX_MS: u64 = 30_000;

/// One part of the long file: where it starts and its matched artist and title (None, or blank: no match).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub start_ms: u64,
    pub artist: Option<String>,
    pub title: Option<String>,
}

impl Entry {
    fn artist(&self) -> Option<String> {
        clean(self.artist.as_deref())
    }

    fn title(&self) -> Option<String> {
        clean(self.title.as_deref())
    }

    fn known(&self) -> bool {
        self.artist().is_some() || self.title().is_some()
    }

    /// The same track: artist and title alike, case and spacing aside; two unknown parts are alike too.
    fn same(&self, other: &Entry) -> bool {
        let key = |e: &Entry| {
            (
                e.artist().map(|s| s.to_lowercase()),
                e.title().map(|s| s.to_lowercase()),
            )
        };
        key(self) == key(other)
    }
}

/// The whole sheet: one line per entry after [`merge`], each ending in `\n`.
pub fn render(entries: &[Entry]) -> String {
    render_tracks(&merge(entries))
}

/// The identification step already resolved repeated windows and kept user cuts.
pub(crate) fn render_tracks(entries: &[Entry]) -> String {
    entries.iter().map(|e| line(e) + "\n").collect()
}

/// `12:34 Artist – Title`, `1:02:03 Title` with no artist, `12:34 Unknown` with no match.
pub fn line(e: &Entry) -> String {
    let what = match (e.artist(), e.title()) {
        (Some(a), Some(t)) => format!("{a} – {t}"),
        (Some(a), None) => format!("{a} – Unknown"),
        (None, Some(t)) => t,
        (None, None) => "Unknown".to_string(),
    };
    format!("{} {what}", timestamp(e.start_ms))
}

/// `MM:SS` under an hour, `H:MM:SS` from an hour on; seconds cut, not rounded, so a line never starts late.
pub fn timestamp(ms: u64) -> String {
    let s = ms / 1000;
    if s < 3600 {
        format!("{:02}:{:02}", s / 60, s % 60)
    } else {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    }
}

/// The entries in time order with repeats folded: the same track twice in a row is one entry, and a short part
/// (at most [`FLIP_MAX_MS`]) between two parts of the same known track joins it, so A B A becomes A and A B A B
/// becomes A then B from where B holds.
pub fn merge(entries: &[Entry]) -> Vec<Entry> {
    let mut out: Vec<Entry> = entries.to_vec();
    out.sort_by_key(|e| e.start_ms);
    out.dedup_by(|later, earlier| later.same(earlier));
    let mut i = 1;
    while i + 1 < out.len() {
        let short = out[i + 1].start_ms - out[i].start_ms <= FLIP_MAX_MS;
        if short && out[i - 1].known() && out[i - 1].same(&out[i + 1]) {
            // What follows differed from the dropped repeat (deduped), so from the entry before it: look again
            // from one back, in case the part before now sits between two of the same.
            out.drain(i..i + 2);
            i = (i - 1).max(1);
        } else {
            i += 1;
        }
    }
    out
}

/// Every run of spaces, tabs or line breaks as one space, trimmed; blank as None.
fn clean(s: Option<&str>) -> Option<String> {
    let s = s?.split_whitespace().collect::<Vec<_>>().join(" ");
    (!s.is_empty()).then_some(s)
}

#[cfg(test)]
mod tests;
