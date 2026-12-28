use crate::grid::History;

/// Sustituye cada color de referencia (Bifrost) por el de la paleta.
/// Misma regla que app.js: distancia <= 30 y el 2.º al menos el doble (en distancia²).
pub fn recolor(rgba: &mut [u8], seed: &[u32], now: &[u32]) {
    swap(rgba, seed, now, 900, 2.0);
}

/// Un color exacto de SVG o SWF. En el tipo Color la regla es estricta, como en app.js
/// (distancia <= 4, margen 1.6): con 30 la piel se confundía con Cloth.
pub fn recolor_vector(rgba: &mut [u8], seed: &[u32], now: &[u32]) {
    static COLOR: std::sync::LazyLock<Vec<u32>> = std::sync::LazyLock::new(|| flat(&History::from_code(crate::palettes::SEEDS[0].1)));
    let (max, margin) = if seed == COLOR.as_slice() { (16, 1.6) } else { (900, 2.0) };
    swap(rgba, seed, now, max, margin);
}

fn swap(rgba: &mut [u8], seed: &[u32], now: &[u32], max: i32, margin: f64) {
    let dist = |a: &[u8], c: u32| -> i32 {
        [16, 8, 0].iter().zip(a).map(|(s, v)| (*v as i32 - ((c >> s) & 0xFF) as i32).pow(2)).sum()
    };
    for px in rgba.chunks_exact_mut(4) {
        if px[3] < 16 { continue; }
        let (mut best, mut first, mut second) = (0, i32::MAX, i32::MAX);
        for (i, &c) in seed.iter().enumerate() {
            let d = dist(px, c);
            if d < first { second = first; first = d; best = i; }
            else if d < second { second = d; }
        }
        if first <= max && f64::from(second) >= f64::from(first) * margin {
            px[..3].copy_from_slice(&now[best].to_be_bytes()[1..]);
        }
    }
}

pub fn flat(h: &History) -> Vec<u32> {
    (0..36).filter(|i| !crate::grid::is_extra(i / 6, i % 6)).filter_map(|i| h.now[i / 6][i % 6]).collect()
}



/// Recolorea cada "#RRGGBB" del SVG (no cubre rgb() ni nombres de color).
pub fn recolor_svg(svg: &str, seed: &[u32], now: &[u32], skin: &[u32]) -> String {
    let mut parts = svg.split('#');
    let mut out = parts.next().unwrap_or("").to_string();
    for part in parts {
        out.push('#');
        let hex = part.get(..6).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()));
        let longer = part.as_bytes().get(6).is_some_and(|b| b.is_ascii_alphanumeric());
        match hex.filter(|_| !longer).and_then(|h| u32::from_str_radix(h, 16).ok()) {
            Some(c) if !skin.contains(&c) => {
                let [_, r, g, b] = c.to_be_bytes();
                let mut px = [r, g, b, 255];
                recolor_vector(&mut px, seed, now);
                out += &format!("{:02X}{:02X}{:02X}", px[0], px[1], px[2]);
                out += &part[6..];
            }
            _ => out += part,
        }
    }
    out
}

/// Cambios hechos a mano: nombre del sprite -> (color original -> color nuevo).
pub type Over = std::collections::HashMap<String, std::collections::HashMap<u32, u32>>;

/// Como `recolor_svg`, pero los colores editados a mano mandan sobre la paleta.
pub fn recolor_svg_over(svg: &str, seed: &[u32], now: &[u32], over: Option<&std::collections::HashMap<u32, u32>>) -> String {
    let Some(over) = over.filter(|o| !o.is_empty()) else { return recolor_svg(svg, seed, now, &[]) };
    let mut out = recolor_svg(svg, seed, now, &over.keys().copied().collect::<Vec<_>>());
    // los excluidos siguen con su color original; el cambio va en una sola pasada
    let mut parts = std::mem::take(&mut out).split('#').map(str::to_string).collect::<Vec<_>>().into_iter();
    out = parts.next().unwrap_or_default();
    for part in parts {
        out.push('#');
        match part.get(..6).and_then(|h| u32::from_str_radix(h, 16).ok()).and_then(|c| over.get(&c)) {
            Some(new) => out += &format!("{new:06X}{}", &part[6..]),
            None => out += &part,
        }
    }
    out
}

/// Tono opuesto y muy vivo; los grises no tienen opuesto y usan magenta.
pub fn contrast(color: u32) -> u32 {
    let (h, s, _) = crate::color::to_hsv(color);
    if s < 0.15 { 0xFF00FF } else { crate::color::from_hsv((h + 180.0) % 360.0, 1.0, 1.0) }
}

/// Qué referencia usa el color de un píxel. `a` y `b` son ese píxel pintado con `markers`.
pub fn slot_of(a: &[u8], b: &[u8]) -> Option<usize> {
    let marked = a[3] > 16 && i32::from(b[1]) - i32::from(a[1]) > 100 && i32::from(a[2]) - i32::from(b[2]) > 100;
    marked.then(|| (f32::from(a[0]).max(10.0) - 10.0) / 6.0).map(|i| i.round() as usize)
}

/// Dos paletas falsas que solo difieren en verde y azul; el rojo lleva el número de referencia.
pub fn markers(n: usize) -> [Vec<u32>; 2] {
    [0x00_00FF, 0x00_FF00].map(|base| (0..n as u32).map(|i| ((10 + i * 6) << 16) | base).collect())
}

/// Halo alrededor de los píxeles que cambian entre `img` y `other`.
pub fn glow(img: &mut image::RgbaImage, other: &image::RgbaImage, color: u32) {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mask: Vec<bool> = img.pixels().zip(other.pixels()).map(|(a, b)| a != b).collect();
    let radius = (w.max(h) / 70).max(2);
    let mut halo: Vec<f32> = mask.iter().map(|&m| f32::from(u8::from(m))).collect();
    // desenfoque de caja: filas y columnas, dos veces
    for _ in 0..2 {
        for (len, lines, step, jump) in [(w, h, 1, w), (h, w, w, 1)] {
            for line in 0..lines {
                let mut sum = vec![0.0f32; len + 1];
                for i in 0..len { sum[i + 1] = sum[i] + halo[line * jump + i * step]; }
                for i in 0..len {
                    let (a, b) = (i.saturating_sub(radius), (i + radius + 1).min(len));
                    halo[line * jump + i * step] = (sum[b] - sum[a]) / (2 * radius + 1) as f32;
                }
            }
        }
    }
    let light = [16, 8, 0].map(|s| ((color >> s) & 0xFF) as f32);
    for ((px, &inside), &amount) in img.pixels_mut().zip(&mask).zip(&halo) {
        let k = (amount * 3.0).min(0.95);
        if inside || k <= 0.01 { continue; }
        let base = f32::from(px[3]) / 255.0;
        let alpha = k + base * (1.0 - k);
        for n in 0..3 { px[n] = ((light[n] * k + f32::from(px[n]) * base * (1.0 - k)) / alpha).round() as u8; }
        px[3] = (alpha * 255.0).round() as u8;
    }
}

/// Engrosa el contorno: los píxeles oscuros crecen `n` píxeles.
pub fn outline(img: &mut image::RgbaImage, n: u32) {
    let dark = |p: &image::Rgba<u8>| p[3] > 127 && p[0] < 24 && p[1] < 24 && p[2] < 24;
    for _ in 0..n {
        let before = img.clone();
        for (x, y, px) in img.enumerate_pixels_mut() {
            let near = [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)];
            if near.iter().any(|&(a, b)| before.get_pixel_checked(a, b).is_some_and(dark)) {
                *px = image::Rgba([0, 0, 0, 255]);
            }
        }
    }
}

pub fn open_image(bytes: &[u8]) -> Result<image::RgbaImage, String> {
    image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map(|i| i.to_rgba8())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn swaps_only_matching_pixels() {
        let seed = flat(&History::default());
        let mut now = seed.clone();
        now[0] = 0x102030;
        let [_, r, g, b] = seed[0].to_be_bytes();
        let mut px = [r, g, b, 255, 0, 0, 0, 255, r, g, b, 0];
        recolor(&mut px, &seed, &now);
        assert_eq!(px, [0x10, 0x20, 0x30, 255, 0, 0, 0, 255, r, g, b, 0]);
    }
    #[test]
    fn color_type_leaves_skin_alone() {
        let seed = flat(&History::from_code(crate::palettes::SEEDS[0].1));
        let now = vec![0x102030; seed.len()];
        // un tono a distancia 10 de cada referencia: antes se recoloreaba
        for &c in &seed {
            let near = c ^ 0x0A;
            if seed.iter().any(|&o| o == near) { continue; }
            let svg = format!("fill=\"#{near:06X}\"");
            assert_eq!(recolor_svg(&svg, &seed, &now, &[]), svg);
            assert_eq!(recolor_svg(&format!("#{c:06X}"), &seed, &now, &[]), "#102030");
        }
    }
    #[test]
    fn contrast_differs_and_markers_identify_the_slot() {
        assert_eq!(contrast(0xFF0000), 0x00FFFF);
        assert_eq!(contrast(0x808080), 0xFF00FF);
        let seed = [0x112233, 0xAABBCC, 0xE3FF8B];
        let [a, b] = markers(seed.len()).map(|now| {
            let mut px = [0xE3, 0xFF, 0x8B, 255];
            recolor(&mut px, &seed, &now);
            px
        });
        assert_eq!(slot_of(&a, &b), Some(2));
        assert_eq!(slot_of(&[5, 5, 5, 255], &[5, 5, 5, 255]), None);
    }
    #[test]
    fn glow_surrounds_only_the_chosen_pixels() {
        let base = image::RgbaImage::new(21, 21);
        let mut other = base.clone();
        other.put_pixel(10, 10, image::Rgba([1, 2, 3, 255]));
        let mut img = base.clone();
        glow(&mut img, &other, 0xFF0000);
        assert!(img.get_pixel(11, 10)[3] > 0);
        assert_eq!(img.get_pixel(10, 10)[3], 0);
        assert_eq!(img.get_pixel(0, 0)[3], 0);
    }
}
