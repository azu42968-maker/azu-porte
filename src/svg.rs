use resvg::{tiny_skia, usvg};

/// Dibuja el SVG a su tamaño natural (máximo 4096 px por lado).
pub fn raster(text: &str) -> Result<image::RgbaImage, String> { raster_scaled(text, 1.0, 4096.0) }

/// Igual, ampliado `scale` veces sin pasar de `limit` px por lado: el vector se ve nítido.
pub fn raster_scaled(text: &str, scale: f32, limit: f32) -> Result<image::RgbaImage, String> {
    static FONTS: std::sync::LazyLock<std::sync::Arc<usvg::fontdb::Database>> = std::sync::LazyLock::new(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_system_fonts();
        std::sync::Arc::new(db)
    });
    let mut options = usvg::Options::default();
    if text.contains("<text") { options.fontdb = FONTS.clone(); }
    let tree = usvg::Tree::from_str(text, &options).map_err(|e| e.to_string())?;
    let size = tree.size();
    let k = (limit / size.width().max(size.height())).min(scale);
    let (w, h) = ((size.width() * k).ceil() as u32, (size.height() * k).ceil() as u32);
    let mut pixmap = tiny_skia::Pixmap::new(w, h).ok_or("SVG vacío")?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut pixmap.as_mut());
    let data = pixmap.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    });
    image::RgbaImage::from_raw(w, h, data.collect()).ok_or_else(|| "SVG inválido".into())
}

#[cfg(test)]
mod tests {
    #[test]
    fn draws_fill_color() {
        let img = super::raster(r##"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="2"><rect width="2" height="2" fill="#102030"/></svg>"##).unwrap();
        assert_eq!(img.get_pixel(0, 0).0, [16, 32, 48, 255]);
    }
}
