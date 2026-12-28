use crate::grid::History;

const CELL: u32 = 32;

/// Imagen de la paleta: 6x6 cuadros en el orden del grid.
pub fn to_image(h: &History) -> image::RgbaImage {
    image::RgbaImage::from_fn(CELL * 6, CELL * 6, |x, y| match h.now[(y / CELL) as usize][(x / CELL) as usize] {
        Some(c) => { let [_, r, g, b] = c.to_be_bytes(); image::Rgba([r, g, b, 255]) }
        None => image::Rgba([0, 0, 0, 0]),
    })
}

pub fn save_image(h: &History) -> String {
    let mut out = std::io::Cursor::new(Vec::new());
    if let Err(e) = to_image(h).write_to(&mut out, image::ImageFormat::Png) { return e.to_string(); }
    match crate::io::save("png", out.into_inner()) { Ok(p) => p.display().to_string(), Err(e) => e.to_string() }
}
