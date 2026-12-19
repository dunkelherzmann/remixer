//! Exercise the real window with the phone's isolated sample library.
use super::*;
use eframe::icon_data::IconDataExt;
use hrx_core::model::Step;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Tour {
    app: App,
    dir: PathBuf,
    index: Arc<AtomicUsize>,
    frame: u32,
    /// Where the pointer rests for a hover picture.
    hover: Option<egui::Pos2>,
    /// Where the next frame clicks, to open a menu for its picture.
    click: Option<egui::Pos2>,
    /// Keeps a busy picture's operation running.
    busy: Option<std::sync::mpsc::Sender<ResultPage>>,
}
pub(super) fn run(dir: PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir(&dir)?;
    let options = eframe::NativeOptions {
        // The app's own title, so a captured window frame shows what dunkelherzmann sees; the app id below stays the tour's.
        viewport: egui::ViewportBuilder::default()
            .with_title("Herb’s Remixer")
            // eframe runs no ui pass while the window is covered, so a covered tour never takes its next picture.
            .with_window_level(egui::WindowLevel::AlwaysOnTop)
            .with_inner_size(if std::env::var_os("HRX_COMPACT_PICTURES").is_some() {
                [760., 520.]
            } else {
                [1040., 660.]
            }),
        persist_window: false,
        persistence_path: Some(dir.join("tour.ron")),
        ..Default::default()
    };
    eframe::run_native(
        "Remixer layout test",
        options,
        Box::new(move |cc| {
            configure(&cc.egui_ctx);
            // Each picture's NAME.controls.json comes from the accessibility tree.
            cc.egui_ctx.enable_accesskit();
            cc.egui_ctx.all_styles_mut(|style| {
                style.animation_time = 0.;
                // A hovered field's picture shows its hover text at once; a focused one, its cursor.
                style.interaction.tooltip_delay = 0.;
                style.visuals.text_cursor.blink = false;
            });
            Ok(Box::new(Tour {
                app: App::new(hrx_ffi::api::fake_backend()),
                dir,
                index: Default::default(),
                frame: 0,
                hover: None,
                click: None,
                busy: None,
            }))
        }),
    )?;
    Ok(())
}
impl eframe::App for Tour {
    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        input.events.clear();
        // Draw as the front window, as on the Mac: a worker's private display gives it no focus,
        // and egui shows no field focused in an unfocused window.
        input.focused = true;
        input.events.push(match self.hover {
            Some(at) => egui::Event::PointerMoved(at),
            None => egui::Event::PointerGone,
        });
        if let Some(at) = self.click.take() {
            input.events.push(egui::Event::PointerMoved(at));
            for pressed in [true, false] {
                input.events.push(egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                });
            }
            input.events.push(egui::Event::PointerGone);
        }
    }
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let songs = (1..=9)
            .find(|id| {
                self.app
                    .backend
                    .job(*id)
                    .is_ok_and(|j| j.kind == hrx_core::model::JobKind::TagTracks)
            })
            .expect("a job of songs");
        let screens = [
            ("import", Page::Import, None),
            ("import-together", Page::Import, None),
            ("import-together-busy", Page::Import, None),
            ("import-partial", Page::Import, None),
            ("import-empty", Page::Import, None),
            ("queue", Page::Queue, None),
            ("queue-selected", Page::Queue, None),
            ("queue-confirm", Page::Queue, None),
            ("originals", Page::Queue, None),
            ("originals-confirm", Page::Queue, None),
            ("split", Page::Job(2), Some(Step::Split)),
            ("split-detect", Page::Job(2), Some(Step::Split)),
            ("manual", Page::Job(2), Some(Step::Split)),
            ("manual-invalid", Page::Job(2), Some(Step::Split)),
            ("manual-hover", Page::Job(2), Some(Step::Split)),
            ("manual-ends", Page::Job(2), Some(Step::Split)),
            ("manual-ends-invalid", Page::Job(2), Some(Step::Split)),
            ("manual-ends-hover", Page::Job(2), Some(Step::Split)),
            ("manual-box-hover", Page::Job(2), Some(Step::Split)),
            ("manual-ends-last", Page::Job(2), Some(Step::Split)),
            ("release", Page::Job(2), Some(Step::Release)),
            ("release-menu", Page::Job(2), Some(Step::Release)),
            ("release-album", Page::Job(2), Some(Step::Release)),
            ("release-hints", Page::Job(2), Some(Step::Release)),
            ("tags", Page::Job(2), Some(Step::Tags)),
            ("tags-lyrics", Page::Job(2), Some(Step::Tags)),
            ("tags-lyrics-hover", Page::Job(2), Some(Step::Tags)),
            ("tags-lyrics-found", Page::Job(2), Some(Step::Tags)),
            (
                "tags-lyrics-unreached-hover",
                Page::Job(2),
                Some(Step::Tags),
            ),
            ("tags-lyrics-chooser", Page::Job(2), Some(Step::Tags)),
            ("tags-lyrics-later", Page::Job(2), Some(Step::Tags)),
            ("tags-lyrics-chosen-hover", Page::Job(2), Some(Step::Tags)),
            ("tags-lyrics-count-hover", Page::Job(2), Some(Step::Tags)),
            ("tags-lyrics-kept-hover", Page::Job(2), Some(Step::Tags)),
            ("tags-lyrics-chooser-error", Page::Job(2), Some(Step::Tags)),
            ("edit-tags", Page::Job(songs), Some(Step::Release)),
            ("edit-tags-error", Page::Job(songs), Some(Step::Release)),
            ("edit-tags-folded", Page::Job(songs), Some(Step::Release)),
            ("edit-tags-open", Page::Job(songs), Some(Step::Release)),
            ("edit-tags-menu", Page::Job(songs), Some(Step::Release)),
            ("edit-tags-hover", Page::Job(songs), Some(Step::Release)),
            (
                "edit-tags-hints-hover",
                Page::Job(songs),
                Some(Step::Release),
            ),
            ("edit-tags-number", Page::Job(songs), Some(Step::Release)),
            ("edit-tags-job", Page::Job(songs), Some(Step::Release)),
            ("search", Page::Job(songs), Some(Step::Release)),
            ("search-edition", Page::Job(songs), Some(Step::Release)),
            ("search-row", Page::Job(songs), Some(Step::Release)),
            ("search-none", Page::Job(songs), Some(Step::Release)),
            ("search-offline", Page::Job(songs), Some(Step::Release)),
            ("search-busy", Page::Job(songs), Some(Step::Release)),
            ("search-searching", Page::Job(songs), Some(Step::Release)),
            ("search-loading", Page::Job(songs), Some(Step::Release)),
            ("search-hover", Page::Job(songs), Some(Step::Release)),
            (
                "search-edition-hover",
                Page::Job(songs),
                Some(Step::Release),
            ),
            ("cover", Page::Job(songs), Some(Step::Release)),
            ("cover-thumb-failed", Page::Job(songs), Some(Step::Release)),
            ("cover-offline", Page::Job(songs), Some(Step::Release)),
            ("cover-kept", Page::Job(songs), Some(Step::Release)),
            ("cover-loading", Page::Job(songs), Some(Step::Release)),
            ("cover-hover", Page::Job(songs), Some(Step::Release)),
            ("settings", Page::Settings, None),
            ("settings-focus", Page::Settings, None),
            ("settings-audio", Page::Settings, None),
            ("settings-matching", Page::Settings, None),
            ("settings-network", Page::Settings, None),
            ("settings-network-hover", Page::Settings, None),
            ("help", Page::Help, None),
            ("about", Page::About, None),
            ("about-hover", Page::About, None),
            ("about-licence", Page::About, None),
            ("about-licence-used", Page::About, None),
            ("about-licence-apache", Page::About, None),
            ("about-licence-warranty", Page::About, None),
            ("about-licence-crates", Page::About, None),
        ];
        let i = self.index.load(Ordering::Acquire);
        if i >= screens.len() * 2 {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let (name, page, step) = screens[i % screens.len()];
        let dark = i >= screens.len();
        let mode = if dark { "dark" } else { "light" };
        ui.ctx().set_theme(if dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        });
        // Do not capture a hover tooltip left by the worker's mouse.
        if self.frame == i as u32 * 4 {
            // A menu the screen before opened (edit-tags-job's Job menu) stays open otherwise.
            egui::Popup::close_all(ui.ctx());
            if i == screens.len() {
                // The dark run starts scrolled as the light run started, not where its last picture left each list.
                ui.ctx()
                    .data_mut(|d| d.remove_by_type::<egui::scroll_area::State>());
                self.app.job.forget_scroll();
            }
            self.app.excluded.clear();
            if name == "import-partial" {
                self.app
                    .excluded
                    .insert(self.app.backend.added()[1].files[0].id);
            } else if name == "import" {
                self.app.backend = hrx_ffi::api::fake_backend();
            } else if name == "import-empty" {
                self.app.backend.clear_added();
            } else if name.starts_with("import-together") {
                // Only the songs stay checked, so the bar offers to keep them together.
                use hrx_core::model::AddedWhat;
                for item in self.app.backend.added() {
                    if !matches!(
                        item.what,
                        AddedWhat::Tracks { .. } | AddedWhat::Batch { long_files: 0, .. }
                    ) {
                        self.app.excluded.extend(item.files.iter().map(|f| f.id));
                    }
                }
            }
            if name == "import-together-busy" {
                let (tx, rx) = std::sync::mpsc::channel();
                self.busy = Some(tx);
                self.app.running = Some(rx);
                self.app.message = "Starting Edit Tags…".into();
            } else if self.busy.take().is_some() {
                self.app.running = None;
                self.app.message.clear();
            }
            let editing = ["edit-tags", "search", "cover"]
                .iter()
                .any(|p| name.starts_with(p));
            self.app.job.edit_tags_picture(
                ui.ctx(),
                &self.app.backend,
                editing.then_some((songs, name)),
            );
            // Look up lyrics is on only for the Tags step's lyrics screens.
            let lyrics = name.starts_with("tags-lyrics");
            let mut settings = self.app.backend.settings();
            if settings.lyrics_lookup != lyrics {
                settings.lyrics_lookup = lyrics;
                let _ = self.app.backend.set_settings(settings);
            }
            // A refused Use: the fake's own answer for a row that has nothing to choose.
            let refused = (name == "tags-lyrics-chooser-error")
                .then(|| self.app.backend.choose_lyrics(2, 2, None).err())
                .flatten()
                .map(|e| e.to_string());
            self.app.job.lyrics_picture(
                match name {
                    "tags-lyrics"
                    | "tags-lyrics-hover"
                    | "tags-lyrics-count-hover"
                    | "tags-lyrics-kept-hover" => Some((1, false, None)),
                    "tags-lyrics-found" => Some((9, false, Some(9))),
                    "tags-lyrics-unreached-hover" => Some((4, false, Some(4))),
                    "tags-lyrics-chooser" | "tags-lyrics-chooser-error" => Some((1, true, None)),
                    // Looking, Instrumental (selected: the secondary ink), Lyrics chosen and No lyrics (your
                    // choice).
                    "tags-lyrics-later" | "tags-lyrics-chosen-hover" => Some((6, false, Some(8))),
                    _ => None,
                },
                refused,
            );
            self.app.pending = None;
            self.app.selection = Default::default();
            if matches!(name, "queue-selected" | "queue-confirm") {
                select_queue(&mut self.app);
                if name == "queue-confirm" {
                    self.app.pending = Some(Action::RemoveSelected(self.app.selection.snapshot()));
                }
            }
        }
        if page == Page::Settings {
            self.app.settings.section = match name {
                "settings-audio" => 1,
                "settings-matching" => 2,
                "settings-network" | "settings-network-hover" => 3,
                _ => 0,
            };
        }
        ui.data_mut(|d| {
            d.insert_temp(
                crate::views::licence_id(),
                name.starts_with("about-licence"),
            );
            // The box at its top (the scroll a screen before is remembered), then scrolled to the crates' notices (a
            // long line, the checksum, a "Used by:" list), Apache's indented title, an upper-case warranty paragraph and
            // a crate's "Used by:" list.
            let key = crate::views::licence_id().with("scroll-to");
            let to = match name {
                "about-licence" => Some("Herb’s Remixer"),
                "about-licence-used" => Some("Third-party licences"),
                "about-licence-apache" => Some("                                 Apache License"),
                "about-licence-warranty" => Some("THE SOFTWARE IS PROVIDED"),
                "about-licence-crates" => Some("Used by: codespan-reporting"),
                _ => None,
            };
            if let Some(to) = to {
                d.insert_temp(key, to.to_owned());
            } else {
                d.remove::<String>(key);
            }
        });
        // A field the tour hovers or focuses, where the screen drew it in its first frame.
        let field = |key: &str| {
            ui.data(|d| {
                d.get_temp::<(egui::Id, egui::Rect)>(egui::Id::unique(("picture-field", key)))
            })
        };
        self.hover = match name {
            "manual-hover" => field("manual-start"),
            "manual-ends-hover" => field("manual-end"),
            "manual-box-hover" => field("manual-ends-box"),
            "about-hover" => field("about-licences"),
            "edit-tags-hover" => field("edit-tags-file"),
            "edit-tags-hints-hover" => field("edit-tags-hints"),
            "search-hover" => field("search-cell"),
            "search-edition-hover" => field("search-combo"),
            "cover-hover" => field("cover-card"),
            "tags-lyrics-hover" => field("lyrics-button"),
            "tags-lyrics-unreached-hover" => field("lyrics-unreachable"),
            "tags-lyrics-chosen-hover" => field("lyrics-chosen"),
            "tags-lyrics-count-hover" => field("lyrics-count"),
            "tags-lyrics-kept-hover" => field("lyrics-kept"),
            "settings-network-hover" => field("lyrics-setting"),
            _ => None,
        }
        .map(|(_, rect)| rect.center());
        // Other Releases… opens with a click a frame after the screen has drawn its button.
        // So do a field's ▾ list in Edit Tags… and the Job menu.
        if self.frame == i as u32 * 4 + 1 {
            let menu = match name {
                "release-menu" => field("other-releases"),
                "edit-tags-menu" => field("edit-tags-artist-menu"),
                "edit-tags-job" => field("job-menu"),
                _ => None,
            };
            if let Some((_, rect)) = menu {
                self.click = Some(rect.center());
            }
        }
        if name == "settings-focus" {
            if let Some((id, _)) = field("output-folder") {
                ui.memory_mut(|m| m.request_focus(id));
            }
        }
        self.app.page = page;
        self.app.job.step = step;
        self.app.job.manual_picture(
            name.starts_with("manual")
                .then(|| self.app.backend.split(2).unwrap()),
            name,
        );
        self.app.job.album_sample = name == "release-album";
        self.app.job.detect_picture(
            (name == "split-detect")
                .then(|| self.app.backend.job(2).unwrap().split_points.len() as u32 + 1),
        );
        self.app.job.hints_picture(name == "release-hints");
        if name == "import-partial" {
            ui.push_id("partial", |ui| self.app.ui(ui, frame));
        } else {
            self.app.ui(ui, frame);
        }
        if name.starts_with("originals") {
            crate::original::picture(ui, name == "originals-confirm");
        }
        ui.ctx().request_repaint();
        if self.frame == i as u32 * 4 + 3 {
            let controls = controls(ui.ctx());
            std::fs::write(
                self.dir.join(format!("{name}-{mode}.controls.json")),
                controls,
            )
            .unwrap();
            let path = self.dir.join(format!("{name}-{mode}.png"));
            let index = self.index.clone();
            ui.ctx().request_screenshot(move |pixels| {
                let icon = egui::IconData {
                    width: pixels.width() as u32,
                    height: pixels.height() as u32,
                    rgba: pixels.pixels.iter().flat_map(|p| p.to_array()).collect(),
                };
                std::fs::write(path, icon.to_png_bytes().unwrap()).unwrap();
                index.fetch_add(1, Ordering::Release);
            });
        }
        if self.frame < (i as u32 + 1) * 4 {
            self.frame += 1
        }
    }
}

/// The window's controls as JSON, for the Designer to judge spacing: each one with a name, in reading order, with its
/// role, name, place and size in points, from this pass's accessibility tree (as Android's NAME.controls.json and
/// Herb's Download Manager's).
fn controls(ctx: &egui::Context) -> String {
    // Each control is listed at the part of it that shows: egui's interact rect is the widget cut to its clip (a
    // scroll area's view among them), so a row scrolled out of view is left out.
    let nodes = ctx.viewport(|v| {
        v.this_pass
            .accesskit_state
            .as_ref()
            .map(|state| {
                state
                    .nodes
                    .iter()
                    .map(|(id, node)| {
                        let shown = v.this_pass.widgets.get(*id).map(|w| w.interact_rect);
                        (shown, node.clone())
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    });
    let mut rows: Vec<(i64, i64, String)> = nodes
        .iter()
        .filter_map(|(shown, node)| {
            let label = node.label().or_else(|| node.value()).unwrap_or_default();
            let mut r = node.bounds()?;
            if let Some(shown) = shown {
                r = r.intersect(egui::accesskit::Rect {
                    x0: shown.min.x as f64,
                    y0: shown.min.y as f64,
                    x1: shown.max.x as f64,
                    y1: shown.max.y as f64,
                });
            }
            (!label.trim().is_empty() && r.width() > 0. && r.height() > 0.).then(|| {
                let row = format!(
                    r#"{{"role": {}, "label": {}, "x": {:.1}, "y": {:.1}, "w": {:.1}, "h": {:.1}}}"#,
                    json_string(&format!("{:?}", node.role())),
                    json_string(label),
                    r.x0,
                    r.y0,
                    r.width(),
                    r.height()
                );
                (r.y0.round() as i64, r.x0.round() as i64, row)
            })
        })
        .collect();
    rows.sort();
    let rows: Vec<String> = rows.into_iter().map(|r| r.2).collect();
    format!("[\n{}\n]\n", rows.join(",\n"))
}

fn json_string(text: &str) -> String {
    let mut out = String::from('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[test]
fn controls_list_each_named_control_in_reading_order() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let mut list = String::new();
    ctx.run_ui(egui::RawInput::default(), |ui| {
        ui.label("Above");
        let _ = ui.button("Say \"hi\"");
        list = controls(ui.ctx());
    })
    .textures_delta
    .clear();
    let above = list.find(r#""Above""#).expect("the label is listed");
    let button = list
        .find(r#""Say \"hi\"""#)
        .expect("the button is listed, its quotes escaped");
    assert!(above < button, "in reading order: {list}");
    assert!(list.contains(r#""role": "Button""#), "{list}");
    assert!(
        list.starts_with("[\n{") && list.ends_with("}\n]\n"),
        "{list}"
    );
}

/// Rows scrolled out of a scroll area's view are left out (RC8f's Designer found Split's hidden rows listed over
/// the Next button and the footer).
#[test]
fn controls_leave_out_rows_scrolled_out_of_view() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let mut list = String::new();
    for _ in 0..2 {
        ctx.run_ui(egui::RawInput::default(), |ui| {
            egui::ScrollArea::vertical()
                .max_height(100.)
                .show(ui, |ui| {
                    for n in 0..40 {
                        let _ = ui.button(format!("Row {n}"));
                    }
                });
            ui.label("Below");
            list = controls(ui.ctx());
        })
        .textures_delta
        .clear();
    }
    assert!(
        list.contains(r#""Row 0""#) && list.contains(r#""Below""#),
        "{list}"
    );
    assert!(
        !list.contains(r#""Row 39""#),
        "a row out of view is listed: {list}"
    );
}

fn select_queue(app: &mut App) {
    let queue = app.backend.queue();
    let visible = queue
        .groups
        .iter()
        .flat_map(|group| &group.jobs)
        .filter(|card| !matches!(card.state, JobState::Done { .. }));
    app.selection.sync(visible, true);
}

#[test]
fn confirmation_counts_only_visible_jobs() {
    let mut app = App::new(hrx_ffi::api::fake_backend());
    select_queue(&mut app);
    let ids = app.selection.snapshot();
    assert_eq!(ids.len(), 5);
    for id in ids {
        assert!(!matches!(
            app.backend.job(id).unwrap().state,
            JobState::Done { .. }
        ));
    }
}
