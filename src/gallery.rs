//! Ventana de PreRenders con miniaturas, cargadas en segundo plano y pintadas con la paleta actual.
use crate::lang::tr;
use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

/// El doble de lo que se muestra, para que no se vea pixelado.
const SIDE: u32 = 240;

/// Original sin recolorear.
enum Source { Svg(String), Png(image::RgbaImage) }

struct Item { name: String, source: Source, texture: Option<egui::TextureHandle>, key: Vec<u32> }

pub struct Gallery { pub folder: PathBuf, rx: Receiver<(String, Source)>, items: Vec<Item> }

fn source(path: &Path) -> Option<Source> {
    let bytes = std::fs::read(path).ok()?;
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) {
        return String::from_utf8(bytes).ok().map(Source::Svg);
    }
    let img = crate::sprite::open_image(&bytes).ok()?;
    // se reduce sin mezclar píxeles, para que los colores sigan coincidiendo con la referencia
    let k = (SIDE as f32 / img.width().max(img.height()) as f32).min(1.0);
    let side = |v: u32| ((v as f32 * k).round() as u32).max(1);
    Some(Source::Png(image::imageops::resize(&img, side(img.width()), side(img.height()), image::imageops::FilterType::Nearest)))
}

fn thumb(source: &Source, seed: &[u32], now: &[u32]) -> Option<image::RgbaImage> {
    match source {
        Source::Svg(text) => {
            let img = crate::svg::raster(&crate::sprite::recolor_svg(text, seed, now, &[])).ok()?;
            Some(image::DynamicImage::ImageRgba8(img).thumbnail(SIDE, SIDE).to_rgba8())
        }
        Source::Png(img) => {
            let mut img = img.clone();
            crate::sprite::recolor(&mut img, seed, now);
            Some(img)
        }
    }
}

impl Gallery {
    pub fn open(folder: PathBuf, ctx: egui::Context) -> Self {
        let (tx, rx) = channel();
        let dir = folder.clone();
        std::thread::spawn(move || {
            for name in crate::prerenders::list(&dir) {
                let Some(source) = source(&dir.join(&name)) else { continue };
                if tx.send((name, source)).is_err() { break; }
                ctx.request_repaint();
            }
        });
        Self { folder, rx, items: vec![] }
    }

    /// Devuelve (sigue abierta, sprite elegido).
    pub fn show(&mut self, ctx: &egui::Context, seed: &[u32], now: &[u32]) -> (bool, Option<PathBuf>) {
        while let Ok((name, source)) = self.rx.try_recv() {
            self.items.push(Item { name, source, texture: None, key: vec![] });
        }
        let key = [seed, now].concat();
        let mut budget = 4;
        let (mut open, mut picked, mut removed) = (true, None, None);
        egui::Window::new(tr("PreRenders")).open(&mut open).default_pos([10.0, 140.0]).default_size([580.0, 460.0]).show(ctx, |ui| {
            if self.items.is_empty() { ui.label(tr("Sin PreRenders todavía")); }
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (i, item) in self.items.iter_mut().enumerate() {
                        ui.allocate_ui(egui::vec2(136.0, 170.0), |ui| {
                            ui.vertical_centered(|ui| {
                                // solo las visibles y unas pocas por fotograma, para no trabar el selector de color
                                if item.key != key && ui.is_rect_visible(ui.max_rect()) {
                                    if budget > 0 {
                                        budget -= 1;
                                        item.key = key.clone();
                                        if let Some(img) = thumb(&item.source, seed, now) {
                                            let size = [img.width() as usize, img.height() as usize];
                                            let pixels = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
                                            item.texture = Some(ui.ctx().load_texture(&item.name, pixels, Default::default()));
                                        }
                                    } else {
                                        ui.ctx().request_repaint();
                                    }
                                }
                                if let Some(texture) = &item.texture {
                                    let image = egui::Image::new(texture).fit_to_exact_size(texture.size_vec2() * 0.5);
                                    if ui.add(egui::ImageButton::new(image)).on_hover_text(&item.name).clicked() {
                                        picked = Some(self.folder.join(&item.name));
                                    }
                                }
                                ui.menu_button(tr("Delete"), |ui| {
                                    if ui.button(tr("Confirm")).clicked() { removed = Some(i); ui.close_menu(); }
                                });
                            });
                        });
                    }
                });
            });
        });
        if let Some(i) = removed {
            if std::fs::remove_file(self.folder.join(&self.items[i].name)).is_ok() { let _ = self.items.remove(i); }
        }
        (open, picked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thumbnails_follow_the_palette() {
        let svg = Source::Svg(r##"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="2"><rect width="2" height="2" fill="#FF0000"/></svg>"##.into());
        let png = Source::Png(image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255])));
        for source in [svg, png] {
            let img = thumb(&source, &[0xFF0000], &[0x00FF00]).unwrap();
            assert_eq!(img.get_pixel(0, 0).0, [0, 255, 0, 255]);
        }
    }
}
