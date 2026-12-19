#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod artwork;
use artwork::art;
mod job;
mod navigation;
mod original;
mod preview;
mod selection;
mod settings;
mod theme;
#[cfg(test)]
mod ui_test;
mod views;

use egui::Ui;
use hrx_core::model::{AddWay, JobKind, JobState};
use hrx_ffi::{
    api::{Backend, BackendError},
    real::Real,
};
use std::{
    path::PathBuf,
    sync::{mpsc, Arc},
    time::Duration,
};

mod connection;
struct Network;
impl hrx_core::net::Connectivity for Network {
    fn network(&self) -> hrx_core::net::Network {
        hrx_core::net::Network::Other
    }
    fn for_lookup(&self, wifi_only: bool) -> hrx_core::net::Network {
        if wifi_only && connection::wifi() {
            hrx_core::net::Network::Wifi
        } else {
            self.network()
        }
    }
}

fn main() {
    if let Err(e) = launch() {
        rfd::MessageDialog::new()
            .set_title("Remixer")
            .set_description(e.to_string())
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
}

fn client_key() -> String {
    std::env::var("ACOUSTID_CLIENT_KEY").unwrap_or_else(|_| {
        option_env!("ACOUSTID_CLIENT_KEY")
            .unwrap_or_default()
            .into()
    })
}

fn private_data(path: &std::path::Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use rustix::fs::{open, Mode, OFlags};
        use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)?;
        let dir = std::fs::File::from(open(
            path,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )?);
        if dir.metadata()?.uid() != rustix::process::geteuid().as_raw() {
            return Err(std::io::Error::other(
                "The Remixer folder belongs to another user.",
            ));
        }
        dir.set_permissions(std::fs::Permissions::from_mode(0o700))?;
    }
    #[cfg(not(unix))]
    std::fs::create_dir_all(path)?;
    Ok(())
}

#[cfg(unix)]
#[test]
fn settings_and_intermediate_audio_stay_in_a_private_directory() {
    use std::{
        fs,
        os::unix::fs::{symlink, PermissionsExt},
    };
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("herbs-remixer");
    private_data(&data).unwrap();
    assert_eq!(
        fs::metadata(&data).unwrap().permissions().mode() & 0o777,
        0o700
    );
    fs::create_dir(data.join("writing")).unwrap();
    fs::write(data.join("writing/1.mp3"), b"audio").unwrap();
    fs::write(data.join("settings.json"), b"{}").unwrap();
    fs::set_permissions(&data, fs::Permissions::from_mode(0o755)).unwrap();
    private_data(&data).unwrap();
    assert_eq!(
        fs::metadata(&data).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(fs::read(data.join("writing/1.mp3")).unwrap(), b"audio");
    let alias = temp.path().join("alias");
    symlink(data, &alias).unwrap();
    assert!(private_data(&alias).is_err());
}

/// A test copy's own folders (`HRX_DATA_DIR` for its queue and settings, `HRX_MUSIC_DIR` for what it writes), so a
/// test never opens or writes the user's own. A variable that is set must hold an absolute path, or the app refuses
/// to start: a typo never falls back to the user's queue or Music. With only `HRX_DATA_DIR` set, the copy writes to
/// `Music` inside it.
fn test_copy_dirs(
    data: Option<std::ffi::OsString>,
    music: Option<std::ffi::OsString>,
) -> Result<(Option<PathBuf>, Option<PathBuf>), String> {
    let check = |name: &str, value: Option<std::ffi::OsString>| match value {
        None => Ok(None),
        Some(value) => absolute(value)
            .map(Some)
            .ok_or(format!("{name} must be an absolute folder path.")),
    };
    let data = check("HRX_DATA_DIR", data)?;
    let music = check("HRX_MUSIC_DIR", music)?.or_else(|| data.as_ref().map(|d| d.join("Music")));
    Ok((data, music))
}

fn absolute(value: std::ffi::OsString) -> Option<PathBuf> {
    Some(PathBuf::from(value)).filter(|p| p.is_absolute())
}

#[test]
fn a_test_copy_folder_must_be_absolute() {
    let here = std::env::temp_dir().join("hrx-test-copy");
    let music = std::env::temp_dir().join("hrx-test-music");
    assert_eq!(test_copy_dirs(None, None), Ok((None, None)));
    assert_eq!(
        test_copy_dirs(Some(here.clone().into()), Some(music.clone().into())),
        Ok((Some(here.clone()), Some(music.clone())))
    );
    assert_eq!(
        test_copy_dirs(Some(here.clone().into()), None),
        Ok((Some(here.clone()), Some(here.join("Music"))))
    );
    assert_eq!(
        test_copy_dirs(None, Some(music.clone().into())),
        Ok((None, Some(music)))
    );
    for bad in ["relative/data", ""] {
        assert!(test_copy_dirs(Some(bad.into()), None).is_err());
        assert!(test_copy_dirs(Some(here.clone().into()), Some(bad.into())).is_err());
    }
}

fn music_dir() -> Option<PathBuf> {
    let dirs = directories::UserDirs::new()?;
    dirs.audio_dir()
        .filter(|p| p.is_absolute() && *p != dirs.home_dir() && p.parent().is_some())
        .map(PathBuf::from)
}

fn launch() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(all(debug_assertions, feature = "pictures"))]
    if let Some(path) = std::env::var_os("HRX_PICTURES") {
        return pictures::run(path.into());
    }
    let base = directories::BaseDirs::new().ok_or("Could not find your home folder.")?;
    let (test_data, test_music) = test_copy_dirs(
        std::env::var_os("HRX_DATA_DIR"),
        std::env::var_os("HRX_MUSIC_DIR"),
    )?;
    let data = test_data.unwrap_or_else(|| base.data_local_dir().join("herbs-remixer"));
    private_data(&data)?;
    let guard = std::fs::File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(data.join("running.lock"))?;
    guard
        .try_lock()
        .map_err(|_| "Could not lock the queue. Close any other copy of Remixer and try again.")?;
    let key = client_key();
    let mut config = hrx_core::jobs::Config::new(&data, base.home_dir());
    config.music_dir = test_music.or_else(music_dir);
    let backend = Arc::new(Real::open_config(config, &key, Arc::new(Network))?);
    let viewport = egui::ViewportBuilder::default()
        .with_app_id("com.dnklhrzmnn.herbsremixer")
        .with_inner_size([1040., 660.])
        .with_min_inner_size([760., 520.])
        .with_icon(eframe::icon_data::from_png_bytes(include_bytes!(
            "../../icon/preview/icon-192.png"
        ))?);
    let options = eframe::NativeOptions {
        viewport,
        persistence_path: Some(data.join("window.ron")),
        ..Default::default()
    };
    eframe::run_native(
        "Herb’s Remixer",
        options,
        Box::new(move |cc| {
            configure(&cc.egui_ctx);
            artwork::start(&cc.egui_ctx, &backend);
            let mut app = App::new(backend.clone());
            app.real = Some(backend);
            Ok(Box::new(app))
        }),
    )?;
    Ok(())
}

fn quantity(n: u32, singular: &str, plural: &str) -> String {
    format!("{n} {}", if n == 1 { singular } else { plural })
}

/// The footer's report of a finished write.
fn wrote(files: u32, folder: &str, note: &str) -> String {
    format!(
        "Wrote {} to {folder}. {note}",
        quantity(files, "file", "files")
    )
}

#[test]
fn one_output_and_one_song_read_in_the_singular() {
    assert_eq!(wrote(1, "/Music/Blue", ""), "Wrote 1 file to /Music/Blue. ");
    assert_eq!(
        wrote(2, "/Music/Blue", ""),
        "Wrote 2 files to /Music/Blue. "
    );
    assert_eq!(views::batch_label(1, 1), "1 song, 1 long");
    assert_eq!(views::batch_label(2, 0), "2 songs, 0 long");
}

#[derive(Clone, Copy, PartialEq, Hash, Debug)]
enum Page {
    Import,
    Queue,
    Job(u64),
    Settings,
    Help,
    About,
}
enum Action {
    Help,
    Open(u64),
    Queue,
    Write(u64, bool, Box<job::Reviewed>),
    Export(String, String),
    Cancel(u64),
    Preview(String, u64),
    RemoveSelected(Vec<u64>),
    Quit,
}
type ResultPage = Result<(Page, String), String>;
struct App {
    real: Option<Arc<Real>>,
    backend: Arc<dyn Backend>,
    page: Page,
    previous: Page,
    job: job::JobView,
    active_job: Option<u64>,
    saved_jobs: std::collections::BTreeMap<u64, job::JobView>,
    settings: settings::SettingsView,
    pending: Option<Action>,
    selection: selection::Selection,
    excluded: std::collections::BTreeSet<u64>,
    running: Option<mpsc::Receiver<ResultPage>>,
    message: String,
    pinned: bool,
    closing: bool,
}
impl App {
    fn new(backend: Arc<dyn Backend>) -> Self {
        Self {
            real: None,
            backend,
            page: Page::Import,
            previous: Page::Import,
            job: Default::default(),
            active_job: None,
            saved_jobs: Default::default(),
            settings: Default::default(),
            pending: None,
            selection: Default::default(),
            excluded: Default::default(),
            running: None,
            message: String::new(),
            pinned: false,
            closing: false,
        }
    }
    fn run(&mut self, label: &str, f: impl FnOnce(&dyn Backend) -> ResultPage + Send + 'static) {
        let backend = self.backend.clone();
        let (tx, rx) = mpsc::channel();
        self.running = Some(rx);
        self.message = label.into();
        std::thread::spawn(move || {
            let _ = tx.send(f(backend.as_ref()));
        });
    }
    fn poll(&mut self) {
        if let Some(rx) = &self.running {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => {
                    self.message =
                        "The operation stopped. Check the queue before trying again.".into()
                }
                Ok(Err(e)) => self.message = e,
                Ok(Ok((page, msg))) => {
                    if let Page::Job(id) = page {
                        self.select_job(id);
                    }
                    self.page = page;
                    self.message = msg;
                }
            }
            self.running = None;
        }
    }
    fn act(&mut self, action: Action) {
        let page = self.page;
        match action {
            Action::Help => {
                self.previous = self.page;
                self.page = Page::Help;
            }
            Action::Queue => self.page = Page::Queue,
            Action::Open(id) => {
                if self.page == Page::Job(id) {
                    return;
                }
                if self.active_job == Some(id) {
                    self.page = Page::Job(id);
                    self.message.clear();
                    return;
                }
                self.run("Opening recording…", move |b| {
                    let job = b.job(id).map_err(err)?;
                    if job.kind == JobKind::SplitLongFile {
                        b.waveform(id, 0, 1, 1).map_err(err)?;
                    }
                    Ok((Page::Job(id), String::new()))
                });
            }
            Action::Preview(path, at) => self.run("Playing preview…", move |_| {
                preview::play(path, at)?;
                Ok((page, String::new()))
            }),
            Action::Export(name, content) => {
                let Some(path) = rfd::FileDialog::new().set_file_name(name).save_file() else {
                    return;
                };
                self.message = match export(path, &content) {
                    Ok(()) => "File saved.".into(),
                    Err(e) => format!("Choose a new file name. {e}"),
                };
            }
            other => self.pending = Some(other),
        }
    }
    fn confirm(&mut self, ui: &mut Ui) {
        let Some(a) = self.pending.take() else { return };
        let bulk_question;
        let (question, yes) = match a {
            Action::RemoveSelected(ref ids) => {
                bulk_question = format!(
                    "Remove {} {} from Queue?",
                    ids.len(),
                    if ids.len() == 1 { "job" } else { "jobs" }
                );
                (bulk_question.as_str(), "Remove")
            }
            Action::Quit => ("Quit Remixer? Unfinished jobs stay in the queue.", "Quit"),
            Action::Cancel(_) => (
                "Cancel this job? Your original files will stay in place.",
                "Cancel job",
            ),
            Action::Write(_, true, _) => (
                "Some split points still need checking. Write these tracks anyway?",
                "Split Anyway",
            ),
            Action::Write(_, false, ref reviewed) if reviewed.preview.in_place => (
                "Write tags? In-place tagging can change the original files without a backup.",
                "Write",
            ),
            Action::Write(_, false, _) => (
                "Write the files shown in the preview? You can’t undo this write.",
                "Write",
            ),
            _ => return,
        };
        let mut choice = None;
        let mut dialog = egui::Modal::new(egui::Id::unique("confirm"));
        let bulk = matches!(a, Action::RemoveSelected(_));
        if bulk {
            dialog.area = dialog.area.anchor(egui::Align2::CENTER_TOP, [0., 80.]);
        }
        let modal = dialog.show(ui.ctx(), |ui| {
            ui.set_max_width(440.);
            ui.heading(question);
            if bulk {
                ui.set_width(420.);
                ui.label("Unfinished jobs will stop. Your files will be kept.");
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let remove = ui.button(yes);
                        let cancel = ui.button("Cancel");
                        if ui.memory(|m| !m.has_focus(remove.id) && !m.has_focus(cancel.id)) {
                            cancel.request_focus();
                        }
                        if ui.memory(|m| m.has_focus(cancel.id)) {
                            ui.painter().rect_stroke(
                                cancel.rect.expand(1.),
                                4.,
                                egui::Stroke::new(2., ui.visuals().strong_text_color()),
                                egui::StrokeKind::Outside,
                            );
                        }
                        if cancel.clicked() {
                            choice = Some(0);
                        }
                        if remove.clicked() {
                            choice = Some(1);
                        }
                    });
                });
                return;
            }
            ui.horizontal_wrapped(|ui| {
                let cancel = ui.button(if matches!(a, Action::Cancel(_)) {
                    "Go back"
                } else {
                    "Cancel"
                });
                if cancel.clicked() {
                    choice = Some(0)
                }
                if matches!(a, Action::Write(_, true, _))
                    && ui.button("Check Split Point").clicked()
                {
                    self.job.check_points();
                    choice = Some(0);
                }
                if ui.button(yes).clicked() {
                    choice = Some(1)
                }
            });
        });
        let Some(choice) = choice else {
            if !modal.should_close() {
                self.pending = Some(a)
            }
            return;
        };
        if choice == 0 {
            return;
        }
        if matches!(a, Action::Quit) {
            self.closing = true;
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        self.run("Working…", move |b| {
            match a {
                Action::Write(id, allow, reviewed) => {
                    let originals = original::capture(b, id);
                    if !reviewed.current(b) {
                        return Err(
                            "The job changed. Review the updated preview before writing.".into(),
                        );
                    }
                    let out = b.write(id, allow).map_err(err)?;
                    let mut note = originals.offer(b, out.history_id);
                    if let Err(e) = b.forget_completed() {
                        note.push_str(&format!(
                            " Files saved. Couldn’t clear completed jobs. {}",
                            err(e)
                        ));
                    }
                    return Ok((Page::Queue, wrote(out.files, &out.folder, &note)));
                }
                Action::RemoveSelected(ids) => return selection::remove(b, ids),
                Action::Cancel(id) => b.cancel_job(id),
                _ => unreachable!(),
            }
            .map_err(err)?;
            Ok((Page::Queue, String::new()))
        });
    }
}
fn err(e: BackendError) -> String {
    e.to_string()
}
fn export(path: PathBuf, content: &str) -> std::io::Result<()> {
    use std::io::Write;
    std::fs::File::create_new(path)?.write_all(content.as_bytes())
}
fn time(ms: u64) -> String {
    let s = ms.saturating_add(500) / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

#[cfg(all(debug_assertions, feature = "pictures"))]
mod pictures;

fn primary(ui: &mut Ui, label: &str) -> egui::Response {
    let text = egui::RichText::new(label)
        .family(emphasis())
        .variation("wght", 680.);
    // Disabled, it is drawn as an ordinary button: faded white on faded blue fell to 2.3:1 (light) and 4.2:1 (dark),
    // while a plain button's faded label keeps 4.5:1, as macOS greys a default button it can't use.
    let response = if ui.is_enabled() {
        ui.add(
            egui::Button::new(text.color(egui::Color32::WHITE))
                .min_size(egui::vec2(125., 28.))
                .fill(theme::primary_color(ui.visuals().dark_mode))
                .stroke(egui::Stroke::NONE),
        )
    } else {
        ui.add(egui::Button::new(text).min_size(egui::vec2(125., 28.)))
    };
    if response.hovered() || response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(2.),
            8.,
            ui.visuals().selection.stroke,
            egui::StrokeKind::Outside,
        );
    }
    response
}

fn emphasis() -> egui::FontFamily {
    egui::FontFamily::Name("Emphasis".into())
}

use theme::configure;
