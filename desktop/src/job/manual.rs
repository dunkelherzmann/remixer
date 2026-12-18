use super::{Backend, BackendError, SplitView, Ui};
use egui::{vec2, TextEdit};
use std::collections::BinaryHeap;

/// The width of a track number's place in the table, right-aligned in it.
const MANUAL_NUMBER: f32 = 24.;

pub(super) enum Action {
    Editing,
    Cancel,
    Applied,
}

pub(super) struct Draft {
    original: SplitView,
    count: String,
    // Both cells at a cut edit the same string, even while the user is typing.
    cuts: Vec<String>,
}

/// A row of the manual table, in points: the table's height is a whole number of them.
const MANUAL_ROW: f32 = 32.;

/// A cell of `size` with its contents left-aligned, `inset` points in.
fn left_cell(ui: &mut egui::Ui, size: egui::Vec2, inset: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(
        size,
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_size(size);
            ui.add_space(inset);
            add(ui);
        },
    );
}

fn stamp(ms: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        ms / 3600000,
        ms / 60000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

fn parse(text: &str) -> Option<u64> {
    fn number(part: &str) -> Option<u64> {
        part.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| part.parse().ok())
            .flatten()
    }
    let text = text.trim();
    let (whole, frac) = match text.split_once(['.', ',']) {
        Some((head, f)) if (1..=3).contains(&f.len()) => {
            (head, number(f)? * 10u64.pow(3 - f.len() as u32))
        }
        Some(_) => return None,
        None => (text, 0),
    };
    let mut parts = whole.rsplit(':');
    let seconds = number(parts.next()?)?;
    let minutes = number(parts.next()?)?;
    let total = if let Some(hours) = parts.next() {
        if minutes >= 60 || parts.next().is_some() {
            return None;
        }
        number(hours)?.checked_mul(60)?.checked_add(minutes)?
    } else {
        minutes
    };
    if seconds >= 60 {
        return None;
    }
    total.checked_mul(60000)?.checked_add(seconds * 1000 + frac)
}

impl Draft {
    pub(super) fn new(view: SplitView) -> Self {
        Self {
            count: (view.points.len() + 1).to_string(),
            cuts: view.points.iter().map(|p| stamp(p.at_ms)).collect(),
            original: view,
        }
    }

    #[cfg(feature = "pictures")]
    pub(super) fn invalid_sample(&mut self) {
        self.cuts[0] = "00:08:30.000".into();
    }

    fn boundaries(&self) -> Result<Vec<u64>, (usize, String)> {
        let mut last = 0;
        self.cuts
            .iter()
            .enumerate()
            .map(|(i, value)| {
                let at = parse(value).ok_or_else(|| {
                    (
                        i,
                        format!(
                            "Track {} needs an end time like 13:53.375 or 1:13:53.",
                            i + 1
                        ),
                    )
                })?;
                let upper = self
                    .cuts
                    .get(i + 1)
                    .and_then(|next| parse(next))
                    .filter(|&t| t > last && t < self.original.length_ms)
                    .unwrap_or(self.original.length_ms);
                if at <= last || at >= upper {
                    return Err((
                        i,
                        format!(
                            "Track {} must end after {} and before {}.",
                            i + 1,
                            stamp(last),
                            stamp(upper)
                        ),
                    ));
                }
                last = at;
                Ok(at)
            })
            .collect()
    }

    fn desired(&self) -> Option<usize> {
        self.count
            .trim()
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=9999).contains(n) && *n as u64 <= self.original.length_ms)
    }

    fn resize(&mut self, n: usize, mut times: Vec<u64>) {
        // Keep existing cuts. Split the longest remaining interval for each new row.
        if n <= times.len() + 1 {
            self.cuts.truncate(n - 1);
            return;
        }
        let mut spans = BinaryHeap::new();
        let mut start = 0;
        for end in times.iter().copied().chain([self.original.length_ms]) {
            spans.push((end - start, start));
            start = end;
        }
        while times.len() + 1 < n {
            let (len, begin) = spans.pop().unwrap();
            let at = begin + len / 2;
            spans.push((len / 2, begin));
            spans.push((len - len / 2, at));
            times.push(at);
        }
        times.sort_unstable();
        self.cuts = times.into_iter().map(stamp).collect();
    }
}

impl Draft {
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        b: &dyn Backend,
        id: u64,
    ) -> Result<Action, BackendError> {
        let duration = self.original.length_ms;
        let mut update = false;
        ui.horizontal(|ui| {
            let label = ui.strong("Number of tracks");
            let edit = ui
                .add_sized(
                    [68., ui.spacing().interact_size.y],
                    TextEdit::singleline(&mut self.count).id_salt((id, "count")),
                )
                .labelled_by(label.id);
            update = ui
                .button("Update")
                .on_hover_text("Add rows by splitting the longest tracks, or merge the last tracks")
                .clicked()
                || (edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(format!("Recording length   {}", stamp(duration)));
            });
        });
        let wanted = self.desired();
        if update {
            if let (Some(n), Ok(times)) = (wanted, self.boundaries()) {
                self.resize(n, times);
            }
        }
        let count = self.cuts.len() + 1;
        let invalid = self.boundaries().err().map(|e| e.0);
        let width = (ui.available_width() - 454.).max(105.);
        // A text field sets its text in by the button padding (theme.rs); fixed times and headings line up with it.
        let field = ui.spacing().button_padding.x;
        ui.add_space(6.);
        ui.horizontal(|ui| {
            for (name, w, inset) in [
                ("Track", width, 0.),
                ("Start", 143., field),
                ("End", 143., field),
                ("Length", 108., 0.),
            ] {
                left_cell(ui, vec2(w, 22.), inset, |ui| {
                    ui.label(egui::RichText::new(name).strong());
                });
            }
        });
        ui.separator();
        // Whole rows only, so no row is cut at the table's edges.
        let height = ((ui.available_height() - 101.) / MANUAL_ROW)
            .floor()
            .max(2.)
            * MANUAL_ROW;
        let spacing = ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 0.;
        egui::ScrollArea::vertical()
            .id_salt(("manual", id))
            .auto_shrink([false, false])
            .max_height(height)
            .show_rows(ui, MANUAL_ROW, count, |ui, range| {
                for row in range {
                    ui.horizontal(|ui| {
                        ui.set_height(MANUAL_ROW);
                        let title = self
                            .original
                            .segments
                            .get(row)
                            .filter(|_| count == self.original.segments.len())
                            .map(|s| s.title.as_str())
                            .unwrap_or("");
                        // The number right-aligned in its own place, as Release's are, so the numbers line up.
                        let label = format!("{}    {}", row + 1, title);
                        let number = (row + 1).to_string();
                        ui.allocate_ui_with_layout(
                            vec2(width, 28.),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 0.;
                                ui.allocate_ui_with_layout(
                                    vec2(MANUAL_NUMBER, 28.),
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| ui.label(number),
                                );
                                ui.add_space(14.);
                                ui.add(egui::Label::new(title).truncate());
                                ui.allocate_space(vec2(ui.available_width(), 28.));
                            },
                        )
                        .response
                        .on_hover_text(label);
                        for (edge, name) in [(row, "Start"), (row + 1, "End")] {
                            if edge == 0 || edge == count {
                                left_cell(ui, vec2(143., 28.), field, |ui| {
                                    ui.label(stamp(if edge == 0 { 0 } else { duration }));
                                });
                            } else {
                                let prompt = format!("Track {} {name}", row + 1);
                                let mut edit = TextEdit::singleline(&mut self.cuts[edge - 1])
                                    .id_salt((id, row, edge))
                                    .hint_text(&prompt);
                                if invalid == Some(edge - 1) {
                                    edit = edit.text_color(ui.visuals().error_fg_color);
                                }
                                let response = ui.add_sized([143., 28.], edit);
                                if response.gained_focus() {
                                    response.scroll_to_me(None);
                                }
                                if row == 0 && name == "End" {
                                    crate::theme::picture_field(ui, "manual-end", &response);
                                }
                                response.on_hover_text(prompt);
                            }
                        }
                        let at = |n: usize| {
                            if n == 0 {
                                Some(0)
                            } else if n == count {
                                Some(duration)
                            } else {
                                parse(&self.cuts[n - 1])
                            }
                        };
                        let length = at(row + 1)
                            .zip(at(row))
                            .and_then(|(end, start)| end.checked_sub(start));
                        ui.label(length.map(stamp).unwrap_or_else(|| "—".into()));
                    });
                }
            });
        ui.spacing_mut().item_spacing.y = spacing;
        ui.separator();
        let times = self.boundaries();
        let ready = wanted == Some(count) && times.is_ok();
        if let Err((_, message)) = &times {
            ui.colored_label(ui.visuals().error_fg_color, message);
        } else if wanted.is_none() {
            ui.colored_label(
                ui.visuals().error_fg_color,
                format!("Enter a track count from 1 to {}.", duration.min(9999)),
            );
        } else if wanted != Some(count) {
            ui.label(if wanted < Some(count) {
                "Update will merge the last tracks."
            } else {
                "Update will divide the longest tracks. Adjust the new times before applying."
            });
        } else {
            ui.label("Use mm:ss or hh:mm:ss.sss. Each end time also sets the next start.");
        }
        if b.settings().trim_silence {
            ui.label("Trim silence is on. Turn it off in Audio settings to keep exact lengths.");
        }
        let mut close = Action::Editing;
        ui.with_layout(
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| -> Result<(), BackendError> {
                ui.visuals_mut().disabled_alpha = 0.83;
                let apply = if ready {
                    crate::primary(ui, "Apply")
                } else {
                    ui.add_enabled(
                        false,
                        egui::Button::new("Apply").min_size(egui::vec2(125., 28.)),
                    )
                };
                if apply.clicked() && ready {
                    if let Ok(times) = times {
                        b.set_manual_cuts(id, self.original.clone(), times)?;
                        close = Action::Applied;
                    }
                }
                if ui
                    .add_sized([90., 28.], egui::Button::new("Cancel"))
                    .clicked()
                {
                    close = Action::Cancel;
                }
                Ok(())
            },
        )
        .inner?;
        Ok(close)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn draft(length_ms: u64) -> Draft {
        Draft::new(SplitView {
            length_ms,
            points: vec![],
            segments: vec![],
            can_undo: false,
            can_redo: false,
        })
    }

    /// The table shows whole rows at every window height, and the headings and the fixed first Start sit where the
    /// typed times' text starts (RC8f's Designer found a sliver of a fifth row at 760 × 520 and centred headings).
    #[test]
    fn whole_rows_and_left_aligned_headings() {
        let backend = hrx_ffi::api::fake_backend();
        let ctx = egui::Context::default();
        crate::theme::configure(&ctx);
        for height in (380..=620).step_by(9) {
            let mut d = Draft::new(backend.split(2).unwrap());
            d.resize(12, vec![]);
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
                    ui.set_max_size(vec2(700., height as f32));
                    d.show(ui, backend.as_ref(), 2).unwrap();
                });
                out.textures_delta.clear();
                output = Some(out);
            }
            let output = output.unwrap();
            let texts: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) => Some((t.galley.text().to_owned(), t.pos, s.clip_rect)),
                    _ => None,
                })
                .collect();
            let find = |text: &str| {
                texts
                    .iter()
                    .find(|(t, ..)| t == text)
                    .unwrap_or_else(|| panic!("at {height}: no {text:?}"))
            };
            let table = find("1").2;
            let rows = table.height() / MANUAL_ROW;
            assert!(
                (rows - rows.round()).abs() < 0.02,
                "at {height}: the table is {:.1} points, {rows:.2} rows",
                table.height()
            );
            let start = find("Start").1.x;
            let fixed = find("00:00:00.000").1.x;
            assert!(
                (start - fixed).abs() < 0.5,
                "at {height}: Start at {start:.1}, 00:00:00.000 at {fixed:.1}"
            );
            let end = find("End").1.x;
            let typed = find(&d.cuts[0]).1.x;
            assert!(
                (end - typed).abs() < 0.5,
                "at {height}: End at {end:.1}, the typed end at {typed:.1}"
            );
            let track = find("Track").1.x;
            assert!(
                track < find("1").1.x,
                "at {height}: Track at {track:.1} sits right of the numbers"
            );
        }
    }

    /// The Track column's numbers line up at their right edge, as Release's do (RC8 found them centred, zigzagging
    /// between one and two digits).
    #[test]
    fn track_numbers_line_up() {
        let backend = hrx_ffi::api::fake_backend();
        let mut d = Draft::new(backend.split(2).unwrap());
        d.resize(12, vec![]);
        let ctx = egui::Context::default();
        crate::theme::configure(&ctx);
        let mut draw = |ui: &mut Ui| {
            d.show(ui, backend.as_ref(), 2).unwrap();
        };
        crate::ui_test::frame(&ctx, vec![], &mut draw);
        let output = crate::ui_test::frame(&ctx, vec![], &mut draw);
        let mut rights = Vec::new();
        for n in 1..=12 {
            let number = n.to_string();
            let right = output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == number => {
                        Some(t.visual_bounding_rect())
                    }
                    _ => None,
                })
                .filter(|r| r.left() < 80.)
                .map(|r| r.right())
                .next();
            if let Some(right) = right {
                rights.push((n, right));
            }
        }
        assert!(
            rights.len() >= 9,
            "numbers 1 to 9 and a two-digit one show: {rights:?}"
        );
        assert!(
            rights.iter().any(|(n, _)| *n >= 10),
            "a two-digit number shows: {rights:?}"
        );
        let first = rights[0].1;
        for (n, right) in &rights {
            assert!(
                (right - first).abs() < 1.5,
                "track {n} ends at {right:.1}, track 1 at {first:.1}"
            );
        }
    }

    #[test]
    fn exact_times_in_album_or_clock_form() {
        for s in ["13:53.375", "00:13:53.375", "13:53,375"] {
            assert_eq!(parse(s), Some(833375));
        }
        assert_eq!(parse("73:01.5"), parse("1:13:01.500"));
        for at in [0, 1, 59999, 3600000, 1234567890, u64::MAX] {
            assert_eq!(parse(&stamp(at)), Some(at));
        }
        for s in [
            "",
            "3",
            "1:60",
            "1:-2",
            "0:60:00",
            "1:2:3:4",
            "1:2.0001",
            "1:2.",
            "999999999999999999:12",
        ] {
            assert_eq!(parse(s), None, "{s}");
        }
    }

    #[test]
    fn manual_count_uses_no_detected_gaps_and_keeps_cuts() {
        let mut d = draft(100001);
        d.resize(2, vec![]);
        d.cuts[0] = "0:30.010".into();
        d.resize(11, d.boundaries().unwrap());
        assert_eq!(d.cuts.len(), 10);
        let times = d.boundaries().unwrap();
        assert!(times.contains(&30010));
        d.resize(1, times);
        assert!(d.boundaries().unwrap().is_empty());
    }

    #[test]
    fn invalid_rows_block_apply() {
        let mut d = draft(10000);
        for n in ["", "0", "10000", "-2", "3.4"] {
            d.count = n.into();
            assert!(d.desired().is_none());
        }
        for t in ["0:00", "0:10", "0:11", "0:04", "0:03", "bad"] {
            d.cuts = vec!["0:04".into(), t.into()];
            assert!(d.boundaries().is_err());
        }
        d.cuts = vec!["0:09".into(), "0:07".into()];
        let (index, error) = d.boundaries().unwrap_err();
        assert_eq!(index, 0);
        assert!(error.contains("before 00:00:07.000"));
        d.resize(9999, vec![]);
        assert_eq!(d.boundaries().unwrap().len(), 9998);
    }
}
