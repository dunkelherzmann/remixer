use super::*;
// Use the same proportional widths for heading and body, including narrow windows.
fn cell(ui: &mut Ui, width: f32, contents: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, 32.),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.set_width(width);
            contents(ui);
        },
    );
}
fn column_width(ui: &Ui, n: usize) -> f32 {
    ui.available_width() - ui.spacing().item_spacing.x * (n - 1) as f32
}
fn headings(ui: &mut Ui, cols: &[(&str, f32)]) {
    let width = column_width(ui, cols.len());
    let rect = egui::Rect::from_min_size(
        ui.next_widget_position(),
        egui::vec2(ui.available_width(), 32.),
    );
    ui.painter()
        .rect_filled(rect, 3., ui.visuals().faint_bg_color);
    let top = rect.top();
    ui.horizontal(|ui| {
        for &(name, part) in cols {
            cell(ui, width * part, |ui| {
                ui.add_space(6.);
                ui.label(
                    egui::RichText::new(name)
                        .family(emphasis())
                        .variation("wght", 680.)
                        .strong(),
                );
            });
        }
    });
    // Start the first row as far below the band as later rows sit below their separator line.
    let used = ui.next_widget_position().y - top;
    ui.add_space((rect.height() + 3. + ui.spacing().item_spacing.y - used).max(0.));
}
fn right(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add);
}
fn import_record(ui: &mut Ui, diameter: f32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(diameter * 3., diameter), egui::Sense::hover());
    let p = ui.painter();
    let center = r.center();
    let blue = ui.visuals().selection.stroke.color;
    let paper = ui.visuals().panel_fill;
    let scale = diameter / 102.;
    for i in 1..=19 {
        let i = i as f32;
        let h = (21. - i) * (0.35 + (i * 19.1).sin().abs()) * 0.65 * scale;
        for side in [-1., 1.] {
            let mid = center + egui::vec2(side * (54. + i * 5.) * scale, 0.);
            let dy = egui::vec2(0., h);
            p.line_segment(
                [mid - dy, mid + dy],
                egui::Stroke::new(2.7 * scale, blue.gamma_multiply(1. - i / 24.)),
            );
        }
    }
    p.circle_filled(center, diameter / 2., blue);
    for groove in 0..6 {
        p.circle_stroke(
            center,
            (47. - groove as f32 * 4.) * scale,
            egui::Stroke::new(1.5 * scale, paper.gamma_multiply(0.38)),
        );
    }
    p.circle_filled(center, 21. * scale, paper);
    p.circle_filled(center, 5. * scale, blue);
}

fn import_icon(ui: &mut Ui, way: AddWay) {
    let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(42.), egui::Sense::hover());
    let p = ui.painter();
    let accent = ui.visuals().selection;
    p.rect_filled(r, 10., accent.bg_fill);
    let at = |x, y| r.center() + egui::vec2(x, y);
    let stroke = egui::Stroke::new(1.7, accent.stroke.color);
    match way {
        AddWay::SplitLongFile => {
            for (i, h) in [3., 7., 4., 10., 5., 7., 2.].into_iter().enumerate() {
                let x = i as f32 * 3. - 9.;
                p.line_segment([at(x, -h), at(x, h)], stroke);
            }
        }
        AddWay::TagTracks => {
            p.add(egui::Shape::closed_line(
                vec![
                    at(-10., -10.),
                    at(-1., -10.),
                    at(10., 1.),
                    at(1., 10.),
                    at(-10., -1.),
                ],
                stroke,
            ));
            p.circle_filled(at(-5., -5.), 1.8, accent.stroke.color);
        }
        AddWay::Batch => {
            p.add(egui::Shape::closed_line(
                vec![
                    at(-10., -8.),
                    at(-3., -8.),
                    at(0., -5.),
                    at(10., -5.),
                    at(10., 8.),
                    at(-10., 8.),
                ],
                stroke,
            ));
            p.line_segment([at(-10., -2.), at(10., -2.)], stroke);
        }
    }
}

fn icon(ui: &Ui, r: &egui::Response, pin: bool) {
    let label = if pin { "Keep on Top" } else { "Main menu" };
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, r.enabled(), label));
    let center = r.rect.center();
    let stroke = egui::Stroke::new(1.7, ui.visuals().text_color());
    let line = |x1: f32, y1: f32, x2: f32, y2: f32| {
        ui.painter().line_segment(
            [center + egui::vec2(x1, y1), center + egui::vec2(x2, y2)],
            stroke,
        );
    };
    if pin {
        line(-6., -7., 6., -7.);
        line(-7., 3., 7., 3.);
        for d in [-1., 1.] {
            line(4. * d, -7., 4. * d, 0.);
            line(4. * d, 0., 7. * d, 3.);
        }
        line(0., 3., 0., 9.);
    } else {
        for y in [-5., 0., 5.] {
            line(-8., y, 8., y);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.poll();
        let ctx = ui.ctx().clone();
        ctx.request_repaint_after(Duration::from_millis(300));
        if !self.closing
            && ctx.input(|i| {
                i.viewport().close_requested()
                    || (i.modifiers.command && i.key_pressed(egui::Key::Q))
            })
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if self.running.is_none() {
                self.pending = Some(Action::Quit)
            }
        }
        let main_frame =
            egui::Frame::central_panel(ui.style()).inner_margin(egui::Margin::symmetric(16, 10));
        if self.running.is_some() {
            // The window keeps its toolbar, sidebar and status bar, which take no clicks, and the
            // task's spinner takes the main area.
            let mut main = ui.max_rect();
            ui.scope(|ui| {
                // Kept opaque and at full contrast: only the spinner says the window is busy.
                ui.visuals_mut().disabled_alpha = 1.;
                ui.disable();
                self.navigation(ui);
                main = ui.available_rect_before_wrap();
            });
            ui.scope_builder(egui::UiBuilder::new().max_rect(main), |ui| {
                egui::CentralPanel::default()
                    .frame(main_frame)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(&self.message);
                        });
                        original::show(ui);
                    });
            });
            return;
        }
        self.navigation(ui);
        egui::CentralPanel::default()
            .frame(main_frame)
            .show(ui, |ui| {
                if self.running.is_some() {
                    return;
                }
                if !self.message.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Dismiss").clicked() {
                            self.message.clear()
                        }
                        ui.label(&self.message);
                    });
                }
                let response = egui::ScrollArea::vertical()
                    .id_salt(("content", self.page))
                    .show(ui, |ui| self.content(ui));
                match response.inner {
                    Ok(Some(a)) => self.act(a),
                    Err(e) => self.message = e.to_string(),
                    _ => {}
                }
            });
        self.confirm(ui);
    }
}
impl App {
    pub(super) fn header(&mut self, ui: &mut Ui, compact: bool) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            for (folder, label) in [(false, "+ Add Files"), (true, "Add Folder")] {
                ui.menu_button(label, |ui| {
                    for way in [AddWay::SplitLongFile, AddWay::TagTracks, AddWay::Batch] {
                        self.pick_sources(ui, way, true, Some(folder));
                    }
                })
                .response
                .on_hover_text(if folder {
                    "Choose how to process folders"
                } else {
                    "Choose how to process files"
                });
            }
            if compact {
                for (page, name) in [(Page::Import, "Import"), (Page::Queue, "Queue")] {
                    if ui
                        .selectable_label(page == self.page.destination(), name)
                        .clicked()
                    {
                        self.page = page;
                        self.message.clear();
                    }
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let menu = ui
                    .menu_button("    ", |ui| {
                        for (label, p) in [
                            ("Settings", Page::Settings),
                            ("Help", Page::Help),
                            ("About Herb’s Remixer", Page::About),
                        ] {
                            if ui.button(label).clicked() {
                                if matches!(self.page, Page::Import | Page::Queue | Page::Job(_)) {
                                    self.previous = self.page
                                }
                                self.page = p;

                                ui.close();
                            }
                        }
                        ui.separator();
                        if ui
                            .button(if cfg!(windows) {
                                "Exit"
                            } else if cfg!(target_os = "macos") {
                                "Quit Herb’s Remixer    ⌘Q"
                            } else {
                                "Quit    Ctrl+Q"
                            })
                            .clicked()
                        {
                            self.pending = Some(Action::Quit);
                            ui.close();
                        }
                    })
                    .response
                    .on_hover_text("Main menu");
                icon(ui, &menu, false);
                let pin = ui
                    .add(egui::Button::new("    ").selected(self.pinned))
                    .on_hover_text("Keep on Top");
                icon(ui, &pin, true);
                if pin.clicked() {
                    self.pinned = !self.pinned;
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::WindowLevel(if self.pinned {
                            egui::WindowLevel::AlwaysOnTop
                        } else {
                            egui::WindowLevel::Normal
                        }));
                }
            });
        });
    }
    fn content(&mut self, ui: &mut Ui) -> Result<Option<Action>, BackendError> {
        let b = self.backend.clone();
        let mut action = None;
        match self.page {
            Page::Job(id) => {
                self.job.backend = Some(b.clone());
                return self.job.show(ui, b.as_ref(), self.real.as_deref(), id);
            }
            Page::Import => self.import(ui)?,
            Page::Queue => {
                let q = b.queue();
                ui.horizontal(|ui| {
                    ui.heading("Queue");
                    right(ui, |ui| {
                        if ui
                            .button(if q.paused { "Resume All" } else { "Pause All" })
                            .on_hover_text("Pause or resume the whole queue")
                            .clicked()
                        {
                            if q.paused {
                                b.resume_all()
                            } else {
                                b.pause_all()
                            }
                        }
                    });
                });
                let cards: Vec<_> = q
                    .groups
                    .iter()
                    .flat_map(|g| &g.jobs)
                    .filter(|card| !matches!(card.state, JobState::Done { .. }))
                    .collect();
                action = self.selection.toolbar(ui, &cards);
                if cards.is_empty() {
                    self.empty(ui, "No jobs in the queue.");
                    return Ok(None);
                }
                let next = cards
                    .iter()
                    .find(|c| {
                        matches!(
                            c.state,
                            JobState::NeedsYourPick { .. }
                                | JobState::ReadyToWrite
                                | JobState::Failed { .. }
                        )
                    })
                    .or_else(|| cards.first());
                let mut next_title = "";
                let mut result = Ok(());
                headings(
                    ui,
                    &[
                        ("Job", 0.31),
                        ("Tracks", 0.11),
                        ("Status", 0.33),
                        ("", 0.25),
                    ],
                );
                egui::ScrollArea::vertical()
                    .id_salt("jobs")
                    .auto_shrink([false, false])
                    .max_height((ui.available_height() - 64.).max(128.))
                    .show(ui, |ui| {
                        for &card in &cards {
                            let count = b
                                .job(card.id)
                                .ok()
                                .map(|j| match j.kind {
                                    JobKind::SplitLongFile => j.split_points.len() + 1,
                                    JobKind::TagTracks => j.files.len(),
                                })
                                .filter(|n| *n > 0);
                            let (title, subtitle) =
                                queue_labels(&card.title, &card.subtitle, count);
                            if next.is_some_and(|job| job.id == card.id) {
                                next_title = title;
                            }
                            let w = column_width(ui, 4);
                            ui.horizontal(|ui| {
                                cell(ui, w * 0.31, |ui| {
                                    self.selection.row(ui, card, title);
                                    if !subtitle.is_empty() {
                                        ui.label(egui::RichText::new(subtitle).small().weak());
                                    }
                                });
                                cell(ui, w * 0.11, |ui| {
                                    ui.label(
                                        count.map(|n| n.to_string()).unwrap_or_else(|| "—".into()),
                                    );
                                });
                                cell(ui, w * 0.33, |ui| {
                                    let status = if card.paused {
                                        "Paused".into()
                                    } else {
                                        state(&card.state)
                                    };
                                    let tint = match card.state {
                                        _ if card.paused => ui.visuals().weak_text_color(),
                                        JobState::Failed { .. } => ui.visuals().warn_fg_color,
                                        JobState::NeedsYourPick { .. } | JobState::ReadyToWrite => {
                                            ui.visuals().hyperlink_color
                                        }
                                        _ => ui.visuals().text_color(),
                                    };
                                    ui.colored_label(tint, status);
                                    if let JobState::Fingerprinting { progress }
                                    | JobState::Writing { progress } = &card.state
                                    {
                                        ui.add(
                                            egui::ProgressBar::new(
                                                progress.done as f32 / progress.total.max(1) as f32,
                                            )
                                            .fill(theme::primary_color(ui.visuals().dark_mode))
                                            .desired_height(4.),
                                        );
                                    }
                                });
                                right(ui, |ui| {
                                    ui.menu_button("More", |ui| {
                                        if ui
                                            .button(if card.paused { "Resume" } else { "Pause" })
                                            .clicked()
                                        {
                                            result = if card.paused {
                                                b.resume_job(card.id)
                                            } else {
                                                b.pause_job(card.id)
                                            };
                                            ui.close();
                                        }
                                        if ui.button("Cancel Job…").clicked() {
                                            action = Some(Action::Cancel(card.id));
                                            ui.close();
                                        }
                                    })
                                    .response
                                    .on_hover_text("Job actions");
                                    if ui.button("Open").on_hover_text("Review this job").clicked()
                                    {
                                        action = Some(Action::Open(card.id));
                                    }
                                });
                            });
                            ui.separator();
                        }
                    });
                result?;
                ui.horizontal(|ui| {
                    ui.label(format!("{} waiting for review", navigation::reviews(&q)));
                    right(ui, |ui| {
                        if let Some(card) = next {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                            if primary(ui, &format!("Open {next_title}"))
                                .on_hover_text(next_title)
                                .clicked()
                            {
                                action = Some(Action::Open(card.id));
                            }
                        }
                    });
                });
            }
            Page::Settings => {
                if self.settings.show(ui, b.as_ref())? {
                    self.settings = Default::default();
                    self.page = self.previous
                }
            }
            Page::Help | Page::About => {
                if self.page == Page::About {
                    ui.add_space(28.);
                    ui.vertical_centered(|ui| {
                        artwork::logo(ui);
                        ui.heading("Herb’s Remixer");
                        ui.label(format!(
                            "Version {} · Testing build",
                            hrx_ffi::core_version()
                        ));
                        ui.add_space(6.);
                        ui.weak("Chromaprint · AcoustID · MusicBrainz · Cover Art Archive");
                        licences(ui);
                        ui.add_space(14.);
                        if ui.button("Close").clicked() {
                            self.page = self.previous
                        }
                    });
                    return Ok(None);
                } else {
                    ui.heading("How to use Remixer");
                    ui.add_space(4.);
                    for (title, body) in [
                        ("Import", "Choose Split One Long File for a recording. If you have a CUE sheet, select both together. For songs, choose Files or Folders under Tag Tracks. Batch splits recordings of 15 minutes or more and tags shorter songs."),
                        ("Queue", "Choose Next: analyze. One job opens directly. For a batch, choose a recording from the queue."),
                        ("Review", "Choose Find album. If the lengths match, split by album or keep your cuts. Choose how to split the recording, check the cuts, then review the names and output folder before saving. Without a match you can save a tracklist."),
                        ("After writing", "Completed jobs leave the queue automatically. You can’t undo a finished write. Keep a copy of your originals."),
                    ] {
                        ui.horizontal_top(|ui| {
                            ui.add_sized([92.,20.],egui::Label::new(egui::RichText::new(title).family(emphasis()).variation("wght",680.).color(ui.visuals().hyperlink_color)));
                            ui.vertical(|ui| {
                                ui.set_width(ui.available_width().min(660.));
                                ui.label(body);
                            });
                        });
                        ui.separator();
                    }
                }
                if ui.button("Close").clicked() {
                    self.page = self.previous
                }
            }
        }
        Ok(action)
    }
    fn empty(&mut self, ui: &mut Ui, text: &str) {
        ui.label(text);
        if ui.button("Import files").clicked() {
            self.page = Page::Import
        }
    }
    fn picker(&mut self, ui: &mut Ui, in_menu: bool) {
        let modes = [
            (
                AddWay::SplitLongFile,
                "Split One Long File",
                "Open a recording or its CUE sheet.",
            ),
            (
                AddWay::TagTracks,
                "Tag Tracks",
                "Keep songs from one or more albums intact.",
            ),
            (
                AddWay::Batch,
                "Batch",
                "Split files of 15 min or more. Tag shorter songs.",
            ),
        ];
        for (index, (way, title, detail)) in modes.into_iter().enumerate() {
            if in_menu {
                self.pick_sources(ui, way, true, None);
                continue;
            }
            if index != 0 {
                ui.separator();
            }
            let height = if ui.clip_rect().height() < 480. {
                58.
            } else {
                72.
            };
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), height),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_height(height);
                    import_icon(ui, way);
                    let width = (ui.available_width() - 194.).max(180.);
                    ui.allocate_ui_with_layout(
                        egui::vec2(width, 42.),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(width);
                            ui.spacing_mut().item_spacing.y = 3.;
                            ui.label(
                                egui::RichText::new(title)
                                    .family(emphasis())
                                    .variation("wght", 680.)
                                    .strong()
                                    .size(17.),
                            );
                            ui.label(
                                egui::RichText::new(detail)
                                    .small()
                                    .color(ui.visuals().weak_text_color()),
                            );
                        },
                    );
                    self.pick_sources(ui, way, false, None);
                },
            );
        }
    }

    fn pick_sources(&mut self, ui: &mut Ui, way: AddWay, in_menu: bool, folders: Option<bool>) {
        for folder in [false, true] {
            if folders.is_some_and(|f| f != folder) {
                continue;
            }
            let (label, help) = match (way, folder) {
                (AddWay::SplitLongFile, true) => continue,
                (AddWay::SplitLongFile, false) => (
                    "Split One Long File…",
                    "Choose a recording or its CUE sheet",
                ),
                (AddWay::TagTracks, false) => {
                    ("Tag Tracks…", "Choose songs from one or several albums")
                }
                (AddWay::TagTracks, true) => (
                    "Tag Folder…",
                    "Keep every song in the folders and subfolders intact, including long songs",
                ),
                (AddWay::Batch, false) => (
                    "Batch Files…",
                    "Sort selected recordings and songs by length",
                ),
                (AddWay::Batch, true) => (
                    "Batch Folders…",
                    "Scan folders and subfolders for recordings and songs",
                ),
            };
            let response = if in_menu {
                ui.button(label)
            } else {
                let (name, width) = if way == AddWay::SplitLongFile {
                    ("Choose file…", 184.)
                } else if folder {
                    ("Folders…", 92.)
                } else {
                    ("Files…", 82.)
                };
                let response = ui.add_sized([width, 34.], egui::Button::new(name));
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, response.enabled(), label)
                });
                if response.has_focus() {
                    ui.painter().rect_stroke(
                        response.rect.expand(2.),
                        7.,
                        egui::Stroke::new(2., ui.visuals().selection.stroke.color),
                        egui::StrokeKind::Outside,
                    );
                }
                response
            };
            if response.on_hover_text(help).clicked() {
                if in_menu {
                    ui.close();
                }
                let picker = rfd::FileDialog::new().set_title(label);
                let paths = if folder {
                    picker.pick_folders()
                } else {
                    picker.pick_files()
                };
                if let Some(paths) = paths {
                    self.add_files(paths, way)
                }
                return;
            }
        }
    }

    fn search_option(&self, ui: &mut Ui) {
        if client_key().trim().is_empty() {
            let mut enabled = self.real.as_ref().is_some_and(|b| b.musicbrainz_enabled());
            if ui.checkbox(&mut enabled, "Search MusicBrainz this session using artist, album and track lengths")
                .on_hover_text("Allow release searches and cover downloads before starting jobs. Audio stays on this computer. Fingerprinting requires an AcoustID application key.")
                .changed() {
                if let Some(b) = &self.real {
                    b.set_musicbrainz_enabled(enabled);
                }
            }
        }
    }

    fn import_start(&mut self, ui: &mut Ui) {
        let height = ui.available_height();
        let compact = height < 480.;
        let diameter = if compact { 52. } else { 92. };
        let content = diameter + if compact { 326. } else { 368. };
        ui.add_space(((height - content) * 0.45).max(0.));
        ui.vertical_centered(|ui| {
            ui.set_width(ui.available_width().min(660.));
            import_record(ui, diameter);
            ui.heading(egui::RichText::new("Import audio").size(if compact { 22. } else { 25. }));
            if !compact { ui.add_space(6.); }
            egui::Frame::new()
                .fill(ui.visuals().window_fill())
                .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                .corner_radius(10.)
                .inner_margin(egui::Margin::symmetric(16, 5))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(10., 2.);
                    self.picker(ui, false);
                });
            self.search_option(ui);
            ui.label(egui::RichText::new("Files already in Music get new copies. You can decide later whether to keep the originals.")
                .small().color(ui.visuals().weak_text_color()));
        });
    }

    fn import(&mut self, ui: &mut Ui) -> Result<(), BackendError> {
        let items = self.backend.added();
        let ids: std::collections::BTreeSet<_> = items
            .iter()
            .flat_map(|i| i.files.iter().map(|f| f.id))
            .collect();
        self.excluded.retain(|id| ids.contains(id));
        if items.is_empty() {
            self.import_start(ui);
            return Ok(());
        }
        ui.horizontal(|ui| {
            ui.heading("Files to process");
            if ids.len() > 1 {
                if ui.button("Select all").clicked() {
                    self.excluded.clear();
                }
                if ui.button("Deselect all").clicked() {
                    self.excluded.clone_from(&ids);
                }
            }
            right(ui, |ui| {
                ui.menu_button("+ Add", |ui| self.picker(ui, true))
                    .response
                    .on_hover_text("Add recordings or folders");
            });
        });
        self.search_option(ui);
        let count = items.len();
        let duration: u64 = items.iter().map(|i| i.length_ms).sum();
        // Checked songs can be kept together as one album and tagged by hand; a long file is started on its own.
        let together = together(&items, &self.excluded);
        headings(
            ui,
            &[
                ("File", 0.37),
                ("Type", 0.16),
                ("Artist", 0.20),
                ("Length", 0.12),
                ("", 0.15),
            ],
        );
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .id_salt("recordings")
            .max_height(
                (ui.available_height() - 64. - if together.is_some() { 52. } else { 0. }).max(128.),
            )
            .show(ui, |ui| -> Result<(), BackendError> {
                for item in items {
                    use hrx_core::model::AddedWhat;
                    let width = column_width(ui, 5);
                    let remove = ui
                        .horizontal(|ui| {
                            cell(ui, width * 0.37, |ui| {
                                let mut checked =
                                    item.files.iter().all(|f| !self.excluded.contains(&f.id));
                                let partial = !checked
                                    && item.files.iter().any(|f| !self.excluded.contains(&f.id));
                                if ui
                                    .add(
                                        egui::Checkbox::new(&mut checked, &item.label)
                                            .indeterminate(partial),
                                    )
                                    .changed()
                                {
                                    for file in &item.files {
                                        if checked {
                                            self.excluded.remove(&file.id);
                                        } else {
                                            self.excluded.insert(file.id);
                                        }
                                    }
                                }
                            });
                            cell(ui, width * 0.16, |ui| {
                                ui.label(match item.what {
                                    AddedWhat::LongFile => "Long file".to_owned(),
                                    AddedWhat::Sides { count } => format!("{count} sides"),
                                    AddedWhat::Tracks { count: 1 } => "Track".to_owned(),
                                    AddedWhat::Tracks { count } => format!("{count} tracks"),
                                    AddedWhat::Batch {
                                        tracks, long_files, ..
                                    } => batch_label(tracks, long_files),
                                });
                            });
                            cell(ui, width * 0.20, |ui| {
                                ui.label(
                                    item.hints
                                        .artist
                                        .as_ref()
                                        .map(|a| a.text.as_str())
                                        .unwrap_or("—"),
                                );
                            });
                            cell(ui, width * 0.12, |ui| {
                                ui.label(time(item.length_ms));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.button("Remove")
                                    .on_hover_text("Remove from this list only")
                                    .clicked()
                            })
                            .inner
                        })
                        .inner;
                    if remove {
                        self.backend.remove_added(item.id)?;
                    }
                    ui.separator();
                    if item.files.len() > 1 {
                        egui::CollapsingHeader::new(format!(
                            "{} files in {}",
                            item.files.len(),
                            item.label
                        ))
                        .id_salt(item.id)
                        .default_open(
                            item.files.iter().any(|f| self.excluded.contains(&f.id))
                                && item.files.iter().any(|f| !self.excluded.contains(&f.id)),
                        )
                        .show(ui, |ui| {
                            for f in item.files {
                                let mut selected = !self.excluded.contains(&f.id);
                                if ui
                                    .checkbox(
                                        &mut selected,
                                        format!("{}    {}", f.name, time(f.length_ms)),
                                    )
                                    .changed()
                                {
                                    if selected {
                                        self.excluded.remove(&f.id);
                                    } else {
                                        self.excluded.insert(f.id);
                                    }
                                }
                            }
                        });
                    }
                }
                Ok(())
            })
            .inner?;
        if let Some(files) = together {
            egui::Frame::new()
                .fill(ui.visuals().extreme_bg_color)
                .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                .corner_radius(8.)
                .inner_margin(egui::Margin::symmetric(14, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "{}, kept together as one album:",
                                together_label(files.len())
                            ))
                            .strong(),
                        );
                        if ui
                            .add(egui::Button::new("Edit Tags…").min_size(egui::vec2(104., 28.)))
                            .on_hover_text("Keep the checked songs together as one album and tag them yourself")
                            .clicked()
                        {
                            self.run("Starting Edit Tags…", move |b| {
                                let id = b.start_together(files).map_err(err)?;
                                Ok((Page::Job(id), String::new()))
                            });
                        } else if ui
                            .button("Clear Selection")
                            .on_hover_text("Uncheck them; Start then groups every file automatically")
                            .clicked()
                        {
                            self.excluded.extend(files.iter().copied());
                        }
                    });
                });
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(format!(
                "{count} {}   ·   {} total   ·   {}",
                if count == 1 { "item" } else { "items" },
                time(duration),
                match ids.len() - self.excluded.len() {
                    0 => "none checked, all analyzed".to_owned(),
                    n => format!("{n} selected"),
                }
            ));
            right(ui, |ui| {
                if ui
                    .add_enabled_ui(!ids.is_empty(), |ui| primary(ui, "Next: analyze"))
                    .inner
                    .on_hover_text(if ids.len() > self.excluded.len() {
                        "Analyze selected files before reviewing and writing"
                    } else {
                        "Nothing is checked: analyze every file, grouped automatically"
                    })
                    .clicked()
                {
                    let mut selected: Vec<u64> = ids.difference(&self.excluded).copied().collect();
                    if selected.is_empty() {
                        selected = ids.iter().copied().collect();
                    }
                    self.run("Starting jobs…", move |b| {
                        let jobs = b.start_selected(selected).map_err(err)?;
                        if let [id] = jobs.as_slice() {
                            return Ok((Page::Job(*id), String::new()));
                        }
                        Ok((
                            Page::Queue,
                            format!("{} jobs added. Choose one to review.", jobs.len()),
                        ))
                    });
                }
                if ui
                    .button("Clear All")
                    .on_hover_text("Clear this list and keep the original files")
                    .clicked()
                {
                    self.backend.clear_added()
                }
            });
        });
        Ok(())
    }
    fn add_files(&mut self, paths: Vec<PathBuf>, way: AddWay) {
        self.run("Reading recordings…", move |b| {
            let paths = paths
                .into_iter()
                .map(|p| {
                    p.into_os_string()
                        .into_string()
                        .map_err(|_| "Unsupported file name")
                })
                .collect::<Result<Vec<_>, _>>()?;
            let result = b.add(paths, way).map_err(err);
            let warnings = b.take_import_warnings();
            let message = warnings.first().map_or_else(String::new, |first| {
                format!(
                    "Skipped {}. {}",
                    warnings.len(),
                    first.chars().take(180).collect::<String>()
                )
            });
            result.map_err(|reason| format!("{reason} {message}"))?;
            Ok((Page::Import, message))
        });
    }
}
/// The checked files Edit Tags… keeps together as one album, when every checked item holds songs.
fn together(
    items: &[hrx_core::model::AddedItem],
    excluded: &std::collections::BTreeSet<u64>,
) -> Option<Vec<u64>> {
    use hrx_core::model::AddedWhat;
    let mut files = Vec::new();
    for item in items {
        let checked: Vec<u64> = item
            .files
            .iter()
            .map(|f| f.id)
            .filter(|id| !excluded.contains(id))
            .collect();
        if checked.is_empty() {
            continue;
        }
        match item.what {
            AddedWhat::Tracks { .. } | AddedWhat::Batch { long_files: 0, .. } => {
                files.extend(checked)
            }
            _ => return None,
        }
    }
    (!files.is_empty()).then_some(files)
}

fn together_label(n: usize) -> String {
    if n == 1 {
        "1 checked song".into()
    } else {
        format!("{n} checked songs")
    }
}

/// What a batch import holds, in the Import table.
pub(super) fn batch_label(tracks: u32, long_files: u32) -> String {
    format!("{}, {long_files} long", quantity(tracks, "song", "songs"))
}

pub(super) fn queue_labels<'a>(
    title: &'a str,
    subtitle: &'a str,
    count: Option<usize>,
) -> (&'a str, &'a str) {
    let (Some(n), Some((detail, suffix))) = (count, subtitle.rsplit_once(" · ")) else {
        return (title, subtitle);
    };
    if n == 1 && title == "1 track" && suffix.contains(':') {
        return (detail, suffix);
    }
    let unit = if n == 1 { "track" } else { "tracks" };
    if suffix == format!("{n} {unit}") {
        (title, detail)
    } else {
        (title, subtitle)
    }
}

pub(super) fn state(s: &JobState) -> String {
    match s {
        JobState::Waiting => "Waiting".into(),
        JobState::Fingerprinting { progress } => {
            format!("Identifying {} of {}", progress.done, progress.total)
        }
        JobState::LookingUp => "Looking up releases…".into(),
        JobState::NeedsYourPick { .. } => "Needs review".into(),
        JobState::ReadyToWrite => "Ready to write".into(),
        JobState::Writing { progress } => {
            format!("Writing {} of {}", progress.done, progress.total)
        }
        JobState::Done { folder } => format!("Finished in {folder}"),
        JobState::Failed {
            cause, next_step, ..
        } => format!("{cause}. {next_step}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_songs_are_kept_together_but_never_a_long_file() {
        use hrx_core::model::AddedWhat;
        let items = hrx_ffi::api::fake_backend().added();
        let ids = |keep: &dyn Fn(&AddedWhat) -> bool| -> std::collections::BTreeSet<u64> {
            items
                .iter()
                .filter(|i| !keep(&i.what))
                .flat_map(|i| i.files.iter().map(|f| f.id))
                .collect()
        };
        let songs = |w: &AddedWhat| matches!(w, AddedWhat::Tracks { .. });
        let excluded = ids(&songs);
        let kept = together(&items, &excluded).expect("the sample has songs");
        assert!(!kept.is_empty() && kept.iter().all(|id| !excluded.contains(id)));
        assert_eq!(together_label(1), "1 checked song");
        assert_eq!(together_label(12), "12 checked songs");
        // A checked long file means no bar: it is started on its own.
        assert_eq!(together(&items, &ids(&|_| true)), None, "nothing checked");
        if items
            .iter()
            .any(|i| matches!(i.what, AddedWhat::LongFile | AddedWhat::Sides { .. }))
        {
            assert_eq!(together(&items, &Default::default()), None);
        }
    }

    #[test]
    fn the_first_row_starts_below_the_heading_band() {
        let ctx = egui::Context::default();
        crate::theme::configure(&ctx);
        let mut band = 0.;
        let row = |ui: &mut Ui, label: &str| {
            ui.horizontal(|ui| {
                cell(ui, 200., |ui| {
                    ui.checkbox(&mut true, label);
                })
            });
        };
        let output = crate::ui_test::frame(&ctx, vec![], &mut |ui| {
            band = ui.next_widget_position().y + 32.;
            headings(ui, &[("File", 0.5), ("Type", 0.5)]);
            row(ui, "First");
            ui.separator();
            row(ui, "Second");
        });
        let top = |label: &str| {
            output.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == label => {
                    Some(t.visual_bounding_rect().top())
                }
                _ => None,
            })
        };
        let line = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::LineSegment { points, .. } if points[0].y == points[1].y => {
                    Some(points[0].y)
                }
                _ => None,
            })
            .expect("separator drawn");
        let (first, second) = (top("First").unwrap() - band, top("Second").unwrap() - line);
        assert!(
            first >= second - 1.,
            "first row {first} below the band, later rows {second} below their line"
        );
    }

    #[test]
    fn queue_labels_keep_artist_year_and_file_without_repeating_the_track_count() {
        assert_eq!(
            queue_labels("Blue", "Joni Mitchell · 10 tracks", Some(10)),
            ("Blue", "Joni Mitchell")
        );
        assert_eq!(
            queue_labels("Blue", "Joni Mitchell · 1971", Some(10)),
            ("Blue", "Joni Mitchell · 1971")
        );
        assert_eq!(
            queue_labels("1 track", "track07.mp3 · 3:58", Some(1)),
            ("track07.mp3", "3:58")
        );
        assert_eq!(
            queue_labels("1 track", "Artist", Some(1)),
            ("1 track", "Artist")
        );
    }
}

/// Whether About's licences box is open (the pictures tour opens it).
pub(crate) fn licence_id() -> egui::Id {
    egui::Id::unique("about-licences")
}

/// Every licence that ships inside the app, one line per row: Herb's Remixer's own, the Inter font's where the app
/// carries it (not on the Mac, which uses its system font), then each Rust crate's (scripts/third-party-notices.sh).
fn licence_lines() -> &'static [&'static str] {
    static LINES: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    LINES.get_or_init(|| {
        let mut lines: Vec<&'static str> = vec!["Herb’s Remixer", ""];
        lines.extend(include_str!("../../LICENSE").lines());
        #[cfg(not(target_os = "macos"))]
        {
            lines.extend(["", "Inter font", ""]);
            lines.extend(include_str!("../assets/Inter-LICENSE.txt").lines());
        }
        lines.push("");
        // The Cargo.lock stamp is for third_party_notices_match_the_lockfile, not for people.
        lines.extend(
            THIRD_PARTY_NOTICES
                .lines()
                .filter(|l| !l.starts_with("Cargo.lock ")),
        );
        lines
    })
}

/// Whether a licence line is a rule: one mark ('=', '-') repeated, which the box cuts to its width.
fn is_rule(line: &str) -> bool {
    let text = line.trim();
    let mut marks = text.chars();
    marks
        .next()
        .is_some_and(|m| m.is_ascii_punctuation() && text.len() > 2 && marks.all(|c| c == m))
}

/// The licence text as paragraphs: the source wraps its text at about 80 columns, and a box narrower than that would
/// break each source line into a full row and a stub, so a line joins the one before it when that one ran long (60
/// characters or more) at the same indent. Titles, rules, blank lines, list items ("(c) ", "2. ", "- ", and
/// "* " as in MPL's frame) and the "Used by:" lines stay on their own.
fn licence_paragraphs() -> Vec<String> {
    let indent = |l: &str| l.len() - l.trim_start().len();
    let item = |text: &str| {
        let (mark, rest) = text.split_once(' ').unwrap_or((text, ""));
        let mark = mark.trim_start_matches('(');
        !rest.is_empty()
            && (["-", "*", "•", "+"].contains(&mark)
                || (mark.len() <= 4
                    && mark.ends_with(['.', ')'])
                    && mark[..mark.len() - 1]
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric())))
    };
    let mut paragraphs: Vec<String> = Vec::new();
    let mut last = "";
    for &line in licence_lines() {
        let text = line.trim_start();
        let joins = last.len() >= 60
            && !line.trim().is_empty()
            && indent(last) == indent(line)
            && !is_rule(last)
            && !is_rule(line)
            && !item(text)
            && !text.starts_with("Used by:");
        match paragraphs.last_mut() {
            Some(paragraph) if joins => {
                paragraph.push(' ');
                paragraph.push_str(text.trim_end());
            }
            _ => paragraphs.push(line.trim_end().to_owned()),
        }
        last = line;
    }
    paragraphs
}

/// The licence paragraphs broken at spaces into rows that each fit `width` points in the body font (a word wider than
/// that breaks between characters), so the box scrolls only up and down. A paragraph's indent stays on its first row.
/// The rows for the latest width are kept, since laying out every line takes a moment.
fn licence_rows(ui: &Ui, width: f32) -> std::sync::Arc<Vec<String>> {
    type Kept = (i32, std::sync::Arc<Vec<String>>);
    let key = licence_id().with("rows");
    let wanted = width.round() as i32;
    if let Some((_, rows)) = ui
        .data(|d| d.get_temp::<Kept>(key))
        .filter(|(kept, _)| *kept == wanted)
    {
        return rows;
    }
    let font = egui::TextStyle::Body.resolve(ui.style());
    // Each distinct word is laid out once; a row's width is its words' plus the spaces between, with a point to spare
    // for kerning across a space.
    let mut known = std::collections::HashMap::<&str, f32>::new();
    let measure = |text: &str| {
        ui.fonts_mut(|f| {
            f.layout_no_wrap(text.to_owned(), font.clone(), egui::Color32::BLACK)
                .size()
                .x
        })
    };
    let space = measure("a a") - measure("aa");
    let width = width - 1.;
    let mut rows = Vec::new();
    let paragraphs = licence_paragraphs();
    for line in &paragraphs {
        let text = line.trim_start_matches(' ');
        let lead = &line[..line.len() - text.len()];
        let lead_width = measure(lead);
        let mut row = lead.to_owned();
        // A rule (a line of one repeated mark, as '=' or '-') is cut to the box, not broken into a row and a stub.
        if is_rule(text) {
            for c in text.chars() {
                row.push(c);
                if measure(&row) > width {
                    row.pop();
                    break;
                }
            }
            rows.push(row);
            continue;
        }
        let mut used = measure(&row);
        // No word on the row yet (it may hold the line's indent).
        let mut fresh = true;
        for word in text.split(' ') {
            let w = *known.entry(word).or_insert_with(|| measure(word));
            let more = if fresh { used + w } else { used + space + w };
            if more <= width {
                if !fresh {
                    row.push(' ');
                }
                row.push_str(word);
                used = more;
                fresh = false;
                continue;
            }
            // A new row keeps the paragraph's indent where the word fits after it.
            if !fresh {
                rows.push(std::mem::take(&mut row));
                if lead_width + w <= width {
                    row.push_str(lead);
                    used = lead_width;
                } else {
                    used = 0.;
                }
            } else {
                row.clear();
                used = 0.;
            }
            fresh = false;
            if used + w <= width {
                row.push_str(word);
                used += w;
                continue;
            }
            // A word wider than the box (a checksum, a rule of '=') breaks between characters.
            row.clear();
            for c in word.chars() {
                row.push(c);
                if measure(&row) > width && row.chars().count() > 1 {
                    let last = row.pop().unwrap();
                    rows.push(std::mem::take(&mut row));
                    row.push(last);
                }
            }
            used = measure(&row);
        }
        rows.push(row);
    }
    let rows = std::sync::Arc::new(rows);
    ui.data_mut(|d| d.insert_temp::<Kept>(key, (wanted, rows.clone())));
    rows
}

const THIRD_PARTY_NOTICES: &str = include_str!("../assets/THIRD-PARTY-NOTICES.txt");

/// About's licences: one centred link under the credits, the same on every system, that opens the text in a bounded
/// box below it. The text is long (about 7,700 lines), so the box draws only the rows in view.
fn licences(ui: &mut Ui) {
    let id = licence_id();
    let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    ui.add_space(4.);
    let link = ui
        .link(if open { "Hide Licences" } else { "Licences" })
        .on_hover_text(if open {
            "Hide the licences"
        } else {
            "Show the licences of Herb’s Remixer and the open-source parts it is built with"
        });
    crate::theme::picture_field(ui, "about-licences", &link);
    if link.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_temp(id, open));
    }
    if open {
        let width = ui.available_width().min(560.);
        // Leave room for Close's row below, so About never scrolls (760 × 520 leaves about 100).
        // A row is a body line as drawn, rounded up to whole pixels (Inter's line at 1.5 is 24.97 pixels): the box,
        // its scroll position and every row then sit on whole pixels, so it ends on a whole line at any scale.
        let font = egui::TextStyle::Body.resolve(ui.style());
        let ppp = ui.pixels_per_point();
        let line = ui.fonts_mut(|f| {
            f.layout_no_wrap("Ag".into(), font, egui::Color32::BLACK)
                .size()
                .y
        });
        let row = (line * ppp - 0.01).ceil() / ppp;
        // Whole lines only, so the box never ends on half a line.
        let height = ((ui.available_height() - 72.).clamp(60., 180.) / row).floor() * row;
        ui.allocate_ui(egui::vec2(width, height + 20.), |ui| {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                // show_rows counts rows at row + item spacing: with none, the box fills to its edge.
                ui.spacing_mut().item_spacing.y = 0.;
                let lines = licence_rows(
                    ui,
                    ui.available_width() - ui.spacing().scroll.allocated_width(),
                );
                let mut area = egui::ScrollArea::vertical()
                    .id_salt("licences")
                    .max_height(height)
                    .auto_shrink([false, true]);
                // The picture tour shows the box scrolled to the first row that starts with this text.
                let target = ui.data(|d| d.get_temp::<String>(licence_id().with("scroll-to")));
                if let Some(at) = target.and_then(|t| lines.iter().position(|l| l.starts_with(&t)))
                {
                    area = area.vertical_scroll_offset(at as f32 * row);
                }
                // egui draws each line on whole pixels: start the box on one too, or at a display scale such as 1.5 its
                // edges fall between pixels and a sliver of the next line shows under the last.
                let top = ui.cursor().top();
                ui.add_space((top * ppp).ceil() / ppp - top);
                area.show_rows(ui, row, lines.len(), |ui, range| {
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        // Each row at its own place, not stacked: egui keeps layout to 1/32 of a point, so a row of
                        // 16.667 points stacks as 16.656 and the rows would creep off the pixels the box ends on.
                        let start = ui.cursor().min;
                        let width = ui.available_width();
                        for (i, line) in lines[range].iter().enumerate() {
                            let rect = egui::Rect::from_min_size(
                                start + egui::vec2(0., i as f32 * row),
                                egui::vec2(width, row),
                            );
                            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                                ui.add(
                                    egui::Label::new(line.as_str())
                                        .wrap_mode(egui::TextWrapMode::Extend),
                                );
                            });
                        }
                    });
                });
            });
        });
    }
}

#[cfg(test)]
mod licence_tests {
    use super::*;

    /// The crates' notices are current: scripts/third-party-notices.sh writes the Cargo.lock they were made from.
    #[test]
    fn third_party_notices_match_the_lockfile() {
        use sha2::Digest;
        let lock = include_str!("../../Cargo.lock").replace("\r\n", "\n");
        let hash = format!("Cargo.lock {:x}", sha2::Sha256::digest(lock.as_bytes()));
        assert!(
            THIRD_PARTY_NOTICES.lines().any(|l| l == hash),
            "Cargo.lock changed: run sh scripts/third-party-notices.sh and commit desktop/assets/THIRD-PARTY-NOTICES.txt"
        );
    }

    /// About carries every licence that ships, on every system: the app's, each crate's (the fingerprinter, egui and
    /// its built-in fonts among them), and Inter's wherever the app carries Inter.
    #[test]
    fn about_lists_every_licence_that_ships() {
        let text = licence_lines().join("\n");
        for part in [
            "MIT License",
            "Copyright (c) 2026 dunkelherzmann",
            "rusty-chromaprint",
            "egui 0.37",
            "epaint_default_fonts",
            "UBUNTU FONT LICENCE",
            "Apache License",
        ] {
            assert!(text.contains(part), "About's licences lack {part}");
        }
        assert!(
            !text.contains("Cargo.lock "),
            "the Cargo.lock stamp isn't shown (RC8f's Designer)"
        );
        assert_eq!(
            text.contains("The Inter Project Authors"),
            cfg!(not(target_os = "macos")),
            "Inter's licence shows exactly where the app carries Inter"
        );
    }

    /// Paragraphs join only running text: list items, MPL's '*' frame, titles and the "Used by:" lines stay on their
    /// own lines.
    #[test]
    fn licence_paragraphs_keep_items_frames_and_titles() {
        let paragraphs = licence_paragraphs();
        let starts = |p: &str| paragraphs.iter().any(|q| q.trim_start().starts_with(p));
        for start in [
            "(c) Modified Versions",
            "2. Grant of Copyright License.",
            "*  6. Disclaimer of Warranty",
            "Used by: moxcms",
            "Apache License",
            "THE SOFTWARE IS PROVIDED",
        ] {
            assert!(starts(start), "a paragraph starts with {start:?}");
        }
        assert!(
            paragraphs
                .iter()
                .all(|p| !p.contains("* *") && !p.contains("*  *")),
            "MPL's frame lines aren't joined"
        );
        assert!(
            starts("THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED,"),
            "running text joins"
        );
    }

    /// Every licence row fits the box's width, and breaking the lines keeps every word in order (RC8f's Reviewer:
    /// upper-case paragraphs of 80 characters ran past a 560-point box).
    #[test]
    fn licence_rows_fit_the_width_and_keep_every_word() {
        let ctx = egui::Context::default();
        crate::theme::configure(&ctx);
        // A word wider than the box breaks between characters, so compare the text without its spaces.
        let words = |text: &str| {
            text.chars()
                .filter(|c| !c.is_whitespace())
                .collect::<String>()
        };
        let prose = |lines: &mut dyn Iterator<Item = &str>| {
            words(&lines.filter(|l| !is_rule(l)).collect::<Vec<_>>().join(" "))
        };
        let source = prose(&mut licence_lines().iter().copied());
        let rules = licence_lines().iter().filter(|l| is_rule(l)).count();
        assert!(rules > 0, "the notices hold rules of '=' and '-'");
        for width in [300., 520.] {
            let mut rows = None;
            ctx.run_ui(egui::RawInput::default(), |ui| {
                rows = Some(licence_rows(ui, width));
            })
            .textures_delta
            .clear();
            let rows = rows.unwrap();
            let font = egui::TextStyle::Body.resolve(&ctx.global_style());
            for row in rows.iter() {
                let drawn = ctx.fonts_mut(|f| {
                    f.layout_no_wrap(row.clone(), font.clone(), egui::Color32::BLACK)
                        .size()
                        .x
                });
                assert!(drawn <= width, "at {width}: {row:?} is {drawn:.1} points");
            }
            assert_eq!(
                prose(&mut rows.iter().map(String::as_str)),
                source,
                "at {width}: every character in order"
            );
            // RC8f's Designer: each '=' rule broke into a full row and a stub.
            assert_eq!(
                rows.iter().filter(|r| is_rule(r)).count(),
                rules,
                "at {width}: each rule is one row"
            );
            assert!(
                rows.len() > licence_paragraphs().len(),
                "at {width}: long paragraphs break"
            );
            // RC8f's Designer: each 80-column source line broke into a full row and a one-word stub ("THE",
            // "SOFTWARE."). In a paragraph, the next row's first word never fits on the row before it.
            let fits = |row: &str| {
                ctx.fonts_mut(|f| {
                    f.layout_no_wrap(row.to_owned(), font.clone(), egui::Color32::BLACK)
                        .size()
                        .x
                }) <= width - 1.
            };
            for start in [
                "THE SOFTWARE IS PROVIDED",
                "   Unless required by applicable law",
            ] {
                let at = rows.iter().position(|r| r.starts_with(start)).unwrap();
                let paragraph: Vec<_> = rows[at..]
                    .iter()
                    .take_while(|r| !r.trim().is_empty())
                    .collect();
                assert!(paragraph.len() > 1, "at {width}: {start:?} is one row");
                // RC8f's Designer: wrapped rows started left of their paragraph's first row.
                let lead = start.len() - start.trim_start().len();
                for row in &paragraph {
                    let indent = row.len() - row.trim_start().len();
                    assert_eq!(
                        indent, lead,
                        "at {width}: {row:?} keeps the paragraph's indent"
                    );
                }
                for pair in paragraph.windows(2) {
                    let word = pair[1].split_whitespace().next().unwrap();
                    assert!(
                        !fits(&format!("{} {word}", pair[0])),
                        "at {width}: {word:?} would fit after {:?}",
                        pair[0]
                    );
                }
            }
            let indented = licence_lines()
                .iter()
                .find(|l| l.starts_with("   ") && l.trim().len() > 3)
                .expect("an indented line");
            let start: String = indented
                .chars()
                .take(indented.len() - indented.trim_start().len() + 3)
                .collect();
            assert!(
                rows.iter().any(|r| r.starts_with(&start)),
                "at {width}: the indent of {indented:?} is kept"
            );
        }
    }

    /// The open licence box is filled with body-size lines down to its bottom edge, whole lines only, at every
    /// display scale and scrolled too (RC8f's Designer found Small text and empty rows under the last line; its
    /// Adversary a last line cut through, since egui draws a line a whole number of pixels tall).
    #[test]
    fn the_licence_box_fills_with_body_text() {
        // The Mac's system font, then Inter as Linux and Windows draw it (a line there isn't a whole number of pixels).
        for inter in [false, true] {
            for scale in [1.0, 1.25, 1.5, 2.0] {
                // One context per scale, so the rows are laid out once for each.
                let ctx = egui::Context::default();
                crate::theme::configure(&ctx);
                if inter {
                    let mut fonts = egui::FontDefinitions::default();
                    fonts.font_data.insert(
                        "Inter".into(),
                        egui::FontData::from_static(include_bytes!("../assets/Inter-Variable.ttf"))
                            .into(),
                    );
                    for family in fonts.families.values_mut() {
                        family.insert(0, "Inter".into());
                    }
                    ctx.set_fonts(fonts);
                }
                for target in [
                    None,
                    Some("Third-party licences"),
                    Some("                                 Apache License"),
                    Some("THE SOFTWARE IS PROVIDED"),
                    Some("Used by: codespan-reporting"),
                ] {
                    for height in [300., 420., 600.] {
                        box_shows_whole_lines(
                            &ctx,
                            if inter { "Inter" } else { "the system font" },
                            scale,
                            target,
                            height,
                        );
                    }
                }
            }
        }
    }

    fn box_shows_whole_lines(
        ctx: &egui::Context,
        font: &str,
        scale: f32,
        target: Option<&str>,
        height: f32,
    ) {
        let at = format!("at {scale}x in {font}, {height} tall, scrolled to {target:?}");
        let body = ctx.global_style().text_styles[&egui::TextStyle::Body].size;
        let mut output = None;
        for _ in 0..3 {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1040., 660.),
                )),
                ..Default::default()
            };
            input
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .native_pixels_per_point = Some(scale);
            let mut out = ctx.run_ui(input, |ui| {
                ui.data_mut(|d| {
                    d.insert_temp(licence_id(), true);
                    let key = licence_id().with("scroll-to");
                    if let Some(t) = target {
                        d.insert_temp(key, t.to_owned());
                    } else {
                        d.remove::<String>(key);
                    }
                });
                ui.set_max_size(egui::vec2(700., height));
                licences(ui);
            });
            out.textures_delta.clear();
            output = Some(out);
        }
        assert_eq!(ctx.pixels_per_point(), scale, "{at}: the scale took");
        let output = output.unwrap();
        let lines: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(text) if text.galley.job.text != "Hide Licences" => {
                    Some((s.clip_rect, text))
                }
                _ => None,
            })
            .collect();
        assert!(!lines.is_empty(), "{at}: no licence lines drawn");
        let clip = lines[0].0;
        // Both the box and each line sit on whole pixels, so they meet to within rounding.
        let px = 0.02;
        let mut last = f32::MIN;
        for (_, text) in &lines {
            let size = text.galley.job.sections[0].format.font_id.size;
            assert!(
                (size - body).abs() < 0.01,
                "{at}: licence text at {size} pt, body is {body}"
            );
            let (top, bottom) = (
                text.pos.y + text.galley.rect.top(),
                text.pos.y + text.galley.rect.bottom(),
            );
            let inside = top >= clip.top() - px && bottom <= clip.bottom() + px;
            let outside = bottom <= clip.top() + px || top >= clip.bottom() - px;
            assert!(
                inside || outside,
                "{at}: {:?} runs {top:.2}..{bottom:.2} across the box's edge {:.2}..{:.2}",
                text.galley.job.text,
                clip.top(),
                clip.bottom()
            );
            if inside {
                last = last.max(bottom);
            }
        }
        let row = lines[0].1.galley.rect.height();
        assert!(
            last >= clip.bottom() - 0.5,
            "{at}: the last whole line ends at {last:.1}, the box at {:.1} (a row is {row:.1})",
            clip.bottom()
        );
        if let Some(t) = target {
            let first = lines
                .iter()
                .filter(|(_, text)| text.pos.y >= clip.top() - px)
                .min_by(|a, b| a.1.pos.y.total_cmp(&b.1.pos.y))
                .unwrap();
            assert!(
                first.1.galley.job.text.starts_with(t),
                "{at}: the box starts at {:?}; clip {:?}; rows {:?}",
                first.1.galley.job.text,
                clip,
                lines
                    .iter()
                    .take(4)
                    .map(|(_, t)| (t.pos.y, t.galley.job.text.clone()))
                    .collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn clear_selection_unchecks_the_songs_and_start_then_takes_every_file() {
        use hrx_core::model::AddedWhat;
        let backend = hrx_ffi::api::fake_backend();
        let items = backend.added();
        let mut app = crate::App::new(backend.clone());
        app.excluded = items
            .iter()
            .filter(|i| !matches!(i.what, AddedWhat::Tracks { .. }))
            .flat_map(|i| i.files.iter().map(|f| f.id))
            .collect();
        let ctx = egui::Context::default();
        assert!(crate::ui_test::click(&ctx, "Clear Selection", |ui| {
            app.import(ui).unwrap();
        }));
        let all: std::collections::BTreeSet<u64> = items
            .iter()
            .flat_map(|i| i.files.iter().map(|f| f.id))
            .collect();
        assert_eq!(app.excluded, all, "every song is unchecked");
        let output = crate::ui_test::frame(&ctx, vec![], &mut |ui| app.import(ui).unwrap());
        assert!(
            crate::ui_test::find(&output, "Clear Selection").is_none(),
            "the bar goes"
        );
        assert!(crate::ui_test::click(&ctx, "Next: analyze", |ui| {
            app.import(ui).unwrap();
        }));
        for _ in 0..200 {
            app.poll();
            if app.running.is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(app.running.is_none());
        assert!(backend.added().is_empty(), "Start took every file");
    }
}
