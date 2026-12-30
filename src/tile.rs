use eframe::egui::{self, ColorImage, TextureHandle};
use std::sync::mpsc::{channel, Receiver};
use std::{thread, time::Duration};

pub const WIDTH: f32 = 460.0;
const HEIGHT: f32 = 215.0;

#[derive(Default)]
pub struct Tile {
    id: u32,
    loading: Option<Receiver<Option<ColorImage>>>,
    texture: Option<TextureHandle>,
}

/// Separate client without cookies: the CDN must not receive them.
fn download(id: u32) -> Option<ColorImage> {
    let http = reqwest::blocking::Client::builder().timeout(Duration::from_secs(15)).build().ok()?;
    let get = |url: &str| http.get(url).send().ok()?.error_for_status().ok()?.bytes().ok();
    let bytes = get(&format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/header.jpg"))
        .or_else(|| {
            // newer games use a hashed URL, provided by the store API
            let json = get(&format!("https://store.steampowered.com/api/appdetails?appids={id}&filters=basic"))?;
            let json = String::from_utf8_lossy(&json);
            let url = json.split("\"header_image\":\"").nth(1)?.split('"').next()?.replace("\\/", "/");
            get(&url)
        })?;
    let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
}

impl Tile {
    pub fn show(&mut self, ui: &mut egui::Ui, id: u32) {
        if self.id != id {
            let (tx, rx) = channel();
            let ctx = ui.ctx().clone();
            thread::spawn(move || {
                let _ = tx.send(download(id));
                ctx.request_repaint();
            });
            *self = Tile { id, loading: Some(rx), texture: None };
        }
        if let Some(Ok(result)) = self.loading.as_ref().map(Receiver::try_recv) {
            self.texture = result.map(|i| ui.ctx().load_texture("tile", i, Default::default()));
            self.loading = None;
        }
        match &self.texture {
            Some(t) => {
                ui.add(egui::Image::new(t).fit_to_exact_size(egui::vec2(WIDTH, HEIGHT)));
            }
            None => {
                ui.label(if self.loading.is_some() { t!("Pobieram grafikę…", "Loading image…") } else { t!("Brak grafiki", "No image") });
            }
        }
    }
}
