//! Ventanas de verdad del sistema: se pueden llevar a otro monitor.
use eframe::egui;
use std::sync::{atomic::{AtomicBool, Ordering}, Mutex};

use crate::lang::tr;

static SPACE: AtomicBool = AtomicBool::new(false);
static KEYS: Mutex<Vec<egui::Event>> = Mutex::new(Vec::new());

/// Las teclas pulsadas en las otras ventanas, para que la principal las atienda.
pub fn take_keys() -> Vec<egui::Event> { KEYS.lock().map(|mut k| std::mem::take(&mut *k)).unwrap_or_default() }

fn is_shortcut(e: &egui::Event) -> bool {
    matches!(e, egui::Event::Key { pressed: true, .. } | egui::Event::Copy | egui::Event::Paste(_))
}

/// ¿Se mantuvo Espacio en alguna de estas ventanas desde la última consulta?
pub fn space_held() -> bool { SPACE.swap(false, Ordering::Relaxed) }

pub fn window(ctx: &egui::Context, id: &str, title: &str, size: [f32; 2], open: &mut bool, mut add: impl FnMut(&mut egui::Ui)) {
    // por defecto quedan encima, para que la principal no las tape
    let pin = egui::Id::new((id, "pin"));
    let mut pinned = ctx.data(|d| d.get_temp(pin)).unwrap_or(true);
    let level = if pinned { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal };
    let builder = egui::ViewportBuilder::default().with_title(title).with_inner_size(size).with_window_level(level);
    ctx.show_viewport_immediate(egui::ViewportId::from_hash_of(id), builder, |child, class| {
        // donde el sistema no permite más ventanas, se queda dentro de la app
        if class == egui::ViewportClass::Embedded {
            egui::Window::new(title).id(egui::Id::new(id)).open(open).default_size(size).show(child, |ui| add(ui));
            return;
        }
        egui::CentralPanel::default().show(child, |ui| {
            if ui.checkbox(&mut pinned, tr("Always on top")).changed() { ui.ctx().data_mut(|d| d.insert_temp(pin, pinned)); }
            add(ui);
        });
        if !child.wants_keyboard_input() {
            let keys: Vec<_> = child.input(|i| i.events.iter().filter(|e| is_shortcut(e)).cloned().collect());
            if !keys.is_empty() {
                if let Ok(mut queue) = KEYS.lock() { queue.extend(keys); }
                child.request_repaint_of(egui::ViewportId::ROOT);
            }
        }
        if !child.wants_keyboard_input() && child.input(|i| i.key_down(egui::Key::Space)) {
            SPACE.store(true, Ordering::Relaxed);
            child.request_repaint_of(egui::ViewportId::ROOT);
        }
        if child.input(|i| i.viewport().close_requested()) {
            *open = false;
            child.request_repaint_of(egui::ViewportId::ROOT);
        }
    });
}
