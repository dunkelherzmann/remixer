//! Edit Tags… ▸ Search Cover… (design/manual-tagging/desktop.png, layout.md rows 22–25): one card per edition the
//! draft's artist and album find, each with its front cover's thumbnail from the Cover Art Archive, the current cover
//! first. Use Cover takes the picked picture once, at Settings' cover art size; if that fails the cover stays.
use egui::{vec2, Button, Context, RichText, TextureHandle, Ui};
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

pub struct CoverSearch {
    job: u64,
    backend: Arc<dyn Backend>,
    terms: Query,
    current: (Option<TextureHandle>, String),
    cards: Vec<Card>,
    /// The picked card; None is the current cover.
    picked: Option<usize>,
    events: mpsc::Receiver<Event>,
    send: mpsc::Sender<Event>,
    searching: bool,
    taking: bool,
    error: Option<String>,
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
        current: (Option<TextureHandle>, String),
    ) -> CoverSearch {
        let (send, events) = mpsc::channel();
        let s = CoverSearch {
            job,
            backend,
            terms,
            current,
            cards: Vec::new(),
            picked: None,
            events,
            send,
            searching: true,
            taking: false,
            error: None,
        };
        s.spawn(ctx, |b, job, q| {
            vec![Event::Found(b.manual_search(job, q, 0))]
        });
        s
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
                            self.error = Some(format!(
                                "{}. The cover is kept as it was.",
                                super::search::said(&e)
                            ))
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
                            Outcome::Failed("Download failed. The cover is kept as it was.".into())
                        }
                        Err(e) => Outcome::Failed(format!(
                            "Download failed: {}. The cover is kept as it was.",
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
        let terms = [("Artist", &self.terms.artist), ("Album", &self.terms.album)]
            .iter()
            .filter(|(_, v)| !v.trim().is_empty())
            .map(|(k, v)| format!("{k}: {}", v.trim()))
            .collect::<Vec<_>>()
            .join("  ·  ");
        ui.label(
            RichText::new(format!(
                "{terms}  ·  {n} edition{} · {fronts} with a front cover",
                if n == 1 { "" } else { "s" }
            ))
            .weak(),
        );
        ui.separator();
        let mut retry = None;
        let height = (ui.available_height() - 110.).max(120.);
        egui::ScrollArea::vertical()
            .id_salt(("cover-cards", self.job))
            .max_height(height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(12., 12.);
                    let current_line = self.current.1.clone();
                    let current = self.current.0.clone();
                    if card(
                        ui,
                        self.picked.is_none(),
                        true,
                        current.as_ref(),
                        "Current cover",
                        &current_line,
                        None,
                    )
                    .0
                    {
                        self.picked = None;
                    }
                    for (i, c) in self.cards.iter().enumerate() {
                        let e = &c.edition;
                        let line = [
                            e.year.map(|y| y.to_string()),
                            e.country.clone(),
                            e.format.clone(),
                        ]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" · ");
                        let (texture, note, pickable) = match &c.thumb {
                            Thumb::Shown(t) => (Some(t), None, true),
                            Thumb::Loading => (None, Some("Loading cover"), false),
                            Thumb::None => (None, Some("No front cover"), false),
                            Thumb::Failed => (None, Some("Download failed"), false),
                        };
                        let (clicked, again) = card(
                            ui,
                            self.picked == Some(i),
                            pickable,
                            texture,
                            &e.title,
                            &format!("{line}\nCover Art Archive"),
                            note.map(|n| (n, matches!(c.thumb, Thumb::Failed))),
                        );
                        if clicked && pickable {
                            self.picked = Some(i);
                        }
                        if again {
                            retry = Some(i);
                        }
                    }
                });
            });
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
            ui.label(RichText::new(size_note(settings.cover_size)).weak());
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
        ui.horizontal(|ui| {
            if loading {
                ui.spinner();
            }
            ui.label(RichText::new(self.state()).weak());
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
            });
        });
        outcome
    }
}

/// One card: the picture, a radio and the edition's lines. Returns (clicked, Try Again clicked).
fn card(
    ui: &mut Ui,
    on: bool,
    pickable: bool,
    texture: Option<&TextureHandle>,
    title: &str,
    line: &str,
    note: Option<(&str, bool)>,
) -> (bool, bool) {
    let mut again = false;
    let frame = egui::Frame::group(ui.style())
        .stroke(if on {
            egui::Stroke::new(2., ui.visuals().selection.stroke.color)
        } else {
            ui.visuals().widgets.noninteractive.bg_stroke
        })
        .corner_radius(8.)
        .inner_margin(8.);
    let r = frame.show(ui, |ui| {
        ui.set_width(150.);
        ui.vertical(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(150., 150.), egui::Sense::hover());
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
                        note.map(|n| n.0).unwrap_or("No picture"),
                        egui::FontId::proportional(12.),
                        ui.visuals().weak_text_color(),
                    );
                }
            }
            ui.add_enabled_ui(pickable, |ui| ui.radio(on, RichText::new(title).strong()));
            ui.label(RichText::new(line).small().weak());
            if let Some((_, true)) = note {
                again = ui
                    .small_button("Try Again")
                    .on_hover_text("Download the thumbnail again")
                    .clicked();
            }
        });
    });
    let clicked = ui
        .interact(
            r.response.rect,
            r.response.id.with("pick"),
            egui::Sense::click(),
        )
        .clicked();
    (clicked, again)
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

    /// The tour's states the fake can't reach: the last card's thumbnail failed (Try Again), or the search refused.
    #[cfg(feature = "pictures")]
    pub fn picture(&mut self, thumb_failed: bool, refused: Option<BackendError>) {
        if thumb_failed {
            if let Some(c) = self.cards.last_mut() {
                c.thumb = Thumb::Failed;
            }
        }
        if let Some(e) = refused {
            self.cards.clear();
            self.error = Some(format!(
                "{}. The cover is kept as it was.",
                super::search::said(&e)
            ));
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
