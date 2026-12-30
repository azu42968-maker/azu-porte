//! Exporta la animación recoloreada como GIF.
use image::RgbaImage;

/// Los cuadros de distinto tamaño se centran en el mayor.
pub fn encode(frames: &[RgbaImage], fps: u32) -> Result<Vec<u8>, String> {
    let w = frames.iter().map(|f| f.width()).max().ok_or("No hay cuadros")?;
    let h = frames.iter().map(|f| f.height()).max().ok_or("No hay cuadros")?;
    let (w16, h16) = (u16::try_from(w).map_err(|_| "Imagen demasiado grande")?, u16::try_from(h).map_err(|_| "Imagen demasiado grande")?);
    let err = |e: gif::EncodingError| e.to_string();
    let mut out = vec![];
    {
        let mut gif = gif::Encoder::new(&mut out, w16, h16, &[]).map_err(err)?;
        gif.set_repeat(gif::Repeat::Infinite).map_err(err)?;
        for img in frames {
            let mut canvas = RgbaImage::new(w, h);
            image::imageops::replace(&mut canvas, img, i64::from((w - img.width()) / 2), i64::from((h - img.height()) / 2));
            // GIF no tiene transparencia parcial
            for p in canvas.pixels_mut() { p.0[3] = if p.0[3] < 128 { 0 } else { 255 }; }
            let mut frame = gif::Frame::from_rgba_speed(w16, h16, &mut canvas.into_raw(), 10);
            frame.delay = (100 / fps.max(1)) as u16;
            // sin esto, lo transparente deja ver el cuadro anterior
            frame.dispose = gif::DisposalMethod::Background;
            gif.write_frame(&frame).map_err(err)?;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn keeps_every_frame() {
        let a = image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255]));
        let b = image::RgbaImage::new(2, 2);
        let data = super::encode(&[a, b], 8).unwrap();
        let mut reader = gif::DecodeOptions::new().read_info(data.as_slice()).unwrap();
        let mut n = 0;
        while let Some(f) = reader.read_next_frame().unwrap() { assert_eq!((f.width, f.delay), (4, 12)); n += 1; }
        assert_eq!(n, 2);
    }
}
