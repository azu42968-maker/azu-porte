//! Idioma y tema claro u oscuro, guardados en appearance.json.
use crate::lang::{tr, ENGLISH};
use std::sync::atomic::Ordering;
use eframe::egui::{self, Color32};
use serde_json::{json, Value};

/// Color de los títulos de cada bloque.
pub fn text2() -> Color32 { Color32::from_rgb(0x4A, 0xA8, 0xFF) }

#[derive(Default)]
pub struct Appearance { light: bool }

fn file() -> std::path::PathBuf { crate::pcode::data_root().join("appearance.json") }

impl Appearance {
    pub fn load(ctx: &egui::Context) -> Self {
        let saved: Value = std::fs::read_to_string(file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        ENGLISH.store(saved["english"] == true, Ordering::Relaxed);
        let a = Self { light: saved["light"] == true };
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
            s.spacing.item_spacing = egui::vec2(8.0, 7.0);
            s.spacing.button_padding = egui::vec2(10.0, 5.0);
            s.visuals = if self.light { egui::Visuals::light() } else { egui::Visuals::dark() };
            let v = &mut s.visuals;
            v.panel_fill = rgb(panel[0], panel[1], panel[2]);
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
        let _ = crate::pcode::write_json(&file(), &json!({ "light": self.light, "english": ENGLISH.load(Ordering::Relaxed) }));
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
    }
}
