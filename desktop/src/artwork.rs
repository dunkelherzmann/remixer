//! One bounded worker loads release thumbnails through Remixer's own cover cache.
use super::*;
use egui::{Color32, ColorImage, Context, Id, TextureHandle};
use std::collections::VecDeque;
use std::sync::Mutex;

use hrx_core::model::CoverSize;
use std::time::Instant;
type Key = (String, CoverSize);
type Tiles = VecDeque<(Key, Option<TextureHandle>, Option<Instant>)>;

fn expire(tiles: &mut Tiles, id: &Key, now: Instant) {
    tiles.retain(|(key, _, until)| key != id || until.is_none_or(|t| now < t));
}
#[derive(Clone)]
struct Covers {
    request: mpsc::SyncSender<Key>,
    tiles: Arc<Mutex<Tiles>>,
}

pub(crate) fn decode(bytes: Vec<u8>) -> Option<ColorImage> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    let pic = reader.decode().ok()?.thumbnail(250, 250).into_rgba8();
    Some(ColorImage::from_rgba_unmultiplied(
        [pic.width() as usize, pic.height() as usize],
        pic.as_raw(),
    ))
}

pub fn logo(ui: &mut Ui) {
    let key = Id::unique("about-icon");
    let texture = ui
        .ctx()
        .data(|d| d.get_temp::<TextureHandle>(key))
        .or_else(|| {
            let image = decode(include_bytes!("../../icon/preview/icon-192.png").to_vec())?;
            let handle = ui.ctx().load_texture("Remixer", image, Default::default());
            ui.ctx().data_mut(|d| d.insert_temp(key, handle.clone()));
            Some(handle)
        });
    if let Some(texture) = texture {
        ui.image((texture.id(), egui::Vec2::splat(88.)));
    }
}

pub fn start(ctx: &Context, backend: &Arc<Real>) {
    let (request, rx) = mpsc::sync_channel::<Key>(8);
    let tiles: Arc<Mutex<Tiles>> = Default::default();
    ctx.data_mut(|d| {
        d.insert_temp(
            Id::unique("covers"),
            Covers {
                request,
                tiles: tiles.clone(),
            },
        )
    });
    let backend = Arc::downgrade(backend);
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        while backend.strong_count() > 0 {
            let id = match rx.recv_timeout(std::time::Duration::from_secs(2)) {
                Ok(id) => id,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
            };
            let Some(b) = backend.upgrade() else { break };
            let result = b.artwork(&id.0, id.1);
            let retry = result
                .as_ref()
                .is_err_and(|e| e.retries())
                .then(|| Instant::now() + Duration::from_secs(30));
            let picture =
                result.ok().flatten().and_then(decode).map(|p| {
                    ctx.load_texture(format!("{}-{:?}", id.0, id.1), p, Default::default())
                });
            if let Some(t) = tiles.lock().unwrap().iter_mut().find(|t| t.0 == id) {
                t.1 = picture;
                t.2 = retry;
            }
            ctx.request_repaint();
        }
    });
}

pub fn art(ui: &mut Ui, url: Option<&str>, size: f32) {
    preview(ui, url, size, Some(250))
}

fn key(id: &str, px: Option<u32>) -> Key {
    (
        id.into(),
        match px {
            Some(250) => CoverSize::Px250,
            Some(500) => CoverSize::Px500,
            Some(1200) => CoverSize::Px1200,
            _ => CoverSize::Original,
        },
    )
}

pub fn preview(ui: &mut Ui, url: Option<&str>, size: f32, px: Option<u32>) {
    let covers = ui
        .ctx()
        .data(|d| d.get_temp::<Covers>(Id::unique("covers")));
    if let (Some(c), Some(id)) = (
        covers,
        url.and_then(|s| s.strip_prefix("https://coverartarchive.org/release/"))
            .and_then(|s| s.split_once('/'))
            .map(|v| v.0),
    ) {
        let mut tiles = c.tiles.lock().unwrap();
        let id = key(id, px);
        expire(&mut tiles, &id, Instant::now());
        if let Some((_, tile, _)) = tiles.iter().find(|t| t.0 == id) {
            if let Some(texture) = tile {
                ui.image((texture.id(), egui::Vec2::splat(size)))
                    .on_hover_text("Release artwork");
                return;
            }
        } else if ui.is_rect_visible(ui.available_rect_before_wrap())
            && c.request.try_send(id.clone()).is_ok()
        {
            if tiles.len() >= 64 {
                tiles.pop_front();
            }
            tiles.push_back((id, None, None));
        }
    }
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 4., Color32::from_rgb(25, 48, 74));
    p.circle_filled(
        rect.left_top() + egui::vec2(size * 0.72, size * 0.23),
        size * 0.105,
        Color32::from_rgb(255, 215, 134),
    );
    for (i, h) in [0.34, 0.28, 0.42, 0.31, 0.39, 0.47, 0.33]
        .iter()
        .enumerate()
    {
        let x = rect.left() + size * (0.14 + i as f32 * 0.12);
        p.vline(
            x,
            rect.bottom() - size * (0.14 + h)..=rect.bottom() - size * 0.14,
            egui::Stroke::new(size * 0.075, Color32::from_rgb(149, 184, 215)),
        );
    }
    response.on_hover_text(
        "Artwork preview unavailable. Large originals may still be embedded when you write tags.",
    );
}

/// Collects the covers views ask for, instead of the loading worker.
#[cfg(test)]
pub(crate) fn listen(ctx: &Context) -> mpsc::Receiver<(String, CoverSize)> {
    let (request, rx) = mpsc::sync_channel(8);
    let tiles = Default::default();
    ctx.data_mut(|d| d.insert_temp(Id::unique("covers"), Covers { request, tiles }));
    rx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn large_original_can_be_previewed_within_the_decode_budget() {
        for (width, height, expected) in [(3000, 3000, true), (4097, 8, false)] {
            let mut data = Vec::new();
            image::codecs::jpeg::JpegEncoder::new(&mut data)
                .encode(
                    &vec![128; (width * height) as usize],
                    width,
                    height,
                    image::ExtendedColorType::L8,
                )
                .unwrap();
            assert_eq!(decode(data).map(|p| p.size), expected.then_some([250, 250]));
        }
    }

    #[test]
    fn temporary_failure_allows_a_new_thumbnail_after_backoff() {
        let now = Instant::now();
        let later = now + Duration::from_secs(30);
        let id = key("id", Some(250));
        let mut tiles = Tiles::from([(id.clone(), None, Some(later))]);
        expire(&mut tiles, &id, now);
        assert_eq!(tiles.len(), 1);
        expire(&mut tiles, &id, later);
        assert!(tiles.is_empty());
        let texture = egui::Context::default().load_texture(
            "id",
            ColorImage::filled([1, 1], Color32::WHITE),
            Default::default(),
        );
        tiles.push_back((id.clone(), Some(texture), None));
        expire(&mut tiles, &id, later);
        let full = key("id", Some(1200));
        assert_eq!(full.1, CoverSize::Px1200);
        tiles.push_back((full.clone(), None, None));
        assert!(tiles.iter().find(|t| t.0 == full).unwrap().1.is_none());
        assert_ne!(key("id", None), full);
        assert!(tiles[0].1.is_some());
    }
}
