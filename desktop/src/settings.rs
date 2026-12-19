//! Settings are edited as a draft. Only Save changes the running backend.
use egui::{DragValue, TextEdit, Ui};
use hrx_core::model::{CoverSize, Id3Version, Settings};
use hrx_ffi::api::{Backend, BackendError};

#[derive(Default)]
pub struct SettingsView {
    draft: Option<Settings>,
    pub(super) section: usize,
    confirm_clicks: bool,
    confirm_cache: bool,
    cache_bytes: Option<u64>,
}

// The core takes slash-separated paths relative to the output base. Keep
// drive prefixes, UNC shares and special device names out on every host.
fn relative(path: &str) -> bool {
    path.split('/').all(|part| {
        if part.trim().is_empty()
            || part.ends_with(['.', ' '])
            || part
                .chars()
                .any(|c| c.is_control() || r#"\:*?"<>|"#.contains(c))
        {
            return false;
        }
        let base = part
            .split('.')
            .next()
            .unwrap_or("")
            .trim_end()
            .to_ascii_uppercase();
        !matches!(
            base.as_str(),
            "CON" | "NUL" | "AUX" | "PRN" | "CONIN$" | "CONOUT$"
        ) && !["LPT", "COM"].iter().any(|prefix| {
            base.strip_prefix(prefix).is_some_and(|suffix| {
                suffix.chars().count() == 1 && "0123456789¹²³".contains(suffix)
            })
        })
    })
}

fn files(ui: &mut Ui, s: &mut Settings) {
    let folder = ui.label(
        egui::RichText::new("Output folder inside your home folder").family(super::emphasis()),
    );
    ui.horizontal_wrapped(|ui| {
        let field = ui
            .add(egui::TextEdit::singleline(&mut s.output_folder).desired_width(300.))
            .labelled_by(folder.id);
        crate::theme::picture_field(ui, "output-folder", &field);
        if ui.button("Choose Folder…").clicked() {
            if let Some(base) = directories::BaseDirs::new() {
                if let Some(folder) = rfd::FileDialog::new()
                    .set_directory(base.home_dir())
                    .pick_folder()
                {
                    if let Some(path) = folder
                        .strip_prefix(base.home_dir())
                        .ok()
                        .and_then(|p| p.to_str())
                        .filter(|p| !p.is_empty())
                    {
                        s.output_folder = path.replace(std::path::MAIN_SEPARATOR, "/");
                    } else {
                        rfd::MessageDialog::new()
                            .set_title("Output folder")
                            .set_description("Choose a folder inside your home folder.")
                            .show();
                    }
                }
            }
        }
    });
    let naming = ui.label(egui::RichText::new("File naming").family(super::emphasis()));
    ui.text_edit_singleline(&mut s.file_naming)
        .labelled_by(naming.id);
    ui.small("Use Artist, Album, Year, D (disc), NN (track) and Title. Separate folders with /.");
    ui.checkbox(&mut s.tag_in_place, "Tag files in place");
    if s.tag_in_place {
        ui.strong("This changes the tags on your original files. Keep a backup. You can’t undo a finished write.");
    }
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.label("ID3 version");
        ui.radio_value(&mut s.id3_version, Id3Version::V24, "ID3v2.4");
        ui.radio_value(&mut s.id3_version, Id3Version::V23, "ID3v2.3");
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Cover art size");
        for (size, label) in [
            (CoverSize::Px250, "250 px"),
            (CoverSize::Px500, "500 px"),
            (CoverSize::Px1200, "1200 px"),
            (CoverSize::Original, "Original"),
        ] {
            ui.radio_value(&mut s.cover_size, size, label);
        }
    });
    ui.checkbox(&mut s.save_cover_jpg, "Save cover.jpg");
}

fn number(ui: &mut Ui, label: &str, value: DragValue<'_>) {
    ui.horizontal_wrapped(|ui| {
        let name = ui.label(label);
        ui.add(value).labelled_by(name.id);
    });
}

fn audio(ui: &mut Ui, s: &mut Settings, confirm: &mut bool) {
    ui.checkbox(&mut s.trim_silence, "Trim silence");
    ui.add_enabled_ui(s.trim_silence, |ui| {
        number(
            ui,
            "Padding",
            DragValue::new(&mut s.padding_ms)
                .range(0..=5000)
                .suffix(" ms"),
        );
    });
    number(
        ui,
        "Silence threshold",
        DragValue::new(&mut s.silence_threshold_db)
            .range(-90..=-20)
            .suffix(" dB"),
    );
    number(
        ui,
        "Minimum silence",
        DragValue::new(&mut s.min_silence_ms)
            .range(200..=10000)
            .suffix(" ms"),
    );
    if ui
        .checkbox(&mut s.click_removal, "Remove vinyl clicks")
        .changed()
        && s.click_removal
    {
        s.click_removal = false;
        *confirm = true;
    }
    if *confirm {
        ui.strong("Removing clicks re-encodes split MP3 tracks at the original bitrate. Sound quality may change.");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Cancel").clicked() {
                *confirm = false;
            }
            if ui.button("Enable click removal").clicked() {
                s.click_removal = true;
                *confirm = false;
            }
        });
    }
}

fn matching(ui: &mut Ui, s: &mut Settings) {
    ui.checkbox(&mut s.auto_best_match, "Use the best match automatically");
    ui.add_enabled_ui(s.auto_best_match, |ui| {
        number(
            ui,
            "Minimum release score",
            DragValue::new(&mut s.best_match_level).range(50..=99),
        );
        number(
            ui,
            "Lead over the next release",
            DragValue::new(&mut s.best_match_lead).range(0..=50),
        );
    });
    number(
        ui,
        "Minimum track score",
        DragValue::new(&mut s.match_threshold).range(0..=100),
    );
    ui.small("Scores are out of 100. Tracks below the minimum stay unmatched.");
}

impl SettingsView {
    pub fn show(&mut self, ui: &mut Ui, backend: &dyn Backend) -> Result<bool, BackendError> {
        let s = self.draft.get_or_insert_with(|| backend.settings());
        ui.heading("Settings");
        ui.add_space(12.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(165.0);
                ui.spacing_mut().interact_size.y = 34.0;
                for (i, label) in ["Files", "Audio", "Matching", "Network and cache"].iter().enumerate() {
                    let selected = self.section == i;
                    let mut text = egui::RichText::new(*label);
                    if selected { text = text.family(super::emphasis()).color(super::theme::selected_section(ui.visuals())); }
                    if ui.add_sized([165., 36.], egui::Button::selectable(selected, text)).clicked() {
                        self.section = i;
                    }
                }
            });
            ui.vertical(|ui| {
            egui::ScrollArea::vertical().id_salt(("preferences", self.section))
                .max_height((ui.available_height()-68.).max(176.)).auto_shrink([false,false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.spacing_mut().text_edit_width = ui.available_width().min(440.0);
                match self.section {
                    0 => files(ui, s),
                    1 => audio(ui, s, &mut self.confirm_clicks),
                    2 => matching(ui, s),
                    _ => {
                        ui.label("Personal AcoustID API key (optional)");
                        ui.add(TextEdit::singleline(s.acoustid_api_key.get_or_insert_default()).password(true));
                        ui.small("Stored in this app’s settings.");
                        ui.checkbox(&mut s.wifi_only, "Look up music only on Wi-Fi")
                            .on_hover_text("Wait when the default connection is not recognised as Wi-Fi.");
                        let lyrics = ui.checkbox(&mut s.lyrics_lookup, "Look up lyrics on LRCLIB");
                        crate::theme::picture_field(ui, "lyrics-setting", &lyrics);
                        lyrics.on_hover_text(crate::job::LYRICS_HOVER);
                        // The note sits under the check box's label, wrapped to the section's width.
                        let pad = ui.spacing().icon_width + ui.spacing().icon_spacing;
                        egui::Frame::new()
                            .inner_margin(egui::Margin { left: pad.round() as i8, ..Default::default() })
                            .show(ui, |ui| {
                                // Wrapped at about the fields' width, as the mockup draws it.
                                ui.set_max_width(440.);
                                ui.add(egui::Label::new(egui::RichText::new("Sends each track’s title, artist, album and length to lrclib.net, never the audio. Lyrics a file already has are kept. Off until you turn it on.").small()).wrap());
                            });
                        ui.separator();
                        let bytes = self.cache_bytes.get_or_insert_with(|| backend.cache_bytes());
                        ui.label(format!("Lookup cache   {:.2} MB", *bytes as f64 / 1e6));
                        if self.confirm_cache {
                            ui.label("Clear cached answers now? Future searches may need to download them again.");
                            ui.horizontal_wrapped(|ui| {
                                if ui.button("Cancel").clicked() { self.confirm_cache = false; }
                                if ui.button("Clear now").clicked() {
                                    backend.clear_cache();
                                    *bytes = backend.cache_bytes();
                                    self.confirm_cache = false;
                                }
                            });
                        } else if ui.button("Clear cache…").clicked() {
                            self.confirm_cache = true;
                        }
                    }
                }
            });
            });
        });
        ui.separator();
        let mut close = false;
        let mut save = false;
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                save = super::primary(ui, "Save and Close").clicked();
                close = ui.button("Cancel").clicked();
            });
        });
        if save {
            let mut next = s.clone();
            next.acoustid_api_key = next.acoustid_api_key.filter(|key| !key.trim().is_empty());
            for (name, path) in [
                ("Output folder", &next.output_folder),
                ("File naming", &next.file_naming),
            ] {
                if !relative(path) {
                    self.section = 0;
                    return Err(BackendError::other(format!("{name} needs a relative path such as Music/Albums. Use / between folders and avoid reserved names.")));
                }
            }
            backend.set_settings(next)?;
            close = true;
        }
        Ok(close)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_keeps_the_wifi_only_restriction() {
        let backend = hrx_ffi::api::fake_backend();
        let mut draft = backend.settings();
        draft.wifi_only = true;
        let mut view = SettingsView {
            draft: Some(draft),
            section: 3,
            confirm_clicks: false,
            confirm_cache: false,
            cache_bytes: None,
        };
        let ctx = egui::Context::default();
        let mut closed = false;
        assert!(crate::ui_test::click(&ctx, "Save and Close", |ui| {
            closed |= view.show(ui, backend.as_ref()).unwrap();
        }));
        assert!(closed);
        assert!(backend.settings().wifi_only);
    }
    #[test]
    fn folders_are_portable() {
        for path in ["Music", "Música/Albums", "Artist/Album (Year)/NN Title"] {
            assert!(relative(path), "{path}");
        }
        for path in [
            "",
            "/",
            "/tmp",
            "../out",
            "a/..",
            "a/./b",
            "a//b",
            "a/.. /b",
            "C:/out",
            r"C:\Music",
            r"\\share\file",
            "con.txt",
            "a/COM1",
            "nul",
            "x:stream",
            "Music/aux .mp3",
        ] {
            assert!(!relative(path), "{path}");
        }
    }
}
