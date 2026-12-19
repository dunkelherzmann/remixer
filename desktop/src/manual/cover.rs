//! Edit Tags… ▸ Search Cover… (design/manual-tagging/desktop.png, layout.md rows 22–25): one card per edition the
//! draft's artist and album find, each with its front cover's thumbnail from the Cover Art Archive, the current cover
//! first. Use Cover takes the picked picture once, at Settings' cover art size; if that fails the cover stays.
use egui::{vec2, Button, Context, RichText, TextEdit, TextureHandle, Ui};
use hrx_core::model::CoverSize;
use hrx_core::musicbrainz::search::{Edition, Page, Query};
use hrx_ffi::api::{Backend, BackendError};
use std::sync::{mpsc, Arc};

pub enum Outcome {
    Open,
    Cancel,
    Taken,
    /// The picture couldn't be taken: the cover stays, and the editor says so.
    Failed(String),
}

enum Event {
    Found(Result<Option<Page>, BackendError>),
    /// An edition's thumbnail: Ok(None) when it has no front cover.
    Thumb(usize, Result<Option<Vec<u8>>, BackendError>),
    Taken(Result<bool, BackendError>),
}

enum Thumb {
    Loading,
    None,
    Failed,
    Shown(TextureHandle),
}

struct Card {
    edition: Edition,
    thumb: Thumb,
}

/// The current cover's card: its picture, which songs have it, its size and format, and how many songs a new one sets.
pub struct Current {
    pub texture: Option<TextureHandle>,
    pub source: String,
    pub size: String,
    pub songs: usize,
}

pub struct CoverSearch {
    job: u64,
    backend: Arc<dyn Backend>,
    terms: Query,
    /// Edit Terms… open: the artist and album boxes in place of the terms line.
    editing: bool,
    current: Current,
    cards: Vec<Card>,
    /// The picked card; None is the current cover.
    picked: Option<usize>,
    events: mpsc::Receiver<Event>,
    send: mpsc::Sender<Event>,
    searching: bool,
    taking: bool,
    error: Option<String>,
    /// The tour scrolls its failed thumbnail's row to the top and keeps it there, while the other thumbnails load
    /// and change the rows' heights, until the cards are scrolled by hand.
    reveal: bool,
    /// Where each row of cards ended last frame (from the top of the cards), where the failed card's row began,
    /// and how far the cards are scrolled: the area ends on a whole row.
    card_rows: (Vec<f32>, Option<f32>, f32),
}

pub fn size_name(s: CoverSize) -> &'static str {
    match s {
        CoverSize::Px250 => "250 px",
        CoverSize::Px500 => "500 px",
        CoverSize::Px1200 => "1200 px",
        CoverSize::Original => "Original",
    }
}

fn size_note(s: CoverSize) -> String {
    let px = match s {
        CoverSize::Px250 => Some(250),
        CoverSize::Px500 => Some(500),
        CoverSize::Px1200 => Some(1200),
        CoverSize::Original => None,
    };
    match px {
        Some(n) => format!("scaled to fit {n} × {n}"),
        None => "embedded as it is".into(),
    }
}

impl CoverSearch {
    pub fn new(
        job: u64,
        backend: Arc<dyn Backend>,
        ctx: &Context,
        terms: Query,
        current: Current,
    ) -> CoverSearch {
        let (send, events) = mpsc::channel();
        let mut s = CoverSearch {
            job,
            backend,
            terms,
            editing: false,
            reveal: false,
            card_rows: (Vec::new(), None, 0.),
            current,
            cards: Vec::new(),
            picked: None,
            events,
            send,
            searching: true,
            taking: false,
            error: None,
        };
        s.search(ctx);
        s
    }

    /// Asks for the editions of the terms. A new channel, so an earlier search's thumbnails don't land on these cards.
    fn search(&mut self, ctx: &Context) {
        (self.send, self.events) = mpsc::channel();
        self.cards.clear();
        self.picked = None;
        self.error = None;
        self.searching = true;
        self.spawn(ctx, |b, job, q| {
            vec![Event::Found(b.manual_search(job, q, 0))]
        });
    }

    fn spawn(
        &self,
        ctx: &Context,
        f: impl FnOnce(&dyn Backend, u64, Query) -> Vec<Event> + Send + 'static,
    ) {
        let (b, send, ctx, job, q) = (
            self.backend.clone(),
            self.send.clone(),
            ctx.clone(),
            self.job,
            self.terms.clone(),
        );
        std::thread::spawn(move || {
            for e in f(b.as_ref(), job, q) {
                let _ = send.send(e);
            }
            ctx.request_repaint();
        });
    }

    fn thumb(&self, ctx: &Context, i: usize) {
        let id = self.cards[i].edition.id.clone();
        let (b, send, ctx, job) = (
            self.backend.clone(),
            self.send.clone(),
            ctx.clone(),
            self.job,
        );
        std::thread::spawn(move || {
            let _ = send.send(Event::Thumb(i, b.manual_cover_thumbnail(job, id, None)));
            ctx.request_repaint();
        });
    }

    fn poll(&mut self, ctx: &Context) -> Option<Outcome> {
        while let Ok(e) = self.events.try_recv() {
            match e {
                Event::Found(r) => {
                    self.searching = false;
                    match r {
                        Ok(Some(page)) => {
                            self.cards = page
                                .editions
                                .into_iter()
                                .map(|edition| Card {
                                    edition,
                                    thumb: Thumb::Loading,
                                })
                                .collect();
                            if self.cards.is_empty() {
                                self.error = Some(
                                    "No editions found for these terms. Search MusicBrainz… to change them."
                                        .into(),
                                );
                            }
                            for i in 0..self.cards.len() {
                                self.thumb(ctx, i);
                            }
                        }
                        Ok(None) => {}
                        Err(e) => {
                            self.error =
                                Some(super::search::failed(&e, "The cover is kept as it was."))
                        }
                    }
                }
                Event::Thumb(i, r) => {
                    let thumb = match r {
                        Ok(Some(bytes)) => match crate::artwork::decode(bytes) {
                            Some(image) => Thumb::Shown(ctx.load_texture(
                                format!("cover-card-{}-{i}", self.job),
                                image,
                                Default::default(),
                            )),
                            None => Thumb::Failed,
                        },
                        Ok(None) => Thumb::None,
                        Err(_) => Thumb::Failed,
                    };
                    if let Some(c) = self.cards.get_mut(i) {
                        c.thumb = thumb;
                    }
                }
                Event::Taken(r) => {
                    self.taking = false;
                    return Some(match r {
                        Ok(true) => Outcome::Taken,
                        Ok(false) => {
                            Outcome::Failed(
                                "Download failed. The cover is kept as it was. Try Search Cover… again."
                                    .into(),
                            )
                        }
                        Err(e) => Outcome::Failed(format!(
                            "Download failed: {}. The cover is kept as it was. Try Search Cover… again.",
                            super::search::said(&e)
                        )),
                    });
                }
            }
        }
        None
    }

    /// "Thumbnails · 4 of 5 loaded, 1 failed".
    fn state(&self) -> String {
        if self.searching {
            return "Asking MusicBrainz…".into();
        }
        // No editions (none found, or the search failed): the message says why, so no count.
        if self.cards.is_empty() {
            return String::new();
        }
        let with = self
            .cards
            .iter()
            .filter(|c| !matches!(c.thumb, Thumb::None))
            .count();
        let loaded = self
            .cards
            .iter()
            .filter(|c| matches!(c.thumb, Thumb::Shown(_)))
            .count();
        let failed = self
            .cards
            .iter()
            .filter(|c| matches!(c.thumb, Thumb::Failed))
            .count();
        let mut s = format!("Thumbnails · {loaded} of {with} loaded");
        if failed > 0 {
            s += &format!(", {failed} failed");
        }
        s
    }

    pub fn show(&mut self, ui: &mut Ui) -> Outcome {
        let ctx = ui.ctx().clone();
        if let Some(o) = self.poll(&ctx) {
            return o;
        }
        let loading = self.searching
            || self.taking
            || self.cards.iter().any(|c| matches!(c.thumb, Thumb::Loading));
        if loading {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        let fronts = self
            .cards
            .iter()
            .filter(|c| !matches!(c.thumb, Thumb::None | Thumb::Loading))
            .count();
        let n = self.cards.len();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Search Cover").strong().size(15.));
            ui.label(
                RichText::new(format!(
                    "Front covers of the editions that match. The one you use goes on {}.",
                    super::model::songs(self.current.songs)
                ))
                .weak(),
            );
        });
        if self.editing {
            let mut go = false;
            ui.horizontal(|ui| {
                for (label, text) in [
                    ("Artist", &mut self.terms.artist),
                    ("Album", &mut self.terms.album),
                ] {
                    ui.label(label);
                    let r = ui.add(TextEdit::singleline(text).desired_width(200.));
                    go |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                }
                go |= ui
                    .add_enabled_ui(!self.searching, |ui| crate::primary(ui, "Search"))
                    .inner
                    .on_hover_text("Find the editions of these terms; only what you submit is sent")
                    .clicked();
            });
            if go && !self.searching {
                self.editing = false;
                self.search(&ctx);
            }
        } else {
            let terms = [("Artist", &self.terms.artist), ("Album", &self.terms.album)]
                .iter()
                .filter(|(_, v)| !v.trim().is_empty())
                .map(|(_, v)| v.trim().to_string())
                .collect::<Vec<_>>()
                .join(" · ");
            // No editions (none found, or the search failed): the message says why, so no count.
            let line = if n == 0 {
                terms
            } else if loading {
                // The front count waits for the thumbnails.
                format!(
                    "{terms} · {n} edition{} · loading covers…",
                    if n == 1 { "" } else { "s" }
                )
            } else {
                format!(
                    "{terms} · {n} edition{}, {fronts} with a front cover",
                    if n == 1 { "" } else { "s" }
                )
            };
            ui.horizontal(|ui| {
                ui.label(RichText::new(line).weak());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(!self.searching, Button::new("Edit Terms…"))
                        .on_hover_text("Change the artist or album and search again")
                        .clicked()
                    {
                        self.editing = true;
                    }
                });
            });
        }
        ui.separator();
        let mut retry = None;
        // The footer below (Embed at, a message line, the buttons) keeps its height; the cards scroll in the rest,
        // their pictures smaller where a whole card would not fit.
        let height = (ui.available_height() - 110.).max(120.);
        // A whole card (picture over its text) needs its picture's side plus 104 points; below a 120-point picture
        // the cards turn sideways, a small picture beside the text.
        let side = if height < 224. {
            SIDEWAYS
        } else {
            (height - 104.).min(150.)
        };
        // The tour's failed thumbnail: its row is scrolled to the top once, so a compact window shows it whole.
        let (bottoms, failed, offset) = &self.card_rows;
        let reveal = failed.filter(|_| self.reveal);
        let offset = reveal.unwrap_or(*offset);
        let fit = super::search::whole_rows(&(bottoms.clone(), offset), height);
        let mut area = egui::ScrollArea::vertical()
            .id_salt(("cover-cards", self.job))
            .max_height(fit)
            .min_scrolled_height(fit)
            .auto_shrink([false, true])
            // No glide after the reveal: the area's height follows the offset, so a glide would leave a sliver.
            .animated(false);
        if let Some(y) = reveal {
            area = area.vertical_scroll_offset(y);
        }
        let mut rects = Vec::new();
        let mut failed = None;
        let shown = area.show(ui, |ui| {
            let top = ui.min_rect().top();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(12., 12.);
                let c = &self.current;
                let size = if c.texture.is_none() && c.size.is_empty() {
                    "No picture".to_string()
                } else {
                    c.size.clone()
                };
                let (picked, _, current) = card(
                    ui,
                    side,
                    self.picked.is_none(),
                    true,
                    c.texture.as_ref(),
                    "Current cover",
                    &c.source,
                    (&size, false),
                    false,
                    if c.size.is_empty() {
                        "No picture"
                    } else {
                        "Not loaded"
                    },
                );
                rects.push(current.rect.y_range());
                if picked {
                    self.picked = None;
                }
                for (i, c) in self.cards.iter().enumerate() {
                    let (texture, size, warn, pickable) = match &c.thumb {
                        Thumb::Shown(t) => (Some(t), "Size not given", false, true),
                        Thumb::Loading => (None, "Loading cover…", false, false),
                        Thumb::None => (None, "No front cover", true, false),
                        Thumb::Failed => (None, "Download failed", true, false),
                    };
                    let (clicked, again, r) = card(
                        ui,
                        side,
                        self.picked == Some(i),
                        pickable,
                        texture,
                        &edition_name(&c.edition),
                        "Cover Art Archive",
                        (size, warn),
                        matches!(c.thumb, Thumb::Failed),
                        match c.thumb {
                            Thumb::None => "No picture",
                            Thumb::Loading => "Loading…",
                            _ => "Not loaded",
                        },
                    );
                    if clicked && pickable {
                        self.picked = Some(i);
                    }
                    if i == 0 {
                        crate::theme::picture_field(ui, "cover-card", &r);
                    }
                    if matches!(c.thumb, Thumb::Failed) {
                        failed.get_or_insert(r.rect.top() - top);
                    }
                    rects.push(r.rect.y_range());
                    if again {
                        retry = Some(i);
                    }
                }
            });
            rects
                .iter_mut()
                .for_each(|r| *r = egui::Rangef::new(r.min - top, r.max - top));
        });
        // A row's bottom is its tallest card's; a card starts a row where its top is below every earlier one.
        let mut rows: Vec<(f32, f32)> = Vec::new();
        for r in &rects {
            match rows.last_mut() {
                Some(last) if r.min < last.1 => {
                    // A taller card beside a shorter one starts above it: the row starts at its highest card.
                    last.0 = last.0.min(r.min);
                    last.1 = last.1.max(r.max);
                }
                _ => rows.push((r.min, r.max)),
            }
        }
        let failed =
            failed.and_then(|f| rows.iter().find(|r| r.0 <= f + 0.5 && f < r.1).map(|r| r.0));
        let offset = shown.state.clamped_offset().y;
        // Held until the cards are scrolled by hand: a one-time scroll left a sliver of the row above once a later
        // thumbnail changed the rows' heights.
        let by_hand =
            ui.input(|i| i.smooth_scroll_delta.y != 0. || i.pointer.is_decidedly_dragging());
        if reveal.is_some()
            && (failed.is_none()
                || (by_hand
                    && shown
                        .inner_rect
                        .contains(ui.input(|i| i.pointer.hover_pos()).unwrap_or_default())))
        {
            self.reveal = false;
        }
        self.card_rows = (rows.iter().map(|r| r.1).collect(), failed, offset);
        if let Some(i) = retry {
            self.cards[i].thumb = Thumb::Loading;
            self.thumb(&ctx, i);
        }
        ui.separator();
        // Embed at: Settings' cover art size.
        let mut settings = self.backend.settings();
        ui.horizontal(|ui| {
            ui.label("Embed at");
            let before = settings.cover_size;
            egui::ComboBox::from_id_salt(("embed-at", self.job))
                .selected_text(size_name(settings.cover_size))
                .show_ui(ui, |ui| {
                    for s in [
                        CoverSize::Px250,
                        CoverSize::Px500,
                        CoverSize::Px1200,
                        CoverSize::Original,
                    ] {
                        ui.selectable_value(&mut settings.cover_size, s, size_name(s));
                    }
                })
                .response
                .on_hover_text("Settings’ cover art size: it counts for every job not yet written");
            ui.add(
                egui::Label::new(RichText::new(size_note(settings.cover_size)).weak()).truncate(),
            );
            if settings.cover_size != before {
                if let Err(e) = self.backend.set_settings(settings.clone()) {
                    self.error = Some(e.to_string());
                }
            }
        });
        let warn = ui.visuals().warn_fg_color;
        ui.label(match &self.error {
            Some(e) => RichText::new(format!("⚠  {e}")).color(warn).strong(),
            None => RichText::new(""),
        });
        let mut outcome = Outcome::Open;
        let state = self.state();
        ui.horizontal(|ui| {
            // The buttons first, from the right; the state takes what is left, cut short, whole on hover.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let picked = self.picked;
                let use_cover = ui
                    .add_enabled_ui(!self.taking, |ui| crate::primary(ui, "Use Cover"))
                    .inner
                    .on_hover_text(
                        "Download this picture once and use it on the ticked songs; if the download fails, the current cover stays",
                    );
                if use_cover.clicked() {
                    match picked {
                        None => outcome = Outcome::Cancel,
                        Some(i) => {
                            self.taking = true;
                            let id = self.cards[i].edition.id.clone();
                            self.spawn(&ctx, move |b, job, _| {
                                vec![Event::Taken(b.take_manual_cover(job, id, None))]
                            });
                        }
                    }
                }
                if ui
                    .add(Button::new("Cancel").min_size(vec2(92., 28.)))
                    .on_hover_text("Keep the current cover")
                    .clicked()
                {
                    outcome = Outcome::Cancel;
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    if loading {
                        ui.spinner();
                    }
                    ui.add(egui::Label::new(RichText::new(&state).weak()).truncate());
                });
            });
        });
        outcome
    }
}

/// A sideways card's picture side and the card's width, for a window too short for whole cards.
const SIDEWAYS: f32 = 72.;
const SIDEWAYS_WIDTH: f32 = 210.;

/// An edition as a card names it: country and year, then format ("NO 2019 · CD"), else its title.
fn edition_name(e: &Edition) -> String {
    let place = [e.country.clone(), e.year.map(|y| y.to_string())]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    let name = [Some(place).filter(|p| !p.is_empty()), e.format.clone()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    if name.is_empty() {
        e.title.clone()
    } else {
        name
    }
}

/// A number keeps its unit on its line ("48 KB", "12" Vinyl").
fn whole(t: &str) -> String {
    t.replace(" KB", "\u{a0}KB")
        .replace(" MB", "\u{a0}MB")
        .replace("\" ", "\"\u{a0}")
}

/// One card: the picture, a radio with the edition, its source, then its size (amber when there is no picture to
/// take, with Try Again under a failed download). Returns (clicked, Try Again clicked, the card).
#[allow(clippy::too_many_arguments)]
fn card(
    ui: &mut Ui,
    side: f32,
    on: bool,
    pickable: bool,
    texture: Option<&TextureHandle>,
    title: &str,
    source: &str,
    size: (&str, bool),
    retry: bool,
    blank: &str,
) -> (bool, bool, egui::Response) {
    let mut again = false;
    let frame = egui::Frame::group(ui.style())
        .stroke(if on {
            egui::Stroke::new(2., ui.visuals().selection.stroke.color)
        } else {
            ui.visuals().widgets.noninteractive.bg_stroke
        })
        .corner_radius(8.)
        .inner_margin(8.);
    let sideways = side <= SIDEWAYS;
    // A frame is laid out where the row's cursor is, so a card that would not fit starts the next row itself.
    let outer = if sideways { SIDEWAYS_WIDTH } else { side + 20. } + 2. * 8. + 2.;
    if ui.available_size_before_wrap().x < outer && ui.cursor().left() > ui.max_rect().left() {
        ui.end_row();
    }
    let picture = |ui: &mut Ui, width: f32| {
        let (rect, _) = ui.allocate_exact_size(vec2(width, side), egui::Sense::hover());
        let rect = egui::Rect::from_center_size(rect.center(), vec2(side, side));
        match texture {
            Some(t) => {
                egui::Image::new(t)
                    .fit_to_exact_size(rect.size())
                    .corner_radius(4.)
                    .paint_at(ui, rect);
            }
            None => {
                ui.painter()
                    .rect_filled(rect, 4., ui.visuals().faint_bg_color);
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    blank,
                    egui::FontId::proportional(12.),
                    ui.visuals().weak_text_color(),
                );
            }
        }
    };
    let mut text = |ui: &mut Ui| {
        ui.add_enabled_ui(pickable, |ui| {
            ui.radio(on, RichText::new(whole(title)).strong())
                .on_hover_text(title)
        });
        ui.label(RichText::new(source).small().weak());
        let note = RichText::new(whole(size.0)).small();
        let note = if size.1 {
            note.color(ui.visuals().warn_fg_color)
        } else {
            note.weak()
        };
        let mut try_again = |ui: &mut Ui| {
            again = ui
                .add(Button::new("Try Again").min_size(vec2(0., 26.)))
                .on_hover_text("Download the thumbnail again")
                .clicked();
        };
        // Try Again on its own line under the note, the same on every system.
        ui.label(note);
        if retry {
            try_again(ui);
        }
    };
    let r = frame.show(ui, |ui| {
        // The card's own lines sit closer than the 12 points between cards.
        ui.spacing_mut().item_spacing.y = 6.;
        if sideways {
            ui.set_width(SIDEWAYS_WIDTH);
            ui.horizontal_top(|ui| {
                picture(ui, side);
                ui.vertical(|ui| text(ui));
            });
        } else {
            let width = side + 20.;
            ui.set_width(width);
            ui.vertical(|ui| {
                picture(ui, width);
                text(ui);
            });
        }
    });
    let pick = ui.interact(
        r.response.rect,
        r.response.id.with("pick"),
        egui::Sense::click(),
    );
    let pick = if pickable {
        pick.on_hover_text("Choose this cover")
    } else {
        pick
    };
    (pick.clicked(), again, pick)
}

#[cfg(any(test, feature = "pictures"))]
impl CoverSearch {
    /// Waits for the search and the thumbnails (the tour's fake answers at once).
    pub fn settle(&mut self, ctx: &Context) {
        for _ in 0..500 {
            self.poll(ctx);
            if !self.searching && !self.cards.iter().any(|c| matches!(c.thumb, Thumb::Loading)) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    /// The tour's states the fake can't reach: the last card's thumbnail failed (Try Again), every thumbnail still
    /// loading, or the search refused.
    pub fn picture(&mut self, thumb_failed: bool, loading: bool, refused: Option<BackendError>) {
        if loading {
            for c in &mut self.cards {
                c.thumb = Thumb::Loading;
            }
        }
        if thumb_failed {
            if let Some(c) = self.cards.last_mut() {
                c.thumb = Thumb::Failed;
            }
            self.reveal = true;
        }
        if let Some(e) = refused {
            self.cards.clear();
            self.error = Some(super::search::failed(&e, "The cover is kept as it was."));
        }
    }
}

#[cfg(test)]
impl CoverSearch {
    /// Waits for the thumbnails, then picks the first edition with a front cover (or, `front` false, without one, as a
    /// download that fails).
    pub fn pick_for_test(&mut self, ctx: &Context, front: bool) {
        self.settle(ctx);
        self.picked = self
            .cards
            .iter()
            .position(|c| matches!(c.thumb, Thumb::Shown(_)) == front);
        assert!(self.picked.is_some(), "an edition to pick");
    }
}
