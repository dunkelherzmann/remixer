use super::*;
use hrx_ffi::api::JobCard;
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Selection {
    ids: BTreeSet<u64>,
}

impl Selection {
    pub(super) fn sync<'a>(&mut self, cards: impl Iterator<Item = &'a JobCard>, all: bool) {
        self.ids = cards
            .filter(|card| {
                !matches!(card.state, JobState::Writing { .. })
                    && (all || self.ids.contains(&card.id))
            })
            .map(|card| card.id)
            .collect();
    }
    fn clear(&mut self) {
        self.ids.clear();
    }
    pub(super) fn snapshot(&self) -> Vec<u64> {
        self.ids.iter().copied().collect()
    }

    fn controls(
        &mut self,
        ui: &mut Ui,
        eligible: usize,
        tip: &str,
        select: impl FnOnce(&mut Self),
    ) {
        if ui
            .add_enabled(self.ids.len() < eligible, egui::Button::new("Select all"))
            .on_hover_text(tip)
            .clicked()
        {
            select(self);
        }
        if ui
            .add_enabled(!self.ids.is_empty(), egui::Button::new("Deselect all"))
            .on_hover_text("Clear the selection without removing anything")
            .clicked()
        {
            self.clear();
        }
    }

    pub(super) fn toolbar(&mut self, ui: &mut Ui, cards: &[&JobCard]) -> Option<Action> {
        self.sync(cards.iter().copied(), false);
        if cards.is_empty() {
            return None;
        }
        let eligible = cards
            .iter()
            .filter(|c| !matches!(c.state, JobState::Writing { .. }))
            .count();
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            self.controls(
                ui,
                eligible,
                "Select every job except those writing files",
                |s| s.sync(cards.iter().copied(), true),
            );
            if ui
                .add_enabled(
                    !self.ids.is_empty(),
                    egui::Button::new(format!("Remove selected ({})…", self.ids.len())),
                )
                .on_hover_text("Remove selected jobs from Queue and keep all files")
                .clicked()
            {
                action = Some(Action::RemoveSelected(self.snapshot()));
            }
        });
        action
    }

    pub(super) fn row(&mut self, ui: &mut Ui, card: &JobCard, title: &str) {
        let mut checked = self.ids.contains(&card.id);
        let writing = matches!(card.state, JobState::Writing { .. });
        ui.push_id(card.id, |ui| {
            if ui
                .add_enabled(
                    !writing,
                    egui::Checkbox::new(
                        &mut checked,
                        egui::RichText::new(title).family(emphasis()),
                    ),
                )
                .on_hover_text(format!("Select or deselect {title}"))
                .on_disabled_hover_text("Wait for writing to finish before removing this job")
                .changed()
            {
                if checked {
                    self.ids.insert(card.id);
                } else {
                    self.ids.remove(&card.id);
                }
            }
        });
    }
}

// The backend checks for active writes while holding the queue lock. Only
// remove the confirmed IDs, even if a batch adds more jobs during the dialog.
pub(super) fn remove(b: &dyn Backend, ids: Vec<u64>) -> ResultPage {
    let mut skipped = 0;
    let mut first_error = None;
    let total = ids.len();
    for id in ids {
        if let Err(e) = b.remove_job(id, false) {
            skipped += 1;
            first_error.get_or_insert_with(|| err(e));
        }
    }
    let count = total - skipped;
    let mut msg = format!(
        "Removed {count} {} from Queue. Files kept.",
        if count == 1 { "job" } else { "jobs" }
    );
    if let Some(reason) = first_error {
        msg.push_str(&format!(" {skipped} skipped. {reason}"));
    }
    Ok((Page::Queue, msg))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_all_is_a_snapshot_and_writing_jobs_are_protected() {
        let b = hrx_ffi::api::fake_backend();
        let mut cards: Vec<_> = b.queue().groups.into_iter().flat_map(|g| g.jobs).collect();
        assert!(cards.len() >= 3);
        cards[0].state = JobState::Writing {
            progress: hrx_core::model::Progress { done: 1, total: 2 },
        };
        let mut selection = Selection::default();
        selection.sync(cards.iter().take(3), true);
        assert_eq!(selection.ids.len(), 2);
        assert!(!selection.ids.contains(&cards[0].id));
        let snapshot = selection.snapshot();
        cards[0].state = JobState::Waiting;
        cards[1].state = JobState::Writing {
            progress: hrx_core::model::Progress { done: 1, total: 2 },
        };
        selection.sync(cards.iter(), false);
        assert_eq!(selection.snapshot(), vec![cards[2].id]);
        selection.clear();
        assert!(selection.snapshot().is_empty());
        assert_eq!(snapshot.len(), 2);
    }

    #[test]
    fn removing_selected_jobs_keeps_history_and_reports_stale_rows() {
        let b = hrx_ffi::api::fake_backend();
        let history = b.history();
        let mut selection = Selection::default();
        let queue = b.queue();
        selection.sync(queue.groups.iter().flat_map(|g| &g.jobs), true);
        let mut ids = selection.snapshot();
        let keep = ids.pop().unwrap();
        ids.push(u64::MAX);
        let (_, status) = remove(b.as_ref(), ids).unwrap();
        assert!(status.contains("1 skipped"), "{status}");
        assert_eq!(b.history(), history);
        let left: Vec<_> = b
            .queue()
            .groups
            .into_iter()
            .flat_map(|g| g.jobs)
            .map(|j| j.id)
            .collect();
        assert_eq!(left, vec![keep]);
        remove(b.as_ref(), left).unwrap();
        assert!(b.queue().groups.iter().all(|g| g.jobs.is_empty()));
    }
}
