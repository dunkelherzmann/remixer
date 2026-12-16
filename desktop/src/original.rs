//! Spec §11. Keep each original unless it is selected and its deletion confirmed.
use hrx_core::audio::open_regular;
use hrx_core::model::{JobKind, JobState};
use hrx_ffi::api::Backend;
use same_file::Handle;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    sync::{mpsc, Mutex},
    time::{Duration, SystemTime},
};

struct Choices {
    paths: Vec<PathBuf>,
    selected: Vec<bool>,
    review_started: Option<std::time::Instant>,
}

impl Choices {
    fn new(paths: Vec<PathBuf>) -> Self {
        Self {
            selected: vec![false; paths.len()],
            paths,
            review_started: None,
        }
    }

    fn review(&mut self) {
        if self.selected.contains(&true) {
            self.review_started = Some(std::time::Instant::now());
        }
    }

    fn ready(&self) -> bool {
        // A double-click on the first button must never confirm deletion.
        self.review_started
            .is_some_and(|t| t.elapsed() >= Duration::from_millis(650))
    }

    fn decision(&self, delete: bool) -> Vec<bool> {
        if delete && self.ready() {
            self.selected.clone()
        } else {
            vec![false; self.paths.len()]
        }
    }

    fn show(&mut self, ui: &mut egui::Ui) -> Option<Vec<bool>> {
        let confirming = self.review_started.is_some();
        let id = egui::Id::unique(("originals", confirming));
        let area = egui::Modal::default_area(id).anchor(egui::Align2::CENTER_TOP, [0., 60.]);
        let modal = egui::Modal::new(id)
            .area(area)
            .show(ui.ctx(), |ui| self.contents(ui, confirming, id));
        if modal.should_close() {
            return Some(self.decision(false));
        }
        modal.inner
    }

    fn contents(&mut self, ui: &mut egui::Ui, confirming: bool, id: egui::Id) -> Option<Vec<bool>> {
        let mut answer = None;
        ui.set_width(540.);
        ui.heading(if confirming {
            "Permanently delete the selected originals?"
        } else {
            "Keep the original files?"
        });
        ui.label("The new files are ready. Deleting originals cannot be undone.");
        if !confirming && self.paths.len() > 1 {
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        self.selected.contains(&false),
                        egui::Button::new("Select all"),
                    )
                    .on_hover_text("Select every original in this job")
                    .clicked()
                {
                    self.selected.fill(true);
                }
                if ui
                    .add_enabled(
                        self.selected.contains(&true),
                        egui::Button::new("Deselect all"),
                    )
                    .on_hover_text("Keep all originals")
                    .clicked()
                {
                    self.selected.fill(false);
                }
            });
        }
        egui::ScrollArea::vertical()
            .id_salt(id)
            .max_height((ui.ctx().content_rect().height() - 300.).clamp(72., 260.))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (path, checked) in self.paths.iter().zip(&mut self.selected) {
                    if confirming {
                        if *checked {
                            ui.label(path.display().to_string());
                        }
                    } else {
                        ui.checkbox(checked, path.display().to_string())
                            .on_hover_text("Select this original for deletion");
                    }
                }
            });
        ui.separator();
        let count = self.selected.iter().filter(|v| **v).count();
        ui.horizontal(|ui| {
            ui.label(format!("{count} selected"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let delete = ui
                    .add_enabled(
                        count > 0 && (!confirming || self.ready()),
                        egui::Button::new(if confirming {
                            "Delete permanently"
                        } else {
                            "Delete selected…"
                        }),
                    )
                    .on_hover_text(if confirming {
                        "Permanently remove only the originals listed above"
                    } else {
                        "Review the selected originals before deleting them"
                    });
                let keep = ui
                    .button("Keep originals")
                    .on_hover_text("Close without deleting any files");
                if ui.memory(|m| m.focused().is_none()) {
                    keep.request_focus();
                }
                if ui.memory(|m| m.has_focus(keep.id)) {
                    ui.painter().rect_stroke(
                        keep.rect.expand(1.),
                        4.,
                        egui::Stroke::new(2., ui.visuals().strong_text_color()),
                        egui::StrokeKind::Outside,
                    );
                }
                if keep.clicked() {
                    answer = Some(self.decision(false));
                } else if delete.clicked() {
                    if confirming {
                        answer = Some(self.decision(true));
                    } else {
                        self.review();
                    }
                }
            });
        });
        answer
    }
}

struct Question {
    choices: Choices,
    answer: mpsc::Sender<Vec<bool>>,
}
static QUESTION: Mutex<Option<Question>> = Mutex::new(None);

// A dropped window, timeout, Escape or an overlapping request keeps the originals.
fn ask(paths: Vec<PathBuf>) -> Option<Vec<bool>> {
    let (answer, rx) = mpsc::channel();
    {
        let mut slot = QUESTION.lock().ok()?;
        if slot.is_some() {
            return None;
        }
        *slot = Some(Question {
            choices: Choices::new(paths),
            answer,
        });
    }
    let result = rx.recv_timeout(Duration::from_secs(60)).ok();
    if result.is_none() {
        QUESTION.lock().ok()?.take();
    }
    result
}

pub(super) fn show(ui: &mut egui::Ui) {
    let Ok(mut slot) = QUESTION.lock() else {
        return;
    };
    let Some(q) = slot.as_mut() else { return };
    if let Some(choice) = q.choices.show(ui) {
        let _ = q.answer.send(choice);
        *slot = None;
    }
}

#[cfg(all(debug_assertions, feature = "pictures"))]
pub(super) fn picture(ui: &mut egui::Ui, confirming: bool) {
    let mut choices = Choices::new(
        ["01 Night trains.mp3", "02 Coastline.mp3", "03 Meadow.mp3"]
            .map(|name| {
                Path::new(if cfg!(windows) {
                    r"C:\Music\Originals"
                } else {
                    "/Music/Originals"
                })
                .join(name)
            })
            .to_vec(),
    );
    choices.selected = vec![true, false, true];
    if confirming {
        choices.review_started = std::time::Instant::now().checked_sub(Duration::from_secs(1));
    }
    let _ = choices.show(ui);
}

#[derive(Debug, PartialEq)]
struct Stamp {
    file: Handle, // Keep the handle open so the file ID cannot be recycled.
    len: u64,
    modified: SystemTime,
    #[cfg(unix)]
    change: (i64, i64),
}
fn identity(path: &Path) -> io::Result<Handle> {
    Handle::from_file(open_regular(path)?)
}

fn stamp(path: &Path, file: &File) -> Option<Stamp> {
    if !path.is_absolute() || path.to_str()?.chars().any(char::is_control) {
        return None;
    }
    for p in path.ancestors() {
        let meta = p.symlink_metadata().ok()?;
        if meta.is_symlink() {
            return None;
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 {
                return None;
            } // Reparse point.
        }
    }
    let meta = file.metadata().ok()?;
    let id = Handle::from_file(file.try_clone().ok()?).ok()?;
    if !meta.is_file() || meta.len() == 0 || identity(path).ok()? != id {
        return None;
    }
    Some(Stamp {
        file: id,
        len: meta.len(),
        modified: meta.modified().ok()?,
        #[cfg(unix)]
        change: {
            use std::os::unix::fs::MetadataExt;
            (meta.ctime(), meta.ctime_nsec())
        },
    })
}

#[derive(Debug, PartialEq)]
struct Source {
    path: PathBuf,
    stamp: Stamp,
    digest: [u8; 32],
}
impl Source {
    fn read(path: &Path) -> Option<Self> {
        if !path.symlink_metadata().ok()?.is_file() {
            return None;
        }
        let mut file = open_regular(path).ok()?;
        let before = stamp(path, &file)?;
        let mut hash = Sha256::new();
        if io::copy(&mut file, &mut hash).ok()? != before.len || stamp(path, &file)? != before {
            return None;
        }
        Some(Self {
            path: path.into(),
            stamp: before,
            digest: hash.finalize().into(),
        })
    }

    fn distinct(&self, uri: &str) -> bool {
        let path = Path::new(uri);
        path.is_absolute() && identity(path).is_ok_and(|h| h != self.stamp.file)
    }

    // A previous cleanup may have removed the input of a finished job.
    // Never take a permission error, pipe or dangling link as proof of absence.
    fn unrelated(&self, uri: &str, finished: bool) -> bool {
        let path = Path::new(uri);
        self.distinct(uri)
            || (finished
                && path.is_absolute()
                && path != self.path
                && path
                    .symlink_metadata()
                    .is_err_and(|e| e.kind() == io::ErrorKind::NotFound))
    }

    fn exclusive(&self, b: &dyn Backend, id: u64) -> bool {
        let Ok(job) = b.job(id) else { return false };
        if !matches!(job.state, JobState::Done { .. })
            || job.tracklist_only
            || job
                .files
                .iter()
                .filter(|f| Path::new(&f.uri) == self.path)
                .count()
                != 1
        {
            return false;
        }
        b.added()
            .iter()
            .all(|i| i.files.iter().all(|f| self.distinct(&f.uri)))
            && b.queue()
                .groups
                .iter()
                .flat_map(|g| &g.jobs)
                .filter(|c| c.id != id)
                .all(|c| {
                    b.job(c.id).is_ok_and(|other| {
                        other.files.iter().all(|f| {
                            self.unrelated(&f.uri, matches!(other.state, JobState::Done { .. }))
                        })
                    })
                })
    }

    // outputs_intact ends with a fast recheck of all output identities.
    // Recheck the input stamp immediately afterwards, without another long read.
    fn remove_verified(
        &self,
        verify_input: impl FnOnce() -> bool,
        outputs_intact: impl FnOnce() -> bool,
    ) -> bool {
        verify_input()
            && outputs_intact()
            && open_regular(&self.path)
                .ok()
                .and_then(|f| stamp(&self.path, &f))
                .as_ref()
                == Some(&self.stamp)
            && fs::remove_file(&self.path).is_ok()
    }

    fn unchanged(&self) -> bool {
        Self::read(&self.path).as_ref() == Some(self)
    }
}

pub(super) struct Originals(u64, Vec<Source>);

pub(super) fn capture(b: &dyn Backend, id: u64) -> Originals {
    let mut originals = Originals(id, vec![]);
    let Ok(job) = b.job(id) else { return originals };
    // Only the completed write tells us whether a tag job produced copies.
    // outputs_intact rejects in-place writes before any prompt can appear.
    if job.tracklist_only || (job.kind == JobKind::SplitLongFile && job.files.len() != 1) {
        return originals;
    }
    originals.1 = job
        .files
        .iter()
        .filter_map(|f| Source::read(Path::new(&f.uri)))
        .collect();
    originals
}

impl Originals {
    pub(super) fn offer(self, b: &dyn Backend, history_id: u64) -> String {
        let Self(id, sources) = self;
        if sources.is_empty() || history_id != id || !b.outputs_intact(id) {
            return String::new();
        }
        let mut deleted = 0;
        let count = sources.len();
        let eligible: Vec<_> = sources
            .into_iter()
            .filter(|s| s.exclusive(b, id) && s.unchanged())
            .collect();
        let mut skipped = count != eligible.len();
        let selected = if eligible.is_empty() || !b.outputs_intact(id) {
            skipped = true;
            Vec::new()
        } else {
            ask(eligible.iter().map(|s| s.path.clone()).collect()).unwrap_or_default()
        };
        for (source, delete) in eligible.into_iter().zip(selected) {
            if !delete {
                continue;
            }
            // Never rely on checks made before the user answered.
            if source.remove_verified(
                || source.exclusive(b, id) && source.unchanged(),
                || b.outputs_intact(id),
            ) {
                deleted += 1;
            } else {
                skipped = true;
            }
        }
        let mut note = String::new();
        if deleted > 0 {
            note.push_str(&format!(" Originals permanently deleted: {deleted}."));
        }
        if skipped {
            note.push_str(" Some originals could not be verified or removed and were left alone.");
        }
        note
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn originals_need_an_explicit_selection_and_separate_confirmation() {
        let mut c = Choices::new(vec!["first".into(), "second".into(), "third".into()]);
        let none = vec![false; 3];
        assert_eq!(c.selected, none);
        c.review();
        assert!(c.review_started.is_none());
        c.selected.fill(true);
        assert_eq!(c.decision(true), none);
        c.selected.fill(false);
        c.selected[1] = true;
        c.review();
        assert_eq!(c.decision(true), none);
        c.review_started = std::time::Instant::now().checked_sub(Duration::from_secs(1));
        assert_eq!(c.decision(false), none);
        assert_eq!(c.decision(true), vec![false, true, false]);
    }

    #[test]
    fn retaining_a_finished_job_after_cleanup_allows_the_next_album() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let first = root.join("first.wav");
        let second = root.join("second.wav");
        fs::write(&first, b"first").unwrap();
        fs::write(&second, b"second").unwrap();
        let old = Source::read(&first).unwrap();
        assert!(old.remove_verified(|| old.unchanged(), || true));
        drop(old);
        let new = Source::read(&second).unwrap();
        let previous = first.to_str().unwrap();
        assert!(!new.unrelated(previous, false));
        assert!(new.unrelated(previous, true));
        assert!(!new.unrelated(second.to_str().unwrap(), true));
        assert!(new.remove_verified(|| new.unrelated(previous, true) && new.unchanged(), || true));
    }

    #[test]
    fn losing_an_output_while_verifying_the_input_keeps_the_original() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let input = root.join("input.wav");
        let output = root.join("split.wav");
        fs::write(&input, b"audio").unwrap();
        fs::write(&output, b"split").unwrap();
        let original = Source::read(&input).unwrap();
        assert!(!original.remove_verified(
            || {
                fs::remove_file(&output).unwrap();
                original.unchanged()
            },
            || output.exists()
        ));
        assert!(input.exists());
        fs::write(&output, b"split").unwrap();
        assert!(!original.remove_verified(
            || original.unchanged(),
            || {
                fs::write(&input, b"edited").unwrap();
                output.exists()
            }
        ));
        assert_eq!(fs::read(input).unwrap(), b"edited");
    }

    #[test]
    #[cfg(unix)]
    fn restored_modification_time_does_not_hide_an_edit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap().join("input.wav");
        fs::write(&path, b"old").unwrap();
        let original = Source::read(&path).unwrap();
        assert!(!original.remove_verified(
            || original.unchanged(),
            || {
                std::thread::sleep(Duration::from_millis(10));
                fs::write(&path, b"new").unwrap();
                File::options()
                    .write(true)
                    .open(&path)
                    .unwrap()
                    .set_modified(original.stamp.modified)
                    .unwrap();
                true
            }
        ));
        assert_eq!(fs::read(path).unwrap(), b"new");
    }

    #[test]
    fn refuses_changes_replacements_and_aliases() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap().join("input.wav");
        fs::write(&path, b"old").unwrap();
        let original = Source::read(&path).unwrap();
        assert!(original.unchanged());
        let alias = path.with_extension("alias");
        fs::hard_link(&path, &alias).unwrap();
        assert!(!original.distinct(alias.to_str().unwrap()));
        fs::write(&path, b"new").unwrap();
        assert!(!original.unchanged());
        fs::rename(&path, path.with_extension("moved")).unwrap();
        fs::write(&path, b"old").unwrap();
        assert!(!original.unchanged());
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn refuses_to_remove_an_original_when_another_input_becomes_a_pipe() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let path = root.join("original.wav");
        fs::write(&path, b"recording").unwrap();
        let original = Source::read(&path).unwrap();
        let other = root.join("other.wav");
        fs::write(&other, b"other").unwrap();
        assert!(original.distinct(other.to_str().unwrap()));
        fs::remove_file(&other).unwrap();
        assert!(std::process::Command::new("mkfifo")
            .arg(&other)
            .status()
            .unwrap()
            .success());
        let (send, receive) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send(original.distinct(other.to_str().unwrap()));
        });
        assert!(!receive.recv_timeout(Duration::from_secs(3)).unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn refuses_symbolic_links() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file");
        fs::write(&file, b"audio").unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert!(Source::read(&link).is_none());
    }
}
