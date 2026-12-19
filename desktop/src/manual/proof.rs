//! The manual tagging proof (docs/studies/manual-tagging.md, "Build order and proof", step 4; docs/proof/manual-tagging.md):
//! the whole desktop app, on the real backend in a scratch folder, finishes the same album by hand with no service,
//! then again with MusicBrainz throttled, with a source moved away between the preview and Write Tags, and with the
//! network lost between them. The album: two discs of real songs by two artists (Nine Inch Nails' "The Slip" and
//! Brad Sucks' "Out of It", both free on archive.org), the second disc missing its track 2. ffprobe, not the
//! core's tag reader, reads what was written.
//!
//! These need the test audio (fetched once into the shared cache, as core's tests do), ffprobe, and for the
//! network-loss run a live connection to MusicBrainz, so they run by name on each computer:
//! `cargo test -p herbs-remixer proof -- --ignored --test-threads 1`.

use super::Editor;
use crate::ui_test::frame;
use crate::{App, Page};
use egui::{Context, Event, Pos2, Ui};
use hrx_core::model::*;
use hrx_core::musicbrainz::cover::CoverImage;
use hrx_core::musicbrainz::pairing::{ImportFields, Imported, TrackRef};
use hrx_core::musicbrainz::search::{Appearance, Page as SearchPage, Query};
use hrx_core::musicbrainz::MusicBrainzError;
use hrx_core::net::{Connectivity, NetError, Network};
use hrx_ffi::api::*;
use hrx_ffi::real::Real;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// ---------- the album ----------

/// One song of the album: the archive.org file, where it goes, and what is typed for it.
struct Song {
    item: &'static str,
    file: &'static str,
    folder: &'static str,
    title: &'static str,
    artist: &'static str,
    disc: u32,
    track: u32,
}

const ALBUM: &str = "TEST Two Discs";
const SONGS: [Song; 5] = [
    Song {
        item: "nine_inch_nails_the_slip",
        file: "01_999999",
        folder: "CD1",
        title: "TEST 999,999",
        artist: "Nine Inch Nails",
        disc: 1,
        track: 1,
    },
    Song {
        item: "nine_inch_nails_the_slip",
        file: "02_1000000",
        folder: "CD1",
        title: "TEST 1,000,000",
        artist: "Nine Inch Nails",
        disc: 1,
        track: 2,
    },
    Song {
        item: "Out_Of_It-3406",
        file: "Brad_Sucks_-_04_-_Bad_Sign",
        folder: "CD1",
        title: "TEST Bad Sign",
        artist: "Brad Sucks",
        disc: 1,
        track: 3,
    },
    Song {
        item: "nine_inch_nails_the_slip",
        file: "03_letting_you",
        folder: "CD2",
        title: "TEST Letting You",
        artist: "Nine Inch Nails",
        disc: 2,
        track: 1,
    },
    // Track 2 of disc 2 is the song we don't have.
    Song {
        item: "Out_Of_It-3406",
        file: "Brad_Sucks_-_07_-_Total_Breakdown",
        folder: "CD2",
        title: "TEST Total Breakdown",
        artist: "Brad Sucks",
        disc: 2,
        track: 3,
    },
];

/// The shared test-audio cache (~/Library/Caches/herbs-remixer/test-audio on the Mac), as core's tests use it.
fn cache() -> PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .expect("a home folder");
    let base = if home.join("Library/Caches").is_dir() {
        home.join("Library/Caches")
    } else {
        home.join(".cache")
    };
    let dir = base.join("herbs-remixer/test-audio");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The song as archive.org has it, fetched once under the name core's tests give it.
fn audio(song: &Song) -> PathBuf {
    let name = if song.item.starts_with("nine") {
        format!("test-slip-{}.mp3", song.file)
    } else {
        format!("test-bradsucks-{}.mp3", song.file)
    };
    let path = cache().join(name);
    static FETCHING: Mutex<()> = Mutex::new(());
    let _turn = FETCHING.lock().unwrap_or_else(|e| e.into_inner());
    if !path.is_file() {
        let tmp = path.with_extension("part.mp3");
        let out = Command::new("curl")
            .args(["-sfL", "-A", "HerbsRemixerTests/0.1", "-o"])
            .arg(&tmp)
            .arg(format!(
                "https://archive.org/download/{}/{}.mp3",
                song.item, song.file
            ))
            .output()
            .expect("curl");
        assert!(out.status.success(), "fetching {}: {:?}", song.file, out);
        std::fs::rename(&tmp, &path).unwrap();
    }
    path
}

/// Answers each lookup by the switches: online or not, MusicBrainz throttling or not.
#[derive(Default)]
struct Switches {
    online: AtomicBool,
    throttled: AtomicBool,
}

struct Net(Arc<Switches>);

impl Connectivity for Net {
    fn network(&self) -> Network {
        if self.0.online.load(Ordering::SeqCst) {
            Network::Other
        } else {
            Network::None
        }
    }
}

/// The real backend, but while `throttled` every MusicBrainz search and cover call ends as the real one does once
/// MusicBrainz has answered 503 to each retry: musicbrainz.org isn't answering.
struct Throttle {
    inner: Arc<Real>,
    switches: Arc<Switches>,
}

impl Throttle {
    fn refused(&self, _call: &str) -> Result<(), BackendError> {
        if self.switches.throttled.load(Ordering::SeqCst) {
            Err(BackendError::from(MusicBrainzError::Net(
                NetError::Unavailable {
                    host: "musicbrainz.org".into(),
                },
            )))
        } else {
            Ok(())
        }
    }
}

impl Backend for Throttle {
    fn set_listener(&self, listener: Option<Arc<dyn Listener>>) {
        Backend::set_listener(self.inner.as_ref(), listener)
    }
    fn add(&self, uris: Vec<String>, way: AddWay) -> Result<Vec<AddedItem>, BackendError> {
        Backend::add(self.inner.as_ref(), uris, way)
    }
    fn added(&self) -> Vec<AddedItem> {
        Backend::added(self.inner.as_ref())
    }
    fn remove_added(&self, id: u64) -> Result<(), BackendError> {
        Backend::remove_added(self.inner.as_ref(), id)
    }
    fn clear_added(&self) {
        Backend::clear_added(self.inner.as_ref())
    }
    fn start(&self) -> Result<Vec<u64>, BackendError> {
        Backend::start(self.inner.as_ref())
    }
    fn start_selected(&self, selected: Vec<u64>) -> Result<Vec<u64>, BackendError> {
        Backend::start_selected(self.inner.as_ref(), selected)
    }
    fn start_together(&self, selected: Vec<u64>) -> Result<u64, BackendError> {
        Backend::start_together(self.inner.as_ref(), selected)
    }
    fn take_import_warnings(&self) -> Vec<String> {
        Backend::take_import_warnings(self.inner.as_ref())
    }
    fn queued_files(&self) -> Vec<AudioFile> {
        Backend::queued_files(self.inner.as_ref())
    }
    fn queue(&self) -> QueueView {
        Backend::queue(self.inner.as_ref())
    }
    fn job(&self, id: u64) -> Result<Job, BackendError> {
        Backend::job(self.inner.as_ref(), id)
    }
    fn pause_all(&self) {
        Backend::pause_all(self.inner.as_ref())
    }
    fn resume_all(&self) {
        Backend::resume_all(self.inner.as_ref())
    }
    fn pause_job(&self, id: u64) -> Result<(), BackendError> {
        Backend::pause_job(self.inner.as_ref(), id)
    }
    fn resume_job(&self, id: u64) -> Result<(), BackendError> {
        Backend::resume_job(self.inner.as_ref(), id)
    }
    fn outputs_intact(&self, id: u64) -> bool {
        Backend::outputs_intact(self.inner.as_ref(), id)
    }
    fn cancel_job(&self, id: u64) -> Result<(), BackendError> {
        Backend::cancel_job(self.inner.as_ref(), id)
    }
    fn remove_job(&self, id: u64, delete_outputs: bool) -> Result<(), BackendError> {
        Backend::remove_job(self.inner.as_ref(), id, delete_outputs)
    }
    fn move_to_album(&self, file_id: u64, to_job: Option<u64>) -> Result<u64, BackendError> {
        Backend::move_to_album(self.inner.as_ref(), file_id, to_job)
    }
    fn split(&self, job_id: u64) -> Result<SplitView, BackendError> {
        Backend::split(self.inner.as_ref(), job_id)
    }
    fn manual_split(&self, job_id: u64) -> Result<SplitView, BackendError> {
        Backend::manual_split(self.inner.as_ref(), job_id)
    }
    fn waveform(
        &self,
        job_id: u64,
        from_ms: u64,
        to_ms: u64,
        buckets: u32,
    ) -> Result<Waveform, BackendError> {
        Backend::waveform(self.inner.as_ref(), job_id, from_ms, to_ms, buckets)
    }
    fn set_manual_cuts(
        &self,
        job_id: u64,
        original: SplitView,
        cuts_ms: Vec<u64>,
        ends_ms: Vec<Option<u64>>,
    ) -> Result<SplitView, BackendError> {
        Backend::set_manual_cuts(self.inner.as_ref(), job_id, original, cuts_ms, ends_ms)
    }
    fn add_split_point(&self, job_id: u64, at_ms: u64) -> Result<SplitView, BackendError> {
        Backend::add_split_point(self.inner.as_ref(), job_id, at_ms)
    }
    fn remove_split_point(&self, job_id: u64, point_id: u64) -> Result<SplitView, BackendError> {
        Backend::remove_split_point(self.inner.as_ref(), job_id, point_id)
    }
    fn move_split_point(
        &self,
        job_id: u64,
        point_id: u64,
        at_ms: u64,
    ) -> Result<SplitView, BackendError> {
        Backend::move_split_point(self.inner.as_ref(), job_id, point_id, at_ms)
    }
    fn snap_to_silence(&self, job_id: u64, point_id: u64) -> Result<SplitView, BackendError> {
        Backend::snap_to_silence(self.inner.as_ref(), job_id, point_id)
    }
    fn set_side_start(
        &self,
        job_id: u64,
        point_id: u64,
        on: bool,
    ) -> Result<SplitView, BackendError> {
        Backend::set_side_start(self.inner.as_ref(), job_id, point_id, on)
    }
    fn mark_checked(&self, job_id: u64, point_id: u64) -> Result<SplitView, BackendError> {
        Backend::mark_checked(self.inner.as_ref(), job_id, point_id)
    }
    fn detect_silence(
        &self,
        job_id: u64,
        threshold_db: i16,
        min_silence_ms: u32,
    ) -> Result<SplitView, BackendError> {
        Backend::detect_silence(self.inner.as_ref(), job_id, threshold_db, min_silence_ms)
    }
    fn set_track_count(&self, job_id: u64, count: u32) -> Result<SplitView, BackendError> {
        Backend::set_track_count(self.inner.as_ref(), job_id, count)
    }
    fn undo_split(&self, job_id: u64) -> Result<SplitView, BackendError> {
        Backend::undo_split(self.inner.as_ref(), job_id)
    }
    fn redo_split(&self, job_id: u64) -> Result<SplitView, BackendError> {
        Backend::redo_split(self.inner.as_ref(), job_id)
    }
    fn set_tracklist_only(&self, job_id: u64, on: bool) -> Result<(), BackendError> {
        Backend::set_tracklist_only(self.inner.as_ref(), job_id, on)
    }
    fn candidates(&self, job_id: u64) -> Result<CandidatesView, BackendError> {
        Backend::candidates(self.inner.as_ref(), job_id)
    }
    fn set_hints(
        &self,
        job_id: u64,
        artist: Option<String>,
        album: Option<String>,
    ) -> Result<CandidatesView, BackendError> {
        Backend::set_hints(self.inner.as_ref(), job_id, artist, album)
    }
    fn compare_lengths(
        &self,
        job_id: u64,
        release_id: String,
    ) -> Result<Vec<LengthPair>, BackendError> {
        Backend::compare_lengths(self.inner.as_ref(), job_id, release_id)
    }
    fn use_release(&self, job_id: u64, release_id: String) -> Result<(), BackendError> {
        Backend::use_release(self.inner.as_ref(), job_id, release_id)
    }
    fn tag_preview(&self, job_id: u64) -> Result<TagPreview, BackendError> {
        Backend::tag_preview(self.inner.as_ref(), job_id)
    }
    fn choose_lyrics(
        &self,
        job_id: u64,
        track: u32,
        song_id: Option<u64>,
    ) -> Result<(), BackendError> {
        Backend::choose_lyrics(self.inner.as_ref(), job_id, track, song_id)
    }
    fn start_manual(&self, job_id: u64, selection: Vec<u64>) -> Result<ManualDraft, BackendError> {
        Backend::start_manual(self.inner.as_ref(), job_id, selection)
    }
    fn set_manual(&self, job_id: u64, draft: ManualDraft) -> Result<(), BackendError> {
        Backend::set_manual(self.inner.as_ref(), job_id, draft)
    }
    fn manual_values(&self, job_id: u64) -> Result<ManualValues, BackendError> {
        Backend::manual_values(self.inner.as_ref(), job_id)
    }
    fn manual_cover(
        &self,
        job_id: u64,
        file_id: Option<u64>,
    ) -> Result<Option<Vec<u8>>, BackendError> {
        Backend::manual_cover(self.inner.as_ref(), job_id, file_id)
    }
    fn set_manual_cover(&self, job_id: u64, picture: Vec<u8>) -> Result<(), BackendError> {
        Backend::set_manual_cover(self.inner.as_ref(), job_id, picture)
    }
    fn discard_manual(&self, job_id: u64) -> Result<(), BackendError> {
        Backend::discard_manual(self.inner.as_ref(), job_id)
    }
    fn manual_search(
        &self,
        job_id: u64,
        query: Query,
        offset: u32,
    ) -> Result<Option<SearchPage>, BackendError> {
        self.refused("manual_search")?;
        Backend::manual_search(self.inner.as_ref(), job_id, query, offset)
    }
    fn manual_edition(
        &self,
        job_id: u64,
        release_id: String,
    ) -> Result<Option<EditionView>, BackendError> {
        self.refused("manual_edition")?;
        Backend::manual_edition(self.inner.as_ref(), job_id, release_id)
    }
    fn manual_pair(
        &self,
        job_id: u64,
        source: RowSource,
        track: Option<TrackRef>,
    ) -> Result<TrackPairing, BackendError> {
        Backend::manual_pair(self.inner.as_ref(), job_id, source, track)
    }
    fn manual_import(&self, job_id: u64, fields: ImportFields) -> Result<Imported, BackendError> {
        Backend::manual_import(self.inner.as_ref(), job_id, fields)
    }
    fn manual_import_song(
        &self,
        job_id: u64,
        source: RowSource,
        artist: String,
        appearance: Appearance,
        fields: ImportFields,
    ) -> Result<Imported, BackendError> {
        Backend::manual_import_song(
            self.inner.as_ref(),
            job_id,
            source,
            artist,
            appearance,
            fields,
        )
    }
    fn manual_cover_images(
        &self,
        job_id: u64,
        release_id: String,
    ) -> Result<Option<Vec<CoverImage>>, BackendError> {
        self.refused("manual_cover_images")?;
        Backend::manual_cover_images(self.inner.as_ref(), job_id, release_id)
    }
    fn manual_cover_thumbnail(
        &self,
        job_id: u64,
        release_id: String,
        image: Option<CoverImage>,
    ) -> Result<Option<Vec<u8>>, BackendError> {
        self.refused("manual_cover_thumbnail")?;
        Backend::manual_cover_thumbnail(self.inner.as_ref(), job_id, release_id, image)
    }
    fn take_manual_cover(
        &self,
        job_id: u64,
        release_id: String,
        image: Option<CoverImage>,
    ) -> Result<bool, BackendError> {
        self.refused("take_manual_cover")?;
        Backend::take_manual_cover(self.inner.as_ref(), job_id, release_id, image)
    }
    fn match_to_track(
        &self,
        job_id: u64,
        index: u32,
        track_number: Option<String>,
    ) -> Result<TagPreview, BackendError> {
        Backend::match_to_track(self.inner.as_ref(), job_id, index, track_number)
    }
    fn write(&self, job_id: u64, split_anyway: bool) -> Result<WriteOutcome, BackendError> {
        Backend::write(self.inner.as_ref(), job_id, split_anyway)
    }
    fn export_cue(&self, job_id: u64) -> Result<String, BackendError> {
        Backend::export_cue(self.inner.as_ref(), job_id)
    }
    fn export_tracklist(&self, job_id: u64) -> Result<String, BackendError> {
        Backend::export_tracklist(self.inner.as_ref(), job_id)
    }
    fn export_history_cue(&self, history_id: u64) -> Result<String, BackendError> {
        Backend::export_history_cue(self.inner.as_ref(), history_id)
    }
    fn forget_completed(&self) -> Result<(), BackendError> {
        Backend::forget_completed(self.inner.as_ref())
    }
    fn history(&self) -> Vec<HistoryEntry> {
        Backend::history(self.inner.as_ref())
    }
    fn clear_history(&self, ids: Vec<u64>) -> Result<(), BackendError> {
        Backend::clear_history(self.inner.as_ref(), ids)
    }
    fn undo(&self, history_id: u64) -> Result<(), BackendError> {
        Backend::undo(self.inner.as_ref(), history_id)
    }
    fn change_release(&self, history_id: u64) -> Result<u64, BackendError> {
        Backend::change_release(self.inner.as_ref(), history_id)
    }
    fn settings(&self) -> Settings {
        Backend::settings(self.inner.as_ref())
    }
    fn set_settings(&self, settings: Settings) -> Result<(), BackendError> {
        Backend::set_settings(self.inner.as_ref(), settings)
    }
    fn cache_bytes(&self) -> u64 {
        Backend::cache_bytes(self.inner.as_ref())
    }
    fn clear_cache(&self) {
        Backend::clear_cache(self.inner.as_ref())
    }
}

// ---------- the app, driven as a person would ----------

/// A scratch copy of the app: its own data and Music folders, the album's songs copied in.
struct Proof {
    dir: PathBuf,
    switches: Arc<Switches>,
    real: Arc<Real>,
    backend: Arc<dyn Backend>,
    app: App,
    ctx: Context,
    sources: Vec<PathBuf>,
    before: Vec<String>,
    /// How many times a write offered to delete the originals (the proof keeps them).
    offered: u32,
}

impl Drop for Proof {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }
}

fn sha(path: &Path) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(std::fs::read(path).unwrap()))
}

impl Proof {
    fn new(name: &str, online: bool) -> Proof {
        // The real path: on the Mac the temp folder is under the /var symlink, and the app never offers to delete
        // originals reached through a symlink, so the proof would skip that question there.
        let dir = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("hrx-proof-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut sources = Vec::new();
        for song in &SONGS {
            let to = dir
                .join("in")
                .join(song.folder)
                .join(format!("{}.mp3", song.file));
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(audio(song), &to).unwrap();
            sources.push(to);
        }
        let before = sources.iter().map(|p| sha(p)).collect();
        let switches = Arc::new(Switches::default());
        switches.online.store(online, Ordering::SeqCst);
        let mut config = hrx_core::jobs::Config::new(dir.join("data"), &dir);
        config.music_dir = Some(dir.join("Music"));
        let real = Arc::new(
            Real::open_config(config, "", Arc::new(Net(switches.clone())))
                .expect("the backend opens"),
        );
        let backend: Arc<dyn Backend> = Arc::new(Throttle {
            inner: real.clone(),
            switches: switches.clone(),
        });
        let mut app = App::new(backend.clone());
        app.real = Some(real.clone());
        let ctx = Context::default();
        crate::theme::configure(&ctx);
        Proof {
            dir,
            switches,
            real,
            backend,
            app,
            ctx,
            sources,
            before,
            offered: 0,
        }
    }

    fn draw(&mut self) -> egui::FullOutput {
        let app = &mut self.app;
        frame(&self.ctx, vec![], &mut |ui: &mut Ui| {
            eframe::App::ui(app, ui, &mut eframe::Frame::_new_kittest())
        })
    }

    /// Every text the window shows now.
    fn texts(&mut self) -> Vec<String> {
        self.draw()
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.text().to_string()),
                _ => None,
            })
            .collect()
    }

    /// Presses and releases the pointer on the text `label`, as a click.
    fn click(&mut self, label: &str) {
        let output = self.draw();
        let Some(pos): Option<Pos2> = crate::ui_test::find(&output, label) else {
            panic!("no “{label}” to click: {:?}", self.texts());
        };
        for pressed in [true, false] {
            let event = Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            let app = &mut self.app;
            frame(
                &self.ctx,
                vec![Event::PointerMoved(pos), event],
                &mut |ui: &mut Ui| eframe::App::ui(app, ui, &mut eframe::Frame::_new_kittest()),
            );
        }
    }

    /// Draws until a text holding `part` shows (a worker thread's answer is in), for up to `secs`.
    fn wait_for(&mut self, part: &str, secs: u64) -> String {
        let until = Instant::now() + Duration::from_secs(secs);
        loop {
            if let Some(t) = self.texts().into_iter().find(|t| t.contains(part)) {
                return t.trim_start_matches(['⚠', ' ']).to_string();
            }
            assert!(
                Instant::now() < until,
                "“{part}” never showed: {:?}",
                self.texts()
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Draws until the app's own task (Starting Edit Tags…, Working…) has finished.
    fn settle(&mut self) {
        let until = Instant::now() + Duration::from_secs(120);
        self.draw();
        while self.app.running.is_some() {
            assert!(Instant::now() < until, "still busy: {}", self.app.message);
            std::thread::sleep(Duration::from_millis(20));
            self.draw();
        }
        self.draw();
    }

    /// Import: the five songs added under Tag Tracks, all checked, then Edit Tags… keeps them as one album.
    fn start_by_hand(&mut self) -> u64 {
        let paths = self
            .sources
            .iter()
            .map(|p| p.display().to_string())
            .collect();
        self.backend.add(paths, AddWay::TagTracks).unwrap();
        self.wait_for("5 checked songs, kept together as one album:", 5);
        self.click("Edit Tags…");
        self.settle();
        let Page::Job(id) = self.app.page else {
            panic!("Edit Tags… opens the job: {:?}", self.texts())
        };
        let until = Instant::now() + Duration::from_secs(10);
        while self.editor().is_none() {
            assert!(
                Instant::now() < until,
                "the job opens in Edit Tags…: {:?}",
                self.texts()
            );
            std::thread::sleep(Duration::from_millis(20));
            self.draw();
        }
        id
    }

    fn editor(&mut self) -> Option<&mut Editor> {
        self.app.job.edit_tags.as_mut()
    }

    /// Cancel in a search, then back in Edit Tags… (opened again where the search went back elsewhere).
    fn cancel_search(&mut self) {
        self.click("Cancel");
        self.draw();
        if self.editor().is_none() {
            self.click("Edit Tags…");
            self.draw();
        }
        assert!(self.editor().is_some(), "{:?}", self.texts());
    }

    /// The album details typed once, and each song's title, number, artist and disc.
    fn type_album(&mut self, id: u64) {
        let job = self.backend.job(id).unwrap();
        let editor = self.editor().unwrap();
        let set = |v: &str| FieldEdit::Set(v.into());
        let shared = &mut editor.draft.shared;
        shared.album = set(ALBUM);
        shared.album_artist = set("Various Artists");
        shared.date = set("2008");
        shared.genre = set("TEST");
        shared.disc_total = set("2");
        shared.track_total = set("3");
        for f in &job.files {
            let song = SONGS
                .iter()
                .find(|s| f.name.ends_with(&format!("{}.mp3", s.file)))
                .unwrap_or_else(|| panic!("which song is {}", f.name));
            let mut row = ManualRow::new(RowSource::File(f.id));
            row.title = set(song.title);
            row.artist = set(song.artist);
            row.track = set(&song.track.to_string());
            row.disc = set(&song.disc.to_string());
            editor.draft.rows.retain(|r| r.source != row.source);
            editor.draft.rows.push(row);
        }
        self.draw();
        assert_eq!(
            self.backend.job(id).unwrap().manual.unwrap().shared.album,
            set(ALBUM),
            "each change is kept with the job as it is made"
        );
    }

    /// A local PNG picked as the front cover (Choose Picture…).
    fn pick_cover(&mut self) {
        let png = self.dir.join("TEST cover.png");
        image::RgbaImage::from_pixel(300, 300, image::Rgba([200, 40, 40, 255]))
            .save(&png)
            .unwrap();
        let backend = self.backend.clone();
        let editor = self.editor().unwrap();
        editor.pick(backend.as_ref(), &png);
        assert_eq!(
            editor.draft.cover,
            CoverEdit::Picked,
            "{:?}",
            editor.message
        );
    }

    /// Apply in Edit Tags…, then the preview in Review & save shows every song.
    fn apply_and_review(&mut self) {
        self.click("Apply");
        self.draw();
        assert!(self.editor().is_none());
        assert_eq!(self.app.job.step, Some(Step::Tags));
        for song in &SONGS {
            self.wait_for(song.title, 5);
        }
    }

    /// Write Tags and Write in its question; returns what the app says after.
    fn write(&mut self) -> String {
        self.click("Write Tags");
        self.wait_for("Write the files shown in the preview?", 5);
        self.click("Write");
        // After writing copies the app offers to delete the originals and waits up to 60 s: keep them.
        let until = Instant::now() + Duration::from_secs(120);
        while self.app.running.is_some() {
            if self.texts().iter().any(|t| t == "Keep originals") {
                self.offered += 1;
                self.click("Keep originals");
            }
            assert!(Instant::now() < until, "still busy: {}", self.app.message);
            std::thread::sleep(Duration::from_millis(20));
        }
        self.settle();
        self.app.message.clone()
    }

    fn written(&self) -> Vec<PathBuf> {
        fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "mp3") {
                    out.push(p);
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.dir.join("Music"), &mut out);
        out.sort();
        out
    }

    /// The written album as ffprobe reads it, and the originals as they were.
    fn check_album(&self) -> Vec<String> {
        let written = self.written();
        assert_eq!(written.len(), 5, "{written:?}");
        let mut report = Vec::new();
        for song in &SONGS {
            let out = written
                .iter()
                .find(|p| probe(p).get("title").map(String::as_str) == Some(song.title))
                .unwrap_or_else(|| panic!("no file titled {}: {written:?}", song.title));
            let t = probe(out);
            let tag = |k: &str| t.get(k).cloned().unwrap_or_default();
            assert_eq!(tag("album"), ALBUM, "{out:?}");
            assert_eq!(tag("album_artist"), "Various Artists", "{out:?}");
            assert_eq!(tag("artist"), song.artist, "{out:?}");
            assert_eq!(tag("date"), "2008", "{out:?}");
            assert_eq!(tag("genre"), "TEST", "{out:?}");
            assert_eq!(tag("disc"), format!("{}/2", song.disc), "{out:?}");
            assert_eq!(tag("track"), format!("{}/3", song.track), "{out:?}");
            assert_eq!(
                t.get("attached_pic").map(String::as_str),
                Some("1"),
                "the cover: {out:?}"
            );
            let source =
                self.sources[SONGS.iter().position(|s| s.title == song.title).unwrap()].clone();
            let ids = |m: &std::collections::BTreeMap<String, String>| -> Vec<String> {
                m.keys()
                    .filter(|k| k.contains("musicbrainz") || k.contains("acoustid"))
                    .cloned()
                    .collect()
            };
            let had = probe(&source);
            assert_eq!(ids(&t), ids(&had), "no ID is made up: {out:?}");
            // Fields the draft never touched stay as the file had them. (ffprobe misses most of The Slip's
            // unsynchronised ID3v2.3 frames, so only what it reads in the source is compared.)
            for kept in ["composer", "copyright"] {
                if let Some(v) = had.get(kept) {
                    assert_eq!(t.get(kept), Some(v), "{kept} kept: {out:?}");
                }
            }
            report.push(format!(
                "{} · {} · disc {} · track {} · {}",
                out.strip_prefix(self.dir.join("Music")).unwrap().display(),
                tag("artist"),
                tag("disc"),
                tag("track"),
                tag("title")
            ));
        }
        let after: Vec<String> = self.sources.iter().map(|p| sha(p)).collect();
        assert_eq!(after, self.before, "the originals are untouched");
        assert!(self.offered > 0, "the app offered to delete the originals");
        report.push(format!(
            "originals: offered for deletion {} time(s), kept",
            self.offered
        ));
        report
    }
}

/// A file's tags as ffprobe reads them (keys lowercased), with "attached_pic" = "1" when it holds a picture.
fn probe(path: &Path) -> std::collections::BTreeMap<String, String> {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format_tags:stream_disposition=attached_pic",
            "-of",
            "default=noprint_wrappers=1",
        ])
        .arg(path)
        .output()
        .expect("ffprobe, the independent reader, is installed");
    assert!(out.status.success(), "ffprobe {path:?}: {out:?}");
    let mut tags = std::collections::BTreeMap::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let k = k.trim_start_matches("TAG:").to_lowercase();
        if k.ends_with("attached_pic") {
            if v == "1" {
                tags.insert("attached_pic".into(), "1".into());
            }
        } else {
            tags.insert(k, v.to_string());
        }
    }
    tags
}

/// What each run found, printed for docs/proof/manual-tagging.md.
fn say(run: &str, lines: &[String]) {
    println!(
        "PROOF {run} ({} {})",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    for l in lines {
        println!("PROOF   {l}");
    }
}

// ---------- the four runs ----------

#[test]
#[ignore = "the manual tagging proof: needs the test audio and ffprobe (docs/proof/manual-tagging.md)"]
fn proof_no_service_finishes_the_album_by_hand() {
    let mut p = Proof::new("offline", false);
    // Lookups on, as in every build that carries the app key.
    p.real.set_musicbrainz_enabled(true);
    let id = p.start_by_hand();
    p.type_album(id);
    // Nothing answers: a search says so and keeps the draft.
    p.click("Search MusicBrainz…");
    p.click("Search");
    let said = p.wait_for("No network.", 10);
    p.cancel_search();
    p.pick_cover();
    p.apply_and_review();
    let message = p.write();
    assert!(message.starts_with("Wrote 5"), "{message}");
    let mut lines = vec![format!("search: {said}"), format!("write: {message}")];
    lines.extend(p.check_album());
    say("no service", &lines);
}

#[test]
#[ignore = "the manual tagging proof: needs the test audio and ffprobe (docs/proof/manual-tagging.md)"]
fn proof_throttled_musicbrainz_still_lets_the_album_be_finished() {
    let mut p = Proof::new("throttled", true);
    p.real.set_musicbrainz_enabled(true);
    p.switches.throttled.store(true, Ordering::SeqCst);
    let id = p.start_by_hand();
    p.type_album(id);
    p.click("Search MusicBrainz…");
    p.click("Search");
    let said = p.wait_for("musicbrainz.org isn't answering.", 10);
    p.cancel_search();
    p.click("Search Cover…");
    let cover = p.wait_for("musicbrainz.org isn't answering.", 10);
    p.cancel_search();
    assert_eq!(
        p.editor().unwrap().draft.cover,
        CoverEdit::Keep,
        "a failed cover search keeps the cover"
    );
    p.pick_cover();
    p.apply_and_review();
    let message = p.write();
    assert!(message.starts_with("Wrote 5"), "{message}");
    let mut lines = vec![
        format!("search: {said}"),
        format!("cover search: {cover}"),
        format!("write: {message}"),
    ];
    lines.extend(p.check_album());
    say("throttled", &lines);
}

#[test]
#[ignore = "the manual tagging proof: needs the test audio and ffprobe (docs/proof/manual-tagging.md)"]
fn proof_a_source_moved_away_after_the_preview_stops_the_write_and_the_draft_survives() {
    let mut p = Proof::new("moved", false);
    let id = p.start_by_hand();
    p.type_album(id);
    p.pick_cover();
    p.apply_and_review();
    let gone = p.sources[4].clone();
    let away = gone.with_extension("moved");
    std::fs::rename(&gone, &away).unwrap();
    let refused = p.write();
    let left = p.written();
    assert!(
        p.backend.job(id).unwrap().manual.is_some(),
        "the draft survives: {refused}"
    );
    std::fs::rename(&away, &gone).unwrap();
    // Back where it was: the user opens the job again and writes.
    p.app.page = Page::Job(id);
    p.draw();
    let mut lines = vec![
        format!("moved away, Write: {refused}"),
        format!("files written then: {}", left.len()),
    ];
    if p.app.job.step != Some(Step::Tags) {
        lines.push(format!("reopened at {:?}", p.app.job.step));
    }
    let message = p.write();
    assert!(message.starts_with("Wrote 5"), "{message}");
    lines.push(format!("put back, Write: {message}"));
    lines.extend(p.check_album());
    say("lost file access", &lines);
}

#[test]
#[ignore = "the manual tagging proof: needs the test audio, ffprobe and MusicBrainz online (docs/proof/manual-tagging.md)"]
fn proof_the_network_lost_between_preview_and_write_doesnt_stop_the_write() {
    let mut p = Proof::new("netloss", true);
    p.real.set_musicbrainz_enabled(true);
    let id = p.start_by_hand();
    p.type_album(id);
    {
        let editor = p.editor().unwrap();
        editor.draft.shared.album = FieldEdit::Set("Out of It".into());
        editor.draft.shared.album_artist = FieldEdit::Set("Brad Sucks".into());
    }
    p.draw();
    // Online: MusicBrainz answers a live search; Cancel keeps the typed draft.
    p.click("Search MusicBrainz…");
    p.click("Search");
    let said = p.wait_for("MusicBrainz answered · ", 30);
    p.cancel_search();
    {
        let editor = p.editor().unwrap();
        editor.draft.shared.album = FieldEdit::Set(ALBUM.into());
        editor.draft.shared.album_artist = FieldEdit::Set("Various Artists".into());
    }
    p.draw();
    p.pick_cover();
    p.apply_and_review();
    p.switches.online.store(false, Ordering::SeqCst);
    let started = Instant::now();
    let message = p.write();
    let took = started.elapsed();
    assert!(message.starts_with("Wrote 5"), "{message}");
    assert!(
        took < Duration::from_secs(20),
        "the write waited for the network: {took:?}"
    );
    let mut lines = vec![
        format!("online search: {said}"),
        format!(
            "network lost, Write: {message} ({:.1} s)",
            took.as_secs_f32()
        ),
    ];
    lines.extend(p.check_album());
    say("network lost", &lines);
}
