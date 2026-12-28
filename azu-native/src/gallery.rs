//! Ventana de PreRenders con miniaturas, cargadas en segundo plano.
use crate::lang::tr;
use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

const SIDE: u32 = 120;

pub struct Gallery { pub folder: PathBuf, rx: Receiver<(String, egui::ColorImage)>, items: Vec<(String, egui::TextureHandle)> }

fn thumb(path: &Path) -> Option<egui::ColorImage> {
    let bytes = std::fs::read(path).ok()?;
    let img = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) {
        crate::svg::raster(std::str::from_utf8(&bytes).ok()?).ok()?
    } else {
        crate::sprite::open_image(&bytes).ok()?
    };
    let small = image::DynamicImage::ImageRgba8(img).thumbnail(SIDE, SIDE).to_rgba8();
    let size = [small.width() as usize, small.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(size, small.as_raw()))
}

impl Gallery {
    pub fn open(folder: PathBuf, ctx: egui::Context) -> Self {
        let (tx, rx) = channel();
        let dir = folder.clone();
        std::thread::spawn(move || {
            for name in crate::prerenders::list(&dir) {
                let Some(img) = thumb(&dir.join(&name)) else { continue };
                if tx.send((name, img)).is_err() { break; }
                ctx.request_repaint();
            }
        });
        Self { folder, rx, items: vec![] }
    }

    /// Devuelve (sigue abierta, sprite elegido).
    pub fn show(&mut self, ctx: &egui::Context) -> (bool, Option<PathBuf>) {
        while let Ok((name, img)) = self.rx.try_recv() {
            let texture = ctx.load_texture(&name, img, Default::default());
            self.items.push((name, texture));
        }
        let (mut open, mut picked, mut removed) = (true, None, None);
        egui::Window::new(tr("PreRenders")).open(&mut open).default_size([580.0, 460.0]).show(ctx, |ui| {
            if self.items.is_empty() { ui.label(tr("Sin PreRenders todavía")); }
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (i, (name, texture)) in self.items.iter().enumerate() {
                        ui.allocate_ui(egui::vec2(136.0, 170.0), |ui| {
                            ui.vertical_centered(|ui| {
                                let image = egui::Image::new(texture).fit_to_exact_size(texture.size_vec2());
                                if ui.add(egui::ImageButton::new(image)).on_hover_text(name).clicked() {
                                    picked = Some(self.folder.join(name));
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
            if std::fs::remove_file(self.folder.join(&self.items[i].0)).is_ok() { let _ = self.items.remove(i); }
        }
        (open && picked.is_none(), picked)
    }
}
