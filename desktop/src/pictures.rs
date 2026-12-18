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
}
pub(super) fn run(dir: PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir(&dir)?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size(
            if std::env::var_os("HRX_COMPACT_PICTURES").is_some() {
                [760., 520.]
            } else {
                [1040., 660.]
            },
        ),
        persist_window: false,
        persistence_path: Some(dir.join("tour.ron")),
        ..Default::default()
    };
    eframe::run_native(
        "Remixer layout test",
        options,
        Box::new(move |cc| {
            configure(&cc.egui_ctx);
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
    }
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let screens = [
            ("import", Page::Import, None),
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
            ("release", Page::Job(2), Some(Step::Release)),
            ("release-album", Page::Job(2), Some(Step::Release)),
            ("release-hints", Page::Job(2), Some(Step::Release)),
            ("tags", Page::Job(2), Some(Step::Tags)),
            ("settings", Page::Settings, None),
            ("settings-focus", Page::Settings, None),
            ("settings-audio", Page::Settings, None),
            ("settings-matching", Page::Settings, None),
            ("settings-network", Page::Settings, None),
            ("help", Page::Help, None),
            ("about", Page::About, None),
            #[cfg(not(target_os = "macos"))]
            ("about-licence", Page::About, None),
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
            self.app.excluded.clear();
            if name == "import-partial" {
                self.app
                    .excluded
                    .insert(self.app.backend.added()[1].files[0].id);
            } else if name == "import" {
                self.app.backend = hrx_ffi::api::fake_backend();
            } else if name == "import-empty" {
                self.app.backend.clear_added();
            }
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
                "settings-network" => 3,
                _ => 0,
            };
        }
        #[cfg(not(target_os = "macos"))]
        ui.data_mut(|d| d.insert_temp(crate::views::licence_id(), name == "about-licence"));
        // A field the tour hovers or focuses, where the screen drew it in its first frame.
        let field = |key: &str| {
            ui.data(|d| {
                d.get_temp::<(egui::Id, egui::Rect)>(egui::Id::unique(("picture-field", key)))
            })
        };
        self.hover = (name == "manual-hover")
            .then(|| field("manual-end"))
            .flatten()
            .map(|(_, rect)| rect.center());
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
            name == "manual-invalid",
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
