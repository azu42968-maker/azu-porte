use crate::grid::History;

const CELL: u32 = 32;

/// Imagen de la paleta: 6x6 cuadros en el orden del grid.
pub fn to_image(h: &History) -> image::RgbaImage {
    image::RgbaImage::from_fn(CELL * 6, CELL * 6, |x, y| match h.now[(y / CELL) as usize][(x / CELL) as usize] {
        Some(c) => { let [_, r, g, b] = c.to_be_bytes(); image::Rgba([r, g, b, 255]) }
        None => image::Rgba([0, 0, 0, 0]),
    })
}

pub fn save_image(h: &History, title: &str) -> String {
    let img = match crate::svg::raster(&card(h, title)) { Ok(i) => i, Err(e) => return e };
    let mut out = std::io::Cursor::new(Vec::new());
    if let Err(e) = img.write_to(&mut out, image::ImageFormat::Png) { return e.to_string(); }
    match crate::io::save("png", out.into_inner()) { Ok(p) => p.display().to_string(), Err(e) => e.to_string() }
}

/// Doble clic en una celda: toda la fila a partir de ese color (con Shift, metálica).
pub fn fill_row(h: &mut History, row: usize, seed: u32, metal: bool, k: f32) {
    let (hue, sat, val) = crate::color::to_hsv(seed);
    // columnas VL, Lt, Base, Dk, VD, Acc
    let (s_mul, v_mul) = if metal { ([0.08, 0.35, 1.0, 1.05, 1.3, 1.3], [2.3, 1.55, 1.0, 0.7, 0.35, 2.3]) }
        else { ([0.5, 0.707, 1.0, 1.414, 2.0, 1.3], [2.0, 1.414, 1.0, 0.707, 0.5, 1.3]) };
    // límites de saturación y brillo por columna
    let bands: [[f32; 4]; 6] = [[0.0, 63.0, 204.0, 255.0], [0.0, 171.0, 128.0, 255.0], [0.0, 255.0, 0.0, 255.0],
        [77.0, 255.0, 0.0, 153.0], [128.0, 255.0, 0.0, 102.0], [204.0, 255.0, 128.0, 255.0]];
    let scale = |m: f32| 1.0 + (m - 1.0) * k;
    h.edit(|r, c, old| {
        if r != row { return old; }
        if c == 2 { return seed; }
        let [s0, s1, v0, v1] = bands[c].map(|x| x / 255.0);
        // un gris sigue siendo gris
        let s = if sat < 0.03 { 0.0 } else { (sat * scale(s_mul[c])).clamp(s0, s1) };
        crate::color::from_hsv(hue, s, (val * scale(v_mul[c])).clamp(v0, v1))
    });
}

/// Tarjeta para compartir: nombre, filas y códigos.
pub fn card(h: &History, title: &str) -> String {
    let title = title.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let text = |x: u32, y: u32, size: u32, color: &str, t: &str| format!(r#"<text x="{x}" y="{y}" font-family="Arial, DejaVu Sans, sans-serif" font-size="{size}" fill="{color}">{t}</text>"#);
    let mut body = text(40, 62, 34, "#FFFFFF", &title);
    for (c, (_, label)) in crate::grid::COLS.iter().enumerate() {
        body += &text(170 + c as u32 * 120, 104, 15, "#8FA3C2", label);
    }
    for (r, row) in crate::grid::ROWS.iter().enumerate() {
        let y = 118 + r as u32 * 84;
        body += &text(40, y + 38, 20, "#4AA8FF", row);
        for c in 0..6 {
            let Some(rgb) = h.now[r][c] else { continue };
            let x = 170 + c as u32 * 120;
            body += &format!(r##"<rect x="{x}" y="{y}" width="108" height="54" rx="10" fill="#{rgb:06X}" stroke="#FFFFFF" stroke-opacity="0.15"/>"##);
            body += &text(x + 22, y + 72, 13, "#C7D2E5", &format!("#{rgb:06X}"));
        }
    }
    format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="920" height="640"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#070E1B"/><stop offset="1" stop-color="#1B2436"/></linearGradient></defs><rect width="920" height="640" fill="url(#g)"/>{body}</svg>"##)
}

#[cfg(test)]
mod row_and_card {
    use super::*;
    #[test]
    fn fills_only_that_row_and_draws_card() {
        let mut h = History::default();
        let before = h.now;
        fill_row(&mut h, 1, 0x8000FF, false, 1.0);
        assert_eq!(h.now[1][2], Some(0x8000FF));
        assert_ne!(h.now[1][0], before[1][0]);
        assert_eq!(h.now[2], before[2]);
        assert_eq!(crate::svg::raster(&card(&h, "a<&b")).unwrap().dimensions(), (920, 640));
    }
}
