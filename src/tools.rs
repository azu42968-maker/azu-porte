//! Mismos algoritmos que app.js (HSV en 0..360 / 0..255, en f64 para redondear igual).
use crate::grid::History;

#[derive(Clone, Copy)]
pub enum Tool { Randomise(f64), Invert, Hue(f64), Bright(f64), Sat(f64), GreyCol,
    /// Sin botón (es Grey con alcance All); solo lo usa la prueba contra app.js.
    #[cfg_attr(not(test), allow(dead_code))]
    GreyAll, Tint(u32), AutoShade(f64), SwapRow, SwapCell, Gradient }

// Columnas: VL, Lt, Base, Dk, VD, Acc
const SHADE: [i32; 6] = [2, 1, 0, -1, -2, 3];
const TINT_SAT: [f64; 6] = [40.0, 110.0, 140.0, 150.0, 180.0, 225.0];
// (sat mín, sat máx, val mín, val máx)
const BAND: [(f64, f64, f64, f64); 6] = [(0., 63., 204., 255.), (0., 171., 128., 255.), (0., 255., 0., 255.),
    (77., 255., 0., 153.), (128., 255., 0., 102.), (204., 255., 128., 255.)];

fn split(c: u32) -> [f64; 3] { [16, 8, 0].map(|s| f64::from((c >> s) & 0xFF)) }
fn join(rgb: [f64; 3]) -> u32 {
    let c = rgb.iter().fold(0, |o, v| (o << 8) | v.round().clamp(0.0, 255.0) as u32);
    if c == 0 { 0x010101 } else { c }
}

fn hsv(c: u32) -> (f64, f64, f64) {
    let [r, g, b] = split(c).map(|v| v / 255.0);
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    let mut h = 0.0;
    if d != 0.0 {
        h = if max == r { ((g - b) / d) % 6.0 } else if max == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 } * 60.0;
        if h < 0.0 { h += 360.0; }
    }
    (h, if max == 0.0 { 0.0 } else { d / max * 255.0 }, max * 255.0)
}

fn rgb(h: f64, s: f64, v: f64) -> [f64; 3] {
    let h = ((h % 360.0) + 360.0) % 360.0;
    let (s, v) = (s.clamp(0.0, 255.0) / 255.0, v.clamp(0.0, 255.0) / 255.0);
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let p = match (h / 60.0) as u32 { 0 => [c, x, 0.], 1 => [x, c, 0.], 2 => [0., c, x], 3 => [0., x, c], 4 => [x, 0., c], _ => [c, 0., x] };
    p.map(|q| ((q + m) * 255.0).round())
}

fn band(col: usize, s: f64, v: f64) -> (f64, f64) {
    let (a, b, c, d) = BAND[col];
    (s.clamp(a, b), v.clamp(c, d))
}

fn shade(base: u32, col: usize, k: f64, random: &mut impl FnMut() -> f64) -> u32 {
    let level = SHADE[col];
    if level == 0 { return base; }
    let (mut h, mut s, mut v) = hsv(base);
    let neutral = s < 8.0;
    if level == 3 {
        if neutral {
            s = 0.0;
        } else {
            h = (h + (random() * 60.0).floor() - 30.0) % 360.0;
            s = s.max(192.0);
        }
        v = v.max(128.0);
    } else {
        let mul = [0.5, std::f64::consts::FRAC_1_SQRT_2, 1.0, std::f64::consts::SQRT_2, 2.0][(level + 2) as usize];
        v *= (1.0 + (mul - 1.0) * k).min(255.0);
    }
    if h < 0.0 { h += 360.0; }
    s = s.min(255.0);
    v = v.min(255.0);
    if neutral { v = v.min(BAND[col].3).max(BAND[col].2); } else { (s, v) = band(col, s, v); }
    join(rgb(h, s, v))
}

fn grey(c: u32) -> u32 {
    let [r, g, b] = split(c);
    join([(0.299 * r + 0.587 * g + 0.114 * b).round(); 3])
}

fn lab(c: u32) -> [f64; 3] {
    let [r, g, b] = split(c).map(|v| { let v = v / 255.0; if v > 0.04045 { ((v + 0.055) / 1.055).powf(2.4) } else { v / 12.92 } });
    let f = |t: f64| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
    let x = f((r * 0.4124564 + g * 0.3575761 + b * 0.1804375) / 0.95047);
    let y = f(r * 0.2126729 + g * 0.7151522 + b * 0.0721750);
    let z = f((r * 0.0193339 + g * 0.1191920 + b * 0.9503041) / 1.08883);
    [(116.0 * y - 16.0).round(), (500.0 * (x - y)).round(), (200.0 * (y - z)).round()]
}

fn from_lab([l, a, bl]: [f64; 3]) -> u32 {
    let y = (l + 16.0) / 116.0;
    let (x, z) = (a / 500.0 + y, y - bl / 200.0);
    let f = |t: f64| if t * t * t > 0.008856 { t * t * t } else { (t - 16.0 / 116.0) / 7.787 };
    let (x, y, z) = (f(x) * 0.95047, f(y), f(z) * 1.08883);
    join([x * 3.2404542 + y * -1.5371385 + z * -0.4985314, x * -0.9692660 + y * 1.8760108 + z * 0.0415560,
        x * 0.0556434 + y * -0.2040259 + z * 1.0572252]
        .map(|t| (if t > 0.0031308 { 1.055 * t.powf(1.0 / 2.4) - 0.055 } else { 12.92 * t }) * 255.0))
}

pub fn apply(h: &mut History, tool: Tool, selected: (usize, usize), other: (usize, usize)) {
    let mut seed = std::time::UNIX_EPOCH.elapsed().map_or(1, |d| d.as_nanos() as u64 | 1);
    apply_with(h, tool, selected, other, &mut || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    });
}

/// `other` es la primera celda elegida en Swap y Gradient.
fn apply_with(h: &mut History, tool: Tool, (sr, sc): (usize, usize), (or, oc): (usize, usize), random: &mut impl FnMut() -> f64) {
    let old = h.now;
    let mut next = old;
    let exists = |r: usize| (0..6).filter(move |&c| old[r][c].is_some());
    match tool {
        Tool::Randomise(k) => for r in 0..6 {
            let hue = (random() * 360.0).floor();
            let s = (random() * 192.0).floor() + 64.0;
            let v = (random() * 192.0).floor() + 64.0;
            let base = rgb(hue, s, v).iter().fold(0, |o, x| (o << 8) | *x as u32);
            for c in exists(r) { next[r][c] = Some(if c == 2 { base } else { shade(base, c, k, random) }); }
        },
        // invierte y además voltea el orden de las sombras de cada fila
        Tool::Invert => for r in 0..6 {
            let cols: Vec<usize> = exists(r).filter(|&c| c < 5).collect();
            let inv = |c: usize| old[r][c].map(|x| { let y = !x & 0xFF_FFFF; if y == 0 { 0x010101 } else { y } });
            for (i, &c) in cols.iter().enumerate() { next[r][c] = inv(cols[cols.len() - 1 - i]); }
            next[r][5] = inv(5);
        },
        Tool::Hue(d) => for c in exists(sr) {
            let (hue, s, v) = hsv(old[sr][c].unwrap_or(0));
            let (s, v) = band(c, s, v);
            next[sr][c] = Some(join(rgb((hue + d) % 360.0, s, v)));
        },
        Tool::Bright(d) => for c in exists(sr) {
            let (hue, s, v) = hsv(old[sr][c].unwrap_or(0));
            next[sr][c] = Some(join(rgb(hue, s, (v + d * 2.55).clamp(0.0, 255.0))));
        },
        // los grises no tienen tono: subirles la saturación los volvería rojos
        Tool::Sat(d) => for c in exists(sr) {
            let (hue, s, v) = hsv(old[sr][c].unwrap_or(0));
            if s > 0.0 { next[sr][c] = Some(join(rgb(hue, s + d * 2.55, v))); }
        },
        Tool::Tint(t) => for c in exists(sr) {
            let (s, v) = band(c, TINT_SAT[c], hsv(old[sr][c].unwrap_or(0)).2);
            next[sr][c] = Some(join(rgb(hsv(t).0, s, v)));
        },
        Tool::GreyCol => for c in exists(sr) { next[sr][c] = old[sr][c].map(grey); },
        Tool::GreyAll => next = old.map(|row| row.map(|x| x.map(grey))),
        Tool::AutoShade(k) => {
            let Some(seed) = old[sr][sc].or(old[sr][2]) else { return };
            let (hue, s, v) = hsv(seed);
            let mul = if SHADE[sc] == 3 { 1.0 } else {
                1.0 + ([0.5, std::f64::consts::FRAC_1_SQRT_2, 1.0, std::f64::consts::SQRT_2, 2.0][(SHADE[sc] + 2) as usize] - 1.0) * k
            };
            let v = if mul != 0.0 { v / mul } else { v };
            let base = rgb(hue, s, v.min(255.0)).iter().fold(0, |o, x| (o << 8) | *x as u32);
            for c in exists(sr).filter(|&c| c != sc) { next[sr][c] = Some(shade(base, c, k, random)); }
        }
        Tool::SwapRow => for c in 0..6 {
            if old[sr][c].is_some() && old[or][c].is_some() { next[sr][c] = old[or][c]; next[or][c] = old[sr][c]; }
        },
        Tool::SwapCell => if old[sr][sc].is_some() && old[or][oc].is_some() {
            next[sr][sc] = old[or][oc];
            next[or][oc] = old[sr][sc];
        },
        Tool::Gradient => {
            if sr != or || sc == 5 || oc == 5 { return; }
            let cols: Vec<usize> = exists(sr).filter(|&c| c < 5).collect();
            let (Some(a), Some(b)) = (cols.iter().position(|&c| c == oc), cols.iter().position(|&c| c == sc)) else { return };
            let (lo, hi) = (a.min(b), a.max(b));
            let (start, end) = (lab(old[sr][cols[lo]].unwrap_or(0)), lab(old[sr][cols[hi]].unwrap_or(0)));
            for i in lo + 1..hi {
                let t = (i - lo) as f64 / (hi - lo) as f64;
                next[sr][cols[i]] = Some(from_lab([0, 1, 2].map(|n| start[n] + (end[n] - start[n]) * t)));
            }
        }
    }
    h.edit(|r, c, rgb| next[r][c].unwrap_or(rgb));
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Casos generados ejecutando las funciones originales de app.js.
    #[test]
    fn same_as_app_js() {
        let cases: serde_json::Value = serde_json::from_str(include_str!("tools_cases.json")).unwrap();
        for case in cases.as_array().unwrap() {
            let palette = |k: &str| case[k].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u32).collect::<Vec<_>>();
            let mut h = History::default();
            let mut start = palette("in").into_iter();
            h.edit(|_, _, _| start.next().unwrap());
            let (r, c, o) = (case["r"].as_u64().unwrap() as usize, case["c"].as_u64().unwrap() as usize, case["o"].as_u64().unwrap() as usize);
            let tool = match case["tool"].as_str().unwrap() {
                "rand" => Tool::Randomise(1.0), "invert" => Tool::Invert, "hue" => Tool::Hue(15.0), "bright" => Tool::Bright(-18.0),
                "greycol" => Tool::GreyCol, "greyall" => Tool::GreyAll, "tint" => Tool::Tint(0x4E96AB), "auto" => Tool::AutoShade(1.0),
                _ => Tool::Gradient,
            };
            apply_with(&mut h, tool, (r, c), (r, o), &mut || 0.5);
            let got: Vec<u32> = h.now.into_iter().flatten().flatten().collect();
            assert_eq!(got, palette("out"), "{} {r} {c}", case["tool"]);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Scope { Selected, Row, All }

pub type Mask = [[bool; 6]; 6];

/// Aplica la herramienta solo a las celdas del alcance, como un solo paso de deshacer.
/// `marked` son las celdas extra elegidas con Ctrl+clic.
pub fn apply_scoped(h: &mut History, tool: Tool, scope: Scope, sel: (usize, usize), marked: &Mask, locked: [bool; 6]) {
    let inside = |r: usize, c: usize| !locked[r] && match scope {
        Scope::Selected => marked[r][c] || (r, c) == sel,
        Scope::Row => r == sel.0,
        Scope::All => true,
    };
    let mut result = h.clone();
    match tool {
        Tool::Invert if scope == Scope::Selected => result.edit(|_, _, rgb| (!rgb & 0xFF_FFFF).max(0x010101)),
        // estas ya recorren toda la paleta
        Tool::Invert | Tool::Randomise(_) => apply(&mut result, tool, sel, sel),
        // las demás trabajan por fila
        _ => for r in 0..6 {
            // Auto Shade parte de la base, salvo en Row, que parte de la celda elegida
            let c = if matches!(tool, Tool::AutoShade(_)) && scope != Scope::Row { 2 } else { sel.1 };
            apply(&mut result, tool, (r, c), (r, c));
        },
    }
    h.edit(|r, c, rgb| if inside(r, c) { result.now[r][c].unwrap_or(rgb) } else { rgb });
}

#[cfg(test)]
mod scope {
    use super::*;
    #[test]
    fn saturation_moves_colors_but_not_greys() {
        let mut h = History::default();
        h.set(1, 0, 0x804040);
        h.set(1, 1, 0x808080);
        apply(&mut h, Tool::Sat(100.0), (1, 0), (1, 0));
        assert_eq!([h.now[1][0], h.now[1][1]], [Some(0x800000), Some(0x808080)]);
    }
    #[test]
    fn each_tool_stays_inside_its_scope() {
        let mut marked = [[false; 6]; 6];
        marked[3][1] = true;
        for tool in [Tool::Randomise(1.0), Tool::AutoShade(1.0), Tool::Hue(15.0), Tool::Bright(-18.0), Tool::Sat(-15.0),
            Tool::GreyCol, Tool::Tint(0x4E96AB), Tool::Invert] {
            for scope in [Scope::Selected, Scope::Row, Scope::All] {
                let start = History::default();
                let mut h = start.clone();
                apply_scoped(&mut h, tool, scope, (1, 0), &marked, [false, false, true, false, false, false]);
                assert!(h.now != start.now);
                for r in 0..6 { for c in 0..6 {
                    let allowed = r != 2 && match scope {
                        Scope::Selected => (r, c) == (1, 0) || (r, c) == (3, 1),
                        Scope::Row => r == 1,
                        Scope::All => true,
                    };
                    if !allowed { assert_eq!(h.now[r][c], start.now[r][c]); }
                } }
                h.undo();
                assert!(h.now == start.now);
            }
        }
    }
}
