//! Color de texto e imagen de fondo, guardados en appearance.json.
use crate::lang::{tr, ENGLISH};
use std::sync::atomic::{AtomicU32, Ordering};
use eframe::egui::{self, Color32};
use serde_json::{json, Value};

const TEXT2: u32 = 0x4AA8FF;
static COLOR2: AtomicU32 = AtomicU32::new(TEXT2);

/// Segundo color de texto: el de los títulos de cada bloque.
pub fn text2() -> Color32 {
    let [_, r, g, b] = COLOR2.load(Ordering::Relaxed).to_be_bytes();
    Color32::from_rgb(r, g, b)
}

#[derive(Default)]
pub struct Appearance { font: Option<String>, light: bool, still: bool, text: Option<[u8; 3]>, background: Option<String>, texture: Option<egui::TextureHandle> }

fn file() -> std::path::PathBuf { crate::pcode::data_root().join("appearance.json") }

impl Appearance {
    pub fn load(ctx: &egui::Context) -> Self {
        let saved: Value = std::fs::read_to_string(file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let mut a = Self { text: serde_json::from_value(saved["text"].clone()).ok(), ..Self::default() };
        a.light = saved["light"] == true;
        a.still = saved["still"] == true;
        ENGLISH.store(saved["english"] == true, Ordering::Relaxed);
        if let Some(path) = saved["background"].as_str() { let _ = a.set_background(ctx, path.to_string()); }
        if let Some(path) = saved["font"].as_str() { let _ = a.set_font(ctx, path.to_string()); }
        COLOR2.store(saved["text2"].as_u64().map_or(TEXT2, |n| n as u32), Ordering::Relaxed);
        a.apply(ctx);
        a
    }

    fn set_background(&mut self, ctx: &egui::Context, path: String) -> Result<(), String> {
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        let img = crate::sprite::open_image(&bytes)?;
        let img = image::DynamicImage::ImageRgba8(img).thumbnail(1920, 1080).to_rgba8();
        let size = [img.width() as usize, img.height() as usize];
        let pixels = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
        self.texture = Some(ctx.load_texture("background", pixels, Default::default()));
        self.background = Some(path);
        Ok(())
    }

    fn set_font(&mut self, ctx: &egui::Context, path: String) -> Result<(), String> {
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        // egui se cierra con una fuente dañada: se valida antes
        ab_glyph::FontRef::try_from_slice(&bytes).map_err(|e| e.to_string())?;
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert("user".into(), egui::FontData::from_owned(bytes).into());
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "user".into());
        ctx.set_fonts(fonts);
        self.font = Some(path);
        Ok(())
    }

    fn apply(&self, ctx: &egui::Context) {
        crate::fx::set(ctx, !self.still);
        // con animaciones el fondo lo pinta fx, debajo de paneles transparentes
        let alpha = if self.texture.is_some() { 215 } else { 255 };
        ctx.set_theme(if self.light { egui::Theme::Light } else { egui::Theme::Dark });
        let rgb = Color32::from_rgb;
        let (panel, button, hover, selection) = if self.light {
            ([244, 246, 250], rgb(220, 226, 238), rgb(200, 210, 232), rgb(150, 195, 245))
        } else {
            ([19, 21, 26], rgb(35, 39, 48), rgb(48, 54, 68), rgb(59, 111, 224))
        };
        ctx.all_styles_mut(|s| {
            s.spacing.item_spacing = egui::vec2(8.0, 7.0);
            s.spacing.button_padding = egui::vec2(10.0, 5.0);
            s.visuals = if self.light { egui::Visuals::light() } else { egui::Visuals::dark() };
            let v = &mut s.visuals;
            v.override_text_color = self.text.map(|[r, g, b]| rgb(r, g, b));
            v.panel_fill = Color32::from_rgba_unmultiplied(panel[0], panel[1], panel[2], alpha);
            v.selection.bg_fill = selection;
            if !self.light {
                v.faint_bg_color = rgb(25, 28, 35);
                v.extreme_bg_color = rgb(12, 13, 17);
                v.window_fill = rgb(25, 28, 35);
                v.selection.stroke.color = Color32::WHITE;
            }
            let w = &mut v.widgets;
            for state in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
                state.corner_radius = egui::CornerRadius::same(7);
            }
            w.inactive.weak_bg_fill = button;
            w.hovered.weak_bg_fill = hover;
        });
    }

    fn save(&self) {
        let _ = std::fs::create_dir_all(crate::pcode::data_root());
        let _ = crate::pcode::write_json(&file(), &json!({ "font": self.font, "still": self.still, "light": self.light, "english": ENGLISH.load(Ordering::Relaxed), "text": self.text, "text2": COLOR2.load(Ordering::Relaxed), "background": self.background }));
    }

    /// Fondo detrás de los paneles.
    pub fn paint(&self, ctx: &egui::Context) {
        crate::fx::background(ctx, self.light, self.texture.is_none());
        let Some(t) = &self.texture else { return };
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ctx.layer_painter(egui::LayerId::background()).image(t.id(), ctx.screen_rect(), uv, Color32::WHITE);
    }

    pub fn menu(&mut self, ui: &mut egui::Ui) {
        let english = ENGLISH.load(Ordering::Relaxed);
        egui::ComboBox::from_id_salt("language").selected_text(if english { "English" } else { "Español" }).show_ui(ui, |ui| {
            for (value, name) in [(false, "Español"), (true, "English")] {
                if ui.selectable_label(english == value, name).clicked() {
                    ENGLISH.store(value, Ordering::Relaxed);
                    self.save();
                }
            }
        });
        if ui.button(tr(if self.light { "Dark mode" } else { "Light mode" })).clicked() {
            self.light = !self.light;
            self.apply(ui.ctx());
            self.save();
        }
        ui.menu_button(tr("Appearance"), |ui| {
            let mut changed = false;
            let mut moving = !self.still;
            if ui.checkbox(&mut moving, tr("Animations")).changed() { self.still = !moving; changed = true; }
            let mut color = self.text.unwrap_or([200, 200, 200]);
            ui.horizontal(|ui| {
                ui.label(tr("Text"));
                if ui.color_edit_button_srgb(&mut color).changed() { self.text = Some(color); changed = true; }
                if ui.button(tr("Reset")).clicked() { self.text = None; changed = true; }
            });
            ui.horizontal(|ui| {
                ui.label(tr("Colour 2"));
                let c = text2();
                let mut second = [c.r(), c.g(), c.b()];
                if ui.color_edit_button_srgb(&mut second).changed() {
                    COLOR2.store(u32::from_be_bytes([0, second[0], second[1], second[2]]), Ordering::Relaxed);
                    changed = true;
                }
                if ui.button(tr("Reset")).clicked() { COLOR2.store(TEXT2, Ordering::Relaxed); changed = true; }
            });
            ui.horizontal(|ui| {
                if ui.button(tr("Background image")).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("Image", &["png"]).pick_file() {
                        changed |= self.set_background(ui.ctx(), p.to_string_lossy().into_owned()).is_ok();
                    }
                }
                if ui.button(tr("Remove")).clicked() { self.texture = None; self.background = None; changed = true; }
            });
            ui.horizontal(|ui| {
                if ui.button(tr("Font")).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("Font", &["ttf", "otf"]).pick_file() {
                        changed |= self.set_font(ui.ctx(), p.to_string_lossy().into_owned()).is_ok();
                    }
                }
                if self.font.is_some() && ui.button(tr("Reset")).clicked() {
                    ui.ctx().set_fonts(egui::FontDefinitions::default());
                    self.font = None;
                    changed = true;
                }
            });
            if changed { self.apply(ui.ctx()); self.save(); }
        });
    }
}
