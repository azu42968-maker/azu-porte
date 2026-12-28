//! Corrección para daltonismo, con las mismas matrices que app.js.
use crate::color::{from_hsv, to_hsv};

pub const MODES: [&str; 4] = ["Protanopia", "Deuteranopia", "Tritanopia", "Achromatopsia"];

pub fn correct(c: u32, mode: usize) -> u32 {
    let out = if mode == 3 {
        let (h, s, v) = to_hsv(c);
        from_hsv(h, s, (0.5 + (v - 0.5) * 1.6).clamp(0.0, 1.0))
    } else {
        let sim: [f32; 9] = [[0.567, 0.433, 0.0, 0.558, 0.442, 0.0, 0.0, 0.242, 0.758],
            [0.625, 0.375, 0.0, 0.7, 0.3, 0.0, 0.0, 0.3, 0.7],
            [0.95, 0.05, 0.0, 0.0, 0.433, 0.567, 0.0, 0.475, 0.525]][mode];
        let fix: [f32; 9] = if mode == 2 { [1.0, 0.0, 0.7, 0.0, 1.0, 0.7, 0.0, 0.0, 0.0] }
            else { [0.0, 0.0, 0.0, 0.7, 1.0, 0.0, 0.7, 0.0, 1.0] };
        let [_, r, g, b] = c.to_be_bytes();
        let rgb = [r, g, b].map(f32::from);
        let row = |m: &[f32; 9], i: usize, v: [f32; 3]| m[i * 3] * v[0] + m[i * 3 + 1] * v[1] + m[i * 3 + 2] * v[2];
        let err = [0, 1, 2].map(|i| rgb[i] - row(&sim, i, rgb));
        let [r, g, b] = [0, 1, 2].map(|i| (rgb[i] + row(&fix, i, err)).round().clamp(0.0, 255.0) as u8);
        u32::from_be_bytes([0, r, g, b])
    };
    if out == 0 { 0x010101 } else { out } // el negro puro se evita, como en la original
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn greys_stay_and_black_is_avoided() {
        assert_eq!(correct(0x808080, 0), 0x808080);
        assert_eq!(correct(0, 1), 0x010101);
    }
}
