//! Edit Tags… ▸ Search MusicBrainz… (design/manual-tagging/desktop.png, layout.md rows 15–21). View A holds the terms
//! and a page of results; view B the chosen edition, its tracks beside the job's songs, and the fields to import.
//! Only what is submitted is sent, on a worker thread, so the window never waits on the network. Apply hands back the
//! draft with the import put in; Cancel, in either view, hands back nothing.
use egui::{vec2, Button, Color32, Context, Key, RichText, TextEdit, Ui};
use hrx_core::model::{ManualDraft, RowSource};
use hrx_core::musicbrainz::pairing::{DraftField, ImportFields, Imported, TrackRef};
use hrx_core::musicbrainz::search::{Appearance, Edition, Page, Query, PAGE_SIZE};
use hrx_ffi::api::{Backend, BackendError, EditionView, TrackPairing};
use std::sync::{mpsc, Arc};

/// A song of the job as the pairing shows it.
#[derive(Clone, Debug)]
pub struct SongRef {
    pub source: RowSource,
    pub name: String,
    pub length_ms: u64,
}

pub enum Outcome {
    Open,
    Cancel,
    /// The draft with the import in; `cover` asks for Search Cover… next (Front cover ticked).
    Applied {
        draft: Box<ManualDraft>,
        cover: bool,
    },
}

/// One answer on its way from a worker thread. `Ok(None)` is a late answer: it changes nothing.
pub struct Pending<T>(mpsc::Receiver<Result<Option<T>, BackendError>>);

impl<T: Send + 'static> Pending<T> {
    pub fn start(
        b: &Arc<dyn Backend>,
        ctx: &Context,
        f: impl FnOnce(&dyn Backend) -> Result<Option<T>, BackendError> + Send + 'static,
    ) -> Pending<T> {
        let (tx, rx) = mpsc::channel();
        let b = b.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f(b.as_ref()));
            ctx.request_repaint();
        });
        Pending(rx)
    }

    /// The answer once it is in.
    pub fn poll(&self) -> Option<Result<Option<T>, BackendError>> {
        match self.0.try_recv() {
            Ok(r) => Some(r),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err(BackendError::other(
                "The search stopped. Search again.",
            ))),
        }
    }
}

/// A results row: an edition, or one edition a song search's recording is on.
#[derive(Clone, Debug)]
struct Row {
    artist: String,
    title: String,
    year: Option<u16>,
    country: Option<String>,
    format: Option<String>,
    label: Option<String>,
    catalog: Option<String>,
    barcode: Option<String>,
    discs_tracks: String,
    release_id: String,
    /// A song search's find: the recording's place on this edition.
    song: Option<(String, Appearance)>,
}

fn rows(page: &Page) -> Vec<Row> {
    let mut out: Vec<Row> = page
        .editions
        .iter()
        .map(|e: &Edition| Row {
            artist: e.artist.clone(),
            title: e.title.clone(),
            year: e.year,
            country: e.country.clone(),
            format: e.format.clone(),
            label: e.label.clone(),
            catalog: e.catalog_number.clone(),
            barcode: e.barcode.clone(),
            discs_tracks: format!("{} · {}", e.discs, e.tracks),
            release_id: e.id.clone(),
            song: None,
        })
        .collect();
    for s in &page.songs {
        for a in &s.appearances {
            out.push(Row {
                artist: s.artist.clone(),
                title: format!("{} — {}", a.title, a.release_title),
                year: a.year,
                country: a.country.clone(),
                format: a.format.clone(),
                label: None,
                catalog: None,
                barcode: None,
                discs_tracks: format!("{} · {}", a.discs, a.tracks_on_disc),
                release_id: a.release_id.clone(),
                song: Some((s.artist.clone(), a.clone())),
            });
        }
    }
    out
}

pub fn length(ms: u64) -> String {
    let s = (ms + 500) / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

fn gap(ms: i64) -> String {
    let s = (ms.abs() + 500) / 1000;
    let sign = if ms < 0 { "−" } else { "+" };
    if s == 0 {
        "same".into()
    } else {
        format!("{sign}{s} s")
    }
}

/// A small magnifying glass, drawn (the fonts have no such glyph).
fn magnifier(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(14., 14.), egui::Sense::hover());
    let stroke = egui::Stroke::new(1.6, ui.visuals().weak_text_color());
    let c = rect.center() + vec2(-1.5, -1.5);
    ui.painter().circle_stroke(c, 4.5, stroke);
    ui.painter()
        .line_segment([c + vec2(3.3, 3.3), c + vec2(7., 7.)], stroke);
}

fn amber(ui: &Ui) -> Color32 {
    ui.visuals().warn_fg_color
}

/// The width of view B's Import column, right of the tracks.
/// How a result column gives way when the table is short of room.
#[derive(Clone, Copy, PartialEq)]
enum Give {
    First,
    Then,
    Never,
}

/// The least a column that gives way keeps.
const LEAST: f32 = 56.;

/// A text's width on one line in the body font.
fn text_width(ui: &Ui, t: RichText) -> f32 {
    egui::WidgetText::from(t)
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Body,
        )
        .size()
        .x
}

/// Shares `width` among columns that want `natural`: room to spare goes to the columns that give way first, in
/// proportion; a shortfall is taken from them down to their `least` (their longest word, so a word never splits),
/// then from the `Then` columns, then from all alike.
fn share(natural: &[f32], gives: &[Give], least: &[f32], width: f32) -> Vec<f32> {
    let mut w = natural.to_vec();
    let total: f32 = w.iter().sum();
    if total <= width {
        let flex: f32 = w
            .iter()
            .zip(gives)
            .filter(|c| *c.1 == Give::First)
            .map(|c| c.0)
            .sum();
        if flex > 0. {
            for (x, g) in w.iter_mut().zip(gives) {
                if *g == Give::First {
                    *x += (width - total) * *x / flex;
                }
            }
        }
        return w;
    }
    let mut short = total - width;
    for stage in [Give::First, Give::Then] {
        let room: f32 = w
            .iter()
            .zip(gives)
            .zip(least)
            .filter(|c| *c.0 .1 == stage)
            .map(|c| (c.0 .0 - c.1).max(0.))
            .sum();
        if room <= 0. || short <= 0. {
            continue;
        }
        let take = short.min(room);
        for ((x, g), l) in w.iter_mut().zip(gives).zip(least) {
            if *g == stage {
                *x -= take * (*x - l).max(0.) / room;
            }
        }
        short -= take;
    }
    if short > 0. {
        let left: f32 = w.iter().sum();
        for x in &mut w {
            *x *= width / left;
        }
    }
    w
}

/// The tallest height up to `room` that ends on a whole row, from where the rows ended last frame (`bottoms`, from the
/// top of the content) and how far the list is scrolled; `room` while no row has been laid out yet.
pub(super) fn whole_rows(fit: &(Vec<f32>, f32), room: f32) -> f32 {
    let (bottoms, offset) = fit;
    bottoms
        .iter()
        .map(|b| b - offset)
        .filter(|h| *h > 0. && *h <= room + 0.5)
        .fold(None, |m: Option<f32>, h| Some(m.map_or(h, |m| m.max(h))))
        .map_or(room, |h| h.min(room))
}

const IMPORT_COLUMN: f32 = 220.;

/// A short fact ("No barcode", "Warner Bros. Records") with non-breaking spaces, so a wrapped line moves it whole;
/// a long one may still break.
fn whole_fact(fact: &str) -> String {
    if fact.chars().count() <= 24 {
        fact.replace(' ', "\u{a0}")
    } else {
        fact.to_owned()
    }
}
/// The room Show (or Hide) takes beside the Replaces lines in the Import column.
const SHOW_BUTTON: f32 = 64.;

/// The import ticks in the order shown; Genre starts unticked.
const TICKS: [(&str, DraftField); 9] = [
    ("Album", DraftField::Album),
    ("Album artist", DraftField::AlbumArtist),
    ("Year", DraftField::Date),
    ("Genre", DraftField::Genre),
    ("Discs", DraftField::Disc),
    ("Tracks on disc", DraftField::TrackTotal),
    ("Titles", DraftField::Title),
    ("Numbers", DraftField::Track),
    ("Artists", DraftField::Artist),
];

fn tick(f: &mut ImportFields, field: DraftField) -> &mut bool {
    match field {
        DraftField::Album => &mut f.album,
        DraftField::AlbumArtist => &mut f.album_artist,
        DraftField::Date => &mut f.date,
        DraftField::Genre => &mut f.genre,
        DraftField::Disc | DraftField::DiscTotal => &mut f.discs,
        DraftField::TrackTotal => &mut f.track_total,
        DraftField::Title => &mut f.titles,
        DraftField::Track => &mut f.numbers,
        DraftField::Artist => &mut f.artists,
    }
}

/// "Replaces 3 titles you typed": the typed values an import replaces, one line per kind.
pub fn replaced_lines(imported: &Imported) -> Vec<String> {
    let kinds: [(DraftField, &str, &str); 10] = [
        (DraftField::Album, "album", "albums"),
        (DraftField::AlbumArtist, "album artist", "album artists"),
        (DraftField::Artist, "artist", "artists"),
        (DraftField::Date, "year", "years"),
        (DraftField::Genre, "genre", "genres"),
        (DraftField::Disc, "disc number", "disc numbers"),
        (DraftField::DiscTotal, "disc count", "disc counts"),
        (DraftField::TrackTotal, "track count", "track counts"),
        (DraftField::Title, "title", "titles"),
        (DraftField::Track, "track number", "track numbers"),
    ];
    kinds
        .iter()
        .filter_map(|(field, one, many)| {
            let n = imported
                .replaced
                .iter()
                .filter(|r| r.field == *field)
                .count();
            (n > 0).then(|| format!("Replaces {n} {} you typed", if n == 1 { one } else { many }))
        })
        .collect()
}

enum View {
    Terms,
    Edition,
}

pub struct Search {
    job: u64,
    backend: Arc<dyn Backend>,
    songs: Vec<SongRef>,
    /// A search started from one song row fills just that row.
    row: Option<RowSource>,
    terms: Query,
    submitted: Option<Query>,
    page: Option<Page>,
    results: Vec<Row>,
    selected: Option<usize>,
    view: View,
    searching: Option<(Pending<Page>, u32)>,
    loading: Option<Pending<EditionView>>,
    edition: Option<EditionView>,
    /// The chosen find of a song search started from one row.
    song: Option<(String, Appearance)>,
    fields: ImportFields,
    cover: bool,
    preview: Option<Imported>,
    show_replaced: bool,
    /// Where the track rows and the Import column's rows ended last frame, and how far each was scrolled: their
    /// lists end on a whole row.
    tracks_offset: f32,
    /// How far the result list was scrolled last frame.
    results_offset: f32,
    fit_ticks: (Vec<f32>, f32),
    error: Option<String>,
    status: String,
}

impl Search {
    pub fn new(
        job: u64,
        backend: Arc<dyn Backend>,
        songs: Vec<SongRef>,
        terms: Query,
        row: Option<RowSource>,
    ) -> Search {
        let mut fields = ImportFields::all();
        fields.genre = false;
        Search {
            job,
            backend,
            songs,
            row,
            terms,
            submitted: None,
            page: None,
            results: Vec::new(),
            selected: None,
            view: View::Terms,
            searching: None,
            loading: None,
            edition: None,
            song: None,
            fields,
            cover: false,
            preview: None,
            show_replaced: false,
            tracks_offset: 0.,
            results_offset: 0.,
            fit_ticks: (Vec::new(), 0.),
            error: None,
            status: String::new(),
        }
    }

    /// Sends `query` for the page at `offset`.
    fn submit(&mut self, ctx: &Context, query: Query, offset: u32) {
        if [
            &query.artist,
            &query.album,
            &query.song,
            &query.barcode,
            &query.link,
        ]
        .iter()
        .all(|t| t.trim().is_empty())
        {
            self.error =
                Some("Type an artist, album, song title, barcode or release link first.".into());
            return;
        }
        let job = self.job;
        let q = query.clone();
        self.submitted = Some(query);
        self.error = None;
        self.status = "Asking MusicBrainz…".into();
        self.searching = Some((
            Pending::start(&self.backend, ctx, move |b| b.manual_search(job, q, offset)),
            offset,
        ));
    }

    fn open(&mut self, ctx: &Context, index: usize) {
        let Some(row) = self.results.get(index).cloned() else {
            return;
        };
        self.selected = Some(index);
        self.error = None;
        self.preview = None;
        self.show_replaced = false;
        self.view = View::Edition;
        if let (Some(source), Some(song)) = (self.row, row.song.clone()) {
            // One row: its find is the whole of view B.
            self.edition = None;
            self.song = Some(song.clone());
            self.preview = self
                .backend
                .manual_import_song(self.job, source, song.0, song.1, self.fields)
                .map_err(|e| self.error = Some(e.to_string()))
                .ok();
            self.status = "Song found · 1 track".into();
            return;
        }
        self.song = None;
        self.edition = None;
        self.status = "Loading tracklist…".into();
        let (job, id) = (self.job, row.release_id);
        self.loading = Some(Pending::start(&self.backend, ctx, move |b| {
            b.manual_edition(job, id)
        }));
    }

    /// Read again what the ticked fields would put in the draft.
    fn refresh(&mut self) {
        let done = match (&self.song, self.row) {
            (Some((artist, a)), Some(source)) => self.backend.manual_import_song(
                self.job,
                source,
                artist.clone(),
                a.clone(),
                self.fields,
            ),
            _ if self.edition.is_some() => self.backend.manual_import(self.job, self.fields),
            _ => return,
        };
        match done {
            Ok(i) => self.preview = Some(i),
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    fn poll(&mut self, ctx: &Context) {
        if let Some(r) = self.searching.as_ref().and_then(|(p, _)| p.poll()) {
            self.searching = None;
            self.found(ctx, r);
        }
        if let Some(r) = self.loading.as_ref().and_then(|p| p.poll()) {
            self.loading = None;
            match r {
                Ok(Some(view)) => {
                    let n: usize = view.discs.iter().map(|d| d.tracks.len()).sum();
                    self.status = format!(
                        "Tracklist loaded · {n} track{}",
                        if n == 1 { "" } else { "s" }
                    );
                    self.edition = Some(view);
                    self.refresh();
                }
                Ok(None) => self.status = "That answer came too late to use.".into(),
                Err(e) => {
                    self.status = String::new();
                    self.error = Some(failed(&e, "Your draft is kept."));
                }
            }
        }
    }

    /// A search's answer: its page of results, or why there is none.
    fn found(&mut self, ctx: &Context, r: Result<Option<Page>, BackendError>) {
        match r {
            Ok(Some(page)) => {
                // A pasted release link opens that edition directly.
                let link = self
                    .submitted
                    .as_ref()
                    .is_some_and(|q| !q.link.trim().is_empty());
                self.results = rows(&page);
                self.status = if page.songs.is_empty() {
                    let n = page.total;
                    format!(
                        "MusicBrainz answered · {n} release{}",
                        if n == 1 { "" } else { "s" }
                    )
                } else {
                    let n = page.total;
                    format!(
                        "MusicBrainz answered · {n} song{}",
                        if n == 1 { "" } else { "s" }
                    )
                };
                if self.results.is_empty() {
                    self.error =
                        Some("No releases found. Change the terms and search again.".into());
                }
                self.selected = (!self.results.is_empty()).then_some(0);
                self.page = Some(page);
                if link && !self.results.is_empty() {
                    self.open(ctx, 0);
                }
            }
            Ok(None) => self.status = "That answer came too late to use.".into(),
            Err(e) => {
                self.status = String::new();
                self.error = Some(failed(&e, "Your draft is kept."));
            }
        }
    }
}

#[cfg(feature = "pictures")]
impl Search {
    /// The tour's states: the terms searched (results), one of them opened (view B), or the search refused with
    /// `refused`. The fake answers at once, so this waits for it.
    pub fn picture(&mut self, ctx: &Context, open: bool, refused: Option<BackendError>) {
        if let Some(e) = refused {
            self.submitted = Some(self.terms.clone());
            self.found(ctx, Err(e));
            return;
        }
        self.submit(ctx, self.terms.clone(), 0);
        self.settle(ctx);
        if open {
            self.open(ctx, 0);
            self.settle(ctx);
        }
    }

    /// The tour's busy states: the search asked and not yet answered, or (`edition`) the first result opened and its
    /// tracklist still loading. A channel whose sender is never dropped holds the answer back.
    pub fn hold(&mut self, ctx: &Context, edition: bool) {
        fn held<T>() -> Pending<T> {
            let (tx, rx) = mpsc::channel();
            std::mem::forget(tx);
            Pending(rx)
        }
        if edition {
            self.open(ctx, 0);
            self.loading = Some(held());
        } else {
            self.submit(ctx, self.terms.clone(), 0);
            self.searching = Some((held(), 0));
        }
    }

    fn settle(&mut self, ctx: &Context) {
        for _ in 0..500 {
            self.poll(ctx);
            if self.searching.is_none() && self.loading.is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

/// A failed search's message: why, what to do next where there is a next step, then `kept` ("Your draft is kept.").
pub fn failed(e: &BackendError, kept: &str) -> String {
    let why = said(e);
    let next = if why == "No network" {
        " Search again when connected."
    } else if why.ends_with("isn't answering")
        || why.starts_with("The server answered 5")
        || why.ends_with("429")
    {
        " Try again in a minute."
    } else {
        ""
    };
    format!("{why}.{next} {kept}")
}

/// An error as a search says it: the search has already tried again, so no "waiting to retry" (the queue's words for
/// a job, which does wait).
pub fn said(e: &BackendError) -> String {
    let text = e.to_string();
    text.strip_suffix(": waiting to retry")
        .unwrap_or(&text)
        .to_string()
}

/// A release link or ID typed in any box goes as the link alone.
fn as_link(q: &Query) -> Query {
    for t in [&q.album, &q.artist, &q.song, &q.barcode, &q.link] {
        if !t.trim().is_empty() && hrx_core::musicbrainz::search::release_id(t).is_ok() {
            return Query {
                link: t.trim().to_string(),
                ..Query::default()
            };
        }
    }
    q.clone()
}

fn or<'a>(v: &'a Option<String>, missing: &'a str) -> &'a str {
    v.as_deref().filter(|s| !s.is_empty()).unwrap_or(missing)
}

impl Search {
    fn terms_line(&self) -> String {
        let q = self.submitted.clone().unwrap_or_else(|| self.terms.clone());
        [
            ("Artist", &q.artist),
            ("Album", &q.album),
            ("Song", &q.song),
            ("Barcode", &q.barcode),
            ("Link", &q.link),
        ]
        .iter()
        .filter(|(_, v)| !v.trim().is_empty())
        .map(|(_, v)| v.trim().to_string())
        .chain(self.page.as_ref().map(|p| {
            format!(
                "{} {}{}",
                p.total,
                if p.songs.is_empty() {
                    "release"
                } else {
                    "song"
                },
                if p.total == 1 { "" } else { "s" }
            )
        }))
        .collect::<Vec<_>>()
        .join(" · ")
    }

    pub fn show(&mut self, ui: &mut Ui) -> Outcome {
        let ctx = ui.ctx().clone();
        self.poll(&ctx);
        if self.searching.is_some() || self.loading.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        let mut outcome = Outcome::Open;
        // The footer keeps its height; the views above it scroll within the rest.
        let footer = 64.;
        let body = egui::Rect::from_min_size(
            ui.cursor().min,
            vec2(
                ui.available_width(),
                (ui.available_height() - footer).max(0.),
            ),
        );
        let mut inner = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(body)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        inner.set_clip_rect(body.intersect(ui.clip_rect()));
        self.body(&mut inner, &ctx);
        ui.advance_cursor_after_rect(body);
        // Footer: the problem, if any, then the state and the buttons.
        let warn = amber(ui);
        ui.label(match &self.error {
            Some(e) => RichText::new(format!("⚠  {e}")).color(warn).strong(),
            None => RichText::new(""),
        });
        let busy = self.searching.is_some() || self.loading.is_some();
        let status = self.status.clone();
        ui.horizontal(|ui| {
            // The buttons first, from the right; the state takes what is left, cut short, whole on hover.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                match self.view {
                    View::Terms => {
                        let open = ui
                            .add_enabled_ui(
                                self.selected.is_some() && self.searching.is_none(),
                                |ui| crate::primary(ui, "Open Edition"),
                            )
                            .inner
                            .on_hover_text("Show this edition’s tracks beside your songs");
                        if open.clicked() {
                            if let Some(i) = self.selected {
                                self.open(&ctx, i);
                            }
                        }
                    }
                    View::Edition => {
                        let ready = self.preview.is_some() && self.loading.is_none();
                        let apply = ui
                            .add_enabled_ui(ready, |ui| crate::primary(ui, "Apply"))
                            .inner
                            .on_hover_text(
                                "Fill the draft with the ticked fields; nothing is written until Write Tags",
                            );
                        if apply.clicked() {
                            if let Some(i) = self.preview.take() {
                                outcome = Outcome::Applied {
                                    draft: Box::new(i.draft),
                                    cover: self.cover && self.song.is_none(),
                                };
                            }
                        }
                    }
                }
                if ui
                    .add(Button::new("Cancel").min_size(vec2(92., 28.)))
                    .on_hover_text("Go back to the draft unchanged")
                    .clicked()
                    || ui.input(|i| i.key_pressed(Key::Escape))
                {
                    outcome = Outcome::Cancel;
                }
                // While busy, the line above the results says so, with its spinner: the footer stays quiet.
                if !busy {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(&status).weak()).truncate());
                    });
                }
            });
        });
        outcome
    }

    /// What sits above the footer: the row searched for, if any, then view A or view B.
    fn body(&mut self, ui: &mut Ui, ctx: &Context) {
        if let Some(source) = self.row {
            if let Some(s) = self.songs.iter().find(|s| s.source == source) {
                ui.label(
                    RichText::new(format!(
                        "Fills one song: {} ({})",
                        s.name,
                        length(s.length_ms)
                    ))
                    .weak(),
                );
            }
        }
        match self.view {
            View::Terms => self.terms(ui, ctx),
            View::Edition => {
                // The submitted terms folded into one band: a magnifier, the terms, Edit Terms… at the right.
                let line = self.terms_line();
                egui::Frame::new()
                    .fill(ui.visuals().faint_bg_color)
                    .corner_radius(6.)
                    .inner_margin(egui::Margin::symmetric(10, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .button("Edit Terms…")
                                        .on_hover_text(
                                            "Change the search; your draft stays as it is",
                                        )
                                        .clicked()
                                    {
                                        self.view = View::Terms;
                                        self.error = None;
                                    }
                                    ui.with_layout(
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            magnifier(ui);
                                            ui.add(egui::Label::new(line).truncate());
                                        },
                                    );
                                },
                            );
                        });
                    });
                ui.separator();
                self.edition(ui);
            }
        }
    }

    fn terms(&mut self, ui: &mut Ui, ctx: &Context) {
        let busy = self.searching.is_some();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Search MusicBrainz").strong().size(15.));
            ui.label(RichText::new("Filled from the draft. Only what you submit is sent.").weak());
        });
        ui.add_space(4.);
        // Four equal boxes, their labels above, then Search.
        let gap = 12.;
        // Search is a primary button, 125 points wide.
        let search_w = 125.;
        let w = ((ui.available_width() - search_w - 4. * gap) / 4.).max(90.);
        let mut enter = false;
        let mut search = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (label, key) in [
                ("Artist", "artist"),
                ("Album", "album"),
                ("Song title", "song"),
                ("Barcode", "barcode"),
            ] {
                ui.vertical(|ui| {
                    ui.set_width(w);
                    ui.label(RichText::new(label).strong());
                    let text = match key {
                        "artist" => &mut self.terms.artist,
                        "album" => &mut self.terms.album,
                        "song" => &mut self.terms.song,
                        _ => &mut self.terms.barcode,
                    };
                    let optional = matches!(key, "song" | "barcode");
                    let r = ui.add(
                        TextEdit::singleline(text)
                            .desired_width(w)
                            .hint_text(if optional { "optional" } else { "" }),
                    );
                    enter |= r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                });
            }
            ui.vertical(|ui| {
                ui.label("");
                search = ui
                    .add_enabled_ui(!busy, |ui| crate::primary(ui, "Search"))
                    .inner
                    .on_hover_text("Ask MusicBrainz for these terms; only what you submit is sent")
                    .clicked();
            });
        });
        if search || (enter && !busy) {
            let q = as_link(&Query {
                link: String::new(),
                ..self.terms.clone()
            });
            self.submit(ctx, q, 0);
        }
        // A release link or ID opens that edition directly.
        ui.add_space(4.);
        let mut open_link = false;
        ui.horizontal(|ui| {
            ui.label("Or paste a MusicBrainz release link or ID");
            let w = (ui.available_width() - 80.).clamp(120., 330.);
            let r = ui.add(
                TextEdit::singleline(&mut self.terms.link)
                    .desired_width(w)
                    .hint_text("https://musicbrainz.org/release/…"),
            );
            let typed = !self.terms.link.trim().is_empty();
            open_link |= r.lost_focus() && typed && ui.input(|i| i.key_pressed(Key::Enter));
            open_link |= ui
                .add_enabled(typed && !busy, Button::new("Open").min_size(vec2(64., 26.)))
                .on_hover_text("Open this edition without searching")
                .clicked();
        });
        if open_link && !busy {
            let q = Query {
                link: self.terms.link.trim().to_string(),
                ..Query::default()
            };
            self.submit(ctx, q, 0);
        }
        ui.add_space(4.);
        // While a search runs, it says so where the count goes. No page buttons or hint when nothing was found: the
        // status says so.
        if busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Searching MusicBrainz…").weak());
            });
        } else if let Some(page) = self.page.as_ref().filter(|p| p.total > 0) {
            let pages = page.total.div_ceil(PAGE_SIZE).max(1);
            let at = page.offset / PAGE_SIZE + 1;
            let (prev, next) = (page.offset > 0, page.offset + PAGE_SIZE < page.total);
            let offset = page.offset;
            let n = page.total;
            let what = if page.songs.is_empty() {
                "release"
            } else {
                "song"
            };
            let mut to = None;
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{n} {what}{} · page {at} of {pages} · double-click or Enter opens one",
                        if n == 1 { "" } else { "s" }
                    ))
                    .weak(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            next && !busy,
                            Button::new("Next ›").min_size(vec2(72., 26.)),
                        )
                        .clicked()
                    {
                        to = Some(offset + PAGE_SIZE);
                    }
                    if ui
                        .add_enabled(
                            prev && !busy,
                            Button::new("‹ Previous").min_size(vec2(92., 26.)),
                        )
                        .clicked()
                    {
                        to = Some(offset.saturating_sub(PAGE_SIZE));
                    }
                });
            });
            if let Some(offset) = to {
                let q = self.submitted.clone().unwrap_or_default();
                self.submit(ctx, q, offset);
            }
        }
        if self.results.is_empty() {
            return;
        }
        let open = self.results_table(ui);
        let n = self.results.len();
        ui.input(|i| {
            if let Some(s) = self.selected {
                if i.key_pressed(Key::ArrowDown) {
                    self.selected = Some((s + 1).min(n - 1));
                }
                if i.key_pressed(Key::ArrowUp) {
                    self.selected = Some(s.saturating_sub(1));
                }
            }
        });
        let typing = ui.ctx().memory(|m| m.focused().is_some());
        let mut open = open;
        if !typing && ui.input(|i| i.key_pressed(Key::Enter)) {
            open = open.or(self.selected);
        }
        if let Some(i) = open {
            self.open(ctx, i);
        }
    }

    /// The results: nine columns fitted to the width (a long value wraps), one band per row, the selected row
    /// highlighted across, the list ending on a whole row. The row double-clicked, if any.
    fn results_table(&mut self, ui: &mut Ui) -> Option<usize> {
        // How each column may give way when the table is short of room: Year, Country and Discs · tracks never;
        // Artist, Title and Label first; the rest only once those are down to their least.
        const COLUMNS: [(&str, Give); 9] = [
            ("Artist", Give::First),
            ("Title", Give::First),
            ("Year", Give::Never),
            ("Country", Give::Never),
            ("Format", Give::Then),
            ("Label", Give::First),
            ("Catalogue no.", Give::Then),
            ("Barcode", Give::Then),
            ("Discs · tracks", Give::Never),
        ];
        let pad = 6.;
        let row_h = 26.;
        // The rows stop short of the scroll bar's lane, so it never cuts a stripe or the last column.
        let width = ui.available_width() - ui.spacing().scroll.allocated_width();
        let row_texts = |r: &Row| -> [String; 9] {
            [
                r.artist.clone(),
                r.title.clone(),
                r.year.map(|y| y.to_string()).unwrap_or_else(|| "—".into()),
                or(&r.country, "—").to_owned(),
                or(&r.format, "—").to_owned(),
                or(&r.label, "—").to_owned(),
                or(&r.catalog, "No number").to_owned(),
                or(&r.barcode, "No barcode").to_owned(),
                r.discs_tracks.clone(),
            ]
        };
        // Each column's own width first: its heading or its widest value, whichever is wider.
        let mut natural: Vec<f32> = COLUMNS
            .iter()
            .map(|c| text_width(ui, RichText::new(c.0).strong()) + 2. * pad + 1.)
            .collect();
        for r in &self.results {
            for (n, t) in natural.iter_mut().zip(row_texts(r)) {
                *n = n.max(text_width(ui, RichText::new(t)) + 2. * pad + 1.);
            }
        }
        // A column gives way no further than its longest word, so "Rumours" never breaks into "Rumour / s".
        let mut least: Vec<f32> = natural.iter().map(|n| n.min(LEAST)).collect();
        for r in &self.results {
            for ((l, n), t) in least.iter_mut().zip(&natural).zip(row_texts(r)) {
                for word in t.split_whitespace() {
                    *l = l.max((text_width(ui, RichText::new(word)) + 2. * pad + 1.).min(*n));
                }
            }
        }
        let gives: Vec<Give> = COLUMNS.iter().map(|c| c.1).collect();
        let widths = share(&natural, &gives, &least, width);
        let inner = |w: f32| (w - 2. * pad).max(8.);
        // Each row as tall as its most wrapped value.
        let heights: Vec<f32> = self
            .results
            .iter()
            .map(|r| {
                row_texts(r)
                    .iter()
                    .zip(&widths)
                    .map(|(t, w)| {
                        egui::WidgetText::from(RichText::new(t))
                            .into_galley(
                                ui,
                                Some(egui::TextWrapMode::Wrap),
                                inner(*w),
                                egui::TextStyle::Body,
                            )
                            .size()
                            .y
                            + 2. * pad
                    })
                    .fold(row_h, f32::max)
                    .ceil()
            })
            .collect();
        // Returns the first cell, which the pictures tour hovers. Headings stay on one line; values wrap.
        let cells = |ui: &mut Ui, rect: egui::Rect, texts: &[RichText], wrap: bool| {
            let mut x = rect.left();
            let mut first = None;
            for (t, w) in texts.iter().zip(&widths) {
                let cell = egui::Rect::from_min_size(
                    egui::pos2(x + pad, rect.top()),
                    vec2(inner(*w), rect.height()),
                );
                let label = egui::Label::new(t.clone()).selectable(false);
                // Left-aligned in a child centred on the row, as view B: `put` justifies a wrapped value, spacing
                // its letters apart.
                let mode = if wrap {
                    egui::TextWrapMode::Wrap
                } else {
                    egui::TextWrapMode::Truncate
                };
                let h = egui::WidgetText::from(t.clone())
                    .into_galley(ui, Some(mode), cell.width(), egui::TextStyle::Body)
                    .size()
                    .y;
                let r = ui
                    .new_child(
                        egui::UiBuilder::new()
                            .max_rect(egui::Rect::from_center_size(
                                cell.center(),
                                vec2(cell.width(), h),
                            ))
                            .layout(egui::Layout::top_down(egui::Align::Min)),
                    )
                    .add(if wrap { label.wrap() } else { label.truncate() });
                first.get_or_insert(r);
                x += w;
            }
            first
        };
        let (head, _) = ui.allocate_exact_size(vec2(width, row_h), egui::Sense::hover());
        cells(
            ui,
            head,
            &COLUMNS.map(|c| RichText::new(c.0).strong()),
            false,
        );
        let line = ui.visuals().widgets.noninteractive.bg_stroke;
        ui.painter().hline(head.x_range(), head.bottom(), line);
        let mut open = None;
        let gap = 2.;
        let mut bottoms = Vec::new();
        let mut end = 0.;
        for h in &heights {
            end += h;
            bottoms.push(end);
            end += gap;
        }
        let room = ui.available_height();
        let fit = whole_rows(&(bottoms, self.results_offset), room);
        let shown = egui::ScrollArea::vertical()
            .id_salt(("mb-results", self.job))
            .max_height(fit)
            // egui raises a list under 64 points to 64, which cut the second of two tall rows.
            .min_scrolled_height(fit)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = gap;
                for (i, r) in self.results.iter().enumerate() {
                    let (rect, resp) =
                        ui.allocate_exact_size(vec2(width, heights[i]), egui::Sense::click());
                    let on = self.selected == Some(i);
                    let v = ui.visuals();
                    let fill = if on {
                        Some(v.selection.bg_fill)
                    } else if resp.hovered() {
                        Some(v.widgets.hovered.weak_bg_fill)
                    } else if i % 2 == 1 {
                        Some(v.faint_bg_color)
                    } else {
                        None
                    };
                    if let Some(f) = fill {
                        ui.painter().rect_filled(rect, 4., f);
                    }
                    let strong = on.then_some(v.selection.stroke.color);
                    let texts = row_texts(r).map(|t| {
                        let t = RichText::new(t);
                        match strong {
                            Some(c) => t.color(c),
                            None => t,
                        }
                    });
                    if let Some(r) = cells(ui, rect, &texts, true).filter(|_| i == 0) {
                        crate::theme::picture_field(ui, "search-cell", &r);
                    }
                    if resp.clicked() {
                        self.selected = Some(i);
                    }
                    if resp.double_clicked() {
                        open = Some(i);
                    }
                }
            });
        self.results_offset = shown.state.clamped_offset().y;
        open
    }

    fn edition(&mut self, ui: &mut Ui) {
        if self.loading.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Loading tracklist…").weak());
            });
            return;
        }
        let warn = amber(ui);
        let mut pair: Option<(RowSource, Option<TrackRef>)> = None;
        let mut column: Option<egui::Rect> = None;
        if let (Some((_, a)), Some(source)) = (&self.song, self.row) {
            ui.label(
                RichText::new(format!(
                    "{} · {} · {} · disc {} · track {}",
                    a.release_title,
                    a.year.map(|y| y.to_string()).unwrap_or_else(|| "—".into()),
                    or(&a.country, "—"),
                    a.disc,
                    a.number
                ))
                .strong(),
            );
            let mine = self.songs.iter().find(|s| s.source == source);
            egui::Grid::new(("mb-song", self.job))
                .spacing(vec2(14., 6.))
                .show(ui, |ui| {
                    for h in ["No.", "Track", "Length", "My song", "Length", "Difference"] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    ui.label(&a.number);
                    ui.label(&a.title);
                    ui.label(a.length_ms.map(length).unwrap_or_else(|| "—".into()));
                    ui.label(mine.map(|s| s.name.as_str()).unwrap_or("—"));
                    ui.label(mine.map(|s| length(s.length_ms)).unwrap_or_default());
                    let d = a
                        .length_ms
                        .zip(mine.map(|s| s.length_ms))
                        .map(|(t, m)| t as i64 - m as i64);
                    // Amber past the same limit as view B's flagged pairs.
                    let far = d.is_some_and(|d| {
                        d.unsigned_abs() > hrx_core::musicbrainz::pairing::CLOSE_MS
                    });
                    let text = RichText::new(d.map(gap).unwrap_or_else(|| "—".into()));
                    ui.label(if far { text.color(warn) } else { text });
                    ui.end_row();
                });
        } else if let Some(view) = &self.edition {
            let e = &view.edition;
            // The edition and its tracks on the left; the Import ticks in a column of their own on the right, as
            // the mockup has them, so the tracks keep the whole height above the footer.
            let area = ui.available_rect_before_wrap();
            let between = 16.;
            let left = egui::Rect::from_min_max(
                area.min,
                egui::pos2(area.right() - IMPORT_COLUMN - between, area.bottom()),
            );
            column = Some(egui::Rect::from_min_max(
                egui::pos2(area.right() - IMPORT_COLUMN, area.top()),
                area.max,
            ));
            ui.advance_cursor_after_rect(area);
            let mut ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(left)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            ui.set_clip_rect(left.intersect(ui.clip_rect()));
            let ui = &mut ui;
            ui.add(
                egui::Label::new(
                    RichText::new(
                        [
                            e.title.clone(),
                            e.artist.clone(),
                            e.year.map(|y| y.to_string()).unwrap_or_else(|| "—".into()),
                            or(&e.country, "—").to_owned(),
                            or(&e.format, "—").to_owned(),
                            or(&e.label, "—").to_owned(),
                            or(&e.barcode, "No barcode").to_owned(),
                        ]
                        .iter()
                        .map(|f| whole_fact(f))
                        .collect::<Vec<_>>()
                        .join(" · "),
                    )
                    .strong(),
                )
                .wrap(),
            );
            let p: &TrackPairing = &view.pairing;
            let paired = p.pairs.iter().filter(|x| x.track.is_some()).count();
            let tracks: usize = view.discs.iter().map(|d| d.tracks.len()).sum();
            ui.label(
                RichText::new(format!(
                    "Tracks and your songs · {paired} of {tracks} paired"
                ))
                .weak(),
            );
            let name = |s: &RowSource| {
                self.songs
                    .iter()
                    .find(|x| x.source == *s)
                    .map(|x| x.name.clone())
                    .unwrap_or_default()
            };
            // No., the lengths and Difference take their own width; Track and My song share the rest by need, and
            // a title that still doesn't fit wraps.
            let strong = |t: &str| RichText::new(t).strong();
            let mut number = text_width(ui, strong("No."));
            let mut title_n = text_width(ui, strong("Track"));
            let mut song_n = text_width(ui, strong("My song"));
            for d in &view.discs {
                for t in &d.tracks {
                    number = number.max(text_width(ui, RichText::new(&t.number)));
                    title_n = title_n.max(text_width(ui, RichText::new(&t.title)));
                }
            }
            title_n = title_n.max(text_width(ui, RichText::new("No track for this song")));
            for x in &self.songs {
                song_n = song_n.max(text_width(ui, RichText::new(&x.name)));
            }
            song_n = song_n.max(text_width(ui, RichText::new("No song paired")));
            let fixed = number
                + 2. * text_width(ui, strong("Length")).max(text_width(ui, RichText::new("00:00")))
                + text_width(ui, strong("Difference"))
                + 5. * 14.
                + 16.;
            let spare = (left.width() - fixed).max(184.);
            // A combo adds its button's padding and arrow to its text.
            let (title_w, combo) = {
                let want = [title_n + 1., song_n + 34.];
                if want[0] + want[1] <= spare {
                    (spare - want[1], want[1])
                } else {
                    let combo = (want[1] * spare / (want[0] + want[1])).clamp(120., want[1]);
                    ((spare - combo).max(64.), combo)
                }
            };
            // Rows laid out by hand, each as tall as this frame's text: egui's Grid places a row by the previous
            // frame's heights, so a row that grew overlapped the next and the list could end on a sliver.
            let space = 14.;
            let len_w =
                text_width(ui, strong("Length")).max(text_width(ui, RichText::new("00:00")));
            let cols = [
                number,
                title_w,
                len_w,
                combo,
                len_w,
                text_width(ui, strong("Difference")),
            ];
            let total = cols.iter().sum::<f32>() + space * (cols.len() - 1) as f32;
            let tall = |ui: &Ui, t: RichText, w: f32, style: egui::TextStyle| {
                egui::WidgetText::from(t)
                    .into_galley(ui, Some(egui::TextWrapMode::Wrap), w.max(8.), style)
                    .size()
                    .y
            };
            // A combo's text wraps inside its padding and arrow; a few pixels less than that, so the estimate
            // never falls short of the real height.
            let s = ui.spacing().clone();
            let combo_text = combo - s.icon_width - s.item_spacing.x - 2. * s.button_padding.x - 6.;
            let combo_h = |ui: &Ui, t: &str| {
                (tall(ui, RichText::new(t), combo_text, egui::TextStyle::Button)
                    + 2. * s.button_padding.y)
                    .max(s.interact_size.y)
            };
            // The Grid's old 5-point gap, split above and below.
            let row_h = |h: f32| (h + 5.).max(26.).ceil();
            enum Line {
                Head,
                Disc(usize),
                Track(usize, usize),
                Orphan(usize),
            }
            let mut lines = vec![(
                Line::Head,
                row_h(tall(ui, strong("Track"), title_w, egui::TextStyle::Body)),
            )];
            let held_by = |id: &str| {
                p.pairs
                    .iter()
                    .find(|x| x.track.as_ref().is_some_and(|k| k.id == id))
            };
            for (di, d) in view.discs.iter().enumerate() {
                if view.discs.len() > 1 {
                    lines.push((
                        Line::Disc(di),
                        row_h(tall(ui, strong("Disc 1"), total, egui::TextStyle::Body)),
                    ));
                }
                for (ti, t) in d.tracks.iter().enumerate() {
                    let song = held_by(&t.id)
                        .map(|x| name(&x.source))
                        .unwrap_or("No song paired".into());
                    let h = tall(ui, RichText::new(&t.title), title_w, egui::TextStyle::Body)
                        .max(combo_h(ui, &song));
                    lines.push((Line::Track(di, ti), row_h(h)));
                }
            }
            for (pi, x) in p
                .pairs
                .iter()
                .enumerate()
                .filter(|(_, x)| x.track.is_none())
            {
                let h = tall(
                    ui,
                    RichText::new("No track for this song"),
                    title_w,
                    egui::TextStyle::Body,
                )
                .max(combo_h(ui, &name(&x.source)));
                lines.push((Line::Orphan(pi), row_h(h)));
            }
            let mut bottoms = Vec::new();
            let mut end = 0.;
            for (_, h) in &lines {
                end += h;
                bottoms.push(end);
            }
            let room = ui.available_height();
            let fit_tracks = whole_rows(&(bottoms, self.tracks_offset), room);
            let shown = egui::ScrollArea::vertical()
                .id_salt(("mb-tracks", self.job))
                .max_height(fit_tracks)
                .min_scrolled_height(fit_tracks)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.;
                    let cells = |row: egui::Rect| {
                        let mut x = row.left();
                        cols.map(|w| {
                            let c = egui::Rect::from_x_y_ranges(x..=x + w, row.y_range());
                            x += w + space;
                            c
                        })
                    };
                    // A value wrapped to its cell's width, centred on the row's height.
                    let text = |ui: &mut Ui, cell: egui::Rect, t: RichText| {
                        let h = tall(ui, t.clone(), cell.width(), egui::TextStyle::Body);
                        let r = egui::Rect::from_center_size(cell.center(), vec2(cell.width(), h));
                        ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(r)
                                .layout(egui::Layout::top_down(egui::Align::Min)),
                        )
                        .add(egui::Label::new(t).wrap());
                    };
                    let in_cell = |ui: &mut Ui, cell: egui::Rect, add: &mut dyn FnMut(&mut Ui)| {
                        add(&mut ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(cell)
                                .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        ));
                    };
                    let mut stripe = false;
                    for (line, h) in &lines {
                        let (row, _) = ui.allocate_exact_size(vec2(total, *h), egui::Sense::hover());
                        let c = cells(row);
                        match *line {
                            Line::Head => {
                                for (cell, h) in c.iter().zip(["No.", "Track", "Length", "My song", "Length", "Difference"]) {
                                    text(ui, *cell, strong(h));
                                }
                            }
                            Line::Disc(di) => {
                                let r = row.with_min_x(c[0].left());
                                text(ui, r, strong(&format!("Disc {}", view.discs[di].position)));
                            }
                            Line::Track(di, ti) => {
                                let d = &view.discs[di];
                                let t = &d.tracks[ti];
                                if stripe {
                                    ui.painter().rect_filled(row, 0., ui.visuals().faint_bg_color);
                                }
                                stripe = !stripe;
                                let r = TrackRef {
                                    disc: d.position,
                                    position: t.position,
                                    id: t.id.clone(),
                                };
                                let held = held_by(&t.id);
                                let colour = held.is_none().then_some(warn);
                                let value = |s: String| match colour {
                                    Some(c) => RichText::new(s).color(c),
                                    None => RichText::new(s),
                                };
                                text(ui, c[0], value(t.number.clone()));
                                text(ui, c[1], value(t.title.clone()));
                                text(ui, c[2], value(t.length_ms.map(length).unwrap_or("—".into())));
                                let shown = held
                                    .map(|x| name(&x.source))
                                    .unwrap_or("No song paired".into());
                                in_cell(ui, c[3], &mut |ui| {
                                    let resp = egui::ComboBox::from_id_salt(("mb-pair", &t.id))
                                        .selected_text(value(shown.clone()))
                                        .wrap()
                                        .width(combo)
                                        .show_ui(ui, |ui| {
                                            if ui.selectable_label(held.is_none(), "No song").clicked() {
                                                if let Some(x) = held {
                                                    pair = Some((x.source, None));
                                                }
                                            }
                                            for s in &self.songs {
                                                let on = held.is_some_and(|x| x.source == s.source);
                                                if ui.selectable_label(on, &s.name).clicked() && !on {
                                                    pair = Some((s.source, Some(r.clone())));
                                                }
                                            }
                                        })
                                        .response
                                        .on_hover_text("Choose which of your songs this track is");
                                    if t.position == 1 && d.position == 1 {
                                        crate::theme::picture_field(ui, "search-combo", &resp);
                                    }
                                });
                                let mine = held.and_then(|x| self.songs.iter().find(|s| s.source == x.source));
                                text(ui, c[4], RichText::new(mine.map(|s| length(s.length_ms)).unwrap_or_default()));
                                let g = held.and_then(|x| x.length_gap_ms).map(gap).unwrap_or_default();
                                let q = held.is_some_and(|x| x.questionable);
                                text(ui, c[5], if q { RichText::new(g).color(warn) } else { RichText::new(g) });
                            }
                            // A song with no track, amber, with ▾ to pick one.
                            Line::Orphan(pi) => {
                                let x = &p.pairs[pi];
                                if stripe {
                                    ui.painter().rect_filled(row, 0., ui.visuals().faint_bg_color);
                                }
                                stripe = !stripe;
                                let mine = self.songs.iter().find(|s| s.source == x.source);
                                text(ui, c[1], RichText::new("No track for this song").color(warn));
                                in_cell(ui, c[3], &mut |ui| {
                                    egui::ComboBox::from_id_salt(("mb-song-track", format!("{:?}", x.source)))
                                        .selected_text(RichText::new(name(&x.source)).color(warn))
                                        .wrap()
                                        .width(combo)
                                        .show_ui(ui, |ui| {
                                            for u in &p.unused {
                                                let t = view
                                                    .discs
                                                    .iter()
                                                    .find(|d| d.position == u.disc)
                                                    .and_then(|d| d.tracks.iter().find(|t| t.id == u.id));
                                                let label = t
                                                    .map(|t| format!("{} {}", t.number, t.title))
                                                    .unwrap_or_else(|| u.id.clone());
                                                if ui.selectable_label(false, label).clicked() {
                                                    pair = Some((x.source, Some(u.clone())));
                                                }
                                            }
                                        })
                                        .response
                                        .on_hover_text("Choose which of this edition’s tracks the song is, or none");
                                });
                                text(ui, c[4], RichText::new(mine.map(|s| length(s.length_ms)).unwrap_or_default()).color(warn));
                            }
                        }
                    }
                });
            self.tracks_offset = shown.state.clamped_offset().y;
        } else {
            return;
        }
        if let Some((source, track)) = pair {
            match self.backend.manual_pair(self.job, source, track) {
                Ok(p) => {
                    if let Some(v) = self.edition.as_mut() {
                        v.pairing = p;
                    }
                    self.refresh();
                }
                Err(e) => self.error = Some(e.to_string()),
            }
        }
        match column {
            Some(rect) => {
                // The ticks at the top; what Apply replaces kept whole at the column's foot (half the column, and
                // scrolling, while its values are listed).
                let foot = self
                    .replaced_height(ui, rect.width())
                    .min(rect.height() * 0.5);
                let (top, bottom) = rect.split_top_bottom_at_y(rect.bottom() - foot);
                let mut child = |rect: egui::Rect| {
                    let mut ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(rect)
                            .layout(egui::Layout::top_down(egui::Align::Min)),
                    );
                    ui.set_clip_rect(rect.intersect(ui.clip_rect()));
                    ui
                };
                self.ticks(&mut child(top), true);
                if foot > 0. {
                    let mut ui = child(bottom.shrink2(vec2(0., 4.)).translate(vec2(0., 4.)));
                    egui::ScrollArea::vertical()
                        .id_salt(("mb-replaced", self.job))
                        .auto_shrink([false, true])
                        .show(&mut ui, |ui| self.replaced(ui, true));
                }
            }
            None => {
                // One song's ticks sit below its track.
                ui.separator();
                self.ticks(ui, false);
            }
        }
    }

    /// The Import ticks, then what Apply replaces: in a column beside the tracks, or in a row below one song's.
    fn ticks(&mut self, ui: &mut Ui, column: bool) {
        let mut changed = false;
        // Column mode: one tick a row where they all fit, else two a row (a compact window).
        let per_row = if column && ui.available_height() < 11. * 32. {
            2
        } else {
            1
        };
        let mut boxes = |ui: &mut Ui, end_rows: bool, row_ended: &mut dyn FnMut(&Ui)| {
            let mut n = 0;
            let mut end = |ui: &mut Ui, n: &mut usize| {
                *n += 1;
                if end_rows && (*n).is_multiple_of(per_row) {
                    ui.end_row();
                    row_ended(ui);
                }
            };
            for (label, field) in TICKS {
                if self.song.is_some()
                    && !matches!(
                        field,
                        DraftField::Title
                            | DraftField::Track
                            | DraftField::Artist
                            | DraftField::Disc
                    )
                {
                    continue;
                }
                changed |= ui.checkbox(tick(&mut self.fields, field), label).changed();
                end(ui, &mut n);
            }
            if self.song.is_none() {
                ui.checkbox(&mut self.cover, "Front cover")
                    .on_hover_text("Choose the front cover with Search Cover… after Apply");
                end(ui, &mut n);
            }
        };
        if column {
            ui.label(RichText::new("Import").strong());
            let room = ui.available_height();
            let mut bottoms = Vec::new();
            let fit_ticks = whole_rows(&self.fit_ticks, room);
            let shown = egui::ScrollArea::vertical()
                .id_salt(("mb-import", self.job))
                .max_height(fit_ticks)
                .min_scrolled_height(fit_ticks)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let top = ui.min_rect().top();
                    // Two a row (a compact window) sit closer, so every row shows above what Apply replaces.
                    egui::Grid::new(("mb-import-grid", self.job))
                        .spacing(vec2(12., if per_row == 2 { 0. } else { 6. }))
                        .show(ui, |ui| {
                            boxes(ui, true, &mut |ui: &Ui| {
                                bottoms.push(ui.min_rect().bottom() - top)
                            })
                        });
                });
            self.fit_ticks = (bottoms, shown.state.clamped_offset().y);
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Import").strong());
                boxes(ui, false, &mut |_: &Ui| {});
            });
        }
        if changed {
            self.refresh();
        }
        if !column {
            self.replaced(ui, false);
        }
    }

    /// The height the Import column keeps at its foot for what Apply replaces: none when it replaces nothing.
    fn replaced_height(&self, ui: &Ui, width: f32) -> f32 {
        let Some(i) = &self.preview else { return 0. };
        let lines = replaced_lines(i);
        if lines.is_empty() {
            return 0.;
        }
        if self.show_replaced {
            return f32::INFINITY;
        }
        let text = egui::WidgetText::from(RichText::new(lines.join("\n"))).into_galley(
            ui,
            Some(egui::TextWrapMode::Wrap),
            width - SHOW_BUTTON,
            egui::TextStyle::Body,
        );
        text.size().y.max(26.) + 8.
    }

    /// What Apply replaces, with Show to list the values: under the Import ticks, or in one song's row.
    fn replaced(&mut self, ui: &mut Ui, column: bool) {
        let warn = amber(ui);
        if let Some(i) = &self.preview {
            let lines = replaced_lines(i);
            if !lines.is_empty() {
                let show = |ui: &mut Ui| {
                    ui.label(RichText::new(lines.join("  ·  ")).color(warn));
                    let label = if self.show_replaced { "Hide" } else { "Show" };
                    if ui
                        .button(label)
                        .on_hover_text("List the values you typed that Apply replaces")
                        .clicked()
                    {
                        self.show_replaced = !self.show_replaced;
                    }
                };
                if column {
                    // The button first, at the right; the lines wrap in what is left beside it.
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        let label = if self.show_replaced { "Hide" } else { "Show" };
                        if ui
                            .add_sized(vec2(SHOW_BUTTON - 8., 26.), egui::Button::new(label))
                            .on_hover_text("List the values you typed that Apply replaces")
                            .clicked()
                        {
                            self.show_replaced = !self.show_replaced;
                        }
                        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.add(
                                egui::Label::new(RichText::new(lines.join("\n")).color(warn))
                                    .wrap(),
                            );
                        });
                    });
                } else {
                    ui.horizontal_wrapped(show);
                }
                if self.show_replaced {
                    for r in &i.replaced {
                        let song = r.row.map(|s| {
                            format!(
                                "{}: ",
                                self.songs
                                    .iter()
                                    .find(|x| x.source == s)
                                    .map(|x| x.name.as_str())
                                    .unwrap_or("")
                            )
                        });
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "{}“{}” → “{}”",
                                    song.unwrap_or_default(),
                                    r.typed.as_deref().unwrap_or("(removed)"),
                                    r.imported
                                ))
                                .small(),
                            )
                            .wrap(),
                        );
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hrx_core::model::FieldEdit;

    #[test]
    fn a_song_rows_search_fills_just_that_row() {
        let backend = hrx_ffi::api::fake_backend_without_matches();
        let id = (1..=9)
            .find(|id| {
                backend
                    .job(*id)
                    .is_ok_and(|j| j.kind == hrx_core::model::JobKind::TagTracks)
            })
            .unwrap();
        let before = backend.start_manual(id, vec![]).unwrap();
        let values = backend.manual_values(id).unwrap();
        let songs: Vec<SongRef> = values
            .songs
            .iter()
            .map(|s| SongRef {
                source: s.source,
                name: s.file_name.clone(),
                length_ms: s.length_ms,
            })
            .collect();
        let source = songs[1].source;
        let terms = Query {
            song: "Dreams".into(),
            ..Query::default()
        };
        let mut s = Search::new(id, backend.clone(), songs, terms, Some(source));
        let ctx = egui::Context::default();
        s.submit(&ctx, s.terms.clone(), 0);
        for _ in 0..500 {
            s.poll(&ctx);
            if s.searching.is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!s.results.is_empty(), "{:?}", s.error);
        s.open(&ctx, 0);
        let draft = s.preview.as_ref().expect("the row's import").draft.clone();
        let changed: Vec<_> = draft
            .rows
            .iter()
            .filter(|r| !before.rows.contains(r))
            .collect();
        assert_eq!(changed.len(), 1);
        assert_eq!(changed[0].source, source);
        assert_eq!(changed[0].title, FieldEdit::Set("Dreams".into()));
        assert_eq!(draft.shared, before.shared, "the album details stay");
    }

    /// A search has tried again before it gives up: it says why without the queue's "waiting to retry".
    #[test]
    fn a_failed_search_says_why_without_waiting_to_retry() {
        use hrx_core::musicbrainz::MusicBrainzError;
        use hrx_core::net::NetError;
        let said = |e: NetError| said(&BackendError::from(MusicBrainzError::Net(e)));
        assert_eq!(said(NetError::Offline), "No network");
        assert_eq!(
            said(NetError::Unavailable {
                host: "musicbrainz.org".into()
            }),
            "musicbrainz.org isn't answering"
        );
        assert_eq!(
            said(NetError::Status { status: 500 }),
            "The server answered 500"
        );
    }

    #[test]
    fn a_pasted_release_link_goes_alone() {
        let q = Query {
            artist: "x".into(),
            album: "https://musicbrainz.org/release/0f1b8a4e-6c3e-4f0f-9a7d-1d2a3b4c5d6e".into(),
            ..Query::default()
        };
        let l = as_link(&q);
        assert!(l.artist.is_empty() && l.album.is_empty());
        assert_eq!(l.link, q.album);
    }

    #[test]
    fn replaced_values_are_counted_by_kind() {
        use hrx_core::musicbrainz::pairing::Replaced;
        let r = |field| Replaced {
            row: None,
            field,
            typed: Some("a".into()),
            imported: "b".into(),
        };
        let i = Imported {
            draft: ManualDraft::default(),
            replaced: vec![
                r(DraftField::Title),
                r(DraftField::Title),
                r(DraftField::Title),
                r(DraftField::Album),
            ],
        };
        assert_eq!(
            replaced_lines(&i),
            ["Replaces 1 album you typed", "Replaces 3 titles you typed"]
        );
    }
}
