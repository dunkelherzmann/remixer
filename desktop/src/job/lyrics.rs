//! Lyrics from LRCLIB on the Tags step (§10.4; design/lyrics/layout.md rows 3-12): the Lyrics column, the changes
//! row, the footer count and the chooser.

use egui::{vec2, Color32, RichText, Sense, Stroke, Ui};
use hrx_core::model::{LyricsChoice, LyricsKind, LyricsView, TagSet};

/// The chooser, open for one Tags row: the song picked so far (None: No lyrics).
pub(super) struct Chooser {
    pub(super) track: usize,
    /// None until first shown, then opened on the song chosen before, else the best (first) one.
    pick: Option<Option<u64>>,
    /// Why the last Use was refused, shown above the buttons.
    pub(super) error: Option<String>,
}

impl Chooser {
    pub(super) fn open(track: usize) -> Self {
        Self {
            track,
            pick: None,
            error: None,
        }
    }
}

fn first_pick(view: &LyricsView) -> Option<u64> {
    match view.kind {
        LyricsKind::NoLyrics => None,
        _ => view.chosen.or(view.songs.first().map(|s| s.id)),
    }
}

/// What the chooser answered: keep it open, close it, or use a song (None: No lyrics).
pub(super) enum Answer {
    Open,
    Cancel,
    Use(Option<u64>),
}

pub(crate) const HOVER_SETTING: &str =
    "Find missing plain lyrics for each track on the Tags step. Unsure matches wait for your choice.";

fn songs(n: usize) -> String {
    format!("{n} song{}", if n == 1 { "" } else { "s" })
}

fn weak(ui: &Ui) -> Color32 {
    ui.visuals().weak_text_color()
}

/// A small cloud with a slash: LRCLIB didn't answer.
fn cloud_off(ui: &mut Ui, ink: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(14., 14.), Sense::hover());
    let p = ui.painter();
    let stroke = Stroke::new(1.2, ink);
    let c = rect.center();
    p.circle_stroke(c + vec2(-3., 1.5), 3., stroke);
    p.circle_stroke(c + vec2(1., -1.), 4., stroke);
    p.circle_stroke(c + vec2(4., 2.), 2.5, stroke);
    p.line_segment(
        [
            rect.left_top() + vec2(1., 1.),
            rect.right_bottom() - vec2(1., 1.),
        ],
        stroke,
    );
}

/// The Lyrics cell of a Tags row (rows 4, 5, 12): true when its button was clicked to open the chooser.
/// On the selected row the grey is the secondary ink, which keeps 4.5:1 on the selection fill (row 4).
pub(super) fn cell(ui: &mut Ui, view: &LyricsView, selected: bool) -> bool {
    let grey = if selected {
        crate::theme::muted_on(ui.visuals(), ui.visuals().selection.bg_fill)
    } else {
        weak(ui)
    };
    let plain = |ui: &mut Ui, text: &str, hover: Option<&str>, ink: Option<Color32>| {
        let mut rich = RichText::new(text);
        if let Some(ink) = ink {
            rich = rich.color(ink);
        }
        let r = ui.add(egui::Label::new(rich).truncate());
        if let Some(hover) = hover {
            r.on_hover_text(hover);
        }
    };
    let button = |ui: &mut Ui, text: String, hover: &str, ink: Option<Color32>| {
        let mut rich = RichText::new(text);
        if let Some(ink) = ink {
            rich = rich.color(ink);
        }
        let r = ui.add(egui::Button::new(rich).small().truncate());
        crate::theme::picture_field(ui, "lyrics-button", &r);
        r.on_hover_text(hover).clicked()
    };
    match view.kind {
        LyricsKind::Looking => {
            ui.add(egui::Spinner::new().size(12.));
            plain(ui, "Looking up lyrics…", None, Some(grey));
        }
        LyricsKind::Found => plain(ui, "Lyrics found", None, None),
        LyricsKind::Kept => plain(
            ui,
            "Keeps its own lyrics",
            Some("This file already has lyrics; they stay."),
            Some(grey),
        ),
        LyricsKind::Instrumental => plain(
            ui,
            "Instrumental",
            Some("LRCLIB marks this song as instrumental."),
            Some(grey),
        ),
        LyricsKind::NotFound => plain(
            ui,
            "No lyrics on LRCLIB",
            Some("LRCLIB has no lyrics for this title, artist and length."),
            Some(grey),
        ),
        LyricsKind::Unreachable => {
            cloud_off(ui, grey);
            let r = ui
                .add(egui::Label::new(RichText::new("LRCLIB not reached").color(grey)).truncate());
            crate::theme::picture_field(ui, "lyrics-unreachable", &r);
            r.on_hover_text(
                "lrclib.net didn't answer. Remixer tries again by itself; Write Tags writes this track without new lyrics.",
            );
        }
        LyricsKind::Choose => {
            let amber = ui.visuals().warn_fg_color;
            return button(
                ui,
                format!("Choose lyrics ({}) ›", songs(view.songs.len())),
                "LRCLIB has more than one song that may fit. Choose one, or No lyrics.",
                Some(amber),
            );
        }
        LyricsKind::Chosen => {
            return button(
                ui,
                "Lyrics chosen ›".into(),
                "Change the lyrics chosen for this track.",
                None,
            )
        }
        LyricsKind::NoLyrics => {
            return button(
                ui,
                "No lyrics (your choice) ›".into(),
                "You chose no lyrics for this track. Click to change.",
                None,
            )
        }
    }
    false
}

/// The Lyrics row of the changes list (row 6): the change, the new value and whether it is amber or grey.
pub(super) fn change(view: &LyricsView) -> Option<(&'static str, String, Option<bool>)> {
    let first = |song: Option<&LyricsChoice>| {
        song.and_then(|s| s.preview.lines().next().map(str::to_owned))
            .unwrap_or_default()
    };
    match view.kind {
        LyricsKind::Found => Some(("Add", first(view.songs.first()), None)),
        LyricsKind::Chosen => {
            let song = view.songs.iter().find(|s| Some(s.id) == view.chosen);
            Some(("Add", first(song), None))
        }
        LyricsKind::Choose => Some((
            "Waits",
            format!("Nothing until you choose ({})", songs(view.songs.len())),
            Some(true),
        )),
        LyricsKind::Unreachable => {
            Some(("Waits", "Not reached yet, tries again".into(), Some(false)))
        }
        _ => None,
    }
}

/// The count beside the buttons while any track is unsettled (row 7), as on Android's top bar, and its hover text;
/// `write` names the write button.
pub(super) fn footer(tracks: &[TagSet], write: &str) -> Option<(String, String)> {
    let kinds = || {
        tracks
            .iter()
            .filter_map(|t| t.lyrics.as_ref().map(|l| l.kind))
    };
    let waits = kinds().filter(|k| *k == LyricsKind::Choose).count();
    let looking = kinds()
        .filter(|k| matches!(k, LyricsKind::Looking | LyricsKind::Unreachable))
        .count();
    let wait = |n: usize| format!("{n} {} for lyrics", if n == 1 { "waits" } else { "wait" });
    let looks = |n: usize| format!("{n} still looking up");
    let count = match (waits, looking) {
        (0, 0) => return None,
        (w, 0) => wait(w),
        (0, l) => looks(l),
        (w, l) => format!("{} · {}", wait(w), looks(l)),
    };
    let them = if waits + looking == 1 { "it" } else { "them" };
    Some((count, format!("{write} writes {them} without new lyrics.")))
}

fn tag<'a>(t: &'a TagSet, field: &str) -> Option<&'a str> {
    let c = t.changes.iter().find(|c| c.field == field)?;
    c.new.as_deref().or(c.old.as_deref())
}

fn time_s(s: u64) -> String {
    format!("{}:{:02}", s / 60, s % 60)
}

/// "Same length as your track", or how much longer or shorter, amber when it differs.
pub(super) fn length_note(song_s: u32, track_ms: u64) -> (String, bool) {
    let diff = song_s as i64 - ((track_ms + 500) / 1000) as i64;
    match diff {
        0 => ("Same length as your track".into(), false),
        d if d > 0 => (format!("{d} s longer than your track"), true),
        d => (format!("{} s shorter than your track", -d), true),
    }
}

/// One radio card: true when clicked anywhere.
fn card(ui: &mut Ui, selected: bool, body: impl FnOnce(&mut Ui)) -> bool {
    let v = ui.visuals();
    let stroke = if selected {
        Stroke::new(2., v.hyperlink_color)
    } else {
        v.widgets.noninteractive.bg_stroke
    };
    let fill = if selected {
        v.selection.bg_fill
    } else {
        Color32::TRANSPARENT
    };
    let r = egui::Frame::new()
        .stroke(stroke)
        .fill(fill)
        .corner_radius(6.)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                let mut on = selected;
                ui.radio_value(&mut on, true, "");
                ui.vertical(body);
            });
        });
    let hit = ui.interact(r.response.rect, r.response.id.with("card"), Sense::click());
    hit.clicked()
}

/// The chooser dialog (rows 8-11).
pub(super) fn chooser(ctx: &egui::Context, open: &mut Chooser, t: &TagSet) -> Answer {
    let Some(view) = t.lyrics.as_ref() else {
        return Answer::Cancel;
    };
    let id = egui::Id::unique(("lyrics-chooser", open.track));
    let pick = open.pick.get_or_insert_with(|| first_pick(view));
    let area = egui::Modal::default_area(id).anchor(egui::Align2::CENTER_TOP, [0., 60.]);
    let modal = egui::Modal::new(id).area(area).show(ctx, |ui| {
        ui.set_width(520.);
        ui.heading(format!("Choose lyrics for {} {}", t.number, t.title));
        let mut own = vec![format!("Your track {}", time_s((t.length_ms + 500) / 1000))];
        own.extend(tag(t, "Artist").map(str::to_owned));
        own.extend(tag(t, "Album").map(str::to_owned));
        ui.label(own.join(" · "));
        ui.label(
            RichText::new(format!(
                "{} on LRCLIB, best first. Nothing is written until you choose.",
                songs(view.songs.len())
            ))
            .color(weak(ui)),
        );
        ui.add_space(4.);
        // The list ends on a whole card: when they don't all fit, its height stops at the last card that does
        // (from the cards' ends in the frame before; a dialog draws several frames before it settles).
        let tall = (ui.ctx().content_rect().height() - 260.).clamp(160., 520.);
        let ends_id = id.with("card-ends");
        let ends: Vec<f32> = ui.data(|d| d.get_temp(ends_id)).unwrap_or_default();
        let height = match ends.last() {
            Some(last) if *last > tall => ends
                .iter()
                .copied()
                .filter(|e| *e <= tall)
                .fold(0., f32::max)
                .max(tall.min(ends[0])),
            _ => tall,
        };
        egui::ScrollArea::vertical()
            .id_salt(id)
            .max_height(height)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.;
                let top = ui.min_rect().top();
                let mut ends = Vec::new();
                for s in &view.songs {
                    let picked = *pick == Some(s.id);
                    if card(ui, picked, |ui| {
                        ui.horizontal(|ui| {
                            ui.strong(&s.title);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(time_s(s.duration_s as u64));
                                },
                            );
                        });
                        let mut by = vec![s.artist.clone()];
                        by.extend(s.album.clone());
                        ui.label(by.join(" · "));
                        let (note, differs) = length_note(s.duration_s, t.length_ms);
                        let ink = if differs {
                            ui.visuals().warn_fg_color
                        } else {
                            weak(ui)
                        };
                        ui.label(RichText::new(note).color(ink));
                        if !s.preview.is_empty() {
                            egui::Frame::new()
                                .inner_margin(egui::Margin {
                                    left: 8,
                                    ..Default::default()
                                })
                                .show(ui, |ui| {
                                    let top = ui.cursor().min;
                                    for line in s.preview.lines().take(2) {
                                        ui.add(
                                            egui::Label::new(RichText::new(line).italics())
                                                .truncate(),
                                        );
                                    }
                                    let bottom = ui.min_rect().bottom();
                                    let x = top.x - 8.;
                                    ui.painter().line_segment(
                                        [egui::pos2(x, top.y), egui::pos2(x, bottom)],
                                        Stroke::new(2., weak(ui)),
                                    );
                                });
                        }
                    }) {
                        *pick = Some(s.id);
                    }
                    ends.push(ui.min_rect().bottom() - top);
                }
                if card(ui, pick.is_none(), |ui| {
                    ui.strong("No lyrics");
                    ui.label("Write this track without lyrics.");
                }) {
                    *pick = None;
                }
                ends.push(ui.min_rect().bottom() - top);
                ui.data_mut(|d| d.insert_temp(ends_id, ends));
            });
        ui.add_space(6.);
        if let Some(error) = &open.error {
            ui.label(RichText::new(error).color(ui.visuals().error_fg_color));
        }
        let mut answer = Answer::Open;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if crate::primary(ui, "Use")
                .on_hover_text("Write these lyrics with the other tags.")
                .clicked()
            {
                answer = Answer::Use(*pick);
            }
            if ui
                .button("Cancel")
                .on_hover_text("Leave this track as it was.")
                .clicked()
            {
                answer = Answer::Cancel;
            }
        });
        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            answer = Answer::Use(*pick);
        }
        answer
    });
    if modal.should_close() {
        return Answer::Cancel;
    }
    modal.inner
}

#[cfg(test)]
mod tests {
    use super::*;
    use hrx_core::model::TagChange;

    fn set(kinds: &[LyricsKind]) -> Vec<TagSet> {
        kinds
            .iter()
            .map(|k| TagSet {
                number: "1".into(),
                title: "T".into(),
                length_ms: 185_000,
                file_name: "f".into(),
                unmatched: false,
                changes: vec![TagChange {
                    field: "Artist".into(),
                    old: None,
                    new: Some("A".into()),
                }],
                stale_ids: false,
                lyrics: Some(LyricsView {
                    kind: *k,
                    songs: vec![],
                    chosen: None,
                }),
            })
            .collect()
    }

    #[test]
    fn the_footer_counts_waits_and_lookups_and_names_the_button() {
        use LyricsKind::*;
        assert_eq!(footer(&set(&[Found, Kept]), "Write Tags"), None);
        assert_eq!(
            footer(&set(&[Choose, Looking, Unreachable]), "Write Tags").unwrap(),
            (
                "1 waits for lyrics · 2 still looking up".to_string(),
                "Write Tags writes them without new lyrics.".into()
            )
        );
        assert_eq!(
            footer(&set(&[Looking, Looking]), "Split and Write Tags").unwrap(),
            (
                "2 still looking up".to_string(),
                "Split and Write Tags writes them without new lyrics.".into()
            )
        );
        assert_eq!(
            footer(&set(&[Choose, Choose]), "Write Tags").unwrap(),
            (
                "2 wait for lyrics".to_string(),
                "Write Tags writes them without new lyrics.".into()
            )
        );
        assert_eq!(
            footer(&set(&[Choose]), "Write Tags").unwrap().1,
            "Write Tags writes it without new lyrics."
        );
    }

    #[test]
    fn length_notes_say_same_longer_or_shorter() {
        assert_eq!(
            length_note(185, 185_200),
            ("Same length as your track".into(), false)
        );
        assert_eq!(
            length_note(199, 185_000),
            ("14 s longer than your track".into(), true)
        );
        assert_eq!(
            length_note(180, 185_000),
            ("5 s shorter than your track".into(), true)
        );
    }

    #[test]
    fn an_outage_waits_and_never_reads_as_no_lyrics() {
        let view = LyricsView {
            kind: LyricsKind::Unreachable,
            songs: vec![],
            chosen: None,
        };
        assert_eq!(
            change(&view),
            Some(("Waits", "Not reached yet, tries again".into(), Some(false)))
        );
    }
}
