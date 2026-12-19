//! Edit Tags…: a job's tags entered by hand (design/manual-tagging/desktop.png, layout.md rows 1–14). The album
//! details apply to the ticked songs; each song row has its own title, number, artist and disc. Every change is saved
//! with the job as it is made, so the draft survives switching jobs and a restart; Cancel puts back the draft as it
//! was when the editor opened, Apply keeps it. Nothing is written before Write Tags in Review & save.
pub mod cover;
pub mod model;
pub mod search;

use egui::{vec2, Button, Color32, Key, RichText, TextEdit, Ui};
use hrx_core::model::{CoverEdit, CoverFacts, FieldEdit, ManualDraft, ManualSong, ManualValues};
use hrx_ffi::api::{Backend, BackendError};
use model::{Column, Shared};
use std::collections::HashMap;
use std::sync::Arc;

pub enum Action {
    Editing,
    Cancel,
    Applied,
}

/// The editor of one job, open in its main area.
pub struct Editor {
    job: u64,
    values: ManualValues,
    /// The draft when the editor opened: Cancel puts it back.
    opened: ManualDraft,
    draft: ManualDraft,
    saved: ManualDraft,
    /// The rows in the order shown, as places in `values.songs`.
    order: Vec<usize>,
    /// The row Move Up and Move Down move, as a place in `order`.
    selected: Option<usize>,
    /// What each box holds while it's typed in; dropped when the draft changes under it.
    shared_text: HashMap<&'static str, String>,
    row_text: HashMap<(usize, Column), String>,
    /// The title box to focus next (Enter, Move Up/Down), as a place in `order`.
    focus: Option<usize>,
    number_from: Option<String>,
    message: Option<String>,
    cover: Option<(Option<u64>, Option<egui::TextureHandle>)>,
    /// Album details unfolded as chosen; None until then: unfolded where three song rows fit below them.
    album_open: Option<bool>,
    /// What the last frame measured: the room the editor had, whether three rows fit under the open details, the
    /// details' height cap once they were opened by hand where they don't, and one song row's height.
    fit: Fit,
    /// The backend shared with Search MusicBrainz… and Search Cover…'s worker threads (the job view hands it over).
    pub shared: Option<Arc<dyn Backend>>,
    /// Search MusicBrainz… or Search Cover…, open in the editor's place.
    sub: Option<Sub>,
    /// A song row's context menu asked for Search MusicBrainz… (a place in `values.songs`).
    row_search: Option<usize>,
}

enum Sub {
    Search(Box<search::Search>),
    Cover(Box<cover::CoverSearch>),
}

#[derive(Default, Debug)]
struct Fit {
    room: f32,
    too_short: bool,
    cap: Option<f32>,
    /// Where the cap is meant to end, before `clear_of` keeps the controls whole in the frame's own layout.
    target: Option<f32>,
    row: f32,
    /// Where each row of album fields ends, from the top of the details: the cap stops there, never mid-row.
    stops: Vec<f32>,
    /// Where the cover square ends, from the top of the details: opened by hand, they cap below it where the
    /// song list's least rows and the footer leave room.
    cover: f32,
    /// The Album details heading's height: a cap never hides it, so they can always be folded.
    heading: f32,
    /// Where each control beside or under the cover starts and ends (a row of album fields, a cover button), from
    /// the top of the details: a cap never ends inside one.
    controls: Vec<(f32, f32)>,
    /// The cap keeps a control whole with room the song list's least rows would take: the list shows one row.
    squeeze: bool,
    /// Points the cap keeps a control whole with, taken from the space above the Songs divider (a few points, as
    /// Windows' taller lines need), so the list keeps its rows.
    tuck: f32,
    /// The warning lines, Changes line and buttons under the rows.
    footer: f32,
    /// The footer's height when the rest was measured: a message line that comes or goes measures again.
    basis: f32,
}

fn facts(c: &CoverFacts) -> String {
    let kb = c.bytes.div_ceil(1024);
    if c.width > 0 {
        format!("{} × {} · {} · {kb} KB", c.width, c.height, c.format)
    } else {
        format!("{} · {kb} KB", c.format)
    }
}

fn blue(ui: &Ui) -> Color32 {
    ui.visuals().hyperlink_color
}

fn length(ms: u64) -> String {
    let s = (ms + 500) / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

impl Editor {
    /// Opens Edit Tags on a job: starts its draft (keeping one it has) and reads what each row starts from.
    pub fn open(b: &dyn Backend, job: u64) -> Result<Editor, BackendError> {
        let draft = b.start_manual(job, vec![])?;
        let values = b.manual_values(job)?;
        Ok(Editor {
            job,
            order: (0..values.songs.len()).collect(),
            values,
            opened: draft.clone(),
            saved: draft.clone(),
            draft,
            selected: None,
            shared_text: HashMap::new(),
            row_text: HashMap::new(),
            focus: None,
            number_from: None,
            message: None,
            cover: None,
            album_open: None,
            fit: Fit::default(),
            shared: None,
            sub: None,
            row_search: None,
        })
    }

    /// The tour's sample draft: the album set, the genre removed, the first row's own title and two rows sharing a
    /// number, for its warning. The `screen` adds: a picked picture refused (`-error`), the album details folded
    /// (`-folded`, `-hover`) or open whatever the window (`-open`, `-menu`), the Number from… prompt (`-number`).
    #[cfg(feature = "pictures")]
    pub fn picture_sample(&mut self, b: &dyn Backend, screen: &str) {
        let error = screen == "edit-tags-error";
        match screen {
            // Folded from the first frame, so the hovered file name stays put and its hover text shows.
            "edit-tags-folded" | "edit-tags-hover" => self.album_open = Some(false),
            "edit-tags-open" | "edit-tags-menu" => self.album_open = Some(true),
            "edit-tags-number" => self.number_from = Some("1".into()),
            _ => {}
        }
        use hrx_core::model::ManualRow;
        self.draft.rows.clear();
        self.draft.shared.album = FieldEdit::Set("Tidewater Songs".into());
        self.draft.shared.genre = FieldEdit::Remove;
        let sources: Vec<_> = self.values.songs.iter().map(|s| s.source).collect();
        for (i, source) in sources.into_iter().take(3).enumerate() {
            let mut row = ManualRow::new(source);
            match i {
                0 => row.title = FieldEdit::Set("Harbour Lights (Live)".into()),
                _ => row.track = FieldEdit::Set("2".into()),
            }
            self.draft.rows.push(row);
        }
        // Row 3 selected, so Move Up and Move Down are on.
        self.selected = Some(2);
        self.save(b);
        if error {
            self.message = Some(
                "The picture is larger than 20 MB: choose one under 20 MB. The cover is kept as it was.".into(),
            );
        }
    }

    /// The tour's Search MusicBrainz… and Search Cover… screens, on the sample draft with Rumours' artist and album
    /// (the fake's editions) and the second row titled Dreams: `search` (results), `search-edition` (view B),
    /// `search-row` (a song row's search, view B), `search-none` (no hits: the album stays Tidewater Songs),
    /// `search-offline`, `search-busy`, `cover` (cards), `cover-thumb-failed`, `cover-offline` and `cover-kept` (a
    /// failed download, back in the editor), and the busy states `search-searching`, `search-loading` (an edition's
    /// tracklist) and `cover-loading` (the thumbnails); `search-hover`, `search-edition-hover` and `cover-hover` are
    /// `search`, `search-edition` and `cover` with the pointer on a result, a My song combo and a card.
    #[cfg(feature = "pictures")]
    pub fn search_picture(&mut self, ctx: &egui::Context, b: Arc<dyn Backend>, screen: &str) {
        use hrx_core::musicbrainz::MusicBrainzError;
        use hrx_core::net::NetError;
        // A hover screen is its screen with the pointer on a cell, a My song combo or a card.
        let screen = screen.trim_end_matches("-hover");
        let net = |e: NetError| Some(BackendError::from(MusicBrainzError::Net(e)));
        let offline = || net(NetError::Offline);
        let busy = || {
            net(NetError::Unavailable {
                host: "musicbrainz.org".into(),
            })
        };
        self.shared = Some(b.clone());
        self.draft.shared.album_artist = FieldEdit::Set("Fleetwood Mac".into());
        if screen != "search-none" {
            self.draft.shared.album = FieldEdit::Set("Rumours".into());
        }
        if let Some(row) = self.draft.rows.get_mut(1) {
            row.title = FieldEdit::Set("Dreams".into());
        }
        self.save(b.as_ref());
        if screen == "cover-kept" {
            self.message = Some(
                "Download failed. The cover is kept as it was. Try Search Cover… again.".into(),
            );
            return;
        }
        if screen.starts_with("cover") {
            self.open_cover(ctx);
            if let Some(Sub::Cover(c)) = self.sub.as_mut() {
                c.settle(ctx);
                c.picture(
                    screen == "cover-thumb-failed",
                    screen == "cover-loading",
                    (screen == "cover-offline").then(offline).flatten(),
                );
            }
            return;
        }
        let row = (screen == "search-row").then(|| self.order[1]);
        self.open_search(row);
        if let Some(Sub::Search(s)) = self.sub.as_mut() {
            if matches!(screen, "search-searching" | "search-loading") {
                if screen == "search-loading" {
                    s.picture(ctx, false, None);
                }
                s.hold(ctx, screen == "search-loading");
                return;
            }
            let refused = match screen {
                "search-offline" => offline(),
                "search-busy" => busy(),
                _ => None,
            };
            s.picture(
                ctx,
                matches!(screen, "search-edition" | "search-row"),
                refused,
            );
        }
    }

    pub fn job(&self) -> u64 {
        self.job
    }

    fn ticked(&self) -> Vec<&ManualSong> {
        self.values
            .songs
            .iter()
            .filter(|s| model::ticked(&self.draft, s))
            .collect()
    }

    /// A long file's parts are tagged together: no ticks.
    fn tickable(&self) -> bool {
        self.values
            .songs
            .iter()
            .all(|s| matches!(s.source, hrx_core::model::RowSource::File(_)))
    }

    /// Whether Search MusicBrainz… or Search Cover… is open.
    pub fn searching(&self) -> Option<&'static str> {
        match self.sub {
            Some(Sub::Search(_)) => Some("search"),
            Some(Sub::Cover(_)) => Some("cover"),
            None => None,
        }
    }

    /// The draft's terms for a search: the album details, and one row's title and artist for a row's search.
    fn query(&self, row: Option<usize>) -> hrx_core::musicbrainz::search::Query {
        let songs = self.ticked();
        let artist = [Shared::AlbumArtist, Shared::Artist]
            .into_iter()
            .map(|f| model::shared_text(f, &self.draft, &songs))
            .find(|t| !t.trim().is_empty())
            .unwrap_or_default();
        let mut q = hrx_core::musicbrainz::search::Query {
            artist,
            album: model::shared_text(Shared::Album, &self.draft, &songs),
            ..Default::default()
        };
        if let Some(song) = row.and_then(|i| self.values.songs.get(i)) {
            q.song = model::resolved(&self.draft, song, Column::Title)
                .or_else(|| song.suggested_title.clone())
                .unwrap_or_default();
            if let Some(a) = model::resolved(&self.draft, song, Column::Artist) {
                q.artist = a;
            }
            q.album = String::new();
        }
        q
    }

    /// Opens Search MusicBrainz… for the album, or for one song row (a place in `values.songs`).
    pub fn open_search(&mut self, row: Option<usize>) {
        let Some(b) = self.shared.clone() else { return };
        let songs = self
            .values
            .songs
            .iter()
            .map(|s| search::SongRef {
                source: s.source,
                name: s.file_name.clone(),
                length_ms: s.length_ms,
            })
            .collect();
        let source = row.and_then(|i| self.values.songs.get(i)).map(|s| s.source);
        self.sub = Some(Sub::Search(Box::new(search::Search::new(
            self.job,
            b,
            songs,
            self.query(row),
            source,
        ))));
    }

    /// Opens Search Cover… for the draft's artist and album.
    pub fn open_cover(&mut self, ctx: &egui::Context) {
        let Some(b) = self.shared.clone() else { return };
        // Opened before Edit Tags… drew its square (a picture tour), the card still shows the cover; a failed read
        // leaves the card's "Not loaded".
        let _ = self.load_cover(ctx, b.as_ref(), self.shown_cover());
        let current = self.cover.as_ref().and_then(|c| c.1.clone());
        let songs = self.ticked();
        let n = songs.len();
        // The current cover's card: which songs have it, then its size and format.
        let (source, size) = match self.draft.cover {
            CoverEdit::Picked => (
                format!("Picked · sets {}", model::songs(n)),
                self.values.picked_cover.as_ref().map(facts),
            ),
            CoverEdit::Remove => (format!("Removes the cover from {}", model::songs(n)), None),
            CoverEdit::Keep => {
                let mut kinds: Vec<(&CoverFacts, usize)> = Vec::new();
                for c in songs.iter().filter_map(|s| s.cover.as_ref()) {
                    match kinds.iter_mut().find(|(k, _)| *k == c) {
                        Some((_, k)) => *k += 1,
                        None => kinds.push((c, 1)),
                    }
                }
                kinds.sort_by_key(|k| std::cmp::Reverse(k.1));
                match kinds.first() {
                    Some((c, k)) => (format!("on {k} of {}", model::songs(n)), Some(facts(c))),
                    None => ("No cover on these songs".into(), None),
                }
            }
        };
        drop(songs);
        self.sub = Some(Sub::Cover(Box::new(cover::CoverSearch::new(
            self.job,
            b,
            ctx,
            self.query(None),
            cover::Current {
                texture: current,
                source,
                size: size.unwrap_or_default(),
                songs: n,
            },
        ))));
    }

    /// Search MusicBrainz… or Search Cover… in the editor's place; true while one is open.
    fn sub(&mut self, ui: &mut Ui, b: &dyn Backend) -> bool {
        let Some(sub) = self.sub.as_mut() else {
            return false;
        };
        match sub {
            Sub::Search(s) => match s.show(ui) {
                search::Outcome::Open => return true,
                search::Outcome::Cancel => self.sub = None,
                search::Outcome::Applied { draft, cover } => {
                    self.sub = None;
                    self.draft = *draft;
                    self.shared_text.clear();
                    self.row_text.clear();
                    if self.save(b) {
                        self.message = None;
                    }
                    if cover {
                        self.open_cover(ui.ctx());
                    }
                }
            },
            Sub::Cover(c) => match c.show(ui) {
                cover::Outcome::Open => return true,
                cover::Outcome::Cancel => self.sub = None,
                cover::Outcome::Taken => {
                    self.sub = None;
                    self.draft.cover = CoverEdit::Picked;
                    self.saved = self.draft.clone();
                    self.message = None;
                    if let Ok(v) = b.manual_values(self.job) {
                        self.values.picked_cover = v.picked_cover;
                    }
                    self.cover = None;
                }
                cover::Outcome::Failed(m) => {
                    self.sub = None;
                    self.message = Some(m);
                }
            },
        }
        ui.ctx().request_repaint();
        true
    }

    pub fn show(&mut self, ui: &mut Ui, b: &dyn Backend) -> Result<Action, BackendError> {
        if self.sub(ui, b) {
            return Ok(Action::Editing);
        }
        if let Some(i) = self.row_search.take() {
            self.open_search(Some(i));
            ui.ctx().request_repaint();
            return Ok(Action::Editing);
        }
        let mut action = Action::Editing;
        let command = ui.input(|i| i.modifiers.command && i.key_pressed(Key::Enter));
        let warnings = model::warnings(&self.draft, &self.values.songs);
        let invalid = model::invalid(&self.draft, &self.values.songs);
        // A message (a refused picture, a bad paste) gets a line of its own above the warnings; the footer's height
        // is the one measured on the last frame.
        let lines = usize::from(self.message.is_some()) + 1;
        let footer = if self.fit.footer > 0. {
            self.fit.footer
        } else {
            40. + 20. * lines as f32
        };
        // The song rows scroll below their fixed header, as Manual timing's do. The album details open down to the
        // last whole row of fields that leaves three whole song rows, and scroll in that; where not even one row of
        // fields fits, the first view folds them to their heading, and opening them by hand shows them down to the
        // cover's end at least, with fewer song rows (measured on the last frame, again whenever the window's size
        // or the footer's height changes).
        let room = ui.available_height();
        if room != self.fit.room || (self.fit.footer - self.fit.basis).abs() > 0.5 {
            self.fit = Fit {
                room,
                row: self.fit.row,
                footer: self.fit.footer,
                basis: self.fit.footer,
                ..Fit::default()
            };
        }
        let open = self.album_open.unwrap_or(!self.fit.too_short);
        let form_top = ui.cursor().top();
        let output = egui::ScrollArea::vertical()
            .id_salt(("edit-tags", self.job))
            .auto_shrink([false, true])
            .max_height(self.fit.cap.unwrap_or(f32::INFINITY))
            // egui's own floor is 64 points, which would show a cap above a row of fields part of the row.
            .min_scrolled_height(self.fit.cap.unwrap_or(64.))
            .show(ui, |ui| self.album(ui, b, open));
        output.inner?;
        // The height the details took (the scroll area's own rect is its whole room).
        let shown = ui.cursor().top() - form_top - ui.spacing().item_spacing.y;
        ui.add_space(2. - self.fit.tuck);
        ui.separator();
        let list = self.songs(ui, footer);
        // The details and the songs' room share `total`, whatever the cap (the tucked points are the gap's).
        let total = shown + list - self.fit.tuck;
        // `list` is the songs' room: three rows need three pitches of it (the spacing after the last stays under them).
        let gap = ui.spacing().item_spacing.y;
        let spacing = ui.spacing().item_spacing.y;
        let three = 3. * self.fit.row;
        let least = least_rows(self.fit.row, gap);
        let mut cap = self.fit.target;
        if open && self.fit.row > 0. && list + 0.5 < three {
            // One test for the first view and for opening by hand: the details show down to the last whole row of
            // fields that leaves three song rows and cuts no cover button. Where not even one row fits, the first
            // view folds them; a click wins over the three rows: they show down to the cover's end at least and
            // scroll, the songs under them.
            let room = total - three;
            let controls = &self.fit.controls;
            let next = match self
                .fit
                .stops
                .iter()
                .rev()
                .find(|&&stop| stop <= room + 0.5 && cut(stop, controls).is_none())
            {
                Some(&stop) => Some(stop),
                None if self.album_open.is_none() => {
                    if !self.fit.too_short {
                        self.fit.too_short = true;
                        ui.ctx().request_repaint();
                    }
                    None
                }
                // The list's own spacing under it is not in `room`: leave it, or the footer slips past the bottom.
                // The list keeps its least rows (two, as `songs` draws them) and the footer stays in view first.
                None => Some(
                    (room - spacing)
                        .max(self.fit.cover)
                        .min(total - least - spacing),
                ),
            };
            if next.is_some() {
                cap = next;
            }
        }
        self.fit.target = cap;
        // A control is never cut: a cap that would end inside one reaches its bottom, with room taken from the song
        // list down to one row, or else ends above it. It is judged on each frame's own layout (the cover moves
        // above the fields when the details' scroll bar takes their width), so a frame drawn before the scroll bar
        // showed leaves no mark.
        let (mut squeeze, mut tuck) = (false, 0.);
        if open && self.fit.row > 0. {
            if let Some(c) = cap {
                let one = total - (self.fit.row - gap) - spacing;
                let mut whole = clear_of(c, &self.fit.controls, one).max(self.fit.heading);
                // Past the least rows' room by no more than the space above the divider: the space gives it.
                let over = whole - (total - least - spacing);
                if over > 0.5 && over <= 2. + spacing + 0.5 {
                    tuck = over;
                }
                squeeze = over > 2. + spacing + 0.5;
                if squeeze {
                    // The list is down to one row: the details take the rest of its room, to the last line that
                    // cuts nothing, so no band is left empty above the footer.
                    whole = whole.max(clear_of(one, &self.fit.controls, one));
                }
                cap = Some(whole);
            }
        }
        // Folded, or with no cap, the list keeps its least rows again; `songs` drew this frame with the old value.
        if squeeze != self.fit.squeeze || (tuck - self.fit.tuck).abs() > 0.01 {
            self.fit.squeeze = squeeze;
            self.fit.tuck = tuck;
            ui.ctx().request_repaint();
        }
        // Measure again only when the cap moves, so an editor that can't reach three rows settles.
        if let Some(cap) = cap.filter(|&c| self.fit.cap.is_none_or(|old| (old - c).abs() > 0.5)) {
            self.fit.cap = Some(cap);
            ui.ctx().request_repaint();
        }
        if self.draft != self.saved {
            match b.set_manual(self.job, self.draft.clone()) {
                Ok(()) => self.saved = self.draft.clone(),
                Err(e) => self.message = Some(e.to_string()),
            }
        }
        let warn = ui.visuals().warn_fg_color;
        let warning = invalid
            .clone()
            .or_else(|| (!warnings.is_empty()).then(|| warnings.join("  ")));
        // The list holds whole rows only; what is left goes above the footer, so it sits at the window's bottom
        // whether or not a message takes a line.
        let spare = ui.available_height() - self.fit.footer - 1.;
        if self.fit.footer > 0. && spare > 0. {
            ui.add_space(spare);
        }
        let top = ui.cursor().top();
        // The warning line is always there, empty when all is well, so the rows above it don't move.
        let shown = [self.message.clone(), Some(warning.unwrap_or_default())];
        for text in shown.into_iter().flatten() {
            if text.is_empty() {
                ui.label("");
                continue;
            }
            ui.add(
                egui::Label::new(RichText::new(format!("⚠  {text}")).color(warn).strong())
                    .truncate()
                    .show_tooltip_when_elided(false),
            )
            .on_hover_text(text);
        }
        let changes = model::changes(&self.draft, &self.values.songs);
        ui.horizontal(|ui| {
            ui.with_layout(
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| -> Result<(), BackendError> {
                    let apply = ui
                        .add_enabled_ui(invalid.is_none(), |ui| crate::primary(ui, "Apply"))
                        .inner
                        .on_hover_text(
                            "Keep these changes in the job; nothing is written until Review & save",
                        )
                        .on_disabled_hover_text("Fix the numbers first");
                    if (apply.clicked() || (command && invalid.is_none())) && self.save(b) {
                        action = Action::Applied;
                    }
                    if ui
                        .add(Button::new("Cancel").min_size(vec2(92., 28.)))
                        .on_hover_text("Drop the changes made since Edit Tags… opened")
                        .clicked()
                    {
                        b.set_manual(self.job, self.opened.clone())?;
                        action = Action::Cancel;
                    }
                    // What Apply changes, then where the draft lives; cut short before it reaches Cancel.
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let note = "Draft kept with the job.";
                        let style = ui.style().clone();
                        let mut line = egui::text::LayoutJob::default();
                        RichText::new(format!("{changes}  ")).append_to(
                            &mut line,
                            &style,
                            egui::FontSelection::Default,
                            egui::Align::Center,
                        );
                        RichText::new(note)
                            .color(ui.visuals().weak_text_color())
                            .append_to(
                                &mut line,
                                &style,
                                egui::FontSelection::Default,
                                egui::Align::Center,
                            );
                        ui.add(
                            egui::Label::new(line)
                                .truncate()
                                .show_tooltip_when_elided(false),
                        )
                        .on_hover_text(format!("{changes} {note}"));
                    });
                    Ok(())
                },
            )
            .inner
        })
        .inner?;
        let footer = ui.min_rect().bottom() - top + ui.spacing().item_spacing.y;
        if (footer - self.fit.footer).abs() > 0.5 {
            self.fit.footer = footer;
            ui.ctx().request_repaint();
        }
        Ok(action)
    }

    fn save(&mut self, b: &dyn Backend) -> bool {
        match b.set_manual(self.job, self.draft.clone()) {
            Ok(()) => {
                self.saved = self.draft.clone();
                true
            }
            Err(e) => {
                self.message = Some(e.to_string());
                false
            }
        }
    }

    fn album(&mut self, ui: &mut Ui, b: &dyn Backend, open: bool) -> Result<(), BackendError> {
        let total = self.values.songs.len();
        let n = self.ticked().len();
        self.fit.controls.clear();
        self.fit.heading = ui
            .horizontal(|ui| {
                let fold = if open { "▾" } else { "▸" };
                if ui
                    .add(
                        Button::new(
                            RichText::new(format!("{fold}  Album details"))
                                .size(15.)
                                .strong(),
                        )
                        .frame(false),
                    )
                    .on_hover_text(if open {
                        "Fold the album details, to see more songs"
                    } else {
                        "Show the album details"
                    })
                    .clicked()
                {
                    self.album_open = Some(!open);
                }
                let line = if self.tickable() {
                    format!(
                        "Applies to {n} of {}: untick a song below to leave it out",
                        model::songs(total)
                    )
                } else {
                    format!("Applies to all {}", model::songs(total))
                };
                ui.add(
                    egui::Label::new(RichText::new(&line).weak())
                        .truncate()
                        .show_tooltip_when_elided(false),
                )
                .on_hover_text(line);
            })
            .response
            .rect
            .height();
        if !open {
            return Ok(());
        }
        let top = ui.min_rect().top();
        self.fit.stops.clear();
        self.fit.cover = top;
        ui.add_space(4.);
        // The cover sits beside the fields while three of them still fit at 150 points, else above them; the fields
        // share the width left, so the form never grows wider than the window.
        let gap = 12.;
        let cover = 96. + 8. + 140.;
        let beside = ui.available_width() - cover - 10. >= 3. * 150. + 2. * gap;
        let drawn = if beside {
            ui.horizontal_top(|ui| -> Result<(), BackendError> {
                ui.vertical(|ui| {
                    ui.set_width(cover);
                    self.cover(ui, b)
                })
                .inner?;
                ui.add_space(10.);
                ui.vertical(|ui| self.fields(ui, gap, top));
                Ok(())
            })
            .inner
        } else {
            self.cover(ui, b)?;
            ui.add_space(6.);
            self.fields(ui, gap, top);
            Ok(())
        };
        self.fit.cover -= top;
        for c in &mut self.fit.controls {
            *c = (c.0 - top, c.1 - top);
        }
        drawn
    }

    /// The album fields in rows: four to a row where they fit at 170 points each, three at 150, else two.
    /// `top` is where the details start: the end of each row is kept in `fit.stops`.
    fn fields(&mut self, ui: &mut Ui, gap: f32, top: f32) {
        let room = ui.available_width();
        let columns: usize = if room >= 4. * 170. + 3. * gap {
            4
        } else if room >= 3. * 150. + 2. * gap {
            3
        } else {
            2
        };
        let width = ((room - (columns as f32 - 1.) * gap) / columns as f32).min(260.);
        use Shared::*;
        let rows: &[&[Shared]] = match columns {
            4 => &[
                &[Album, AlbumArtist, Artist, Year],
                &[Genre, Disc, DiscTotal, TrackTotal],
            ],
            3 => &[
                &[Album, AlbumArtist, Artist],
                &[Year, Genre],
                &[Disc, DiscTotal, TrackTotal],
            ],
            _ => &[
                &[Album, AlbumArtist],
                &[Artist, Year],
                &[Genre, Disc],
                &[DiscTotal, TrackTotal],
            ],
        };
        for row in rows {
            let r = ui
                .horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for &field in *row {
                        ui.vertical(|ui| {
                            ui.set_width(width);
                            self.field(ui, field, width);
                        });
                    }
                })
                .response
                .rect;
            self.fit.controls.push((r.top(), r.bottom()));
            ui.add_space(4.);
            self.fit.stops.push(ui.min_rect().bottom() - top);
        }
    }

    fn field(&mut self, ui: &mut Ui, field: Shared, width: f32) {
        let songs: Vec<&ManualSong> = self.ticked();
        let values = model::values(field, &songs);
        let edit = field.edit(&self.draft.shared).clone();
        let note = model::shared_note(field, &self.draft, &songs);
        let start = model::shared_text(field, &self.draft, &songs);
        let n = songs.len();
        let old = match values.as_slice() {
            [(Some(v), _)] => v.clone(),
            _ => "Varies".into(),
        };
        drop(songs);
        ui.label(RichText::new(field.label()).strong());
        let mut choice = None;
        let mut typed = None;
        let height = ui.spacing().interact_size.y;
        let layout = egui::Layout::right_to_left(egui::Align::Center);
        ui.allocate_ui_with_layout(vec2(width, height), layout, |ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            let hint = match &edit {
                FieldEdit::Remove => RichText::new(&old).strikethrough().weak(),
                FieldEdit::Keep if values.len() > 1 => RichText::new("Varies").italics().weak(),
                _ => RichText::new(""),
            };
            let menu = ui
                .menu_button("▾", |ui| {
                    ui.set_min_width(width);
                    let keep = if values.len() > 1 {
                        "Keep  (Varies)"
                    } else {
                        "Keep"
                    };
                    if ui.selectable_label(edit.is_keep(), keep).clicked() {
                        choice = Some(FieldEdit::Keep);
                        ui.close();
                    }
                    for (v, count) in &values {
                        let Some(v) = v else { continue };
                        let label = format!("{v}    {}", model::songs(*count));
                        let set = FieldEdit::Set(v.clone());
                        if ui.selectable_label(edit == set, label).clicked() {
                            choice = Some(set);
                            ui.close();
                        }
                    }
                    ui.separator();
                    let remove = RichText::new(format!("Remove from {}", model::songs(n)))
                        .color(ui.visuals().warn_fg_color);
                    if ui
                        .selectable_label(edit == FieldEdit::Remove, remove)
                        .clicked()
                    {
                        choice = Some(FieldEdit::Remove);
                        ui.close();
                    }
                })
                .response
                .on_hover_text("Keep each song’s value, use one of them, or remove the tag");
            if field == Shared::Artist {
                crate::theme::picture_field(ui, "edit-tags-artist-menu", &menu);
            }
            let name = format!("{} values", field.label());
            menu.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone()));
            let text = self.shared_text.entry(field.label()).or_insert(start);
            let mut box_ = TextEdit::singleline(text)
                .desired_width(ui.available_width())
                .hint_text(hint);
            if matches!(edit, FieldEdit::Set(_)) {
                box_ = box_.text_color(blue(ui));
            }
            let r = ui.add(box_).on_hover_text(match field {
                Shared::Year => "A year, or a date such as 2019-09-26",
                Shared::Artist => "The artist of every song that doesn’t name its own",
                _ => "Type a value for every ticked song; ▾ lists their values and Remove",
            });
            if r.changed() {
                typed = Some(text.clone());
            }
        });
        if let Some(text) = typed {
            let songs = self.ticked();
            let edit = model::typed_shared(field, &text, &songs);
            *field.edit_mut(&mut self.draft.shared) = edit;
        }
        if let Some(edit) = choice {
            *field.edit_mut(&mut self.draft.shared) = edit;
            self.shared_text.remove(field.label());
            self.row_text.clear();
        }
        let colour = match field.edit(&self.draft.shared) {
            FieldEdit::Set(_) => blue(ui),
            FieldEdit::Remove => ui.visuals().warn_fg_color,
            FieldEdit::Keep => ui.visuals().weak_text_color(),
        };
        ui.add(
            egui::Label::new(RichText::new(&note).small().color(colour))
                .truncate()
                .show_tooltip_when_elided(false),
        )
        .on_hover_text(note);
    }

    /// The cover the square shows: the picked one (`Some(None)`), the ticked songs' most common one (the file of the
    /// first song that has it), or none.
    fn shown_cover(&self) -> Option<Option<u64>> {
        match self.draft.cover {
            CoverEdit::Picked => Some(None),
            CoverEdit::Remove => None,
            CoverEdit::Keep => {
                let songs = self.ticked();
                let mut kinds: Vec<(&CoverFacts, usize, u64)> = Vec::new();
                for s in &songs {
                    let Some(c) = s.cover.as_ref() else { continue };
                    match kinds.iter_mut().find(|(k, _, _)| *k == c) {
                        Some((_, k, _)) => *k += 1,
                        None => kinds.push((c, 1, s.file_id)),
                    }
                }
                kinds.sort_by_key(|k| std::cmp::Reverse(k.1));
                kinds.first().map(|k| Some(k.2))
            }
        }
    }

    /// Decodes the cover the square shows (`shown`: a song's file, or `None` inside for the picked one) unless it is
    /// the one already loaded.
    fn load_cover(
        &mut self,
        ctx: &egui::Context,
        b: &dyn Backend,
        shown: Option<Option<u64>>,
    ) -> Result<(), BackendError> {
        if self.cover.as_ref().map(|c| c.0) != shown {
            let texture = match shown {
                Some(file) => b
                    .manual_cover(self.job, file)?
                    .and_then(crate::artwork::decode)
                    .map(|image| {
                        ctx.load_texture(
                            format!("edit-tags-cover-{}-{file:?}", self.job),
                            image,
                            Default::default(),
                        )
                    }),
                None => None,
            };
            self.cover = shown.map(|file| (file, texture));
        }
        Ok(())
    }

    fn cover(&mut self, ui: &mut Ui, b: &dyn Backend) -> Result<(), BackendError> {
        let songs = self.ticked();
        let n = songs.len();
        let mut kinds: Vec<(Option<CoverFacts>, usize, u64)> = Vec::new();
        for s in &songs {
            match kinds.iter_mut().find(|(c, _, _)| *c == s.cover) {
                Some((_, k, _)) => *k += 1,
                None => kinds.push((s.cover.clone(), 1, s.file_id)),
            }
        }
        kinds.sort_by_key(|k| std::cmp::Reverse(k.1));
        drop(songs);
        let (shown, line, detail) = match self.draft.cover {
            CoverEdit::Picked => (
                Some(None),
                format!("Picked · sets {}", model::songs(n)),
                self.values.picked_cover.as_ref().map(facts),
            ),
            CoverEdit::Remove => (
                None,
                format!("Removes the cover from {}", model::songs(n)),
                None,
            ),
            CoverEdit::Keep => match kinds.iter().find(|(c, _, _)| c.is_some()) {
                Some((c, k, file)) => (
                    Some(Some(*file)),
                    format!("Keep · on {k} of {n}"),
                    c.as_ref().map(facts),
                ),
                None => (None, "No cover on these songs".into(), None),
            },
        };
        self.load_cover(ui.ctx(), b, shown)?;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 8.;
            let (rect, _) = ui.allocate_exact_size(vec2(96., 96.), egui::Sense::hover());
            // Where the square ends, on screen; `album` makes it relative to the details' top.
            self.fit.cover = rect.bottom();
            match self.cover.as_ref().and_then(|c| c.1.as_ref()) {
                Some(t) => {
                    egui::Image::new(t)
                        .fit_to_exact_size(rect.size())
                        .corner_radius(6.)
                        .paint_at(ui, rect);
                }
                None => {
                    ui.painter()
                        .rect_filled(rect, 6., ui.visuals().faint_bg_color);
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "No cover",
                        egui::FontId::proportional(12.),
                        ui.visuals().weak_text_color(),
                    );
                }
            }
            ui.vertical(|ui| {
                ui.set_width(140.);
                ui.label(RichText::new("Front cover").strong());
                let colour = match self.draft.cover {
                    CoverEdit::Keep => ui.visuals().weak_text_color(),
                    CoverEdit::Picked => blue(ui),
                    CoverEdit::Remove => ui.visuals().warn_fg_color,
                };
                ui.label(RichText::new(line).small().color(colour));
                if let Some(d) = detail {
                    ui.label(RichText::new(d).small().weak());
                }
                ui.add_space(4.);
                let choose = ui.add(Button::new("Choose Picture…").min_size(vec2(140., 26.)));
                self.fit
                    .controls
                    .push((choose.rect.top(), choose.rect.bottom()));
                if choose
                    .on_hover_text("A JPEG or PNG of up to 20 MB for every ticked song")
                    .clicked()
                {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_title("Choose Picture")
                        .add_filter("JPEG or PNG", &["jpg", "jpeg", "png"])
                        .pick_file()
                    {
                        self.pick(b, &path);
                    }
                }
                let search = ui.add_enabled(
                    self.shared.is_some(),
                    Button::new("Search Cover…").min_size(vec2(140., 26.)),
                );
                self.fit
                    .controls
                    .push((search.rect.top(), search.rect.bottom()));
                if search
                    .on_hover_text("Find this album’s front cover in the Cover Art Archive")
                    .clicked()
                {
                    self.open_cover(ui.ctx());
                }
                let last = if self.draft.cover == CoverEdit::Keep {
                    let remove = ui
                        .add_enabled(
                            kinds.iter().any(|(c, _, _)| c.is_some()),
                            Button::new("Remove").min_size(vec2(140., 26.)),
                        )
                        .on_hover_text("Take the front cover out of every ticked song");
                    if remove.clicked() {
                        self.draft.cover = CoverEdit::Remove;
                    }
                    remove.rect
                } else {
                    let keep = ui
                        .add(Button::new("Keep Covers").min_size(vec2(140., 26.)))
                        .on_hover_text("Leave each song’s cover as it is");
                    if keep.clicked() {
                        self.draft.cover = CoverEdit::Keep;
                    }
                    keep.rect
                };
                self.fit.controls.push((last.top(), last.bottom()));
            });
        });
        Ok(())
    }

    /// A picture picked as the cover: read, checked by the core and kept with the draft.
    pub fn pick(&mut self, b: &dyn Backend, path: &std::path::Path) {
        let picked = std::fs::metadata(path)
            .map_err(|e| e.to_string())
            .and_then(|m| {
                if m.len() > 20 * 1024 * 1024 {
                    Err("The picture is larger than 20 MB: choose one under 20 MB".into())
                } else {
                    std::fs::read(path).map_err(|e| e.to_string())
                }
            })
            .and_then(|bytes| {
                // Save the draft first: the core keeps the picture with the draft it holds.
                b.set_manual(self.job, self.draft.clone())
                    .and_then(|()| b.set_manual_cover(self.job, bytes))
                    .map_err(|e| e.to_string())
            });
        match picked {
            Ok(()) => {
                self.draft.cover = CoverEdit::Picked;
                self.saved = self.draft.clone();
                self.message = None;
                if let Ok(v) = b.manual_values(self.job) {
                    self.values.picked_cover = v.picked_cover;
                }
                self.cover = None;
            }
            Err(e) => {
                self.message = Some(format!("{e}. The cover is kept as it was."));
            }
        }
    }

    /// The song rows under their header, a whole number of them; returns the room there was for them.
    fn songs(&mut self, ui: &mut Ui, footer: f32) -> f32 {
        let tickable = self.tickable();
        let count = self.values.songs.len();
        let mut moved = None;
        let flagged = model::flagged(&self.draft, &self.values.songs);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Songs").size(15.).strong());
            ui.weak(count.to_string());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let open = self.number_from.is_some();
                if ui
                    .add(Button::new("Number from…").selected(open))
                    .on_hover_text("Number the ticked songs in the order shown, again from the start on each disc")
                    .clicked()
                {
                    self.number_from = if open { None } else { Some("1".into()) };
                }
                let alt = if cfg!(target_os = "macos") { "⌥" } else { "Alt+" };
                if ui
                    .add_enabled(
                        self.selected.is_some_and(|p| p + 1 < count),
                        Button::new("Move Down"),
                    )
                    .on_hover_text(format!("Move the selected song down ({alt}↓); its number stays"))
                    .clicked()
                {
                    moved = Some(1);
                }
                if ui
                    .add_enabled(self.selected.is_some_and(|p| p > 0), Button::new("Move Up"))
                    .on_hover_text(format!("Move the selected song up ({alt}↑); its number stays"))
                    .clicked()
                {
                    moved = Some(-1);
                }
            });
        });
        if let Some(text) = self.number_from.as_mut() {
            let mut go = false;
            let mut cancel = false;
            ui.horizontal(|ui| {
                ui.label("Number the ticked songs from");
                let r = ui.add(TextEdit::singleline(text).desired_width(48.));
                go = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                go |= ui.button("Number").clicked();
                cancel = ui.button("Cancel").clicked();
            });
            if go {
                match text.trim().parse::<u32>().ok().filter(|n| *n > 0) {
                    Some(start) => {
                        model::number_from(&mut self.draft, &self.values.songs, &self.order, start);
                        self.row_text.clear();
                        self.number_from = None;
                        self.message = None;
                    }
                    None => {
                        self.message = Some(format!("“{}” isn’t a number above 0.", text.trim()))
                    }
                }
            }
            if cancel {
                self.number_from = None;
            }
        }
        if moved.is_none() {
            moved = ui.input(|i| {
                if !i.modifiers.alt {
                    None
                } else if i.key_pressed(Key::ArrowUp) {
                    Some(-1)
                } else if i.key_pressed(Key::ArrowDown) {
                    Some(1)
                } else {
                    None
                }
            });
        }
        if let (Some(delta), Some(pos)) = (moved, self.selected) {
            if let Some(to) = model::move_row(&mut self.order, pos, delta) {
                self.selected = Some(to);
                self.focus = Some(to);
            }
        }
        // The rows leave the scroll bar its own width, as the licence box does; the header lines up with them.
        let width = ui.available_width() - ui.spacing().scroll.allocated_width();
        // Handle, tick, No., Title, Artist, Disc, File, Length.
        // The tick's cell is as wide as a checkbox is in a 24-point row.
        let fixed = 16. + 24. + 44. + 40. + 52.;
        let flex = (width - fixed - 7. * ui.spacing().item_spacing.x).max(300.);
        // Title, Artist and File share what is left by what their longest text needs (a box's text plus its
        // padding), so titles and file names show whole wherever the window allows; extra room is shared by need,
        // and a shortfall is taken from Artist first (down to 14%), then from Title and File alike.
        let font = egui::TextStyle::Body.resolve(ui.style());
        let measure = |text: String| {
            ui.painter()
                .layout_no_wrap(text, font.clone(), Color32::WHITE)
                .size()
                .x
        };
        let (mut title, mut artist, mut file) = (0f32, 0f32, 0f32);
        for song in &self.values.songs {
            for column in [Column::Title, Column::Artist] {
                let shown = model::row_text(&self.draft, song, column);
                let under = match column {
                    Column::Title => song.suggested_title.clone().unwrap_or_default(),
                    _ => model::inherited(&self.draft, song, column),
                };
                let need = measure(shown).max(measure(under)) + 24.;
                if column == Column::Title {
                    title = title.max(need);
                } else {
                    artist = artist.max(need);
                }
            }
            file = file.max(measure(song.file_name.clone()) + 4.);
        }
        let (title, artist, file) = share(flex, title.max(60.), artist.max(60.), file.max(60.));
        let widths = [16., 24., 44., title, artist, 40., file, 52.];
        ui.horizontal(|ui| {
            for (w, label) in widths
                .iter()
                .zip(["", "", "No.", "Title", "Artist", "Disc", "File", "Length"])
            {
                let layout = if label == "Length" {
                    egui::Layout::right_to_left(egui::Align::Center)
                } else {
                    egui::Layout::left_to_right(egui::Align::Center)
                };
                ui.allocate_ui_with_layout(vec2(*w, 20.), layout, |ui| {
                    ui.set_min_width(*w);
                    if label == "Length" {
                        ui.add_space(LENGTH_INSET);
                    }
                    ui.label(RichText::new(label).strong());
                });
            }
        });
        ui.separator();
        let mut drop_at = None;
        // Whole rows only, ending on the last one's bottom edge: never on half a row.
        let pitch = self.fit.row.max(1.);
        let gap = ui.spacing().item_spacing.y;
        let room = ui.available_height() - footer;
        // Squeezed by a cap that keeps a control whole, the list may show a single row.
        let list = if self.fit.squeeze {
            ((room / pitch).floor() * pitch).max(pitch) - gap
        } else {
            rows_in(room, pitch, gap)
        };
        egui::ScrollArea::vertical()
            .id_salt(("edit-tags-songs", self.job))
            .auto_shrink([false, false])
            // egui's own floor is 64 points, which would show a sliver of the next row under two.
            .min_scrolled_height(list)
            .max_height(list)
            .show(ui, |ui| {
                for pos in 0..self.order.len() {
                    let i = self.order[pos];
                    let row = ui.horizontal(|ui| {
                        ui.spacing_mut().interact_size.y = 24.;
                        let handle = ui
                            .dnd_drag_source(
                                egui::Id::unique(("edit-tags-row", self.job, i)),
                                pos,
                                |ui| {
                                    ui.allocate_exact_size(
                                        vec2(widths[0], 22.),
                                        egui::Sense::hover(),
                                    );
                                },
                            )
                            .response;
                        let c = handle.rect.center();
                        for dx in [-2.5, 2.5] {
                            for dy in [-5., 0., 5.] {
                                ui.painter().circle_filled(
                                    c + vec2(dx, dy),
                                    1.4,
                                    ui.visuals().weak_text_color(),
                                );
                            }
                        }
                        handle.on_hover_text("Drag to move the song; its number stays");
                        let song = &self.values.songs[i];
                        let mut on = model::ticked(&self.draft, song);
                        let tick = ui
                            .add_enabled_ui(tickable, |ui| {
                                ui.add_sized(
                                    vec2(widths[1], 22.),
                                    egui::Checkbox::without_text(&mut on),
                                )
                            })
                            .inner
                            .on_hover_text(
                                "Ticked songs get the album details; unticked ones aren’t written",
                            );
                        if tick.changed() {
                            let file = song.file_id;
                            model::tick(&mut self.draft, &self.values.songs, file, on);
                        }
                        for (column, w) in [
                            (Column::Number, widths[2]),
                            (Column::Title, widths[3]),
                            (Column::Artist, widths[4]),
                            (Column::Disc, widths[5]),
                        ] {
                            let flag = flagged.contains(&(i, column));
                            self.cell(ui, pos, i, column, w, flag);
                        }
                        let song = &self.values.songs[i];
                        ui.allocate_ui_with_layout(
                            vec2(widths[6], 22.),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.set_min_width(widths[6]);
                                let file = ui
                                    .add(
                                        egui::Label::new(RichText::new(&song.file_name).weak())
                                            .truncate()
                                            .show_tooltip_when_elided(false),
                                    )
                                    .on_hover_text(&song.file_name);
                                if pos == 2 {
                                    crate::theme::picture_field(ui, "edit-tags-file", &file);
                                }
                            },
                        );
                        ui.allocate_ui_with_layout(
                            vec2(widths[7], 22.),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                ui.set_min_width(widths[7]);
                                ui.add_space(LENGTH_INSET);
                                ui.label(length(song.length_ms));
                            },
                        );
                    });
                    if pos == 0 {
                        self.fit.row = row.response.rect.height() + ui.spacing().item_spacing.y;
                    }
                    if self.selected == Some(pos) {
                        // Inside the row, in the room its cells leave: drawn outside, the list's clip cut its
                        // top on the first row and its right side on every row.
                        ui.painter().rect_stroke(
                            row.response.rect,
                            4.,
                            egui::Stroke::new(1., ui.visuals().selection.stroke.color),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if let Some(from) = row.response.dnd_release_payload::<usize>() {
                        drop_at = Some((*from, pos));
                    }
                }
            });
        if let Some((from, to)) = drop_at {
            if from != to && from < self.order.len() && to < self.order.len() {
                let i = self.order.remove(from);
                self.order.insert(to, i);
                self.selected = Some(to);
            }
        }
        room
    }

    /// One editable cell; `flag` frames it amber, for the warning that names it.
    fn cell(&mut self, ui: &mut Ui, pos: usize, i: usize, column: Column, width: f32, flag: bool) {
        let song = &self.values.songs[i];
        let start = model::row_text(&self.draft, song, column);
        let hint = match column {
            Column::Artist | Column::Disc => model::inherited(&self.draft, song, column),
            Column::Title => song.suggested_title.clone().unwrap_or_default(),
            Column::Number => String::new(),
        };
        let own = self
            .draft
            .row(song.source)
            .is_some_and(|r| matches!(column.edit(r), FieldEdit::Set(_)));
        let key = (i, column);
        let text = self.row_text.entry(key).or_insert(start);
        let mut edit = TextEdit::singleline(text)
            .desired_width(width)
            .hint_text(RichText::new(hint).weak());
        if own {
            edit = edit.text_color(blue(ui));
        }
        let id = egui::Id::unique(("edit-tags-cell", self.job, i, column as u8));
        let edit = edit.id(id);
        if column == Column::Title && self.focus == Some(pos) {
            ui.memory_mut(|m| m.request_focus(id));
            self.focus = None;
        }
        // Several lines pasted into a title fill the titles from this row down, after checking the count.
        let mut pasted = None;
        if column == Column::Title && ui.memory(|m| m.has_focus(id)) {
            ui.input_mut(|input| {
                input.events.retain(|e| match e {
                    egui::Event::Paste(p) if p.trim_end().contains('\n') => {
                        pasted = Some(p.clone());
                        false
                    }
                    _ => true,
                })
            });
        }
        let r = ui.add_sized(vec2(width, 22.), edit);
        let mut search = false;
        r.context_menu(|ui| {
            if ui
                .button("Search MusicBrainz…")
                .on_hover_text("Find this song on MusicBrainz and fill just this row")
                .clicked()
            {
                search = true;
                ui.close();
            }
        });
        if search {
            self.row_search = Some(i);
        }
        if flag {
            ui.painter().rect_stroke(
                r.rect,
                ui.visuals().widgets.inactive.corner_radius,
                egui::Stroke::new(1.5, ui.visuals().warn_fg_color),
                egui::StrokeKind::Inside,
            );
        }
        if r.gained_focus() || r.clicked() {
            self.selected = Some(pos);
        }
        let changed = r.changed().then(|| text.clone());
        let enter =
            column == Column::Title && r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if let Some(text) = changed {
            let song = &self.values.songs[i];
            model::typed_row(&mut self.draft, song, column, &text);
        }
        if enter && pos + 1 < self.order.len() {
            self.focus = Some(pos + 1);
        }
        if let Some(p) = pasted {
            match model::paste_titles(&mut self.draft, &self.values.songs, &self.order, pos, &p) {
                Ok(_) => {
                    self.row_text.clear();
                    self.message = None;
                }
                Err(e) => self.message = Some(e),
            }
        }
    }
}

#[cfg(test)]
mod tests;

/// Room kept at the right end of the Length column: a digit's ink reaches past its advance, and the list's clip
/// ends where the column does, so "4:20" would lose its last pixel.
const LENGTH_INSET: f32 = 2.;

/// The control (top and bottom) a cap at `y` would end inside, if any.
fn cut(y: f32, controls: &[(f32, f32)]) -> Option<(f32, f32)> {
    controls
        .iter()
        .find(|c| c.0 + 0.5 < y && y < c.1 - 0.5)
        .copied()
}

/// Where a cap meant to end at `cap` ends so that it cuts no control: below each control it would cut, while that
/// stays within `most`, else above it.
fn clear_of(cap: f32, controls: &[(f32, f32)], most: f32) -> f32 {
    let mut down = cap;
    while let Some((_, bottom)) = cut(down, controls) {
        down = bottom;
    }
    if down <= most + 0.5 {
        return down;
    }
    let mut up = cap;
    while let Some((top, _)) = cut(up, controls) {
        up = top;
    }
    up
}

/// Title, Artist and File widths out of `flex`, from what each needs (see the song rows).
fn share(flex: f32, title: f32, artist: f32, file: f32) -> (f32, f32, f32) {
    let need = title + artist + file;
    if need <= flex {
        let k = flex / need;
        return (title * k, artist * k, file * k);
    }
    let artist = artist.min(flex - title - file).max(flex * 0.14);
    let k = (flex - artist) / (title + file);
    (title * k, artist, file * k)
}

/// The song list's height in `room`: whole rows only (at least the 72 points that hold two), ending on the last
/// row's bottom edge. The spacing after the last row stays in `room`, under the list, so the footer keeps its place.
fn rows_in(room: f32, pitch: f32, gap: f32) -> f32 {
    ((room.max(72.) / pitch).floor() * pitch).max(pitch) - gap
}

/// The least song list the details opened by hand leave: what `rows_in` gives the smallest room.
fn least_rows(pitch: f32, gap: f32) -> f32 {
    rows_in(0., pitch, gap)
}
