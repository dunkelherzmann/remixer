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
    /// Each track's start after the first, as typed.
    cuts: Vec<String>,
    /// Set end times (§4): one typed end per track; a blank one follows the next start.
    ends_on: bool,
    ends: Vec<String>,
    /// The pictures' tour shows the last rows.
    at_bottom: bool,
}

/// The field a correction points at: a cut (Track `n + 2`'s Start) or a track's End.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Field {
    Start(usize),
    End(usize),
}

/// The checked times: the cuts, and each track's end before its next start (empty with Set end times off).
type Times = (Vec<u64>, Vec<Option<u64>>);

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
        // Point n's gap is where Track n + 1 ends; the view's end is the last track's.
        let mut ends: Vec<String> = view
            .points
            .iter()
            .map(|p| p.gap_from_ms.map(stamp).unwrap_or_default())
            .collect();
        ends.push(view.end_ms.map(stamp).unwrap_or_default());
        Self {
            count: (view.points.len() + 1).to_string(),
            cuts: view.points.iter().map(|p| stamp(p.at_ms)).collect(),
            ends_on: ends.iter().any(|e| !e.is_empty()),
            ends,
            at_bottom: false,
            original: view,
        }
    }

    #[cfg(feature = "pictures")]
    pub(super) fn invalid_sample(&mut self) {
        self.cuts[0] = "00:08:30.000".into();
    }

    /// Set end times on, Track 2 ending 4.5 s before Track 3 starts; with `invalid`, Track 2 ending after it.
    #[cfg(feature = "pictures")]
    pub(super) fn ends_sample(&mut self, invalid: bool, at_bottom: bool) {
        self.ends_on = true;
        self.at_bottom = at_bottom;
        if let Some(next) = self.cuts.get(1).and_then(|c| parse(c)) {
            self.ends[1] = stamp(if invalid { next + 2000 } else { next - 4500 });
        }
    }

    /// The typed starts, checked in order.
    fn starts(&self) -> Result<Vec<u64>, (Field, String)> {
        let length = self.original.length_ms;
        let mut last = 0;
        self.cuts
            .iter()
            .enumerate()
            .map(|(i, value)| {
                let track = i + 2;
                let at = parse(value).ok_or_else(|| {
                    (
                        Field::Start(i),
                        format!("Track {track} needs a start time like 13:53.375 or 1:13:53."),
                    )
                })?;
                let upper = self
                    .cuts
                    .get(i + 1)
                    .and_then(|next| parse(next))
                    .filter(|&t| t > last && t < length)
                    .unwrap_or(length);
                if at <= last || at >= upper {
                    return Err((
                        Field::Start(i),
                        format!(
                            "Track {track} must start after {} and before {}.",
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

    /// The starts and, with Set end times on, each track's end: blank, or at the next start, is none.
    fn times(&self) -> Result<Times, (Field, String)> {
        let cuts = self.starts()?;
        if !self.ends_on {
            return Ok((cuts, vec![]));
        }
        let length = self.original.length_ms;
        let ends = self
            .ends
            .iter()
            .enumerate()
            .map(|(row, value)| {
                if value.trim().is_empty() {
                    return Ok(None);
                }
                let start = if row == 0 { 0 } else { cuts[row - 1] };
                let next = cuts.get(row).copied().unwrap_or(length);
                let track = row + 1;
                let end = parse(value).ok_or_else(|| {
                    (
                        Field::End(row),
                        format!("Track {track} needs an end time like 13:53.375 or 1:13:53."),
                    )
                })?;
                if end <= start || end > next {
                    return Err((
                        Field::End(row),
                        format!(
                            "Track {track} must end after {} and no later than {}.",
                            stamp(start),
                            stamp(next)
                        ),
                    ));
                }
                Ok((end < next).then_some(end))
            })
            .collect::<Result<_, _>>()?;
        Ok((cuts, ends))
    }

    fn desired(&self) -> Option<usize> {
        self.count
            .trim()
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=9999).contains(n) && *n as u64 <= self.original.length_ms)
    }

    fn resize(&mut self, n: usize, mut times: Vec<u64>) {
        // A typed end stays with the track that starts where it did, while it still fits before the next start.
        let starts = |t: &[u64]| {
            std::iter::once(0)
                .chain(t.iter().copied())
                .collect::<Vec<_>>()
        };
        let kept: std::collections::HashMap<u64, String> = starts(&times)
            .into_iter()
            .zip(std::mem::take(&mut self.ends))
            .collect();
        if n <= times.len() + 1 {
            times.truncate(n - 1);
        } else {
            // Keep existing cuts. Split the longest remaining interval for each new row.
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
        }
        let starts = starts(&times);
        self.ends = starts
            .iter()
            .enumerate()
            .map(|(row, start)| {
                let next = starts
                    .get(row + 1)
                    .copied()
                    .unwrap_or(self.original.length_ms);
                kept.get(start)
                    .filter(|e| parse(e).is_none_or(|e| e <= next))
                    .cloned()
                    .unwrap_or_default()
            })
            .collect();
        self.cuts = times.into_iter().map(stamp).collect();
    }

    /// Track `row`'s start and its next start (the recording's end for the last), where they parse.
    fn bounds(&self, row: usize) -> (Option<u64>, Option<u64>) {
        let at = |n: usize| {
            if n == 0 {
                Some(0)
            } else if n == self.cuts.len() + 1 {
                Some(self.original.length_ms)
            } else {
                parse(&self.cuts[n - 1])
            }
        };
        (at(row), at(row + 1))
    }

    /// Track `row`'s typed end before its next start, when Set end times is on.
    fn end(&self, row: usize) -> Option<u64> {
        let (start, next) = self.bounds(row);
        self.ends_on
            .then(|| parse(&self.ends[row]))
            .flatten()
            .filter(|&e| start.is_some_and(|s| e > s) && next.is_some_and(|n| e < n))
    }
}

/// A line of the table: a track, or the gap after one (Set end times).
#[derive(Clone, Copy)]
enum Line {
    Track(usize),
    Gap(usize),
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
            ui.add_space(8.);
            let ends = ui
                .checkbox(&mut self.ends_on, "Set end times")
                .on_hover_text("Type an end for a track that stops before the next one starts");
            crate::theme::picture_field(ui, "manual-ends-box", &ends);
            if ends.changed() && !self.ends_on {
                // Turning it off drops the typed ends.
                self.ends.iter_mut().for_each(String::clear);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.ctx().content_rect().width() < 900. {
                    // Stacked in a compact window, so Set end times keeps its room.
                    ui.vertical(|ui| {
                        ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                            ui.spacing_mut().item_spacing.y = 0.;
                            ui.small("Recording length");
                            ui.label(stamp(duration));
                        });
                    });
                } else {
                    ui.label(format!("Recording length   {}", stamp(duration)));
                }
            });
        });
        let wanted = self.desired();
        if update {
            if let (Some(n), Ok(times)) = (wanted, self.starts()) {
                self.resize(n, times);
            }
        }
        let count = self.cuts.len() + 1;
        let invalid = self.times().err().map(|e| e.0);
        let width = (ui.available_width() - 454.).max(105.);
        // A text field sets its text in by the button padding (theme.rs); fixed times and headings line up with it.
        let field = ui.spacing().button_padding.x;
        ui.add_space(6.);
        ui.horizontal(|ui| {
            // The Length column stays put whether or not the End column shows.
            for (name, w, inset) in [
                ("Track", width, 0.),
                ("Start", 143., field),
                (if self.ends_on { "End" } else { "" }, 143., field),
                ("Length", 108., 0.),
            ] {
                left_cell(ui, vec2(w, 22.), inset, |ui| {
                    ui.label(egui::RichText::new(name).strong());
                });
            }
        });
        ui.separator();
        let lines: Vec<Line> = (0..count)
            .flat_map(|row| {
                let gap = self.end(row).map(|_| Line::Gap(row));
                std::iter::once(Line::Track(row)).chain(gap)
            })
            .collect();
        // Whole rows only, so no row is cut at the table's edges.
        let height = ((ui.available_height() - 121.) / MANUAL_ROW)
            .floor()
            .max(2.)
            * MANUAL_ROW;
        let spacing = ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 0.;
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt(("manual", id))
            .auto_shrink([false, false])
            .max_height(height);
        if self.at_bottom {
            scroll =
                scroll.vertical_scroll_offset((lines.len() as f32 * MANUAL_ROW - height).max(0.));
        }
        scroll.show_rows(ui, MANUAL_ROW, lines.len(), |ui, range| {
            for line in lines[range].iter().copied() {
                ui.horizontal(|ui| {
                    ui.set_height(MANUAL_ROW);
                    match line {
                        Line::Gap(row) => self.gap_row(ui, row, width),
                        Line::Track(row) => self.track_row(ui, id, row, width, field, invalid),
                    }
                });
            }
        });
        ui.spacing_mut().item_spacing.y = spacing;
        ui.separator();
        let times = self.times();
        let ready = wanted == Some(count) && times.is_ok();
        let typing = "Each track ends where the next one starts, so typing a start moves the previous track’s end.";
        let ends = if self.ends_on {
            "Type an End to end a track sooner. The time until the next start is left out."
        } else {
            "Turn on Set end times to end a track sooner. The time until the next start is left out."
        };
        // The hint area keeps the two hints' height, so Apply and Cancel stay put when an error replaces them.
        // Each label ends with one item spacing below it, so two hints take both spacings. Whole points, so both
        // states end on the same line whatever rounding the labels get.
        let font = egui::TextStyle::Body.resolve(ui.style());
        let wrap = ui.available_width();
        let hints = ui.fonts_mut(|f| {
            [typing, ends]
                .map(|t| {
                    f.layout(t.into(), font.clone(), egui::Color32::BLACK, wrap)
                        .size()
                        .y
                        .ceil()
                })
                .iter()
                .sum::<f32>()
        }) + 2. * ui.spacing().item_spacing.y;
        let top = ui.cursor().top();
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
            ui.label(typing);
            ui.label(ends);
        }
        ui.add_space((top + hints - ui.cursor().top()).max(0.));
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
                    if let Ok((cuts, ends)) = times {
                        b.set_manual_cuts(id, self.original.clone(), cuts, ends)?;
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

    /// The audio between Track `row`'s end and the next start: in no file.
    fn gap_row(&self, ui: &mut egui::Ui, row: usize, width: f32) {
        let rect =
            egui::Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), MANUAL_ROW));
        ui.painter()
            .rect_filled(rect.shrink2(vec2(0., 1.)), 0., ui.visuals().faint_bg_color);
        let length = self
            .end(row)
            .zip(self.bounds(row).1)
            .map(|(end, next)| next - end);
        left_cell(ui, vec2(width, 28.), MANUAL_NUMBER + 14., |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new("Gap, left out of every track")
                        .italics()
                        .weak(),
                )
                .truncate(),
            );
        });
        left_cell(ui, vec2(143., 28.), 0., |_| {});
        left_cell(ui, vec2(143., 28.), 0., |_| {});
        ui.label(egui::RichText::new(length.map(stamp).unwrap_or_default()).weak());
    }

    fn track_row(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        row: usize,
        width: f32,
        field: f32,
        invalid: Option<Field>,
    ) {
        let count = self.cuts.len() + 1;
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
        let error = ui.visuals().error_fg_color;
        // Start: the first is the recording's start.
        if row == 0 {
            left_cell(ui, vec2(143., 28.), field, |ui| {
                ui.label(stamp(0));
            });
        } else {
            let prompt = format!("Track {} Start", row + 1);
            let mut edit = TextEdit::singleline(&mut self.cuts[row - 1])
                .id_salt((id, row, "start"))
                .hint_text(&prompt);
            if invalid == Some(Field::Start(row - 1)) {
                edit = edit.text_color(error);
            }
            let response = ui.add_sized([143., 28.], edit);
            if response.gained_focus() {
                response.scroll_to_me(None);
            }
            if row == 1 {
                crate::theme::picture_field(ui, "manual-start", &response);
            }
            response.on_hover_text(prompt);
        }
        // End: with Set end times on, blank follows the next start, shown in grey.
        if self.ends_on {
            let prompt = format!("Track {} End", row + 1);
            let follows = self.bounds(row).1.map(stamp).unwrap_or_default();
            let mut edit = TextEdit::singleline(&mut self.ends[row])
                .id_salt((id, row, "end"))
                .hint_text(follows);
            if invalid == Some(Field::End(row)) {
                edit = edit.text_color(error);
            }
            let response = ui.add_sized([143., 28.], edit);
            if row == 1 {
                crate::theme::picture_field(ui, "manual-end", &response);
            }
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_label(prompt.clone()));
            if response.gained_focus() {
                response.scroll_to_me(None);
            }
            response.on_hover_text(prompt);
        } else {
            left_cell(ui, vec2(143., 28.), 0., |_| {});
        }
        let (start, next) = self.bounds(row);
        let length = self
            .end(row)
            .or(next)
            .zip(start)
            .and_then(|(end, start)| end.checked_sub(start));
        ui.label(length.map(stamp).unwrap_or_else(|| "—".into()));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn draft(length_ms: u64) -> Draft {
        Draft::new(SplitView {
            length_ms,
            points: vec![],
            end_ms: None,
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
            d.ends_on = true;
            d.ends[0] = "00:00:01.000".into();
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
            let typed = find(&d.ends[0]).1.x;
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
        d.resize(11, d.starts().unwrap());
        assert_eq!(d.cuts.len(), 10);
        let times = d.starts().unwrap();
        assert!(times.contains(&30010));
        d.resize(1, times);
        assert!(d.starts().unwrap().is_empty());
    }

    /// Apply and Cancel stay where they are when an error replaces the two hints (the Designer saw them move up).
    /// Cancel is measured: Apply is a different button when it is ready.
    #[test]
    fn apply_stays_put_when_an_error_shows() {
        let backend = hrx_ffi::api::fake_backend();
        let mut d = Draft::new(backend.split(2).unwrap());
        let ctx = egui::Context::default();
        crate::theme::configure(&ctx);
        let cancel = |d: &mut Draft| {
            let mut draw = |ui: &mut Ui| {
                d.show(ui, backend.as_ref(), 2).unwrap();
            };
            crate::ui_test::frame(&ctx, vec![], &mut draw);
            crate::ui_test::find(&crate::ui_test::frame(&ctx, vec![], &mut draw), "Cancel")
                .expect("Cancel is drawn")
                .y
        };
        let calm = cancel(&mut d);
        d.cuts[0] = "bad".into();
        assert!(d.times().is_err());
        let error = cancel(&mut d);
        assert!(
            (calm - error).abs() < 0.1,
            "Cancel at {calm:.1}, then {error:.1}"
        );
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
            assert!(d.starts().is_err());
        }
        d.cuts = vec!["0:09".into(), "0:07".into()];
        let (index, error) = d.starts().unwrap_err();
        assert_eq!(index, Field::Start(0));
        assert!(error.contains("Track 2 must start after 00:00:00.000 and before 00:00:07.000"));
        d.resize(9999, vec![]);
        assert_eq!(d.starts().unwrap().len(), 9998);
    }

    /// Set end times (§4): blank ends follow the next start, an end at the next start is none, an earlier one is
    /// kept, and a wrong one names its track; with the setting off no ends are sent.
    #[test]
    fn end_times_are_optional_and_checked() {
        let mut d = draft(60000);
        d.resize(3, vec![]);
        d.cuts = vec!["0:20".into(), "0:40".into()];
        d.ends = vec!["".into(), "0:35".into(), "0:50".into()];
        assert_eq!(d.times().unwrap(), (vec![20000, 40000], vec![]));
        d.ends_on = true;
        assert_eq!(
            d.times().unwrap(),
            (vec![20000, 40000], vec![None, Some(35000), Some(50000)])
        );
        d.ends[1] = "0:40".into();
        assert_eq!(d.times().unwrap().1, [None, None, Some(50000)]);
        for (bad, message) in [
            (
                "0:20",
                "Track 2 must end after 00:00:20.000 and no later than 00:00:40.000.",
            ),
            (
                "0:41",
                "Track 2 must end after 00:00:20.000 and no later than 00:00:40.000.",
            ),
            (
                "soon",
                "Track 2 needs an end time like 13:53.375 or 1:13:53.",
            ),
        ] {
            d.ends[1] = bad.into();
            assert_eq!(d.times().unwrap_err(), (Field::End(1), message.into()));
        }
        // Adding a track keeps the ends of tracks that start where they did, if they still fit.
        d.ends[1] = "0:35".into();
        d.resize(4, d.starts().unwrap());
        assert_eq!(d.cuts.len(), 3);
        assert_eq!(d.ends.len(), 4);
        assert_eq!(
            d.times().unwrap().1.iter().flatten().count(),
            1,
            "{:?}",
            d.ends
        );
        d.resize(1, d.starts().unwrap());
        assert_eq!(d.ends, [""]);
    }
}
