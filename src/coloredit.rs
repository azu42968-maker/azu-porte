//! Edición de color: cuentagotas, filas, armonías, temperatura, contraste y favoritos.
use crate::color::{from_hsv, to_hsv};
use crate::grid::History;
use crate::lang::tr;
use crate::tools::Scope;
use eframe::egui::{self, Color32};

type Row = [Option<u32>; 6];

#[derive(Default)]
pub struct ColorEdit { row: Option<Row>, favorites: Option<Vec<u32>>, reference: Option<image::RgbaImage>, texture: Option<egui::TextureHandle> }

/// Dónde se aplica: celda elegida, marcadas, alcance y filas bloqueadas.
pub struct At { pub sel: (usize, usize), pub marked: [[bool; 6]; 6], pub scope: Scope, pub locked: [bool; 6] }

impl At {
    pub fn inside(&self, r: usize, c: usize) -> bool {
        !self.locked[r] && match self.scope {
            Scope::Selected => self.marked[r][c] || (r, c) == self.sel,
            Scope::Row => r == self.sel.0,
            Scope::All => true,
        }
    }
}

fn paste_row(h: &mut History, at: &At, src: Row) {
    h.edit(|r, c, old| if at.inside(r, c) { src[c].unwrap_or(old) } else { old });
}

/// Copia los saltos de saturación y brillo respecto a Base; el tono es el de cada fila destino.
fn paste_style(h: &mut History, at: &At, src: Row) {
    let Some(from) = src[2] else { return };
    let bases = h.now.map(|row| row[2]);
    let (_, fs, fv) = to_hsv(from);
    h.edit(|r, c, old| match (src[c], bases[r]) {
        (Some(color), Some(base)) if c != 2 && at.inside(r, c) => {
            let (hue, s, v) = to_hsv(base);
            let (_, cs, cv) = to_hsv(color);
            let sat = if fs < 0.03 { s } else { (s * cs / fs).min(1.0) };
            from_hsv(hue, sat, (v * cv / fv.max(0.03)).min(1.0))
        }
        _ => old,
    });
}

/// Giro de tono por fila (Hair, Body1, Body2, Special, Cloth, Weapon); Special es el llamativo.
const HARMONIES: [(&str, [f32; 6]); 3] = [
    ("Complementary", [0.0, 0.0, 0.0, 180.0, 0.0, 0.0]),
    ("Analogous", [0.0, -30.0, 30.0, 60.0, -30.0, 30.0]),
    ("Triad", [0.0, 0.0, 120.0, 240.0, 120.0, 0.0]),
];

fn harmony(h: &mut History, at: &At, turns: [f32; 6]) {
    let Some(seed) = h.now[at.sel.0][at.sel.1] else { return };
    let (hue, sat, _) = to_hsv(seed);
    if sat < 0.05 { return; }
    h.edit(|r, c, old| {
        let (_, s, v) = to_hsv(old);
        // los grises se quedan; Special gana saturación para destacar
        if !at.inside(r, c) || (s < 0.05 && r != 3) { return old; }
        from_hsv((hue + turns[r]).rem_euclid(360.0), if r == 3 { s.max(0.75) } else { s }, v)
    });
}

fn channels(rgb: u32, f: impl Fn(usize, f32) -> f32) -> u32 {
    let [_, r, g, b] = rgb.to_be_bytes();
    let v = [r, g, b];
    let n = |i: usize| f(i, f32::from(v[i])).round().clamp(0.0, 255.0) as u8;
    u32::from_be_bytes([0, n(0), n(1), n(2)])
}
fn warmth(rgb: u32, d: f32) -> u32 { channels(rgb, |i, x| x + [d, 0.0, -d][i]) }
fn contrast(rgb: u32, k: f32) -> u32 { channels(rgb, |_, x| (x - 128.0) * k + 128.0) }

fn file() -> std::path::PathBuf { crate::pcode::data_root().join("favorites.json") }

fn swatch(ui: &mut egui::Ui, rgb: u32) -> egui::Response {
    let [_, r, g, b] = rgb.to_be_bytes();
    ui.add(egui::Button::new("").fill(Color32::from_rgb(r, g, b)).min_size(egui::vec2(24.0, 24.0)))
}

impl ColorEdit {
    pub fn show(&mut self, ui: &mut egui::Ui, h: &mut History, at: At) {
        crate::group(ui, "Row", |ui| {
            if ui.button(tr("Copy row")).clicked() { self.row = Some(h.now[at.sel.0]); }
            if let Some(row) = self.row {
                if ui.button(tr("Paste row")).clicked() { paste_row(h, &at, row); }
                if ui.button(tr("Paste style")).clicked() { paste_style(h, &at, row); }
            }
        });
        ui.separator();
        crate::group(ui, "Harmony", |ui| {
            for (name, turns) in HARMONIES {
                if ui.button(tr(name)).clicked() { harmony(h, &at, turns); }
            }
        });
        ui.separator();
        crate::group(ui, "Tone", |ui| {
            for (name, d) in [("Warmer", 10.0), ("Cooler", -10.0)] {
                if ui.button(tr(name)).clicked() { h.edit(|r, c, x| if at.inside(r, c) { warmth(x, d) } else { x }); }
            }
            for (name, k) in [("Contrast +", 1.12), ("Contrast −", 1.0 / 1.12)] {
                if ui.button(tr(name)).clicked() { h.edit(|r, c, x| if at.inside(r, c) { contrast(x, k) } else { x }); }
            }
        });
        ui.separator();
        self.favorites_row(ui, h, &at);
        if ui.button(tr("Eyedropper")).clicked() {
            if let Some(p) = rfd::FileDialog::new().add_filter("PNG / SVG", &["png", "svg"]).pick_file() {
                let img = std::fs::read(&p).map_err(|e| e.to_string()).and_then(|b| {
                    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) { crate::svg::raster(&String::from_utf8_lossy(&b)) }
                    else { crate::sprite::open_image(&b) }
                });
                self.reference = img.ok();
                self.texture = None;
            }
        }
        self.reference_window(ui.ctx(), h, &at);
    }

    fn favorites_row(&mut self, ui: &mut egui::Ui, h: &mut History, at: &At) {
        let list = self.favorites.get_or_insert_with(|| {
            std::fs::read_to_string(file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
        });
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Favourites"));
            let mut remove = None;
            for (i, &rgb) in list.iter().enumerate() {
                let r = swatch(ui, rgb).on_hover_text(format!("#{rgb:06X}"));
                if r.clicked() && !at.locked[at.sel.0] { h.set(at.sel.0, at.sel.1, rgb); }
                if r.secondary_clicked() { remove = Some(i); }
            }
            if let Some(i) = remove { list.remove(i); changed = true; }
            if ui.button("+").clicked() {
                if let Some(rgb) = h.now[at.sel.0][at.sel.1].filter(|c| !list.contains(c)) { list.push(rgb); changed = true; }
            }
        });
        if changed {
            let _ = std::fs::create_dir_all(crate::pcode::data_root());
            let _ = crate::pcode::write_json(&file(), &serde_json::json!(list));
        }
    }

    /// Imagen de referencia: un clic pone ese color en la celda elegida.
    fn reference_window(&mut self, ctx: &egui::Context, h: &mut History, at: &At) {
        let Some(img) = &self.reference else { return };
        let texture = self.texture.get_or_insert_with(|| {
            let size = [img.width() as usize, img.height() as usize];
            ctx.load_texture("reference", egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()), egui::TextureOptions::NEAREST)
        });
        let mut open = true;
        egui::Window::new(tr("Eyedropper")).open(&mut open).default_size([360.0, 360.0]).show(ctx, |ui| {
            let size = egui::vec2(img.width() as f32, img.height() as f32);
            let zoom = (ui.available_width() / size.x).min(4.0);
            egui::ScrollArea::both().show(ui, |ui| {
                let shown = ui.add(egui::Image::new((texture.id(), size * zoom)).sense(egui::Sense::click()));
                if let Some(p) = shown.interact_pointer_pos().filter(|_| shown.clicked()) {
                    let p = (p - shown.rect.min) / zoom;
                    if let Some(px) = img.get_pixel_checked(p.x.max(0.0) as u32, p.y.max(0.0) as u32).filter(|x| x.0[3] > 16) {
                        if !at.locked[at.sel.0] { h.set(at.sel.0, at.sel.1, u32::from_be_bytes([0, px.0[0], px.0[1], px.0[2]])); }
                    }
                }
            });
        });
        if !open { (self.reference, self.texture) = (None, None); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at() -> At { At { sel: (1, 2), marked: [[false; 6]; 6], scope: Scope::Row, locked: [false; 6] } }
    #[test]
    fn rows_and_harmony() {
        let mut h = History::default();
        let hair = h.now[0];
        let base = h.now[1][2].unwrap();
        paste_style(&mut h, &at(), hair);
        assert_eq!(h.now[1][2], Some(base));
        assert_eq!(h.now[0], hair);
        paste_row(&mut h, &at(), hair);
        assert_eq!(h.now[1][1], hair[1]);
        let special = h.now[3];
        harmony(&mut h, &At { scope: Scope::All, ..at() }, HARMONIES[0].1);
        assert_ne!(h.now[3], special);
        assert_eq!(warmth(0x808080, 10.0), 0x8A8076);
    }
    #[test]
    fn row_tools_follow_the_scope() {
        let mut marked = [[false; 6]; 6];
        marked[3][1] = true;
        for scope in [Scope::Selected, Scope::Row, Scope::All] {
            let zone = At { sel: (1, 0), marked, scope, locked: [false, false, true, false, false, false] };
            let start = History::default();
            let source = [Some(0x123456); 6];
            for tool in [paste_row as fn(&mut History, &At, Row), paste_style, |h, at, _| harmony(h, at, HARMONIES[2].1)] {
                let mut h = start.clone();
                tool(&mut h, &zone, source);
                assert!(h.now != start.now);
                for r in 0..6 { for c in 0..6 {
                    if !zone.inside(r, c) { assert_eq!(h.now[r][c], start.now[r][c]); }
                }}
            }
        }
    }
}
