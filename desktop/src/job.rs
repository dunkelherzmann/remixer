mod album;
#[path = "manual/mod.rs"]
pub(super) mod edit_tags;
mod lyrics;
pub(crate) use lyrics::HOVER_SETTING as LYRICS_HOVER;
mod manual;
use crate::{Action, Real};
use egui::{pos2, vec2, Button, Color32, RichText, Ui};
use hrx_core::model::{Job, JobKind, JobState, SplitPoint, Step};
use hrx_ffi::api::{Backend, BackendError, SplitView};

/// The completed count, so identification never reads as "track 0".
fn identifying(progress: &hrx_core::model::Progress) -> String {
    format!(
        "Identifying tracks · {} of {} complete",
        progress.done, progress.total
    )
}

fn warning_half_width(index: usize) -> f32 {
    16. + 5. * (index + 1).ilog10() as f32
}

fn hits_split(index: usize, warning: bool, dx: f32, y: f32) -> bool {
    dx.abs() < 12.
        || (warning && (0.0..=22.0).contains(&y) && dx.abs() <= warning_half_width(index) * y / 22.)
}

pub(super) struct Reviewed {
    job: Job,
    pub(super) preview: hrx_core::model::TagPreview,
    settings: hrx_core::model::Settings,
    tracklist: Option<String>,
}

impl Reviewed {
    pub(super) fn current(&self, b: &dyn Backend) -> bool {
        let id = self.job.id;
        self.settings == b.settings()
            && b.job(id).is_ok_and(|j| j == self.job)
            && b.tag_preview(id).is_ok_and(|p| p == self.preview)
            && self
                .tracklist
                .as_ref()
                .is_none_or(|t| b.export_tracklist(id).is_ok_and(|s| &s == t))
    }
}

fn version_score(
    index: usize,
    primary: &str,
    choice: Option<&str>,
    score: u8,
    saved: Option<&str>,
) -> (&'static str, String) {
    // A release restored from the job has no score from a new lookup.
    if score == 0 && saved.is_some() && saved == choice.or(Some(primary)) {
        return ("Selected release", "Saved choice".into());
    }
    if choice.is_some_and(|id| id != primary) {
        ("Selected release", format!("Best in group {score}/100"))
    } else {
        (
            if index == 0 {
                "Best match"
            } else {
                "Selected release"
            },
            format!("{score}/100"),
        )
    }
}

/// The release artwork in Tags, at the cover size the preview will embed.
fn cover(ui: &mut Ui, preview: &hrx_core::model::TagPreview) {
    super::artwork::preview(ui, preview.cover_url.as_deref(), 82., preview.cover_px);
}

fn searching(job: &Job) -> bool {
    matches!(
        job.state,
        JobState::Waiting | JobState::LookingUp | JobState::Fingerprinting { .. }
    )
}

#[derive(Default)]
pub struct JobView {
    #[cfg(feature = "pictures")]
    pub(super) album_sample: bool,
    pub(super) step: Option<Step>,
    selected: Option<u64>,
    segment: Option<usize>,
    /// The track row Split last scrolled into view.
    shown_row: Option<usize>,
    /// How far Split's track table is scrolled.
    table_offset: f32,
    cursor: Option<u64>,
    drag: Option<(u64, u64)>,
    radius: Option<u64>,
    manual: Option<manual::Draft>,
    gap_count: u32,
    hints: Option<(String, String)>,
    compare: bool,
    detect: bool,
    release_id: Option<String>,
    edit_hints: bool,
    /// Edit Tags…, open in the job's main area.
    edit_tags: Option<edit_tags::Editor>,
    /// The backend Search MusicBrainz… and Search Cover… share with their worker threads (set by the window).
    pub(crate) backend: Option<std::sync::Arc<dyn Backend>>,
    /// Find album automatically asks first when the draft holds typed values: how many.
    drop_typed: Option<usize>,
    track: usize,
    /// The lyrics chooser, open for one Tags row.
    lyrics: Option<lyrics::Chooser>,
    /// The Tags row the pictures scroll to the table's bottom edge.
    reveal: Option<usize>,
    moving: std::collections::BTreeSet<u64>,
}

fn time(ms: u64) -> String {
    let seconds = (ms + 500) / 1000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

impl JobView {
    // The final track shares its leading boundary with the previous track.
    fn select_segment(&mut self, row: usize, points: &[SplitPoint]) {
        self.segment = Some(row);
        self.selected = points.get(row).or_else(|| points.last()).map(|p| p.id);
        self.cursor = None;
    }

    fn selected_segment(&self, point: usize, count: usize) -> usize {
        self.segment
            .filter(|&row| row == count && point + 1 == count)
            .unwrap_or(point)
    }

    pub(super) fn check_points(&mut self) {
        self.step = Some(Step::Split);
        self.segment = None;
        self.selected = None;
        self.cursor = None;
        self.drag = None;
    }

    #[cfg(feature = "pictures")]
    pub(super) fn manual_picture(&mut self, view: Option<SplitView>, sample: &str) {
        self.manual = view.map(manual::Draft::new);
        if let Some(draft) = self.manual.as_mut() {
            match sample {
                "manual-invalid" => draft.invalid_sample(),
                "manual-ends" | "manual-ends-hover" | "manual-box-hover" => {
                    draft.ends_sample(false, false)
                }
                "manual-ends-last" => draft.ends_sample(false, true),
                "manual-ends-invalid" => draft.ends_sample(true, false),
                _ => {}
            }
        }
    }

    /// The tour cleared every list's scroll: Split's table scrolls its row into view again, as on first opening.
    #[cfg(feature = "pictures")]
    pub(super) fn forget_scroll(&mut self) {
        self.shown_row = None;
        self.table_offset = 0.;
    }

    /// The pictures' lyrics screens: the Tags row to select, whether its chooser is open and the row to scroll to.
    #[cfg(feature = "pictures")]
    /// `error` is the note of a refused Use.
    pub(super) fn lyrics_picture(
        &mut self,
        sample: Option<(usize, bool, Option<usize>)>,
        error: Option<String>,
    ) {
        self.lyrics = None;
        self.reveal = None;
        if let Some((track, chooser, reveal)) = sample {
            // No row to reveal still sets the scroll, to the top: the screen before may have left it scrolled.
            let reveal = Some(reveal.unwrap_or(0));
            self.track = track;
            self.lyrics = chooser.then(|| {
                let mut open = lyrics::Chooser::open(track);
                open.error = error;
                open
            });
            self.reveal = reveal;
        }
    }

    /// Edit Tags open on a job with the tour's sample draft, or closed.
    #[cfg(feature = "pictures")]

    pub(super) fn edit_tags_picture(
        &mut self,
        ctx: &egui::Context,
        b: &std::sync::Arc<dyn Backend>,
        sample: Option<(u64, &str)>,
    ) {
        self.edit_tags = sample.map(|(id, screen)| {
            let mut editor = edit_tags::Editor::open(b.as_ref(), id).unwrap();
            editor.picture_sample(b.as_ref(), screen);
            if screen.starts_with("search") || screen.starts_with("cover") {
                editor.search_picture(ctx, b.clone(), screen);
            }
            editor
        });
    }

    /// Detect Silence's question open in Check cuts, its count set as Detect Silence… sets it.
    #[cfg(feature = "pictures")]
    pub(super) fn detect_picture(&mut self, sections: Option<u32>) {
        self.detect = sections.is_some();
        if let Some(n) = sections {
            self.gap_count = n;
        }
    }

    /// Edit Hints open, the artist filled in and the album left empty.
    #[cfg(feature = "pictures")]
    pub(super) fn hints_picture(&mut self, on: bool) {
        if self.edit_hints != on {
            self.edit_hints = on;
            self.hints = on.then(|| ("Fleetwood Mac".into(), String::new()));
        }
    }

    /// Search MusicBrainz… and Edit Tags…, then Find album's own buttons greyed while the editor is open.
    fn find_album_buttons(
        &mut self,
        ui: &mut Ui,
        b: &dyn Backend,
        job: &Job,
        wide: impl Fn(f32) -> f32,
    ) -> Result<(), BackendError> {
        let id = job.id;
        let searching = self.edit_tags.as_ref().and_then(|e| e.searching());
        if search_button(ui, searching == Some("search"), editable(job), wide(150.)) {
            if self.edit_tags.is_none() {
                self.edit_tags = Some(edit_tags::Editor::open(b, id)?);
            }
            let editor = self.edit_tags.as_mut().unwrap();
            editor.shared = self.backend.clone();
            editor.open_search(None);
        }
        if edit_tags_button(
            ui,
            // Search Cover… is part of Edit Tags…, so Edit Tags… stays the open one.
            self.edit_tags.is_some() && searching != Some("search"),
            editable(job) && searching.is_none(),
            wide(110.),
        ) {
            self.edit_tags = Some(edit_tags::Editor::open(b, id)?);
        }
        if self.edit_tags.is_some() {
            // Find album's own buttons stay in sight beside the open editor.
            ui.visuals_mut().disabled_alpha = 0.83;
            for (name, width) in [("Other Releases…", 125.), ("Edit Hints…", 115.)] {
                let greyed = ui
                    .add_enabled(false, Button::new(name).min_size(vec2(wide(width), 28.)))
                    .on_disabled_hover_text("Apply or cancel the tag edits first");
                crate::theme::picture_field(ui, "edit-tags-hints", &greyed);
            }
        }
        Ok(())
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        b: &dyn Backend,
        real: Option<&Real>,
        id: u64,
    ) -> Result<Option<Action>, BackendError> {
        let job = b.job(id)?;
        let long = job.kind == JobKind::SplitLongFile;
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(Button::new("‹  Queue").min_size(vec2(90., 28.)))
                .on_hover_text("Return without cancelling this job")
                .clicked()
            {
                action = Some(Action::Queue);
            }
            // What is left of the row after Queue: a wrapping row's available_width is the whole row.
            let width = ui.available_size_before_wrap().x - if long { 245. } else { 80. };
            ui.allocate_ui_with_layout(
                vec2(width.max(80.), 28.),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_width(width.max(80.));
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&job.title)
                                .size(18.)
                                .variation("wght", 680.),
                        )
                        .truncate()
                        .show_tooltip_when_elided(false),
                    )
                },
            )
            .inner
            .on_hover_text(format!("{}  ·  {}", job.title, job.subtitle));
            ui.with_layout(
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| -> Result<(), BackendError> {
                    if long
                        && ui
                            .add(Button::new("Export Tracklist…").min_size(vec2(155., 28.)))
                            .on_hover_text("Save track names and start times to a new text file")
                            .clicked()
                    {
                        action = Some(Action::Export(
                            "tracklist.txt".into(),
                            b.export_tracklist(id)?,
                        ));
                    }
                    let menu = ui.menu_button("Job", |ui| -> Result<(), BackendError> {
                        if job.manual.is_some()
                            && ui
                                .button("Find album automatically")
                                .on_hover_text(
                                    "Drop the tags entered by hand and look the album up again",
                                )
                                .clicked()
                        {
                            ui.close();
                            let typed = job
                                .manual
                                .as_ref()
                                .map(edit_tags::model::typed)
                                .unwrap_or(0);
                            if typed > 0 {
                                self.drop_typed = Some(typed);
                            } else {
                                b.discard_manual(id)?;
                                self.edit_tags = None;
                                self.step = Some(Step::Release);
                            }
                        }
                        if long {
                            if ui
                                .button("Export Cue Sheet…")
                                .on_hover_text("Save a CUE sheet for this recording")
                                .clicked()
                            {
                                ui.close();
                                action =
                                    Some(Action::Export("tracks.cue".into(), b.export_cue(id)?));
                            }
                        } else {
                            let mut movement = None;
                            ui.menu_button("Move to Album", |ui| {
                                let queue = b.queue();
                                let ids: std::collections::BTreeSet<_> =
                                    job.files.iter().map(|f| f.id).collect();
                                self.moving.retain(|id| ids.contains(id));
                                if job.files.len() > 1 {
                                    ui.horizontal(|ui| {
                                        if ui.button("Select all").clicked() {
                                            self.moving.clone_from(&ids);
                                        }
                                        if ui.button("Deselect all").clicked() {
                                            self.moving.clear();
                                        }
                                    });
                                    egui::ScrollArea::vertical()
                                        .max_height(160.)
                                        .show(ui, |ui| {
                                            for file in &job.files {
                                                let mut checked = self.moving.contains(&file.id);
                                                if ui.checkbox(&mut checked, &file.name).changed() {
                                                    if checked {
                                                        self.moving.insert(file.id);
                                                    } else {
                                                        self.moving.remove(&file.id);
                                                    }
                                                }
                                            }
                                        });
                                    ui.separator();
                                } else {
                                    self.moving = ids;
                                }
                                ui.add_enabled_ui(!self.moving.is_empty(), |ui| {
                                    if job.files.len() > 1
                                        && ui.button("Separate into individual jobs").clicked()
                                    {
                                        movement = Some(None);
                                        ui.close();
                                    }
                                    let mut available = false;
                                    for card in
                                        queue.groups.iter().flat_map(|group| &group.jobs).filter(
                                            |card| {
                                                card.id != id
                                                    && card.kind == JobKind::TagTracks
                                                    && !matches!(
                                                        card.state,
                                                        JobState::Done { .. }
                                                            | JobState::Writing { .. }
                                                    )
                                            },
                                        )
                                    {
                                        available = true;
                                        if ui
                                            .button(format!("{} · {}", card.title, card.subtitle))
                                            .clicked()
                                        {
                                            movement = Some(Some(card.id));
                                            ui.close();
                                        }
                                    }
                                    if !available {
                                        ui.label("No other albums available.");
                                    }
                                });
                            });
                            if let Some(to) = movement {
                                for file in std::mem::take(&mut self.moving) {
                                    b.move_to_album(file, to)?;
                                }
                                action = Some(Action::Queue);
                                ui.close();
                            }
                        }
                        if ui
                            .button(if job.paused {
                                "Resume This Job"
                            } else {
                                "Pause This Job"
                            })
                            .clicked()
                        {
                            ui.close();
                            if job.paused {
                                b.resume_job(id)?
                            } else {
                                b.pause_job(id)?
                            }
                        }
                        if ui
                            .button("Cancel Job…")
                            .on_hover_text("Stop processing this job and keep the original files")
                            .clicked()
                        {
                            ui.close();
                            action = Some(Action::Cancel(id))
                        }
                        if ui
                            .button("Help")
                            .on_hover_text("How to review a job")
                            .clicked()
                        {
                            ui.close();
                            action = Some(Action::Help)
                        }
                        Ok(())
                    });
                    crate::theme::picture_field(ui, "job-menu", &menu.response);
                    menu.inner.transpose()?;
                    Ok(())
                },
            )
            .inner
        })
        .inner?;
        if let Some(typed) = self.drop_typed {
            let mut answer = None;
            let modal = egui::Modal::new(egui::Id::unique(("drop-typed", id))).show(ui.ctx(), |ui| {
                ui.set_width(380.);
                ui.label(RichText::new("Drop the tags you typed?").strong());
                ui.label(format!(
                    "Find album automatically looks the album up again and drops {typed} value{} you entered by hand. Nothing has been written to the files.",
                    if typed == 1 { "" } else { "s" }
                ));
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(Button::new("Drop and Find Album").min_size(vec2(150., 28.))).clicked() {
                            answer = Some(true);
                        }
                        if crate::primary(ui, "Keep My Tags").clicked() {
                            answer = Some(false);
                        }
                    });
                });
            });
            if modal.should_close() {
                answer = answer.or(Some(false));
            }
            match answer {
                Some(true) => {
                    self.drop_typed = None;
                    b.discard_manual(id)?;
                    self.edit_tags = None;
                    self.step = Some(Step::Release);
                }
                Some(false) => self.drop_typed = None,
                None => {}
            }
        }
        if self.step.is_none() && job.manual.is_some() && editable(&job) {
            self.edit_tags = Some(edit_tags::Editor::open(b, id)?);
        }
        self.edit_tags = self.edit_tags.take().filter(|e| e.job() == id);
        // A copy, so the steps row can borrow the view; written back after the row.
        let mut current = *self.step.get_or_insert(Step::Release);
        let step = &mut current;
        let albums = (*step == Step::Release
            && self.edit_tags.is_none()
            && job.manual.is_none()
            && !searching(&job)
            && !matches!(job.state, JobState::Writing { .. } | JobState::Done { .. }))
        .then(|| b.candidates(id))
        .transpose()?;
        let current = *step;
        let strip = |ui: &mut Ui, current: Step| {
            ui.spacing_mut().item_spacing.x = 6.;
            let mut number = 0;
            for (target, name) in [
                (Step::Release, "Find album"),
                (Step::Split, "Check cuts"),
                (Step::Tags, "Review & save"),
            ] {
                if !long && target == Step::Split {
                    continue;
                }
                number += 1;
                if number > 1 {
                    ui.weak("›");
                }
                let current = current == target;
                let label = format!("{number}   {name}");
                if current {
                    egui::Frame::new()
                        .fill(crate::theme::primary_color(ui.visuals().dark_mode))
                        .corner_radius(6.)
                        .inner_margin(egui::Margin::symmetric(12, 5))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(label)
                                    .color(Color32::WHITE)
                                    .variation("wght", 680.),
                            );
                        });
                } else {
                    ui.label(label);
                }
            }
        };
        // The strip's buttons, right-aligned beside the steps. When they don't fit there (Inter is wider than the
        // Mac's font), they shrink to their words, and only then take a row of their own.
        let mut tools = |ui: &mut Ui, tight: bool| -> Result<(), BackendError> {
            // Tight: narrower padding and gaps too, so Inter's four buttons stay beside the steps in a compact
            // window; a row of their own takes its height from view B's tracks.
            ui.spacing_mut().item_spacing.x = if tight { 4. } else { 6. };
            if tight {
                ui.spacing_mut().button_padding.x = 6.;
            }
            let wide = |width: f32| if tight { 0. } else { width };
            if long
                && albums
                    .as_ref()
                    .is_some_and(|view| !view.candidates.is_empty())
            {
                let label = if job.release_id.is_some() {
                    "Review cuts"
                } else {
                    "Check cuts first"
                };
                if ui
                    .button(label)
                    .on_hover_text("Review the current cuts without applying an album")
                    .clicked()
                {
                    *step = Step::Split;
                }
            } else if !long && *step == Step::Release {
                self.find_album_buttons(ui, b, &job, wide)?;
            } else if *step == Step::Split && !self.detect {
                if edit_tags_button(
                    ui,
                    self.edit_tags.is_some(),
                    editable(&job) && self.manual.is_none(),
                    wide(110.),
                ) {
                    self.edit_tags = Some(edit_tags::Editor::open(b, id)?);
                }
                let editing = self.manual.is_some() || self.edit_tags.is_some();
                ui.visuals_mut().disabled_alpha = 0.83;
                let why = if editing {
                    "Apply or cancel the timing edits first"
                } else {
                    "CUE sheets and jobs being written have fixed cuts"
                };
                let allowed = !editing
                    && job.cue_titles.is_none()
                    && !matches!(job.state, JobState::Writing { .. } | JobState::Done { .. });
                if ui
                    .add_enabled(
                        allowed,
                        Button::new("Manual timing…")
                            .selected(editing)
                            .min_size(vec2(wide(135.), 28.)),
                    )
                    .on_hover_text("Type the track count and exact start and end times")
                    .on_disabled_hover_text(why)
                    .clicked()
                {
                    self.manual = Some(manual::Draft::new(b.manual_split(id)?));
                }
                if ui
                    .add_enabled(
                        allowed,
                        Button::new("Detect Silence…").min_size(vec2(wide(140.), 28.)),
                    )
                    .on_hover_text("Review the silence settings before replacing cuts")
                    .on_disabled_hover_text(why)
                    .clicked()
                {
                    *step = Step::Split;
                    self.gap_count = job.split_points.len() as u32 + 1;
                    self.detect = true;
                }
            }
            Ok(())
        };
        let rtl = egui::Layout::right_to_left(egui::Align::Center);
        let mut width = |tight: bool| -> Result<f32, BackendError> {
            let mut probe = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt(("step-tools-probe", tight))
                    .layout(rtl)
                    .sizing_pass()
                    .invisible(),
            );
            tools(&mut probe, tight)?;
            Ok(probe.min_rect().width() + 12.)
        };
        let (full, tight) = (width(false)?, width(true)?);
        let mut below = false;
        ui.horizontal(|ui| -> Result<(), BackendError> {
            strip(ui, current);
            let room = ui.available_width();
            below = room < tight;
            if below {
                return Ok(());
            }
            ui.with_layout(rtl, |ui| tools(ui, room < full)).inner
        })
        .inner?;
        if below {
            ui.horizontal(|ui| ui.with_layout(rtl, |ui| tools(ui, false)).inner)
                .inner?;
        }
        self.step = Some(*step);
        ui.separator();
        if action.is_some() {
            return Ok(action);
        }
        match &job.state {
            JobState::Waiting => {
                ui.label("Waiting in the queue");
            }
            JobState::LookingUp => {
                ui.label("Finding albums…");
            }
            JobState::Fingerprinting { progress } => {
                ui.label(identifying(progress));
            }
            JobState::Failed {
                cause, next_step, ..
            } => {
                ui.label(format!("{cause}  {next_step}"));
            }
            JobState::Writing { .. } => {
                ui.label("Writing files…");
                return Ok(None);
            }
            JobState::Done { folder } => {
                ui.label(format!("Saved in {folder}"));
                return Ok(None);
            }
            _ => {}
        }
        if let Some(editor) = self.edit_tags.as_mut() {
            editor.shared = self.backend.clone();
            match editor.show(ui, b)? {
                edit_tags::Action::Editing => {}
                edit_tags::Action::Cancel => self.edit_tags = None,
                edit_tags::Action::Applied => {
                    self.edit_tags = None;
                    self.step = Some(Step::Tags);
                }
            }
            return Ok(None);
        }
        if *step == Step::Split {
            if let Some(draft) = self.manual.as_mut() {
                match draft.show(ui, b, id)? {
                    manual::Action::Editing => {}
                    manual::Action::Cancel => self.manual = None,
                    manual::Action::Applied => {
                        self.manual = None;
                        self.check_points();
                    }
                }
                return Ok(None);
            }
        }
        match *step {
            Step::Split if self.detect && job.cue_titles.is_none() => {
                let s = b.settings();
                ui.heading("Detect Silence");
                ui.horizontal(|ui| -> Result<(), BackendError> {
                    ui.label("Use the strongest gaps for");
                    let unit = if self.gap_count == 1 {
                        " track"
                    } else {
                        " tracks"
                    };
                    ui.add(
                        egui::DragValue::new(&mut self.gap_count)
                            .range(1..=9999)
                            .suffix(unit),
                    );
                    if ui
                        .button("Find Gaps")
                        .on_hover_text(
                            "Replace the cuts with the strongest gaps for this many tracks",
                        )
                        .clicked()
                    {
                        b.set_track_count(id, self.gap_count)?;
                        self.detect = false;
                        self.check_points();
                    }
                    Ok(())
                })
                .inner?;
                ui.separator();
                ui.label(format!("Replace the current {} sections with cuts at gaps of at least {} ms below {} dB? You can undo this in Split.",job.split_points.len()+1,s.min_silence_ms,s.silence_threshold_db));
                ui.horizontal(|ui| -> Result<(), BackendError> {
                    if ui
                        .button("Cancel")
                        .on_hover_text("Keep the current cuts")
                        .clicked()
                    {
                        self.detect = false;
                    }
                    if super::primary(ui, "Detect Silence")
                        .on_hover_text("Replace the current cuts and review the result")
                        .clicked()
                    {
                        b.detect_silence(id, s.silence_threshold_db, s.min_silence_ms)?;
                        self.detect = false;
                        self.check_points();
                    }
                    Ok(())
                })
                .inner?;
                Ok(None)
            }
            Step::Split => self
                .split(ui, b, &job)
                .inspect_err(|_| self.back_button(ui, Step::Release)),
            Step::Release if job.manual.is_some() => {
                ui.label("Tagged by hand. Edit Tags… changes the tags; Find album automatically in the Job menu looks the album up again.");
                ui.separator();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let next = if long {
                        "Next: check cuts"
                    } else {
                        "Next: review tags"
                    };
                    if super::primary(ui, next).clicked() {
                        self.step = Some(if long { Step::Split } else { Step::Tags });
                    }
                });
                Ok(None)
            }
            Step::Release => {
                if let Some(view) = albums {
                    self.release(ui, b, real, &job, view)?;
                }
                Ok(None)
            }
            Step::Tags => self.tags(ui, b, real, &job),
        }
    }

    fn split(
        &mut self,
        ui: &mut Ui,
        b: &dyn Backend,
        job: &Job,
    ) -> Result<Option<Action>, BackendError> {
        let id = job.id;
        let view = b.split(id)?;
        let points = &view.points;
        let selected = points
            .iter()
            .position(|p| Some(p.id) == self.selected)
            .or_else(|| points.iter().position(|p| p.check))
            .unwrap_or(0);
        let point = points.get(selected);
        self.selected = point.map(|p| p.id);
        let center = self
            .cursor
            .unwrap_or_else(|| point.map_or(view.length_ms / 2, |p| p.at_ms));
        let radius = self.radius.unwrap_or(5000);
        let ctx = ui.ctx().clone();
        let shortcuts = self.drag.is_none()
            && !egui::Popup::is_any_open(&ctx)
            && ctx.memory(|m| m.focused().is_none() && m.top_modal_layer().is_none());
        let pressed =
            |modifiers, key| shortcuts && ctx.input_mut(|i| i.consume_key(modifiers, key));
        use egui::{Key, Modifiers};
        let redo = pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
            || pressed(Modifiers::COMMAND, Key::Y);
        let undo = !redo && pressed(Modifiers::COMMAND, Key::Z);
        self.wave(ui, b, id, &view, 0, view.length_ms, true)?;
        self.wave(
            ui,
            b,
            id,
            &view,
            center.saturating_sub(radius),
            (center + radius).min(view.length_ms),
            false,
        )?;
        let mut action = None;
        ui.horizontal_wrapped(|ui| -> Result<(), BackendError> {
            ui.spacing_mut().item_spacing.x = 4.;
            ui.spacing_mut().button_padding.x = 6.;
            if ui
                .button(
                    egui::RichText::new("Preview")
                        .family(crate::emphasis())
                        .color(ui.visuals().hyperlink_color),
                )
                .on_hover_text("Play two seconds before and after the cursor (Space)")
                .clicked()
                || pressed(Modifiers::NONE, Key::Space)
            {
                action = Some(Action::Preview(job.files[0].uri.clone(), center));
            }
            if let Some(p) = point {
                for (label, offset) in [("−0.1 s", -100), ("+0.1 s", 100)] {
                    if ui
                        .button(label)
                        .on_hover_text("Move the selected split point by a tenth of a second")
                        .clicked()
                    {
                        b.move_split_point(id, p.id, p.at_ms.saturating_add_signed(offset))?;
                        self.cursor = None;
                    }
                }
                if ui
                    .button("Snap to Silence")
                    .on_hover_text("Move the selected split point to the quietest place nearby")
                    .clicked()
                {
                    b.snap_to_silence(id, p.id)?;
                    self.cursor = None
                }
                if p.check
                    && ui
                        .button("Mark Checked")
                        .on_hover_text(
                            "Accept this point and select the next one that needs review",
                        )
                        .clicked()
                {
                    let updated = b.mark_checked(id, p.id)?;
                    self.segment = None;
                    self.selected = updated
                        .points
                        .iter()
                        .skip(selected + 1)
                        .chain(updated.points.iter().take(selected))
                        .find(|other| other.check)
                        .map(|p| p.id)
                        .or(Some(p.id));
                    self.cursor = None;
                }
            }
            ui.menu_button("Edit", |ui| -> Result<(), BackendError> {
                if ui
                    .button("Add Split Point at Cursor")
                    .on_hover_text("Start another track at the current position")
                    .clicked()
                {
                    ui.close();
                    let new = b.add_split_point(id, center)?;
                    self.segment = None;
                    self.selected = new.points.iter().find(|p| p.at_ms == center).map(|p| p.id);
                    self.cursor = None;
                }
                if let Some(p) = point {
                    if ui
                        .button("Remove Split Point")
                        .on_hover_text("Join the tracks on either side of the selected point")
                        .clicked()
                    {
                        ui.close();
                        self.segment = None;
                        b.remove_split_point(id, p.id)?;
                        self.cursor = None
                    }
                    let mut side = p.starts_side;
                    if ui
                        .checkbox(&mut side, "Start a new side")
                        .on_hover_text("Number the following tracks on a new record side")
                        .changed()
                    {
                        b.set_side_start(id, p.id, side)?;
                    }
                }

                Ok(())
            })
            .inner
            .transpose()?;
            if ui
                .add_enabled(view.can_undo, Button::new("Undo"))
                .on_hover_text(if cfg!(target_os = "macos") {
                    "Undo a split edit (⌘Z)"
                } else {
                    "Undo a split edit (Ctrl+Z)"
                })
                .clicked()
                || (undo && view.can_undo)
            {
                self.segment = None;
                b.undo_split(id)?;
                self.cursor = None
            }
            if ui
                .add_enabled(view.can_redo, Button::new("Redo"))
                .on_hover_text(if cfg!(target_os = "macos") {
                    "Redo a split edit (⇧⌘Z)"
                } else {
                    "Redo a split edit (Ctrl+Shift+Z)"
                })
                .clicked()
                || (redo && view.can_redo)
            {
                self.segment = None;
                b.redo_split(id)?;
                self.cursor = None
            }
            for (name, target, key, hint) in [
                (
                    "‹ Cut",
                    selected.checked_sub(1),
                    Key::ArrowLeft,
                    "Previous split point (Left arrow)",
                ),
                (
                    "Cut ›",
                    Some(selected + 1),
                    Key::ArrowRight,
                    "Next split point (Right arrow)",
                ),
            ] {
                let next = target.and_then(|i| points.get(i));
                if ui
                    .add_enabled(next.is_some(), Button::new(name))
                    .on_hover_text(hint)
                    .clicked()
                    || (next.is_some() && pressed(Modifiers::NONE, key))
                {
                    self.segment = None;
                    self.selected = next.map(|p| p.id);
                    self.cursor = None;
                }
            }
            Ok(())
        })
        .inner?;
        let status = if let Some(p) = point {
            let status = if p.check {
                "Check split point"
            } else {
                "Split point"
            };
            format!(
                "{status} {} at {}.{:03}   ·   Cursor {}.{:03}",
                selected + 1,
                time(p.at_ms / 1000 * 1000),
                p.at_ms % 1000,
                time(center / 1000 * 1000),
                center % 1000
            )
        } else {
            "Click a waveform, then choose Edit → Add Split Point at Cursor.".into()
        };
        // Whole rows only, so no row is cut at the table's edges.
        // The heading row stays put above the rows that scroll.
        let space = ui.available_height() - 62. - SEGMENT_ROW;
        let rows = (space / SEGMENT_ROW).floor().max(2.);
        let active_row = self.selected_segment(selected, points.len());
        let mut table = egui::ScrollArea::vertical()
            // Each job keeps its own scroll, so coming back to one still shows its row (shown_row says it does).
            .id_salt(("segments", id))
            .auto_shrink([false, false])
            .max_height(rows * SEGMENT_ROW);
        // A newly selected row comes fully into view, with a row's room beyond it when the table has three rows or
        // more, so the next row shows below it. Whole rows of room keep the rows whole.
        if self.shown_row != Some(active_row) {
            self.shown_row = Some(active_row);
            let room = if rows >= 3. { SEGMENT_ROW } else { 0. };
            let top = active_row as f32 * SEGMENT_ROW;
            let last = ((view.segments.len() as f32 - rows) * SEGMENT_ROW).max(0.);
            let offset = self
                .table_offset
                .min(top - room)
                .max(top + SEGMENT_ROW + room - rows * SEGMENT_ROW)
                .clamp(0., last);
            table = table.vertical_scroll_offset(offset);
        }
        let shown = ui
            .scope(|ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                segment_row(ui, None, false);
                table.show(ui, |ui| {
                    let first = ui.cursor().top();
                    for (i, segment) in view.segments.iter().enumerate() {
                        if segment_row(ui, Some(segment), i == active_row).clicked() {
                            self.select_segment(i, points);
                        }
                    }
                    first
                })
            })
            .inner;
        self.table_offset = shown.inner_rect.top() - shown.inner;
        // What is left under the last whole row goes above the actions, so they sit at the step's foot as on the
        // other steps.
        ui.add_space((space - rows * SEGMENT_ROW).max(0.));
        ui.separator();
        ui.horizontal(|ui| {
            ui.with_layout(
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| -> Result<(), BackendError> {
                    let timestamps = job.release_id.is_none() || job.tracklist_only;
                    if super::primary(
                        ui,
                        if timestamps {
                            "Next: review tracklist"
                        } else {
                            "Next: review tags"
                        },
                    )
                    .on_hover_text("Check names and destination before saving")
                    .clicked()
                    {
                        if timestamps && !job.tracklist_only {
                            b.set_tracklist_only(id, true)?;
                        }
                        self.step = Some(Step::Tags);
                    }
                    if ui.button("‹ Back to album").clicked() {
                        self.step = Some(Step::Release);
                    }
                    let text = egui::RichText::new(&status);
                    let text = if point.is_some_and(|p| p.check) {
                        text.family(crate::emphasis())
                            .color(ui.visuals().warn_fg_color)
                    } else {
                        text
                    };
                    ui.add(
                        egui::Label::new(text)
                            .truncate()
                            .show_tooltip_when_elided(false),
                    )
                    .on_hover_text(status);
                    Ok(())
                },
            )
            .inner
        })
        .inner?;
        Ok(action)
    }

    // Commit one edit per drag. Keep the zoom range fixed until the pointer is released.
    #[allow(clippy::too_many_arguments)]
    fn wave(
        &mut self,
        ui: &mut Ui,
        b: &dyn Backend,
        id: u64,
        v: &SplitView,
        from: u64,
        to: u64,
        overview: bool,
    ) -> Result<(), BackendError> {
        if to <= from {
            return Ok(());
        }
        // A second toolbar row must still leave room for the review action.
        let compact = ui.ctx().content_rect().height() < 600.;
        let height = match (overview, compact) {
            (true, true) => 42.,
            (false, true) => 76.,
            (true, false) => 58.,
            (false, false) => 108.,
        };
        let (r, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), height),
            egui::Sense::click_and_drag(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Image,
                ui.is_enabled(),
                if overview {
                    "Recording overview"
                } else {
                    "Zoomed waveform"
                },
            )
        });
        let w = b.waveform(id, from, to, (r.width() as u32).clamp(1, 20000))?;
        let paint = ui.painter_at(r);
        paint.rect_filled(r, 4., ui.visuals().extreme_bg_color);
        let color = ui.visuals().hyperlink_color;
        for (i, a) in w.peaks.iter().enumerate() {
            let x = r.left() + i as f32 * r.width() / w.peaks.len() as f32;
            let h =
                (*a as f32 / 255. * (r.height() / 2. - if overview { 14. } else { 23. })).max(0.5);
            paint.line_segment(
                [pos2(x, r.center().y - h), pos2(x, r.center().y + h)],
                (1., color),
            );
        }
        let x_at =
            |ms: u64| r.left() + r.width() * (ms.saturating_sub(from) as f32 / (to - from) as f32);
        paint.rect_stroke(
            r,
            4.,
            ui.visuals().widgets.noninteractive.bg_stroke,
            egui::StrokeKind::Inside,
        );
        let bottom = if overview {
            r.bottom()
        } else {
            r.bottom() - 21.
        };
        if !overview {
            let span = to - from;
            let tick = tick_step(span, r.width());
            let start = from.div_ceil(tick) * tick;
            for ms in (start..=to).step_by(tick as usize) {
                let x = x_at(ms);
                if x - r.left() < 45. || r.right() - x < 45. {
                    continue;
                }
                let ink = ui.visuals().text_color();
                paint.line_segment([pos2(x, bottom - 4.), pos2(x, bottom)], (1., ink));
                paint.text(
                    pos2(x, r.bottom() - 11.),
                    egui::Align2::CENTER_CENTER,
                    tick_label(ms, tick),
                    egui::FontId::proportional(14.),
                    ink,
                );
            }
            // Label only the portions visible on either side of the selected cut.
            if let Some((i, point)) = v
                .points
                .iter()
                .enumerate()
                .find(|(_, p)| Some(p.id) == self.selected && (from..=to).contains(&p.at_ms))
            {
                let padding = warning_half_width(i) + 6.;
                for (index, left, right, align) in [
                    (
                        i,
                        r.left() + 10.,
                        x_at(point.at_ms) - padding,
                        egui::Align2::LEFT_CENTER,
                    ),
                    (
                        i + 1,
                        x_at(point.at_ms) + padding,
                        r.right() - 10.,
                        egui::Align2::RIGHT_CENTER,
                    ),
                ] {
                    let Some(segment) = v.segments.get(index) else {
                        continue;
                    };
                    if right - left < 80. || self.drag.is_some() {
                        continue;
                    }
                    // Keep the marker hit targets clear even with tightly spaced cuts.
                    let crowded = v.points.iter().enumerate().any(|(j, p)| {
                        j != i
                            && (from..=to).contains(&p.at_ms)
                            && (left - warning_half_width(j)..=right + warning_half_width(j))
                                .contains(&x_at(p.at_ms))
                    });
                    if crowded {
                        continue;
                    }
                    let name =
                        egui::RichText::new(format!("{}  {}", segment.number, segment.title))
                            .size(14.)
                            .family(crate::emphasis());
                    let label = egui::WidgetText::from(name).into_galley(
                        ui,
                        Some(egui::TextWrapMode::Truncate),
                        right - left,
                        egui::TextStyle::Small,
                    );
                    let x = if index == i { left } else { right };
                    let rect = align.anchor_size(pos2(x, r.top() + 12.), label.size());
                    paint.galley(rect.min, label, ui.visuals().strong_text_color());
                }
            }
        }
        if response.hovered() && !overview {
            let scroll = ui.input(|i| i.smooth_scroll_delta().y);
            if scroll != 0. {
                self.radius = Some(
                    ((self.radius.unwrap_or(5000) as f32 * (-scroll * 0.01).exp()) as u64)
                        .clamp(250, 120000),
                );
            }
        }
        if let Some(pos) = response.interact_pointer_pos() {
            let ms = from
                + (((pos.x - r.left()) / r.width()).clamp(0., 1.) * (to - from) as f32).round()
                    as u64;
            if response.clicked() || response.drag_started() {
                let press = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
                let near = v
                    .points
                    .iter()
                    .enumerate()
                    .filter(|(index, p)| {
                        (from..=to).contains(&p.at_ms)
                            && hits_split(
                                *index,
                                p.check,
                                press.x - x_at(p.at_ms),
                                press.y - r.top(),
                            )
                    })
                    .map(|(_, p)| p)
                    .min_by_key(|p| (x_at(p.at_ms) - press.x).abs() as u32);
                if let Some(p) = near {
                    if response.drag_started() {
                        self.drag = Some((p.id, ms));
                    } else {
                        self.segment = None;
                        self.selected = Some(p.id);
                        self.cursor = None;
                    }
                } else {
                    self.cursor = Some(ms);
                }
            }
            if response.dragged() {
                if let Some((_, at)) = &mut self.drag {
                    *at = ms;
                }
            }
            if response.drag_stopped() {
                if let Some((point, _)) = self.drag.take() {
                    b.move_split_point(id, point, ms)?;
                    self.segment = None;
                    self.selected = Some(point);
                    self.cursor = None;
                }
            }
        }
        if let Some(ms) = self.cursor.filter(|ms| (from..=to).contains(ms)) {
            paint.line_segment(
                [pos2(x_at(ms), r.top()), pos2(x_at(ms), bottom)],
                (2., color),
            );
        }
        for (i, p) in v.points.iter().enumerate() {
            let ms = self
                .drag
                .filter(|(point, _)| *point == p.id)
                .map_or(p.at_ms, |(_, ms)| ms);
            if !(from..=to).contains(&ms) {
                continue;
            }
            let x = x_at(ms);
            let ink = match (p.check, ui.visuals().dark_mode) {
                (true, false) => Color32::from_rgb(161, 52, 0),
                (true, true) => Color32::from_rgb(255, 180, 110),
                (false, _) => ui.visuals().text_color(),
            };
            paint.line_segment(
                [pos2(x, r.top()), pos2(x, bottom)],
                (if self.selected == Some(p.id) { 3. } else { 1. }, ink),
            );
            let label = (i + 1).to_string();
            let top = pos2(x, r.top() + 10.);
            let center = if p.check {
                // Keep the digits in the wide part of the triangle.
                let half = warning_half_width(i);
                paint.add(egui::Shape::convex_polygon(
                    vec![
                        top + vec2(0., -10.),
                        top + vec2(-half, 12.),
                        top + vec2(half, 12.),
                    ],
                    ink,
                    egui::Stroke::NONE,
                ));
                top + vec2(0., 4.)
            } else {
                paint.circle_filled(top, 10., ink);
                top
            };
            paint.text(
                center,
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(13.),
                ui.visuals().extreme_bg_color,
            );
        }
        response.on_hover_text("Click to set the cursor or drag a split point. Scroll over the lower waveform to zoom.");
        Ok(())
    }
    fn back_button(&mut self, ui: &mut Ui, previous: Step) {
        let label = if previous == Step::Split {
            "‹ Back to cuts"
        } else {
            "‹ Back to album"
        };
        if ui
            .button(label)
            .on_hover_text("Return to the previous step")
            .clicked()
        {
            self.step = Some(previous);
        }
    }

    fn tags(
        &mut self,
        ui: &mut Ui,
        b: &dyn Backend,
        real: Option<&Real>,
        job: &Job,
    ) -> Result<Option<Action>, BackendError> {
        let previous = if job.kind == JobKind::SplitLongFile {
            Step::Split
        } else {
            Step::Release
        };
        self.review(ui, b, real, job, previous)
            .inspect_err(|_| self.back_button(ui, previous))
    }

    fn review(
        &mut self,
        ui: &mut Ui,
        b: &dyn Backend,
        real: Option<&Real>,
        job: &Job,
        previous: Step,
    ) -> Result<Option<Action>, BackendError> {
        let id = job.id;
        let long = job.kind == JobKind::SplitLongFile;
        if long && job.release_id.is_some() {
            let mut only = job.tracklist_only;
            if ui
                .checkbox(&mut only, "Tracklist only")
                .on_hover_text("Write timestamps and leave the recording in one piece")
                .changed()
            {
                b.set_tracklist_only(id, only)?;
                return Ok(None);
            }
        }
        if !job.tracklist_only && job.release_id.is_none() && job.manual.is_none() {
            if ui.button("‹ Back to album").clicked() {
                self.step = Some(Step::Release);
            }
            ui.label("Choose an album before writing tags.");
            if long && ui.button("Review tracklist instead").clicked() {
                b.set_tracklist_only(id, true)?;
            }
            return Ok(None);
        }
        if !matches!(&job.state, JobState::ReadyToWrite)
            && !matches!(&job.state,JobState::NeedsYourPick{reason} if !matches!(reason,hrx_core::model::PickReason::Release{..}))
        {
            self.back_button(ui, previous);
            return Ok(None);
        }
        let mut tracklist = None;
        let preview = b.tag_preview(id)?;
        self.track = self.track.min(preview.tracks.len().saturating_sub(1));
        if preview.in_place {
            ui.label("Writing changes the original files.");
        }
        if job.tracklist_only {
            let text = b.export_tracklist(id)?;
            tracklist = Some(text.clone());
            egui::ScrollArea::vertical()
                .id_salt("tracklist")
                .max_height((ui.available_height() - 56.).max(60.))
                .show(ui, |ui| {
                    ui.label(text);
                });
        } else {
            let stride = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
            let rows = (ui.available_height() * 0.43 / stride).floor().max(3.);
            let bar = ui.spacing().scroll.allocated_width();
            let with_lyrics = preview.tracks.iter().any(|t| t.lyrics.is_some());
            let gaps = if with_lyrics { 4. } else { 3. };
            let inner = (ui.available_width() - bar - gaps * ui.spacing().item_spacing.x).max(1.);
            let (columns, tail) = tag_columns(inner, with_lyrics);
            // The header stays above the scrolling rows, as wide as they are.
            ui.allocate_ui(vec2(ui.available_width() - bar, stride), |ui| {
                row_with(
                    ui,
                    columns,
                    ["Track", "Length", "Output file", "Status"],
                    true,
                    false,
                    with_lyrics.then_some((tail, &mut |ui: &mut Ui| {
                        ui.add(egui::Label::new(
                            RichText::new("Lyrics").family(crate::emphasis()).strong(),
                        ));
                    })),
                );
            });
            let mut area = egui::ScrollArea::vertical()
                .id_salt("tags")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .auto_shrink([false, false])
                .max_height((rows - 1.) * stride - ui.spacing().item_spacing.y);
            if let Some(last) = self.reveal {
                // The pictures scroll by whole rows until `last` is the bottom row in view.
                area = area.vertical_scroll_offset(stride * (last as f32 + 2. - rows).max(0.));
            }
            area.show(ui, |ui| {
                for (i, t) in preview.tracks.iter().enumerate() {
                    let state = if t.unmatched { "Unmatched" } else { "Matched" };
                    let frame = if i == self.track {
                        egui::Frame::new().fill(ui.visuals().selection.bg_fill)
                    } else {
                        egui::Frame::new()
                    };
                    let mut choose = false;
                    let selected = i == self.track;
                    let mut draw = |ui: &mut Ui| {
                        if let Some(view) = &t.lyrics {
                            choose = lyrics::cell(ui, view, selected);
                        }
                    };
                    let cell: Option<(f32, &mut dyn FnMut(&mut Ui))> =
                        t.lyrics.is_some().then_some((tail, &mut draw));
                    let shown = frame.show(ui, |ui| {
                        row_with(
                            ui,
                            columns,
                            [
                                &format!("{}  {}", t.number, t.title),
                                &time(t.length_ms),
                                &t.file_name,
                                state,
                            ],
                            false,
                            true,
                            cell,
                        )
                    });
                    if shown.inner {
                        self.track = i;
                    }
                    if choose {
                        self.lyrics = Some(lyrics::Chooser::open(i));
                    }
                }
            });
            if let Some(t) = preview.tracks.get(self.track) {
                ui.horizontal(|ui| -> Result<(), BackendError> {
                    ui.strong(format!("Changes to track {}", t.number));
                    // An existing match can still be corrected or cleared before writing.
                    let candidates = b.candidates(id)?;
                    let picked = candidates.picked_release_id.as_deref();
                    if let Some(c) = candidates.candidates.iter().find(|c| {
                        Some(c.release.id.as_str()) == picked
                            || c.versions
                                .iter()
                                .any(|v| Some(v.release_id.as_str()) == picked)
                    }) {
                        let version = match (real, picked) {
                            (Some(real), Some(selected)) => {
                                Some(real.release_details(id, selected)?)
                            }
                            _ => None,
                        };
                        let shown = version.as_ref().unwrap_or(&c.release);
                        let mut choice = None;
                        ui.menu_button("Match to Track", |ui| {
                            if ui
                                .button("Leave unmatched")
                                .on_hover_text("Keep this track separate from the release")
                                .clicked()
                            {
                                choice = Some(None);
                                ui.close();
                            }
                            egui::ScrollArea::vertical()
                                .max_height(240.)
                                .show(ui, |ui| {
                                    for (index, track) in shown.tracks.iter().enumerate() {
                                        if ui
                                            .button(format!(
                                                "Disc {}   {}   {}",
                                                track.disc, track.number, track.title
                                            ))
                                            .clicked()
                                        {
                                            choice = Some(Some(index));
                                            ui.close();
                                        }
                                    }
                                });
                        });
                        if let Some(n) = choice {
                            if let Some(real) = real {
                                real.match_by_index(id, self.track, &shown.id, n)?;
                            } else {
                                b.match_to_track(
                                    id,
                                    self.track as u32,
                                    n.map(|i| shown.tracks[i].number.clone()),
                                )?;
                            }
                        }
                    }
                    Ok(())
                })
                .inner?;
                // The Lyrics row's New text, laid out at its cell's width before the list: the row is as many lines
                // tall as the text needs (the first line of the words is never cut), and the list's height counts it.
                let row_h = ui.spacing().interact_size.y;
                let gap = ui.spacing().item_spacing.y;
                let columns = [0.19, 0.14, 0.29, 0.38];
                let found =
                    t.lyrics
                        .as_ref()
                        .and_then(lyrics::change)
                        .map(|(action, new, tone)| {
                            let ink = match tone {
                                Some(true) => ui.visuals().warn_fg_color,
                                Some(false) => ui.visuals().weak_text_color(),
                                None => ui.visuals().text_color(),
                            };
                            // The same widths as the list's: its scroll bar, the cover's 100 pt, the row's four gaps.
                            let inner = (ui.available_width()
                                - ui.spacing().scroll.allocated_width()
                                - 100.)
                                .max(225.);
                            let cell = (inner - ui.spacing().item_spacing.x * 3.) * columns[3];
                            let mut job = egui::text::LayoutJob::single_section(
                                new.clone(),
                                egui::TextFormat::simple(
                                    egui::TextStyle::Body.resolve(ui.style()),
                                    ink,
                                ),
                            );
                            job.wrap = egui::text::TextWrapping {
                                max_width: cell.max(1.),
                                max_rows: 4,
                                break_anywhere: false,
                                overflow_character: Some('…'),
                            };
                            let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
                            (action, new, galley)
                        });
                let lines = found.as_ref().map_or(0, |(_, _, g)| g.rows.len().max(1));
                // The list shows whole rows: the heading, the Lyrics row, then as many tag rows as fit.
                let lyrics_h = if found.is_some() {
                    row_h + (lines - 1) as f32 * ui.text_style_height(&egui::TextStyle::Body) + gap
                } else {
                    0.
                };
                let room = (ui.available_height() - 62.).max(85.);
                let first = row_h + gap + lyrics_h;
                // No more than the room: a tall Lyrics row leaves fewer tag rows (none at worst), never pushing
                // the buttons under the list out of the window.
                let fit = ((room - first + gap) / (row_h + gap)).floor().max(0.);
                egui::ScrollArea::vertical()
                    .id_salt("changes")
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .auto_shrink([false, false])
                    .max_height((first + fit * (row_h + gap) - gap).min(room))
                    .show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width((ui.available_width() - 100.).max(225.));
                                row(
                                    ui,
                                    columns,
                                    ["Tag", "Change", "Original", "New"],
                                    true,
                                    false,
                                );
                                // Lyrics come first, so the row shows without scrolling in a small window.
                                if let Some((action, new, galley)) = &found {
                                    row_lines(
                                        ui,
                                        [columns[0], columns[1], columns[2]],
                                        ["Lyrics", action, "—"],
                                        false,
                                        false,
                                        Some((columns[3], &mut |ui: &mut Ui| {
                                            // A Label in the cell's row layout would lay the text out again on one
                                            // line, so it shows the galley laid out above.
                                            ui.add(egui::Label::new(galley.clone()))
                                                .on_hover_text(new);
                                        })),
                                        lines,
                                    );
                                }
                                if t.changes.is_empty() {
                                    ui.label("No tag changes.");
                                }
                                for change in &t.changes {
                                    row(
                                        ui,
                                        columns,
                                        [
                                            &change.field,
                                            tag_action(
                                                change.old.as_deref(),
                                                change.new.as_deref(),
                                            ),
                                            change.old.as_deref().unwrap_or("—"),
                                            change.new.as_deref().unwrap_or("—"),
                                        ],
                                        false,
                                        false,
                                    );
                                }
                            });
                            cover(ui, &preview);
                        });
                    });
            }
        }
        let label = if job.tracklist_only {
            "Write Tracklist"
        } else if preview.splits {
            "Split and Write Tags"
        } else {
            "Write Tags"
        };
        let unchecked = !job.tracklist_only && preview.split_points_to_check > 0;
        if let Some(open) = &mut self.lyrics {
            // The chooser closes once its row no longer offers songs (the setting was turned off, or the job moved
            // on); a refused Use stays open and says why.
            let offers = |t: &&hrx_core::model::TagSet| {
                t.lyrics.as_ref().is_some_and(|l| {
                    use hrx_core::model::LyricsKind::*;
                    matches!(l.kind, Choose | Chosen | NoLyrics)
                })
            };
            match preview.tracks.get(open.track).filter(offers) {
                Some(t) => match lyrics::chooser(ui.ctx(), open, t) {
                    lyrics::Answer::Open => {}
                    lyrics::Answer::Cancel => self.lyrics = None,
                    lyrics::Answer::Use(song) => match b.choose_lyrics(id, open.track as u32, song)
                    {
                        Ok(()) => self.lyrics = None,
                        Err(e) => open.error = Some(e.to_string()),
                    },
                },
                None => self.lyrics = None,
            }
        }
        ui.separator();
        let count = (!job.tracklist_only)
            .then(|| lyrics::footer(&preview.tracks, label))
            .flatten();
        Ok(ui
            .horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let write = super::primary(ui, label)
                        .on_hover_text("Confirm before writing files")
                        .clicked();
                    self.back_button(ui, previous);
                    if let Some((count, hover)) = &count {
                        let r = ui.add(egui::Label::new(count.as_str()));
                        // A rule between the count and the output folder, so the two never read as one line.
                        ui.separator();
                        crate::theme::picture_field(ui, "lyrics-count", &r);
                        r.on_hover_text(hover.as_str());
                    }
                    ui.add(
                        egui::Label::new(format!("Output folder   {}", preview.folder))
                            .truncate()
                            .show_tooltip_when_elided(false),
                    )
                    .on_hover_text(&preview.folder);
                    write.then(|| {
                        Action::Write(
                            id,
                            unchecked,
                            Box::new(Reviewed {
                                job: job.clone(),
                                preview: preview.clone(),
                                settings: b.settings(),
                                tracklist,
                            }),
                        )
                    })
                })
                .inner
            })
            .inner)
    }
}

/// Edit Tags… works on a job the queue isn't writing and hasn't finished.
fn editable(job: &Job) -> bool {
    !matches!(job.state, JobState::Writing { .. } | JobState::Done { .. })
}

/// Search MusicBrainz… in the steps row: true when clicked to open it.
fn search_button(ui: &mut Ui, open: bool, allowed: bool, width: f32) -> bool {
    ui.add_enabled(
        allowed,
        Button::new("Search MusicBrainz…")
            .selected(open)
            .min_size(vec2(width, 28.)),
    )
    .on_hover_text("Look up the album or a song on MusicBrainz by the terms you type")
    .on_disabled_hover_text("Finish the current edit first")
    .clicked()
        && !open
}

/// Edit Tags… in the steps row: true when clicked to open it.
fn edit_tags_button(ui: &mut Ui, open: bool, allowed: bool, width: f32) -> bool {
    ui.add_enabled(
        allowed,
        Button::new("Edit Tags…")
            .selected(open)
            .min_size(vec2(width, 28.)),
    )
    .on_hover_text("Enter the album details and each song’s title and number yourself")
    .on_disabled_hover_text("Finish the current edit first")
    .clicked()
        && !open
}

fn tag_action(old: Option<&str>, new: Option<&str>) -> &'static str {
    match (old, new) {
        (a, b) if a == b => "Keep",
        (_, None) => "Remove",
        (None, _) => "Add",
        _ => "Replace",
    }
}

fn tick_step(span: u64, width: f32) -> u64 {
    let count = (width / 112.).floor().max(1.) as u64;
    [
        50, 100, 200, 500, 1000, 2000, 5000, 10000, 15000, 30000, 60000, 120000, 240000,
    ]
    .into_iter()
    .find(|&step| step * count >= span)
    .unwrap_or(span.max(1))
}

fn tick_label(ms: u64, tick: u64) -> String {
    if tick >= 1000 {
        time(ms)
    } else {
        format!("{}.{:03}", time(ms / 1000 * 1000), ms % 1000)
    }
}

/// A row of Split's track table, 32 points tall (the table's height is a whole number of them).
const SEGMENT_ROW: f32 = 32.;

fn segment_row(
    ui: &mut Ui,
    segment: Option<&hrx_core::model::Segment>,
    active: bool,
) -> egui::Response {
    let size = vec2(ui.available_width(), SEGMENT_ROW);
    let (r, response) = ui.allocate_exact_size(
        size,
        if segment.is_some() {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    let visuals = ui.visuals();
    let paint = ui.painter_at(r);
    let mut ink = visuals.text_color();
    let mut warning = None;
    let (number, title, duration) = if let Some(s) = segment {
        let style = ui.style().interact_selectable(&response, active);
        if active || response.hovered() || response.has_focus() {
            paint.rect_filled(r, 0., style.weak_bg_fill);
            ink = style.text_color();
        }
        if active {
            paint.vline(r.left() + 1.5, r.y_range(), (3., visuals.hyperlink_color));
        }
        if response.has_focus() {
            paint.rect_stroke(r, 2., style.fg_stroke, egui::StrokeKind::Inside);
        }
        if s.length_differs() {
            warning = s
                .release_length_ms
                .map(|ms| format!("Release {}", time(ms)));
        }
        (&s.number[..], &s.title[..], time(s.length_ms))
    } else {
        paint.rect_filled(r, 0., visuals.faint_bg_color);
        ("Track", "Title", "Length".to_owned())
    };
    let label = format!("{number}   {title}   {duration}");
    let role = if segment.is_some() {
        egui::Role::Button
    } else {
        egui::Role::Label
    };
    response.widget_info(|| egui::WidgetInfo::selected(role, response.enabled(), active, &label));
    let font = if active || segment.is_none() {
        egui::FontId::new(15., crate::emphasis())
    } else {
        egui::FontId::proportional(15.)
    };
    let y = r.center().y;
    paint.text(
        pos2(r.left() + 14., y),
        egui::Align2::LEFT_CENTER,
        number,
        font.clone(),
        ink,
    );
    paint.text(
        pos2(r.right() - 14., y),
        egui::Align2::RIGHT_CENTER,
        duration,
        font.clone(),
        ink,
    );
    let mut end = r.right() - 102.;
    if let Some(warning) = warning {
        let area = paint.text(
            pos2(end, y),
            egui::Align2::RIGHT_CENTER,
            warning,
            font.clone(),
            visuals.warn_fg_color,
        );
        end = area.left() - 16.;
    }
    let start = r.left() + 84.;
    let galley = egui::WidgetText::from(egui::RichText::new(title).font(font)).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        (end - start).max(1.),
        egui::TextStyle::Body,
    );
    paint.galley(pos2(start, y - galley.size().y / 2.), galley, ink);
    paint.hline(
        r.x_range(),
        r.bottom() - 0.5,
        visuals.widgets.noninteractive.bg_stroke,
    );
    let hint = if let Some(s) = segment.filter(|s| s.length_differs()) {
        format!(
            "{label}   Length differs by {} seconds",
            s.release_length_ms
                .unwrap_or_default()
                .abs_diff(s.length_ms)
                / 1000
        )
    } else {
        label
    };
    response.on_hover_text(hint)
}

fn row<const N: usize>(
    ui: &mut Ui,
    widths: [f32; N],
    values: [&str; N],
    header: bool,
    selectable: bool,
) -> bool {
    row_with(ui, widths, values, header, selectable, None)
}

/// The Tags table's column shares of `inner` points. With lyrics, Length and Status get what their words need and
/// Lyrics what its widest button needs, so the states always show whole; Track and Output file share the rest and
/// keep at least 60 pt each, which a narrow window takes from Lyrics first.
fn tag_columns(inner: f32, with_lyrics: bool) -> ([f32; 4], f32) {
    if !with_lyrics {
        return ([0.35, 0.13, 0.37, 0.15], 0.);
    }
    let (length, status, least) = (52. / inner, 80. / inner, 60. / inner);
    let tail = (190. / inner)
        .max(0.23)
        .min((1. - length - status - 2. * least).max(0.));
    let rest = ((1. - tail - length - status) / 2.).max(0.);
    ([rest, length, rest, status], tail)
}

/// A table row whose last cell (`tail`: its share of the width and what it draws) isn't plain text.
fn row_with<const N: usize>(
    ui: &mut Ui,
    widths: [f32; N],
    values: [&str; N],
    header: bool,
    selectable: bool,
    tail: Option<(f32, &mut dyn FnMut(&mut Ui))>,
) -> bool {
    row_lines(ui, widths, values, header, selectable, tail, 1)
}

/// A table row `lines` lines of text tall (its tail cell may wrap); one line is a control's height.
fn row_lines<const N: usize>(
    ui: &mut Ui,
    widths: [f32; N],
    values: [&str; N],
    header: bool,
    selectable: bool,
    tail: Option<(f32, &mut dyn FnMut(&mut Ui))>,
    lines: usize,
) -> bool {
    let height = ui.spacing().interact_size.y
        + (lines.max(1) - 1) as f32 * ui.text_style_height(&egui::TextStyle::Body);
    let mut clicked = false;
    let gaps = N - 1 + usize::from(tail.is_some());
    let mut frame = egui::Frame::new();
    if header {
        frame = frame.fill(ui.visuals().faint_bg_color);
    }
    frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            let width = ui.available_width() - ui.spacing().item_spacing.x * gaps as f32;
            for (i, (ratio, text)) in widths.into_iter().zip(values).enumerate() {
                let mut value = egui::RichText::new(text);
                if header || i == 0 {
                    value = value.family(crate::emphasis()).strong();
                }
                let sense = if selectable {
                    egui::Sense::click()
                } else {
                    egui::Sense::hover()
                };
                let label = egui::Label::new(value).truncate().sense(sense);
                // Every column's text starts at its left edge, as in every other table.
                let layout = egui::Layout::left_to_right(egui::Align::Center);
                let size = vec2(width * ratio, height);
                let response = ui
                    .allocate_ui_with_layout(size, layout, |ui| {
                        ui.set_min_size(size);
                        ui.add(label)
                    })
                    .inner
                    .on_hover_text(text);
                clicked |= response.clicked();
            }
            if let Some((ratio, draw)) = tail {
                // The cell keeps exactly its share, whatever it draws (a button, a spinner): a wider or taller
                // cell would move the columns of its row away from the others'. A child Ui doesn't move the
                // row's cursor, and the clip keeps a long word inside the cell.
                let size = vec2(width * ratio, height);
                let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                let layout = egui::Layout::left_to_right(egui::Align::Center);
                let mut cell = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout));
                cell.shrink_clip_rect(rect);
                cell.spacing_mut().item_spacing.x = 4.;
                draw(&mut cell);
            }
        });
    });
    clicked
}

fn details(
    year: Option<u16>,
    country: &Option<String>,
    media: &str,
    label: &Option<String>,
    barcode: &Option<String>,
) -> String {
    let country = match country.as_deref() {
        Some("XW") => Some("Worldwide"),
        other => other,
    };
    let date = year.map(|n| n.to_string());
    [
        date.as_deref(),
        country,
        Some(media),
        label.as_deref(),
        barcode.as_deref(),
    ]
    .into_iter()
    .flatten()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join("   ·   ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_columns_fill_the_width_and_keep_track_and_file_readable() {
        for inner in [420., 500., 690., 1000.] {
            let (c, tail) = tag_columns(inner, true);
            let sum: f32 = c.iter().sum::<f32>() + tail;
            assert!((sum - 1.).abs() < 1e-4, "{inner}: {sum}");
            assert!(
                c[0] * inner >= 59.9 && c[2] * inner >= 59.9,
                "{inner}: {c:?}"
            );
        }
        assert!(
            tag_columns(690., true).1 * 690. >= 189.9,
            "Lyrics gets its widest button at compact size"
        );
    }

    #[test]
    fn every_lyrics_state_keeps_the_rows_height_and_the_cells_place() {
        use hrx_core::model::{LyricsChoice, LyricsKind::*, LyricsView};
        let song = |id| LyricsChoice {
            id,
            artist: "A".into(),
            title: "T".into(),
            album: None,
            duration_s: 185,
            preview: String::new(),
        };
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                vec2(760., 520.),
            )),
            ..Default::default()
        };
        let mut rows = Vec::new();
        let mut out = ctx.run_ui(input, |ui| {
            for kind in [
                Looking,
                Found,
                Kept,
                Instrumental,
                NotFound,
                Unreachable,
                Choose,
                Chosen,
                NoLyrics,
            ] {
                let view = LyricsView {
                    kind,
                    songs: vec![song(1), song(2)],
                    chosen: Some(1),
                };
                for selected in [false, true] {
                    let top = ui.cursor().top();
                    let mut cell = egui::Rect::NOTHING;
                    let mut draw = |ui: &mut Ui| {
                        cell = ui.max_rect();
                        lyrics::cell(ui, &view, selected);
                    };
                    row_with(
                        ui,
                        [0.28, 0.09, 0.28, 0.12],
                        [
                            "7  A long track title that runs on",
                            "3:05",
                            "07 A long file name.flac",
                            "Matched",
                        ],
                        false,
                        true,
                        Some((0.23, &mut draw)),
                    );
                    rows.push((kind, ui.cursor().top() - top, cell));
                }
            }
        });
        out.textures_delta.clear();
        let (_, height, cell) = rows[0];
        for (kind, h, c) in rows {
            assert_eq!(h, height, "{kind:?}: the row's height");
            assert_eq!(
                (c.left(), c.width()),
                (cell.left(), cell.width()),
                "{kind:?}: the cell's place"
            );
        }
    }

    #[test]
    fn identifying_shows_the_completed_count() {
        let progress = hrx_core::model::Progress { done: 0, total: 1 };
        assert_eq!(
            identifying(&progress),
            "Identifying tracks · 0 of 1 complete"
        );
    }

    #[test]
    fn zoom_scale_keeps_subsecond_ticks_distinct_across_a_minute() {
        let step = tick_step(500, 960.);
        assert_eq!(step, 100);
        assert_eq!(tick_label(59900, step), "0:59.900");
        assert_eq!(tick_label(60000, step), "1:00.000");
        assert_eq!(tick_label(90000, tick_step(240000, 900.)), "1:30");
    }

    #[test]
    fn tag_action_distinguishes_removal_from_an_empty_original() {
        assert_eq!(tag_action(Some("a"), None), "Remove");
        assert_eq!(tag_action(None, Some("a")), "Add");
        assert_eq!(tag_action(Some("a"), Some("b")), "Replace");
        assert_eq!(tag_action(Some("a"), Some("a")), "Keep");
    }

    #[test]
    fn two_digit_warning_drags_from_either_corner_but_not_outside_the_triangle() {
        for dx in [-16., 16.] {
            assert!(hits_split(9, true, dx, 20.));
            assert!(!hits_split(9, true, dx, 12.));
            assert!(!hits_split(9, true, dx, 23.));
            assert!(!hits_split(9, false, dx, 20.));
        }
        assert!(!hits_split(9, true, 22., 22.));
    }

    #[test]
    fn tags_asks_for_the_reviewed_cover_size() {
        let backend = hrx_ffi::api::fake_backend();
        let mut preview = backend.tag_preview(2).unwrap();
        preview.cover_url = Some("https://coverartarchive.org/release/r1/front-250".into());
        for (px, size) in [
            (Some(1200), hrx_core::model::CoverSize::Px1200),
            (None, hrx_core::model::CoverSize::Original),
        ] {
            let ctx = egui::Context::default();
            let asked = crate::artwork::listen(&ctx);
            preview.cover_px = px;
            crate::ui_test::frame(&ctx, vec![], &mut |ui| cover(ui, &preview));
            assert_eq!(asked.try_recv().unwrap(), ("r1".into(), size));
        }
    }

    #[test]
    fn alternative_version_does_not_inherit_the_best_match_label() {
        assert_eq!(
            version_score(0, "first", Some("first"), 97, None),
            ("Best match", "97/100".into())
        );
        assert_eq!(
            version_score(0, "first", Some("bonus"), 97, None),
            ("Selected release", "Best in group 97/100".into())
        );
    }

    #[test]
    fn restored_release_without_a_new_score_is_the_saved_choice() {
        let saved = ("Selected release", "Saved choice".to_owned());
        assert_eq!(
            version_score(0, "first", Some("first"), 0, Some("first")),
            saved
        );
        assert_eq!(
            version_score(0, "first", Some("bonus"), 0, Some("bonus")),
            saved
        );
        // A fresh lookup's own scores are kept, and an unsaved zero stays a score.
        assert_eq!(
            version_score(0, "first", Some("first"), 97, Some("first")),
            ("Best match", "97/100".into())
        );
        assert_eq!(
            version_score(0, "first", Some("first"), 0, None),
            ("Best match", "0/100".into())
        );
    }

    #[test]
    fn rematching_invalidates_a_pending_write() {
        let b = hrx_ffi::api::fake_backend();
        let mut job = b.job(2).unwrap();
        let reviewed = Reviewed {
            job: job.clone(),
            preview: b.tag_preview(2).unwrap(),
            settings: b.settings(),
            tracklist: None,
        };
        assert!(reviewed.current(b.as_ref()));
        job.state = JobState::LookingUp;
        assert!(searching(&job));
        b.match_to_track(2, 5, Some("A1".into())).unwrap();
        assert!(!reviewed.current(b.as_ref()));
    }

    #[test]
    fn match_menu_survives_choosing_correcting_and_clearing_a_track() {
        let backend = hrx_ffi::api::fake_backend();
        let id = 2; // The sample vinyl recording has an unmatched sixth track.
        let mut view = JobView {
            track: 5,
            ..Default::default()
        };
        let ctx = egui::Context::default();
        assert!(backend.tag_preview(id).unwrap().tracks[5].unmatched);
        for choice in [Some("A1"), Some("A6"), None] {
            let preview = backend
                .match_to_track(id, 5, choice.map(str::to_owned))
                .unwrap();
            let track = &preview.tracks[5];
            assert_eq!(track.unmatched, choice.is_none());
            if let Some(number) = choice {
                assert_eq!(track.number, number);
            }
            let job = backend.job(id).unwrap();
            let mut frame = ctx.run_ui(Default::default(), |ui| {
                view.tags(ui, backend.as_ref(), None, &job).unwrap();
            });
            frame.textures_delta.clear();
            assert!(frame.shapes.iter().any(|shape| matches!(
                &shape.shape, egui::Shape::Text(text) if text.galley.text().contains("Match to Track")
            )));
        }
    }

    #[test]
    fn back_from_review_preserves_later_cut_even_after_preview_error_and_retry() {
        let backend = hrx_ffi::api::fake_backend();
        let job = backend.job(2).unwrap();
        assert!(backend.tag_preview(2).unwrap().split_points_to_check > 0);
        let points = backend.split(2).unwrap().points;
        let last = points.last().unwrap();
        assert!(points[..points.len() - 1].iter().any(|p| p.check));
        let mut view = JobView::default();
        view.select_segment(points.len(), &points);
        view.cursor = Some(last.at_ms + 100);
        for failed in [true, false] {
            view.step = Some(Step::Tags);
            let mut active = job.clone();
            if failed {
                active.id = u64::MAX; // Force tag_preview to fail.
            }
            let ctx = egui::Context::default();
            crate::theme::configure(&ctx);
            let mut frame = |events| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        events,
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(900., 600.),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        let result = view.tags(ui, backend.as_ref(), None, &active);
                        assert_eq!(result.is_err(), failed);
                    },
                );
                output.textures_delta.clear();
                output
            };
            let output = frame(vec![]);
            let button = |label: &str| {
                output.shapes.iter().find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == label => {
                        Some(t.visual_bounding_rect().center())
                    }
                    _ => None,
                })
            };
            assert_eq!(button("Split and Write Tags").is_some(), !failed);
            let pos = button("‹ Back to cuts").expect("Back to cuts should always be available");
            for pressed in [true, false] {
                let _ = frame(vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ]);
            }
            assert_eq!(view.step, Some(Step::Split));
            assert_eq!(view.selected, Some(last.id));
            assert_eq!(view.segment, Some(points.len()));
            assert_eq!(view.cursor, Some(last.at_ms + 100));
        }
    }

    /// Split’s track table shows whole rows at every height from the compact window’s (385 points) up, and a selected
    /// track is always fully in view (RC8 found A3's row cut at the compact window's list edge, and the last visible
    /// row cut mid-line at full size).
    #[test]
    fn split_shows_whole_rows_and_the_selected_one_in_full() {
        let backend = hrx_ffi::api::fake_backend();
        let points = backend.split(2).unwrap().points;
        let segments = backend.split(2).unwrap().segments.len();
        assert!(segments > 4, "enough tracks to scroll");
        let ctx = egui::Context::default();
        crate::theme::configure(&ctx);
        let accent = ctx.global_style().visuals.hyperlink_color;
        for height in (385..=600).step_by(7) {
            for row in 0..segments {
                let mut view = JobView {
                    step: Some(Step::Split),
                    ..Default::default()
                };
                view.select_segment(row, &points);
                let mut output = None;
                for _ in 0..3 {
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(1040., 660.),
                        )),
                        ..Default::default()
                    };
                    let mut out = ctx.run_ui(input, |ui| {
                        ui.set_max_size(vec2(680., height as f32));
                        view.show(ui, backend.as_ref(), None, 2).unwrap();
                    });
                    out.textures_delta.clear();
                    output = Some(out);
                }
                let output = output.unwrap();
                // The selected row's accent bar is drawn clipped to the row and the table: it shows in full.
                let bar = output
                    .shapes
                    .iter()
                    .find(|s| {
                        matches!(&s.shape, egui::Shape::LineSegment { points, stroke }
                            if stroke.width == 3. && stroke.color == accent
                                && (points[1].y - points[0].y - SEGMENT_ROW).abs() < 0.5)
                    })
                    .unwrap_or_else(|| panic!("row {row} at {height}: no selection bar"));
                // The heading stays in view just above the rows, however far they scroll.
                let heading = output
                    .shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        egui::Shape::Text(text) if text.galley.job.text == "Title" => {
                            Some((text.pos.y, s.clip_rect))
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("row {row} at {height}: no Title heading"));
                assert!(
                    heading.0 >= heading.1.top() && heading.0 < bar.clip_rect.top(),
                    "row {row} at {height}: the heading at {:.1} (shown from {:.1}), the row at {:.1}",
                    heading.0,
                    heading.1.top(),
                    bar.clip_rect.top()
                );
                let shown = bar.clip_rect.height();
                assert!(
                    (shown - SEGMENT_ROW).abs() < 0.5,
                    "row {row} at {height}: the selected row shows {shown:.1} of {SEGMENT_ROW} points"
                );
                // Every row line of the same table is a whole row or out of view, never cut.
                for s in &output.shapes {
                    let clip = s.clip_rect;
                    if matches!(&s.shape, egui::Shape::LineSegment { .. })
                        && (clip.width() - bar.clip_rect.width()).abs() < 0.5
                        && (clip.left() - bar.clip_rect.left()).abs() < 0.5
                        && clip.height() > 0.5
                    {
                        assert!(
                            (clip.height() - SEGMENT_ROW).abs() < 0.5,
                            "row {row} at {height}: a row cut to {:.1} points: {:?} {:?} bar {:?}",
                            clip.height(),
                            clip,
                            s.shape,
                            bar.clip_rect
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn next_from_cuts_goes_on_to_review_tags() {
        let backend = hrx_ffi::api::fake_backend();
        let mut view = JobView {
            step: Some(Step::Split),
            ..Default::default()
        };
        let ctx = egui::Context::default();
        crate::theme::configure(&ctx);
        assert!(crate::ui_test::click(&ctx, "Next: review tags", |ui| {
            view.show(ui, backend.as_ref(), None, 2).unwrap();
        }));
        assert_eq!(view.step, Some(Step::Tags));
    }

    #[test]
    fn switching_views_keeps_job_and_compact_actions_visible() {
        let backend = hrx_ffi::api::fake_backend();
        let before = backend.job(2).unwrap();
        let mut view = JobView::default();
        let ctx = egui::Context::default();
        crate::theme::configure(&ctx);
        for (step, button) in [
            (Step::Release, "Next: check cuts"),
            (Step::Split, "Next: review tags"),
            (Step::Tags, "Split and Write Tags"),
            (Step::Release, "Next: check cuts"),
        ] {
            view.step = Some(step);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    vec2(760., 520.),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                // The job view's room in the smallest window (760 by 520), as the compact pictures measure it.
                ui.set_max_size(vec2(728., 420.));
                assert!(view.show(ui, backend.as_ref(), None, 2).unwrap().is_none());
            });
            output.textures_delta.clear();
            assert_eq!(before, backend.job(2).unwrap());
            let mut found = false;
            for shape in &output.shapes {
                if let egui::Shape::Text(text) = &shape.shape {
                    if step == Step::Release
                        && matches!(text.galley.text(), "Track" | "Second Hand News" | "Dreams")
                    {
                        assert!(
                            text.visual_bounding_rect().left() < 70.,
                            "{}",
                            text.galley.text()
                        );
                    }
                    if text.galley.text() == button {
                        let bounds = text.visual_bounding_rect();
                        assert!(
                            bounds.right() < 728. && bounds.bottom() < 420.,
                            "{button}: {bounds:?}"
                        );
                        found = true;
                    }
                }
            }
            assert!(found, "missing {button}");
        }
    }

    /// Coming back to a job shows the row it showed: another job's table must not move its scroll (the Reviewer
    /// found both tables sharing one).
    #[test]
    fn each_job_keeps_its_split_table_scroll() {
        let backend = hrx_ffi::api::fake_backend();
        let ctx = egui::Context::default();
        crate::theme::configure(&ctx);
        let last = backend.split(2).unwrap();
        let title = last.segments.last().unwrap().title.clone();
        let mut rumours = JobView {
            step: Some(Step::Split),
            selected: last.points.last().map(|p| p.id),
            ..Default::default()
        };
        let mut other = JobView {
            step: Some(Step::Split),
            ..Default::default()
        };
        let shows = |view: &mut JobView, id: u64| {
            let mut output = None;
            for _ in 0..2 {
                let mut o = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(760., 640.),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        ui.set_max_size(vec2(728., 480.));
                        view.show(ui, backend.as_ref(), None, id).unwrap();
                    },
                );
                o.textures_delta.clear();
                output = Some(o);
            }
            output.unwrap().shapes.iter().any(|s| match &s.shape {
                egui::Shape::Text(t) => {
                    // Rows scrolled away are still drawn, clipped out of sight.
                    t.galley.text() == title
                        && s.clip_rect.contains(t.visual_bounding_rect().center())
                }
                _ => false,
            })
        };
        let mut first = JobView {
            step: Some(Step::Split),
            selected: last.points.first().map(|p| p.id),
            ..Default::default()
        };
        assert!(
            !shows(&mut first, 2),
            "at the top, the last row is out of view"
        );
        assert!(shows(&mut rumours, 2), "the last row scrolls into view");
        shows(&mut other, 1);
        assert!(
            shows(&mut rumours, 2),
            "back on the job, its last row still shows"
        );
    }

    /// Check cuts' step strip and its buttons never overlap, however narrow the window (Linux's Inter ran
    /// "3   Review & save" under Detect Silence… at 760 wide).
    #[test]
    fn step_strip_and_its_buttons_never_overlap() {
        let backend = hrx_ffi::api::fake_backend();
        let mut view = JobView::default();
        let ctx = egui::Context::default();
        crate::theme::configure(&ctx);
        for width in [900., 680., 600., 520.] {
            view.step = Some(Step::Split);
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        vec2(width + 80., 640.),
                    )),
                    ..Default::default()
                },
                |ui| {
                    ui.set_max_size(vec2(width, 560.));
                    view.show(ui, backend.as_ref(), None, 2).unwrap();
                },
            );
            output.textures_delta.clear();
            let rect = |label: &str| {
                output.shapes.iter().find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == label => {
                        Some(t.visual_bounding_rect())
                    }
                    _ => None,
                })
            };
            let steps = rect("3   Review & save").expect("the strip is drawn");
            for button in ["Edit Tags…", "Manual timing…", "Detect Silence…"] {
                let at = rect(button).unwrap_or_else(|| panic!("{button} at {width}"));
                assert!(
                    at.right() <= width + 0.5 && !at.expand(3.).intersects(steps),
                    "at {width}: {button} {at:?}, the strip ends {steps:?}"
                );
            }
        }
    }

    #[test]
    fn both_tracks_can_be_selected_around_one_split_point() {
        let points = [SplitPoint {
            id: 7,
            at_ms: 20_000,
            check: false,
            starts_side: false,
            gap_from_ms: None,
        }];
        let mut job = JobView::default();
        for row in [0, 1, 0] {
            job.select_segment(row, &points);
            assert_eq!(job.selected, Some(7));
            assert_eq!(job.selected_segment(0, points.len()), row);
        }
    }
}
