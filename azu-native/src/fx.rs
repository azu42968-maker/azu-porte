//! Animaciones de la interfaz, con los tiempos de styles.css.
use eframe::egui::{self, Color32, Id, LayerId, Order, Pos2, Rect, Stroke};

pub fn colors(light: bool) -> (Color32, Color32) {
    if light { (Color32::from_rgb(10, 143, 224), Color32::from_rgb(31, 79, 216)) }
    else { (Color32::from_rgb(54, 194, 255), Color32::from_rgb(47, 107, 255)) }
}

fn on_id() -> Id { Id::new("fx-on") }
pub fn set(ctx: &egui::Context, on: bool) { ctx.data_mut(|d| d.insert_temp(on_id(), on)); }
pub fn enabled(ctx: &egui::Context) -> bool { ctx.data(|d| d.get_temp(on_id())).unwrap_or(true) }

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

/// Fondo con cuadrícula que avanza 72 px cada 5 s y línea de neón arriba.
pub fn background(ctx: &egui::Context, light: bool, grid: bool) {
    if !enabled(ctx) { return; }
    let (screen, t) = (ctx.screen_rect(), ctx.input(|i| i.time) as f32);
    let (acid, hazard) = colors(light);
    if grid {
        let p = ctx.layer_painter(LayerId::background());
        p.rect_filled(screen, 0.0, if light { Color32::from_rgb(244, 246, 250) } else { Color32::from_rgb(17, 21, 32) });
        let offset = (t / 5.0).fract() * 72.0;
        // se desvanece desde la esquina superior derecha
        let reach = screen.size().length() * 0.85;
        let fade = |at: Pos2| (1.0 - at.distance(screen.right_top()) / reach).max(0.0) * if light { 0.35 } else { 0.4 };
        let cell = 24.0;
        for (vertical, color) in [(true, acid), (false, hazard)] {
            let (long, short) = if vertical { (screen.width(), screen.height()) } else { (screen.height(), screen.width()) };
            let mut a = offset;
            while a < long {
                let mut b = 0.0;
                while b < short {
                    let (from, to) = if vertical { (egui::pos2(a, b), egui::pos2(a, b + cell)) } else { (egui::pos2(b, a), egui::pos2(b + cell, a)) };
                    let alpha = fade(from);
                    if alpha > 0.01 { p.line_segment([from, to], Stroke::new(1.0, color.gamma_multiply(alpha))); }
                    b += cell;
                }
                a += 72.0;
            }
        }
    }
    let top = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("neon")));
    let w = screen.width() / 64.0;
    for i in 0..64 {
        let phase = (i as f32 / 32.0 - t / 3.0).rem_euclid(2.0);
        let color = mix(acid, hazard, if phase > 1.0 { 2.0 - phase } else { phase });
        top.rect_filled(Rect::from_min_size(egui::pos2(i as f32 * w, 0.0), egui::vec2(w + 1.0, 3.0)), 0.0, color);
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(33));
}

/// Entrada escalonada: aparece subiendo 24 px en 0,6 s.
pub fn rise(ui: &mut egui::Ui, delay: f64) {
    if !enabled(ui.ctx()) { return; }
    // leer la hora antes: pedirla dentro de data_mut bloquea egui
    let now = ui.input(|i| i.time);
    let start = ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(Id::new("fx-start"), || now));
    let t = ((now - start - delay) / 0.6).clamp(0.0, 1.0) as f32;
    if t >= 1.0 { return; }
    let eased = 1.0 - (1.0 - t).powi(3);
    ui.multiply_opacity(eased);
    ui.add_space((1.0 - eased) * 24.0);
    ui.ctx().request_repaint();
}

/// Celda: crece al pasar el ratón; la seleccionada tiene una luz que recorre el borde.
pub fn cell(ui: &egui::Ui, r: &egui::Response, color: Color32, selected: bool) {
    if !enabled(ui.ctx()) { return; }
    let grow = ui.ctx().animate_bool_with_time(r.id, r.hovered(), 0.2);
    let rect = r.rect.expand(grow * r.rect.width() * 0.06);
    if grow > 0.0 { ui.painter().rect_filled(rect, 7.0, color); }
    if !selected { return; }
    let (w, h) = (rect.width() + 6.0, rect.height() + 6.0);
    let min = rect.min - egui::vec2(3.0, 3.0);
    let around = 2.0 * (w + h);
    let point = |d: f32| {
        let d = d.rem_euclid(around);
        min + if d < w { egui::vec2(d, 0.0) } else if d < w + h { egui::vec2(w, d - w) }
            else if d < 2.0 * w + h { egui::vec2(2.0 * w + h - d, h) } else { egui::vec2(0.0, around - d) }
    };
    let (acid, hazard) = colors(!ui.visuals().dark_mode);
    let head = (ui.input(|i| i.time) / 2.6).fract() as f32 * around;
    for i in 0..40 {
        let f = i as f32 / 40.0;
        let d = head - (1.0 - f) * around * 0.45;
        ui.painter().line_segment([point(d), point(d + around * 0.45 / 40.0)], Stroke::new(3.0, mix(acid, hazard, f).gamma_multiply(f)));
    }
}
