//! Ventana con todas las miniaturas del ZIP: buscar, ver y elegir cuáles recolorear.
use crate::anim::Frame;
use crate::lang::tr;
use eframe::egui::{self, TextureHandle};
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Default)]
pub struct Preview {
    /// SWF abierto: botón de guardar y filtro de las shapes que cambian.
    pub swf: bool,
    pub only_changing: bool,
    pub relevant: HashSet<String>, pub open: bool, search: String, key: Vec<u32>, thumbs: HashMap<usize, TextureHandle>, picked: BTreeSet<usize>, manual: bool, editing: Option<usize>, pub over: crate::sprite::Over, pub rev: u32, pub export: bool }

pub enum Click { Show(usize), Play(usize), Export }

pub struct Palette<'a> { pub key: &'a [u32], pub seed: &'a [u32], pub now: &'a [u32] }

impl Preview {
    /// Olvida las miniaturas al abrir otro ZIP.
    pub fn reset(&mut self) { self.thumbs.clear(); self.search.clear(); self.picked.clear(); self.editing = None; }

    /// Cuadro que sigue: entre los elegidos si hay al menos 2; si no, entre todos.
    pub fn next(&self, current: usize, total: usize) -> usize {
        if self.picked.len() < 2 { return (current + 1) % total.max(1); }
        *self.picked.range(current + 1..).next().or_else(|| self.picked.first()).unwrap_or(&0)
    }

    /// Colores de un solo sprite; no toca la paleta ni los demás.
    fn editor(&mut self, ctx: &egui::Context, names: &[String], frames: &[Frame]) {
        let Some(i) = self.editing.filter(|_| self.manual) else { return };
        let (Some(name), Some(svg)) = (names.get(i), frames.get(i).and_then(|f| f.svg.as_ref())) else { return };
        if name.starts_with("anim_") { return; }
        let colors: BTreeSet<u32> = svg.split('#').skip(1).filter_map(|p| u32::from_str_radix(p.get(..6)?, 16).ok()).collect();
        let (mut open, mut changed) = (true, false);
        egui::Window::new(name.as_str()).id(egui::Id::new("manual")).open(&mut open).vscroll(true).show(ctx, |ui| {
            for c in colors {
                let now = self.over.get(name).and_then(|m| m.get(&c)).copied().unwrap_or(c);
                let [_, r, g, b] = now.to_be_bytes();
                let mut rgb = [r, g, b];
                ui.horizontal(|ui| {
                    if ui.color_edit_button_srgb(&mut rgb).changed() {
                        self.over.entry(name.clone()).or_default().insert(c, u32::from_be_bytes([0, rgb[0], rgb[1], rgb[2]]));
                        changed = true;
                    }
                    ui.monospace(format!("#{c:06X}"));
                });
            }
            if ui.button(tr("Reset")).clicked() { changed |= self.over.remove(name).is_some(); }
        });
        if changed { self.thumbs.remove(&i); self.rev += 1; }
        if !open { self.editing = None; }
    }

    /// Devuelve el cuadro en el que se hizo clic. `skip` son los que no se recolorean.
    pub fn show(&mut self, ctx: &egui::Context, names: &[String], frames: &[Frame], skip: &mut HashSet<String>, p: Palette) -> Option<Click> {
        if !self.open { return None; }
        if self.key != p.key { self.thumbs.clear(); self.key = p.key.to_vec(); }
        let (mut open, mut clicked, mut budget) = (true, None, 4);
        let (title, id) = if self.export { ("Fast export", "fast-export") } else { ("Preview", "zip-preview") };
        egui::Window::new(tr(title)).id(egui::Id::new(id)).open(&mut open).default_pos(if self.swf { [355.0, 500.0] } else { [10.0, 140.0] }).default_size(if self.swf { [900.0, 250.0] } else { [620.0, 460.0] }).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(tr("Search")));
                let query = self.search.to_lowercase();
                // los botones actúan sobre lo que muestra la búsqueda
                for (label, select) in [("Select all", true), ("Select none", false)] {
                    if ui.button(tr(label)).clicked() {
                        for name in names.iter().filter(|n| n.to_lowercase().contains(&query)) {
                            if select { skip.remove(name); } else { skip.insert(name.clone()); }
                        }
                        self.thumbs.clear();
                    }
                }
                let shown: Vec<_> = names.iter().filter(|n| !(self.swf && self.only_changing) || self.relevant.contains(*n)).collect();
                ui.label(format!("{}/{}", shown.iter().filter(|n| !skip.contains(**n)).count(), shown.len()));
            });
            if self.export {
                let any = names.iter().any(|n| !skip.contains(n));
                if ui.add_enabled(any, egui::Button::new(tr("Export ZIP"))).clicked() { clicked = Some(Click::Export); }
            } else {
                if self.swf {
                    ui.label(tr("1. Change colours  2. Untick what should stay  3. Save"));
                    ui.horizontal(|ui| {
                        if ui.button(egui::RichText::new(tr("Save SWF")).size(18.0).strong()).clicked() { clicked = Some(Click::Export); }
                        ui.checkbox(&mut self.only_changing, tr("Only shapes that change"));
                    });
                }
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.manual, tr("Manual mode"));
                    ui.weak(tr("Shift + click to animate several"));
                    if !self.picked.is_empty() && ui.button(tr("Clear selection")).clicked() { self.picked.clear(); }
                });
            }
            let query = self.search.to_lowercase();
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (i, (name, frame)) in names.iter().zip(frames).enumerate() {
                        if !name.to_lowercase().contains(&query) || (self.swf && self.only_changing && !self.relevant.contains(name)) { continue; }
                        ui.allocate_ui_with_layout(egui::vec2(110.0, 132.0), egui::Layout::top_down(egui::Align::Center), |ui| {
                            let (rect, response) = ui.allocate_exact_size(egui::vec2(104.0, 104.0), egui::Sense::click());
                            if response.clicked() {
                                if ui.input(|x| x.modifiers.shift) {
                                    if !self.picked.remove(&i) { self.picked.insert(i); }
                                    if let (true, Some(&first)) = (self.picked.len() >= 2, self.picked.first()) { clicked = Some(Click::Play(first)); }
                                } else {
                                    self.picked.clear();
                                    clicked = Some(Click::Show(i));
                                    self.editing = self.manual.then_some(i);
                                }
                            }
                            if self.picked.contains(&i) {
                                ui.painter().rect_stroke(rect, 6.0, egui::Stroke::new(2.0, ui.visuals().selection.bg_fill), egui::StrokeKind::Inside);
                            }
                            // solo se pintan las visibles, unas pocas por fotograma
                            if ui.is_rect_visible(rect) && !self.thumbs.contains_key(&i) {
                                if budget > 0 {
                                    budget -= 1;
                                    let img = match &frame.svg {
                                        Some(svg) if !skip.contains(name) => crate::svg::raster(&crate::sprite::recolor_svg_over(svg, p.seed, p.now, self.over.get(name))).ok(),
                                        _ => None,
                                    };
                                    let img = image::DynamicImage::ImageRgba8(img.unwrap_or_else(|| frame.img.clone())).thumbnail(104, 104).to_rgba8();
                                    let size = [img.width() as usize, img.height() as usize];
                                    let pixels = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
                                    self.thumbs.insert(i, ui.ctx().load_texture(format!("thumb{i}"), pixels, Default::default()));
                                } else {
                                    ui.ctx().request_repaint();
                                }
                            }
                            if let Some(t) = self.thumbs.get(&i) {
                                egui::Image::new(t).paint_at(ui, egui::Rect::from_center_size(rect.center(), t.size_vec2()));
                            }
                            let mut on = !skip.contains(name);
                            let short = name.rsplit('/').next().unwrap_or(name);
                            if name.starts_with("anim_") {
                                ui.label(name.trim_end_matches(".svg"));
                            } else if ui.checkbox(&mut on, short).changed() {
                                if on { skip.remove(name); } else { skip.insert(name.clone()); }
                                self.thumbs.remove(&i);
                            }
                        });
                    }
                });
            });
        });
        self.open = open;
        self.editor(ctx, names, frames);
        clicked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn draws_thumbnails_without_hanging() {
        let ctx = egui::Context::default();
        let names = vec!["a.svg".to_string()];
        let frames = vec![Frame { img: image::RgbaImage::new(8, 8), svg: None }];
        let (mut preview, mut skip) = (Preview { open: true, ..Default::default() }, HashSet::new());
        for _ in 0..3 {
            let _ = ctx.run(Default::default(), |ctx| {
                preview.show(ctx, &names, &frames, &mut skip, Palette { key: &[], seed: &[], now: &[] });
            });
        }
        assert_eq!(preview.thumbs.len(), 1);
    }

    #[test]
    fn animates_only_the_picked_frames() {
        let mut preview = Preview::default();
        assert_eq!(preview.next(4, 5), 0);
        preview.picked.extend([1, 3]);
        assert_eq!([preview.next(1, 5), preview.next(3, 5)], [3, 1]);
    }
}
