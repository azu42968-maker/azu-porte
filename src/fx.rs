//! La única animación: la del color que se clica o está seleccionado, en ese mismo color.
use eframe::egui::{self, Color32, Id, Rect, Stroke, StrokeKind};

pub fn cell(ui: &egui::Ui, r: &egui::Response, color: Color32, selected: bool) {
    if !selected { return; }
    let (id, now) = (Id::new("fx-selected"), ui.input(|i| i.time));
    let last = ui.data(|d| d.get_temp::<(Id, f64)>(id));
    let since = match last {
        Some((cell, at)) if cell == r.id && !r.clicked() => at,
        _ => { ui.data_mut(|d| d.insert_temp(id, (r.id, now))); now }
    };
    // al clicar: un anillo que sale de la celda y se desvanece
    let t = ((now - since) / 0.4) as f32;
    if t < 1.0 {
        ui.painter().rect_stroke(r.rect.expand(3.0 + 14.0 * t), 9.0, Stroke::new(3.0, color.gamma_multiply(1.0 - t)), StrokeKind::Middle);
    }
    // mientras siga seleccionada: una luz que recorre el borde
    let rect: Rect = r.rect.expand(4.0);
    let (w, h) = (rect.width(), rect.height());
    let around = 2.0 * (w + h);
    let point = |d: f32| {
        let d = d.rem_euclid(around);
        rect.min + if d < w { egui::vec2(d, 0.0) } else if d < w + h { egui::vec2(w, d - w) }
            else if d < 2.0 * w + h { egui::vec2(2.0 * w + h - d, h) } else { egui::vec2(0.0, around - d) }
    };
    let head = (now / 2.6).fract() as f32 * around;
    for i in 0..40 {
        let f = i as f32 / 40.0;
        let d = head - (1.0 - f) * around * 0.45;
        ui.painter().line_segment([point(d), point(d + around * 0.45 / 40.0)], Stroke::new(3.0, color.gamma_multiply(f)));
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
}
