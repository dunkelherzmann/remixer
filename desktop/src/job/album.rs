use super::*;
use egui::{Label, RichText};

fn difference(current: u64, album: Option<u64>) -> String {
    let Some(album) = album.filter(|_| current > 0) else {
        return "Unknown".into();
    };
    let diff = current.abs_diff(album);
    if diff == 0 {
        return "Same length".into();
    }
    let direction = if current > album { "longer" } else { "shorter" };
    format!("File is {} s {direction}", diff as f64 / 1000.)
}

fn line(ui: &mut Ui, text: &str, size: f32) {
    ui.add(Label::new(RichText::new(text).size(size).variation("wght", 680.)).truncate())
        .on_hover_text(text);
}

/// The height of as many whole 21-point rows as fit in `space` (at least one).
fn whole_rows(space: f32) -> f32 {
    (space / 21.).floor().max(1.) * 21.
}

fn album_row(
    ui: &mut Ui,
    number: &str,
    title: &str,
    length: &str,
    file: Option<&str>,
    header: bool,
) {
    ui.horizontal(|ui| {
        let remaining = ui.available_width()
            - if file.is_some() { 190. } else { 125. }
            - ui.spacing().item_spacing.x * if file.is_some() { 3. } else { 2. };
        let mut cell = |text: &str, width: f32, align| {
            let mut value = RichText::new(text);
            if header {
                value = value.variation("wght", 680.);
            }
            let layout = if align == egui::Align::Min {
                egui::Layout::left_to_right(egui::Align::Center)
            } else {
                egui::Layout::right_to_left(egui::Align::Center)
            };
            ui.allocate_ui_with_layout(vec2(width, 21.), layout, |ui| {
                ui.set_min_size(vec2(width, 21.));
                ui.add(Label::new(value).truncate())
            })
            .inner
            .on_hover_text(text);
        };
        cell(number, 45., egui::Align::Max);
        cell(title, remaining, egui::Align::Min);
        if let Some(value) = file {
            cell(value, 65., egui::Align::Max);
        }
        cell(length, 77., egui::Align::Max);
    });
}

impl JobView {
    pub(super) fn release(
        &mut self,
        ui: &mut Ui,
        b: &dyn Backend,
        real: Option<&Real>,
        job: &Job,
        view: hrx_ffi::api::CandidatesView,
    ) -> Result<(), BackendError> {
        let id = job.id;
        let long = job.kind == JobKind::SplitLongFile;
        let (artist, album) = self.hints.get_or_insert_with(|| {
            (
                view.hints.artist.map(|g| g.text).unwrap_or_default(),
                view.hints.album.map(|g| g.text).unwrap_or_default(),
            )
        });
        if self.edit_hints {
            let mut apply = false;
            ui.horizontal_wrapped(|ui| {
                for (name, value) in [("Artist", &mut *artist), ("Album", &mut *album)] {
                    let label = ui.label(name);
                    ui.add(egui::TextEdit::singleline(value).desired_width(135.))
                        .labelled_by(label.id);
                }
                apply = ui
                    .button("Apply Hints")
                    .on_hover_text("Search again using these names")
                    .clicked();
                if ui
                    .button("Cancel")
                    .on_hover_text("Discard these edits")
                    .clicked()
                {
                    self.edit_hints = false;
                }
            });
            if apply {
                b.set_hints(id, Some(artist.clone()), Some(album.clone()))?;
                self.release_id = None;
                self.compare = false;
                self.edit_hints = false;
            }
            if !self.edit_hints {
                self.hints = None;
                return Ok(());
            }
        }
        let chosen = self.release_id.as_ref().or(view.picked_release_id.as_ref());
        let index = view.candidates.iter().position(|c| {
            chosen.is_some_and(|s| {
                s == &c.release.id || c.versions.iter().any(|v| s == &v.release_id)
            })
        });
        let Some(c) = view.candidates.get(index.unwrap_or(0)) else {
            if !self.edit_hints
                && ui
                    .button("Edit Hints…")
                    .on_hover_text("Edit artist and album names")
                    .clicked()
            {
                self.edit_hints = true;
            }
            ui.label("No matching release. Check the names in Edit Hints and make sure online identification is on.");
            if long {
                ui.label(if job.cue_titles.is_some() {
                    "Use the cue sheet to review track times and save a tracklist."
                } else {
                    "Review the silence cuts and save a tracklist without an album."
                });
                ui.separator();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::primary(ui, "Next: check cuts").clicked() {
                        self.step = Some(Step::Split);
                    }
                });
            }
            return Ok(());
        };
        let r = &c.release;
        let selected = chosen.filter(|_| index.is_some()).unwrap_or(&r.id);
        let version = match real {
            Some(real) if selected != &r.id => Some(real.release_details(id, selected)?),
            _ => None,
        };
        let shown = version.as_ref().unwrap_or(r);
        let edition = details(
            shown.year,
            &shown.country,
            &shown.media,
            &shown.label,
            &shown.barcode,
        );
        let (heading, score) = version_score(
            index.unwrap_or(0),
            &r.id,
            Some(selected),
            c.score,
            job.release_id.as_deref(),
        );
        let mut choice = None;
        ui.horizontal(|ui| {
            crate::art(ui, shown.cover_url.as_deref(), 38.);
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 295.).max(120.));
                ui.spacing_mut().item_spacing.y = 1.;
                line(ui, &shown.artist, 16.);
                let subtitle = if shown.title == job.title {
                    edition.clone()
                } else {
                    format!("{}  ·  {edition}", shown.title)
                };
                ui.add(Label::new(&subtitle).truncate())
                    .on_hover_text(format!("{subtitle}  ·  {heading}  ·  {score}"));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let menu = ui
                    .menu_button("Other Releases…", |ui| {
                        ui.set_max_width(430.);
                        if ui
                            .checkbox(&mut self.compare, "Compare Lengths")
                            .on_hover_text("Show current lengths beside the album tracks")
                            .changed()
                        {
                            ui.close();
                        }
                        ui.separator();
                        egui::ScrollArea::vertical()
                            .max_height(225.)
                            .show(ui, |ui| {
                                for other in &view.candidates {
                                    let release = &other.release;
                                    ui.strong(format!(
                                        "{} · {} · {}/100",
                                        release.artist, release.title, other.score
                                    ));
                                    let mut pick = |key: &String, data: String| {
                                        if ui
                                        .selectable_label(
                                            key == selected,
                                            if data.is_empty() {
                                                "Unknown edition".into()
                                            } else {
                                                data
                                            },
                                        )
                                        .on_hover_text(
                                            "Preview this edition without changing cuts or tags",
                                        )
                                        .clicked()
                                    {
                                        choice = Some(key.clone());
                                        ui.close();
                                    }
                                    };
                                    pick(
                                        &release.id,
                                        details(
                                            release.year,
                                            &release.country,
                                            &release.media,
                                            &release.label,
                                            &release.barcode,
                                        ),
                                    );
                                    for v in
                                        other.versions.iter().filter(|v| v.release_id != release.id)
                                    {
                                        pick(
                                            &v.release_id,
                                            details(
                                                v.year, &v.country, &v.media, &v.label, &v.barcode,
                                            ),
                                        );
                                    }
                                }
                            });
                    })
                    .response
                    .on_hover_text("Compare lengths or preview another edition");
                crate::theme::picture_field(ui, "other-releases", &menu);
                if !self.edit_hints
                    && ui
                        .add(Button::new("Edit Hints…").min_size(vec2(115., 28.)))
                        .on_hover_text("Edit artist and album names")
                        .clicked()
                {
                    self.edit_hints = true;
                }
            });
        });
        if let Some(new) = choice {
            self.release_id = Some(new);
            return Ok(());
        }
        let tracks = &shown.tracks;
        let count = tracks.len();
        let complete = count > 0
            && tracks.iter().all(|t| t.length_ms > 0)
            && real.is_none_or(|backend| backend.complete_tracklist(id, &shown.id));
        let total = complete.then(|| tracks.iter().map(|t| t.length_ms).sum::<u64>());
        let current = job.files.iter().map(|f| f.length_ms).sum::<u64>();
        #[cfg(feature = "pictures")]
        let current = if self.album_sample {
            total.unwrap_or_default() + 4000
        } else {
            current
        };
        let fits = long
            && job.files.len() == 1
            && job.cue_titles.is_none()
            && complete
            && hrx_core::split::album_fits(current, tracks);
        let sections = if long {
            job.split_points.len() + 1
        } else {
            job.files.len()
        };
        let units = match (long, sections) {
            (true, 1) => "section",
            (true, _) => "sections",
            (false, 1) => "file",
            (false, _) => "files",
        };
        egui::Frame::new()
            .fill(ui.visuals().faint_bg_color)
            .inner_margin(10.)
            .corner_radius(6.)
            .show(ui, |ui| {
                ui.columns(3, |columns| {
                    columns[0].label(if long {
                        "Current cuts"
                    } else {
                        "Current files"
                    });
                    line(
                        &mut columns[0],
                        &format!("{sections} {units} · {}", time(current)),
                        15.,
                    );
                    columns[1].label("Album");
                    line(
                        &mut columns[1],
                        &format!(
                            "{} · {}",
                            crate::quantity(count as u32, "track", "tracks"),
                            total.map(time).unwrap_or_else(|| "—".into())
                        ),
                        15.,
                    );
                    columns[2].label("Difference");
                    let diff = difference(current, total);
                    line(
                        &mut columns[2],
                        &if long {
                            diff
                        } else {
                            diff.replace("File is", "Total is")
                        },
                        15.,
                    );
                });
            });
        let pairs = if self.compare {
            Some(b.compare_lengths(id, shown.id.clone())?)
        } else {
            None
        };
        // Whole rows only: the list never ends on part of a track.
        let height = whole_rows(ui.available_height() - 77.);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            ui.spacing_mut().interact_size.y = 21.;
            album_row(
                ui,
                "#",
                "Track",
                "Length",
                self.compare.then_some("File"),
                true,
            );
            egui::ScrollArea::vertical()
                .id_salt(("album", id, &shown.id))
                .auto_shrink([false, false])
                .max_height(height)
                .show(ui, |ui| {
                    let len = pairs.as_ref().map_or(count, Vec::len);
                    for i in 0..len {
                        let mut frame = egui::Frame::new();
                        if i % 2 == 0 {
                            frame = frame.fill(ui.visuals().faint_bg_color);
                        }
                        frame.show(ui, |ui| {
                            let duration = |ms: Option<u64>| {
                                ms.filter(|m| *m != 0)
                                    .map(time)
                                    .unwrap_or_else(|| "—".into())
                            };
                            if let Some(pairs) = &pairs {
                                let p = &pairs[i];
                                album_row(
                                    ui,
                                    &p.number,
                                    &p.title,
                                    &duration(p.release_ms),
                                    Some(&duration(p.file_ms)),
                                    false,
                                );
                            } else {
                                let t = &tracks[i];
                                album_row(
                                    ui,
                                    &t.number,
                                    &t.title,
                                    &duration(Some(t.length_ms)),
                                    None,
                                    false,
                                );
                            }
                        });
                    }
                });
        });
        ui.separator();
        let caption = if !long {
            "Preview tags before writing files."
        } else if fits {
            "Review split points before writing files."
        } else if job.cue_titles.is_some() {
            "Keeping cue sheet cuts."
        } else {
            "Keeping cuts. Album timings unavailable or totals differ."
        };
        let mut apply = None;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if fits {
                if crate::primary(
                    ui,
                    &format!(
                        "Split into {}",
                        crate::quantity(count as u32, "track", "tracks")
                    ),
                )
                .on_hover_text("Review the new cuts. Undo restores the previous cuts.")
                .clicked()
                {
                    apply = Some(true);
                }
                if ui
                    .button("Keep current cuts")
                    .on_hover_text("Use this album and review existing cuts")
                    .clicked()
                {
                    apply = Some(false);
                }
            } else if crate::primary(
                ui,
                if long {
                    "Next: check cuts"
                } else {
                    "Next: review tags"
                },
            )
            .on_hover_text("Use this release and continue to review")
            .clicked()
            {
                apply = Some(false);
            }
            ui.add(Label::new(caption).truncate())
                .on_hover_text(caption);
        });
        if let Some(split) = apply {
            self.advance_album(b, real, job, selected.clone(), split)?;
        }
        Ok(())
    }

    fn advance_album(
        &mut self,
        b: &dyn Backend,
        real: Option<&Real>,
        job: &Job,
        selected: String,
        split: bool,
    ) -> Result<(), BackendError> {
        let id = job.id;
        let long = job.kind == JobKind::SplitLongFile;
        // Picking again schedules a fresh match and discards manual corrections.
        if split || job.release_id.as_ref() != Some(&selected) {
            if let Some(real) = real.filter(|_| long) {
                real.choose_long_release(id, &selected, split)?;
            } else {
                b.use_release(id, selected)?;
            }
            self.track = 0;
            if long && job.tracklist_only {
                b.set_tracklist_only(id, false)?;
            }
        }
        if long && split {
            self.check_points();
        } else {
            // Only replacing boundaries invalidates the listener's current position.
            self.step = Some(if long { Step::Split } else { Step::Tags });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comparison_reports_direction_and_missing_lengths() {
        assert_eq!(difference(3005000, Some(3001000)), "File is 4 s longer");
        assert_eq!(difference(1000, Some(2500)), "File is 1.5 s shorter");
        assert_eq!(difference(0, None), "Unknown");
        assert_eq!(difference(1234, Some(1234)), "Same length");
    }

    #[test]
    fn unchanged_album_preserves_output_choice_and_manual_matches() {
        let backend = hrx_ffi::api::fake_backend();
        for (id, number, next) in [(2, "A2", Step::Split), (3, "2", Step::Tags)] {
            backend.match_to_track(id, 0, Some(number.into())).unwrap();
            let preview = backend.match_to_track(id, 1, None).unwrap();
            assert_eq!(preview.tracks[0].number, number);
            assert!(preview.tracks[1].unmatched);
            if next == Step::Split {
                backend.set_tracklist_only(id, true).unwrap();
            }
            let job = backend.job(id).unwrap();
            let mut view = JobView {
                step: Some(Step::Release),
                track: 1,
                ..Default::default()
            };
            if next == Step::Split {
                assert!(job.split_points.len() > 1);
                view.select_segment(job.split_points.len(), &job.split_points);
                view.cursor = Some(job.split_points.last().unwrap().at_ms + 100);
            }
            let position = (view.selected, view.segment, view.cursor);
            view.advance_album(
                backend.as_ref(),
                None,
                &job,
                job.release_id.clone().unwrap(),
                false,
            )
            .unwrap();
            assert_eq!(view.step, Some(next));
            assert_eq!(view.track, 1);
            assert_eq!((view.selected, view.segment, view.cursor), position);
            assert_eq!(backend.job(id).unwrap(), job);
            assert_eq!(backend.tag_preview(id).unwrap(), preview);
        }
    }

    #[test]
    fn no_album_match_offers_one_way_on_and_no_dead_end() {
        let backend = hrx_ffi::api::fake_backend_without_matches();
        for id in [1, 3] {
            assert!(backend.candidates(id).unwrap().candidates.is_empty());
            let long = backend.job(id).unwrap().kind == JobKind::SplitLongFile;
            let mut view = JobView {
                step: Some(Step::Release),
                ..Default::default()
            };
            let ctx = egui::Context::default();
            let output = crate::ui_test::frame(&ctx, vec![], &mut |ui| {
                view.show(ui, backend.as_ref(), None, id).unwrap();
            });
            let shown = |label| crate::ui_test::find(&output, label).is_some();
            assert!(
                shown("No matching release. Check the names in Edit Hints and make sure online identification is on."),
                "job {id}"
            );
            assert_eq!(shown("Next: check cuts"), long, "job {id}");
            assert!(
                !shown("Check cuts first") && !shown("Review cuts"),
                "job {id}"
            );
            assert!(!shown("Review Tags"), "job {id}");
            assert!(shown("Edit Hints…"), "job {id}");
        }
    }

    #[test]
    fn applying_hints_forgets_the_previous_selection() {
        let backend = hrx_ffi::api::fake_backend();
        let candidates = backend.candidates(1).unwrap().candidates;
        let mut view = JobView {
            step: Some(Step::Release),
            release_id: Some(candidates[1].release.id.clone()),
            edit_hints: true,
            ..Default::default()
        };
        let ctx = egui::Context::default();
        assert!(crate::ui_test::click(&ctx, "Apply Hints", |ui| {
            view.show(ui, backend.as_ref(), None, 1).unwrap();
        }));
        assert_eq!(view.release_id, None);
        assert!(!view.edit_hints);
    }

    #[test]
    fn cuts_can_be_reviewed_before_picking_an_album() {
        let backend = hrx_ffi::api::fake_backend();
        let before = backend.job(1).unwrap();
        assert!(before.release_id.is_none());
        assert!(backend.candidates(1).unwrap().candidates.len() > 1);
        let mut view = JobView::default();
        let ctx = egui::Context::default();
        let mut frame = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    view.show(ui, backend.as_ref(), None, 1).unwrap();
                },
            );
            output.textures_delta.clear();
            output
        };
        let output = frame(vec![]);
        let pos = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "Check cuts first" => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap();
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
        assert_eq!(backend.job(1).unwrap(), before);
    }
}
