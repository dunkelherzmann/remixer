//! Grouping single tracks and batches by album (§6), and Move to Album….
//!
//! Files go together when their recordings share a release group: the group most files share first (ties: more
//! files with the same album tag, an album over a compilation, more distinct track numbers, then the order met), as
//! long as at least two files share it. A file that shares none stands on its own, unless its album tag and folder
//! are those of a group's file; files no fingerprint matched go by album tag and folder the same way.

use std::collections::{BTreeMap, HashSet};

use super::Segment;
use crate::hints::similarity;

/// A recording's match below this AcoustID score doesn't count for grouping.
pub const GROUP_MIN_SCORE: f64 = 0.5;

/// What grouping knows of a file besides its lookup: its album tag, its folder and its tagged or inferred track number.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrackFile {
    pub album: Option<String>,
    pub folder: String,
    pub number: Option<u32>,
}

/// One album's files (indices into the batch), with the release group they share when the fingerprints found one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub files: Vec<usize>,
    pub release_group: Option<String>,
}

fn same_album(a: &TrackFile, b: &TrackFile) -> bool {
    match (&a.album, &b.album) {
        (Some(x), Some(y)) => a.folder == b.folder && similarity(x, y) >= 90,
        _ => false,
    }
}

/// The batch's groups, in the order of their first file. `files[i]` and `segments[i]` are the same file.
pub fn group(files: &[TrackFile], segments: &[Segment]) -> Vec<Group> {
    // Each file's release groups, and whether each group is an album (not a compilation, single or live album).
    let mut of: Vec<HashSet<&str>> = Vec::new();
    let mut album: BTreeMap<&str, bool> = BTreeMap::new();
    for s in segments {
        let mut set = HashSet::new();
        for m in s.matches.iter().filter(|m| m.score >= GROUP_MIN_SCORE) {
            for g in m.recordings.iter().flat_map(|r| &r.release_groups) {
                set.insert(g.id.as_str());
                album.insert(
                    &g.id,
                    g.kind.as_deref() == Some("Album") && g.secondary_kinds.is_empty(),
                );
            }
        }
        of.push(set);
    }
    assert_eq!(files.len(), segments.len(), "a file and its lookup each");
    let mut left: Vec<usize> = (0..files.len()).collect();
    let mut groups: Vec<Group> = Vec::new();
    loop {
        let best = album
            .keys()
            .map(|g| {
                let cover: Vec<usize> = left
                    .iter()
                    .copied()
                    .filter(|&i| of[i].contains(g))
                    .collect();
                let tagged = cover
                    .iter()
                    .filter(|&&i| {
                        cover
                            .iter()
                            .any(|&j| j != i && same_album(&files[i], &files[j]))
                    })
                    .count();
                let numbers: HashSet<u32> = cover.iter().filter_map(|&i| files[i].number).collect();
                let first = cover.first().copied().unwrap_or(usize::MAX);
                (
                    (
                        cover.len(),
                        tagged,
                        album[g],
                        numbers.len(),
                        std::cmp::Reverse(first),
                    ),
                    *g,
                    cover,
                )
            })
            .max_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(a.1)));
        match best {
            Some((_, g, cover)) if cover.len() >= 2 => {
                left.retain(|i| !cover.contains(i));
                groups.push(Group {
                    files: cover,
                    release_group: Some(g.to_string()),
                });
            }
            _ => break,
        }
    }
    // A folder alone is weak evidence. Only infer an untagged album if
    // every song in this exact folder forms one uninterrupted 1..N run
    // and no fingerprint supplies a competing release. Never use these
    // inferred groups as release matches.
    let mut folders = BTreeMap::<&str, Vec<usize>>::new();
    for (i, file) in files.iter().enumerate() {
        folders.entry(&file.folder).or_default().push(i);
    }
    let mut grouped = vec![false; files.len()];
    for (folder, indices) in folders {
        if indices.len() < 2
            || indices
                .iter()
                .any(|&i| files[i].album.is_some() || !of[i].is_empty())
        {
            continue;
        }
        let name = folder.rsplit(['/', '\\']).next().unwrap_or_default().trim();
        if name.is_empty() || crate::hints::is_generic_folder(name) {
            continue;
        }
        let mut numbers: Vec<_> = indices.iter().filter_map(|&i| files[i].number).collect();
        numbers.sort_unstable();
        if numbers.into_iter().eq(1..=indices.len() as u32) {
            for &i in &indices {
                grouped[i] = true;
            }
            groups.push(Group {
                files: indices,
                release_group: None,
            });
        }
    }
    left.retain(|&i| !grouped[i]);
    // What's left joins a group by album tag and folder, or another such file, or stands alone.
    for i in left {
        let joined = files[i].album.as_ref().and_then(|_| {
            groups
                .iter_mut()
                .find(|g| g.files.iter().any(|&j| same_album(&files[i], &files[j])))
        });
        match joined {
            Some(g) => g.files.push(i),
            None => groups.push(Group {
                files: vec![i],
                release_group: of[i]
                    .iter()
                    .min_by_key(|g| (!album[*g], **g))
                    .map(|g| g.to_string()),
            }),
        }
    }
    for g in &mut groups {
        g.files.sort_unstable();
    }
    groups.sort_by_key(|g| g.files[0]);
    groups
}

/// Move to Album… (§6): `file` leaves its group for group `to` (an index before the move), or for a group of its
/// own with `None`. Groups left empty go.
pub fn move_to_album(groups: &mut Vec<Group>, file: usize, to: Option<usize>) {
    let from = groups.iter().position(|g| g.files.contains(&file));
    if from.is_some() && from == to {
        return;
    }
    if let Some(f) = from {
        groups[f].files.retain(|&i| i != file);
    }
    match to.and_then(|t| groups.get_mut(t)) {
        Some(g) => {
            g.files.push(file);
            g.files.sort_unstable();
        }
        None => groups.push(Group {
            files: vec![file],
            release_group: None,
        }),
    }
    groups.retain(|g| !g.files.is_empty());
    groups.sort_by_key(|g| g.files[0]);
}
