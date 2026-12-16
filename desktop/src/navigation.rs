//! Keep the current recording visible while switching review tools.
use super::*;

const MIN_CONTENT: f32 = 720.;
const MIN_SIDEBAR: f32 = 184.;

pub(super) fn reviews(queue: &hrx_ffi::api::QueueView) -> u32 {
    queue
        .groups
        .iter()
        .flat_map(|group| &group.jobs)
        .filter(|card| {
            matches!(
                card.state,
                JobState::NeedsYourPick { .. } | JobState::ReadyToWrite
            )
        })
        .count() as u32
}

impl Page {
    pub(super) fn destination(self) -> Self {
        match self {
            Self::Job(_) => Self::Queue,
            page => page,
        }
    }
}

impl App {
    // Restore in-progress editor choices only after successfully opening the recording.
    pub(super) fn select_job(&mut self, id: u64) {
        if self.active_job == Some(id) {
            return;
        }
        if let Some(old) = self.active_job.replace(id) {
            self.saved_jobs.insert(old, std::mem::take(&mut self.job));
        }
        self.job = self.saved_jobs.remove(&id).unwrap_or_default();
    }

    fn destinations(&mut self, ui: &mut Ui, waiting: u32) {
        for (page, name, count) in [
            (Page::Import, "Import", 0),
            (Page::Queue, "Queue", waiting as usize),
        ] {
            let selected = self.page.destination() == page;
            if theme::destination(ui, page, name, count, selected).clicked() {
                self.page = page;
                self.message.clear();
            }
        }
    }

    pub(super) fn navigation(&mut self, ui: &mut Ui) {
        let dark = ui.visuals().dark_mode;
        let width = ui.available_width();
        let compact = width < MIN_CONTENT + MIN_SIDEBAR;
        let bar = egui::Frame::new().fill(theme::bar(dark));
        egui::Panel::top("toolbar")
            .resizable(false)
            .frame(bar.inner_margin(egui::Margin::symmetric(10, 7)))
            .show(ui, |ui| self.header(ui, compact));
        let queue = self.backend.queue();
        let waiting = reviews(&queue);
        let jobs: std::collections::BTreeMap<_, _> = queue
            .groups
            .iter()
            .flat_map(|group| &group.jobs)
            .filter(|job| !matches!(job.state, JobState::Done { .. }))
            .map(|job| (job.id, job))
            .collect();
        if self.active_job.is_some_and(|id| !jobs.contains_key(&id)) && self.running.is_none() {
            self.active_job = None;
            self.job = Default::default();
            if matches!(self.page, Page::Job(_)) {
                self.page = Page::Queue;
            }
            if matches!(self.previous, Page::Job(_)) {
                self.previous = Page::Queue;
            }
        }
        self.saved_jobs.retain(|id, _| jobs.contains_key(id));
        egui::Panel::bottom("status")
            .resizable(false)
            .frame(bar.inner_margin(egui::Margin::symmetric(12, 5)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{} in queue",
                        quantity(jobs.len() as u32, "job", "jobs")
                    ));
                    ui.separator();
                    if queue.paused {
                        ui.label("Queue paused");
                    } else if waiting > 0 {
                        ui.label(format!("{} awaiting review", waiting));
                    } else {
                        ui.label("No pending reviews");
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Page::Job(id) = self.page {
                            if let Some(job) = jobs.get(&id) {
                                let mut status = super::views::state(&job.state);
                                if !matches!(
                                    job.state,
                                    JobState::Writing { .. } | JobState::Failed { .. }
                                ) {
                                    status.push_str(" · No files written");
                                }
                                ui.add(egui::Label::new(&status).truncate())
                                    .on_hover_text(&status);
                                return;
                            }
                        }
                        ui.label(match self.page {
                            Page::Import => "Review files before adding to the queue",
                            Page::Job(_) => "Review changes before writing",
                            Page::Settings => "Settings",
                            Page::Queue => "Queue",
                            Page::About => "About",
                            Page::Help => "Help",
                        });
                    });
                });
            });
        if compact {
            return;
        }
        egui::Panel::left("sidebar")
            .resizable(true)
            .default_size(210.)
            .size_range(MIN_SIDEBAR..=(width - MIN_CONTENT).min(375.))
            .frame(
                egui::Frame::new()
                    .fill(theme::sidebar(dark))
                    .inner_margin(egui::Margin::symmetric(9, 10)),
            )
            .show(ui, |ui| {
                self.destinations(ui, waiting);
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("recordings")
                    .show(ui, |ui| {
                        for group in &queue.groups {
                            use hrx_core::model::QueueSection;
                            let heading = match group.section {
                                QueueSection::WaitingForYou => "Needs review",
                                QueueSection::Running => "Processing",
                                QueueSection::Next => "Up next",
                                QueueSection::Done => "Failed",
                            };
                            if !group.jobs.iter().any(|card| jobs.contains_key(&card.id)) {
                                continue;
                            }
                            ui.label(
                                egui::RichText::new(heading)
                                    .variation("wght", 620.)
                                    .color(ui.visuals().weak_text_color()),
                            );
                            for card in group.jobs.iter().filter(|card| jobs.contains_key(&card.id))
                            {
                                let selected = self.page == Page::Job(card.id);
                                let (title, _) = super::views::queue_labels(
                                    &card.title,
                                    &card.subtitle,
                                    Some(1),
                                );
                                let name = if title.is_empty() {
                                    &card.subtitle
                                } else {
                                    title
                                };
                                if ui
                                    .add_sized(
                                        [ui.available_width(), 28.],
                                        egui::Button::selectable(selected, format!("♫   {name}"))
                                            .right_text("")
                                            .truncate(),
                                    )
                                    .on_hover_text(format!("{}\n{}", card.title, card.subtitle))
                                    .clicked()
                                {
                                    self.act(Action::Open(card.id));
                                }
                            }
                        }
                    });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hrx_core::model::Step;

    #[test]
    fn reopening_a_job_restores_its_review_tab_without_changing_other_jobs() {
        let mut app = App::new(hrx_ffi::api::fake_backend());
        app.select_job(2);
        app.job.step = Some(Step::Tags);
        app.select_job(1);
        assert!(app.job.step.is_none());
        app.job.step = Some(Step::Release);
        app.select_job(2);
        assert_eq!(app.job.step, Some(Step::Tags));
        app.select_job(2);
        app.select_job(1);
        assert_eq!(app.job.step, Some(Step::Release));
    }
}
