//! Idioma y tema claro u oscuro, guardados en appearance.json.
use crate::lang::{tr, ENGLISH};
use std::sync::atomic::{AtomicU32, Ordering};
use eframe::egui::{self, Color32};
use serde_json::{json, Value};

/// Color de los títulos de cada bloque.
pub fn text2() -> Color32 { let [_, r, g, b] = TITLE.load(Ordering::Relaxed).to_be_bytes(); Color32::from_rgb(r, g, b) }

const BLUE: u32 = 0x4AA8FF;
static TITLE: AtomicU32 = AtomicU32::new(BLUE);

/// Selector dentro del propio menú: uno emergente contaría como clic fuera y lo cerraría.
fn color_section(ui: &mut egui::Ui, name: &str, rgb: &mut [u8; 3]) -> bool {
    let mut color = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    let changed = ui.collapsing(tr(name), |ui| {
        egui::color_picker::color_picker_color32(ui, &mut color, egui::color_picker::Alpha::Opaque)
    }).body_returned == Some(true);
    if changed { *rgb = [color.r(), color.g(), color.b()]; }
    changed
}

#[derive(Default)]
pub struct Appearance { light: bool, fxless: bool, text: Option<[u8; 3]>, background: Option<String>, font: Option<String>, image: Option<egui::TextureHandle> }

fn file() -> std::path::PathBuf { crate::pcode::data_root().join("appearance.json") }

impl Appearance {
    pub fn load(ctx: &egui::Context) -> Self {
        let saved: Value = std::fs::read_to_string(file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        ENGLISH.store(saved["english"] == true, Ordering::Relaxed);
        let path = |k: &str| saved[k].as_str().map(str::to_string);
        let color = |k: &str| saved[k].as_u64().map(|c| c as u32);
        TITLE.store(color("title").unwrap_or(BLUE), Ordering::Relaxed);
        let mut a = Self { light: saved["light"] == true, fxless: saved["fxless"] == true,
            text: color("text").map(|c| { let [_, r, g, b] = c.to_be_bytes(); [r, g, b] }),
            background: path("background"), font: path("font"), image: None };
        a.load_image(ctx);
        a.load_font(ctx);
        a.apply(ctx);
        a
    }

    fn apply(&self, ctx: &egui::Context) {
        ctx.set_theme(if self.light { egui::Theme::Light } else { egui::Theme::Dark });
        let rgb = Color32::from_rgb;
        let (panel, button, hover, selection) = if self.light {
            ([244, 246, 250], rgb(220, 226, 238), rgb(200, 210, 232), rgb(150, 195, 245))
        } else {
            ([19, 21, 26], rgb(35, 39, 48), rgb(48, 54, 68), rgb(59, 111, 224))
        };
        ctx.all_styles_mut(|s| {
            s.animation_time = if self.fxless { 0.0 } else { 1.0 / 12.0 };
            s.spacing.item_spacing = egui::vec2(8.0, 7.0);
            s.spacing.button_padding = egui::vec2(10.0, 5.0);
            s.visuals = if self.light { egui::Visuals::light() } else { egui::Visuals::dark() };
            let v = &mut s.visuals;
            v.panel_fill = rgb(panel[0], panel[1], panel[2]);
            v.selection.bg_fill = selection;
            // con imagen de fondo los paneles quedan translúcidos
            if self.image.is_some() { v.panel_fill = Color32::from_rgba_unmultiplied(panel[0], panel[1], panel[2], 200); }
            v.override_text_color = self.text.map(|[r, g, b]| rgb(r, g, b));
            if self.fxless { v.window_shadow = egui::Shadow::NONE; v.popup_shadow = egui::Shadow::NONE; }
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
        let _ = crate::pcode::write_json(&file(), &json!({ "light": self.light, "english": ENGLISH.load(Ordering::Relaxed), "fxless": self.fxless,
            "text": self.text.map(|[r, g, b]| u32::from_be_bytes([0, r, g, b])), "title": TITLE.load(Ordering::Relaxed),
            "background": self.background, "font": self.font }));
    }

    fn load_image(&mut self, ctx: &egui::Context) {
        self.image = self.background.as_ref().and_then(|p| image::open(p).ok()).map(|i| {
            let i = i.thumbnail(2048, 2048).to_rgba8();
            let size = [i.width() as usize, i.height() as usize];
            ctx.load_texture("background", egui::ColorImage::from_rgba_unmultiplied(size, i.as_raw()), Default::default())
        });
    }

    fn load_font(&self, ctx: &egui::Context) {
        let mut fonts = egui::FontDefinitions::default();
        // un archivo que no es fuente haría fallar a egui: se comprueba antes
        let data = self.font.as_ref().and_then(|p| std::fs::read(p).ok()).filter(|d| ab_glyph::FontRef::try_from_slice(d).is_ok());
        if let Some(data) = data {
            fonts.font_data.insert("custom".into(), std::sync::Arc::new(egui::FontData::from_owned(data)));
            fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "custom".into());
        }
        ctx.set_fonts(fonts);
    }

    /// Imagen de fondo, detrás de los paneles.
    pub fn background(&self, ctx: &egui::Context) {
        if let Some(t) = &self.image {
            let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
            ctx.layer_painter(egui::LayerId::background()).image(t.id(), ctx.screen_rect(), uv, Color32::WHITE);
        }
    }

    fn customize(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        let now = ui.visuals().text_color();
        let mut text = self.text.unwrap_or([now.r(), now.g(), now.b()]);
        if color_section(ui, "Text", &mut text) { self.text = Some(text); changed = true; }
        let title = text2();
        let mut title = [title.r(), title.g(), title.b()];
        if color_section(ui, "Titles", &mut title) {
            TITLE.store(u32::from_be_bytes([0, title[0], title[1], title[2]]), Ordering::Relaxed);
            changed = true;
        }
        if ui.button(tr("Background (PNG)")).clicked() {
            if let Some(p) = rfd::FileDialog::new().add_filter("PNG", &["png"]).pick_file() {
                self.background = Some(p.to_string_lossy().into_owned());
                self.load_image(ui.ctx());
                changed = true;
            }
        }
        if ui.button(tr("Font file")).clicked() {
            if let Some(p) = rfd::FileDialog::new().add_filter("TTF / OTF", &["ttf", "otf"]).pick_file() {
                self.font = Some(p.to_string_lossy().into_owned());
                self.load_font(ui.ctx());
                changed = true;
            }
        }
        changed |= ui.checkbox(&mut self.fxless, tr("No effects")).changed();
        if ui.button(tr("Reset")).clicked() {
            (self.text, self.background, self.font, self.image, self.fxless) = (None, None, None, None, false);
            TITLE.store(BLUE, Ordering::Relaxed);
            self.load_font(ui.ctx());
            changed = true;
        }
        if changed { self.apply(ui.ctx()); self.save(); }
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
        ui.menu_button(tr("Customize"), |ui| self.customize(ui));
        if ui.button(tr(if self.light { "Dark mode" } else { "Light mode" })).clicked() {
            self.light = !self.light;
            self.apply(ui.ctx());
            self.save();
        }
    }
}
