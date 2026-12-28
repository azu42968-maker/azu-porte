//! Shapes de un SWF sin FFDec: cada DefineShape a SVG, y recoloreado cambiando solo los bytes de color.
use crate::abc::{Res, Swf};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write;

/// Lector de bits; `colors` anota dónde está cada color (índice del primer byte).
struct Bits<'a> { d: &'a [u8], bit: usize, colors: Vec<usize> }
type Point = (i32, i32);
/// Segmento: inicio, punto de control si es curva, final.
type Edge = (Point, Option<Point>, Point);

impl Bits<'_> {
    fn ub(&mut self, n: u32) -> Res<u32> {
        let mut v = 0;
        for _ in 0..n {
            let byte = *self.d.get(self.bit / 8).ok_or("SWF truncado o dañado")?;
            v = (v << 1) | u32::from((byte >> (7 - self.bit % 8)) & 1);
            self.bit += 1;
        }
        Ok(v)
    }
    fn sb(&mut self, n: u32) -> Res<i32> {
        let v = self.ub(n)?;
        Ok(if n == 0 { 0 } else { ((v << (32 - n)) as i32) >> (32 - n) })
    }
    fn align(&mut self) { self.bit = self.bit.div_ceil(8) * 8; }
    fn u8(&mut self) -> Res<u8> { self.align(); Ok(self.ub(8)? as u8) }
    fn u16(&mut self) -> Res<u16> { Ok(u16::from_le_bytes([self.u8()?, self.u8()?])) }
    fn rect(&mut self) -> Res<[i32; 4]> {
        self.align();
        let n = self.ub(5)?;
        Ok([self.sb(n)?, self.sb(n)?, self.sb(n)?, self.sb(n)?])
    }
    fn color(&mut self, alpha: bool) -> Res<(String, f32)> {
        self.align();
        self.colors.push(self.bit / 8);
        let (r, g, b) = (self.u8()?, self.u8()?, self.u8()?);
        let a = if alpha { self.u8()? } else { 255 };
        Ok((format!("#{r:02x}{g:02x}{b:02x}"), f32::from(a) / 255.0))
    }
    /// Matriz de SWF como matrix(a b c d e f) de SVG.
    fn matrix(&mut self) -> Res<String> {
        self.align();
        let mut m = [1.0, 0.0, 0.0, 1.0];
        for pair in [[0, 3], [1, 2]] {
            if self.ub(1)? == 1 {
                let n = self.ub(5)?;
                for i in pair { m[i] = self.sb(n)? as f32 / 65536.0; }
            }
        }
        let n = self.ub(5)?;
        let (x, y) = (self.sb(n)? as f32 / 20.0, self.sb(n)? as f32 / 20.0);
        Ok(format!("matrix({} {} {} {} {x} {y})", m[0], m[1], m[2], m[3]))
    }
}

/// Atributo de relleno; los degradados se añaden a `defs`.
fn fill(b: &mut Bits, alpha: bool, defs: &mut String, next: &mut usize) -> Res<String> {
    let kind = b.u8()?;
    Ok(match kind {
        0x00 => { let (c, a) = b.color(alpha)?; format!("fill=\"{c}\" fill-opacity=\"{a}\"") }
        0x10 | 0x12 | 0x13 => {
            let matrix = b.matrix()?;
            let count = b.u8()? & 15;
            let mut stops = String::new();
            for _ in 0..count {
                let ratio = f32::from(b.u8()?) / 255.0;
                let (c, a) = b.color(alpha)?;
                let _ = write!(stops, "<stop offset=\"{ratio}\" stop-color=\"{c}\" stop-opacity=\"{a}\"/>");
            }
            if kind == 0x13 { b.u16()?; }
            let (tag, geometry) = if kind == 0x10 { ("linearGradient", "x1=\"-819.2\" x2=\"819.2\" y1=\"0\" y2=\"0\"") }
                else { ("radialGradient", "cx=\"0\" cy=\"0\" r=\"819.2\"") };
            *next += 1;
            let _ = write!(defs, "<{tag} id=\"g{next}\" gradientUnits=\"userSpaceOnUse\" {geometry} gradientTransform=\"{matrix}\">{stops}</{tag}>");
            format!("fill=\"url(#g{next})\"")
        }
        // los rellenos de bitmap no se recolorean: gris de referencia
        0x40..=0x43 => { b.u16()?; b.matrix()?; "fill=\"#808080\"".into() }
        _ => return Err("Relleno desconocido en una shape".into()),
    })
}

fn count(b: &mut Bits, version: u8) -> Res<usize> {
    let n = b.u8()?;
    Ok(if n == 255 && version > 1 { usize::from(b.u16()?) } else { usize::from(n) })
}

/// Atributos de cada estilo: primero rellenos, después líneas.
fn styles(b: &mut Bits, version: u8, defs: &mut String, next: &mut usize) -> Res<(Vec<String>, Vec<String>)> {
    let alpha = version >= 3;
    let mut fills = vec![];
    for _ in 0..count(b, version)? { fills.push(fill(b, alpha, defs, next)?); }
    let mut lines = vec![];
    for _ in 0..count(b, version)? {
        let width = f32::from(b.u16()?) / 20.0;
        let paint = if version == 4 {
            let flags = b.u8()?;
            b.u8()?;
            if (flags >> 4) & 3 == 2 { b.u16()?; }
            if flags & 8 != 0 { fill(b, true, defs, next)?.replace("fill", "stroke") } else {
                let (c, a) = b.color(true)?;
                format!("stroke=\"{c}\" stroke-opacity=\"{a}\"")
            }
        } else {
            let (c, a) = b.color(alpha)?;
            format!("stroke=\"{c}\" stroke-opacity=\"{a}\"")
        };
        lines.push(format!("fill=\"none\" {paint} stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"", width.max(0.05)));
    }
    Ok((fills, lines))
}

/// Une los segmentos sueltos en contornos.
fn path(edges: &[Edge]) -> String {
    let mut from: HashMap<Point, Vec<usize>> = HashMap::new();
    for (i, e) in edges.iter().enumerate().rev() { from.entry(e.0).or_default().push(i); }
    let mut used = vec![false; edges.len()];
    let (mut d, px) = (String::new(), |v: i32| v as f32 / 20.0);
    for first in 0..edges.len() {
        if used[first] { continue; }
        let _ = write!(d, "M{} {}", px(edges[first].0 .0), px(edges[first].0 .1));
        let mut at = Some(first);
        while let Some(i) = at {
            used[i] = true;
            let (_, control, to) = edges[i];
            let _ = match control {
                Some(c) => write!(d, "Q{} {} {} {}", px(c.0), px(c.1), px(to.0), px(to.1)),
                None => write!(d, "L{} {}", px(to.0), px(to.1)),
            };
            at = from.get_mut(&to).and_then(|list| {
                while let Some(j) = list.pop() { if !used[j] { return Some(j); } }
                None
            });
        }
    }
    d
}

/// (id, SVG, posiciones de los colores) de un tag DefineShape.
struct Shape { id: u16, defs: String, body: String, bounds: [f32; 4], colors: Vec<usize> }

fn document(defs: &str, body: &str, [x0, y0, x1, y1]: [f32; 4]) -> String {
    let (w, h) = ((x1 - x0).max(1.0), (y1 - y0).max(1.0));
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"{x0} {y0} {w} {h}\"><defs>{defs}</defs>{body}</svg>")
}

fn shape(data: &[u8], version: u8) -> Res<Shape> {
    let mut b = Bits { d: data, bit: 0, colors: vec![] };
    let id = b.u16()?;
    let [x0, x1, y0, y1] = b.rect()?;
    if version == 4 { b.rect()?; b.u8()?; }
    let (mut defs, mut next, mut body) = (String::new(), usize::from(id) << 16, String::new());
    let (mut fills, mut lines) = styles(&mut b, version, &mut defs, &mut next)?;
    b.align();
    let (mut nf, mut nl) = (b.ub(4)?, b.ub(4)?);
    // clave: (0 relleno | 1 línea, índice)
    let mut groups: BTreeMap<(u8, usize), Vec<Edge>> = BTreeMap::new();
    let (mut at, mut f0, mut f1, mut line) = ((0, 0), 0, 0, 0);
    let flush = |groups: &mut BTreeMap<(u8, usize), Vec<Edge>>, fills: &[String], lines: &[String], body: &mut String| {
        for ((kind, i), edges) in std::mem::take(groups) {
            if let Some(attr) = if kind == 0 { fills } else { lines }.get(i - 1) {
                let _ = write!(body, "<path {attr} d=\"{}\"/>", path(&edges));
            }
        }
    };
    loop {
        if b.ub(1)? == 1 {
            let straight = b.ub(1)? == 1;
            let n = b.ub(4)? + 2;
            let (control, to) = if straight {
                let (dx, dy) = if b.ub(1)? == 1 { (b.sb(n)?, b.sb(n)?) }
                    else if b.ub(1)? == 1 { (0, b.sb(n)?) } else { (b.sb(n)?, 0) };
                (None, (at.0 + dx, at.1 + dy))
            } else {
                let c = (at.0 + b.sb(n)?, at.1 + b.sb(n)?);
                (Some(c), (c.0 + b.sb(n)?, c.1 + b.sb(n)?))
            };
            if f1 > 0 { groups.entry((0, f1)).or_default().push((at, control, to)); }
            if f0 > 0 { groups.entry((0, f0)).or_default().push((to, control, at)); }
            if line > 0 { groups.entry((1, line)).or_default().push((at, control, to)); }
            at = to;
        } else {
            let flags = b.ub(5)?;
            if flags == 0 { break; }
            if flags & 1 != 0 { let n = b.ub(5)?; at = (b.sb(n)?, b.sb(n)?); }
            if flags & 2 != 0 { f0 = b.ub(nf)? as usize; }
            if flags & 4 != 0 { f1 = b.ub(nf)? as usize; }
            if flags & 8 != 0 { line = b.ub(nl)? as usize; }
            if flags & 16 != 0 {
                flush(&mut groups, &fills, &lines, &mut body);
                (fills, lines) = styles(&mut b, version, &mut defs, &mut next)?;
                b.align();
                (nf, nl) = (b.ub(4)?, b.ub(4)?);
                (f0, f1, line) = (0, 0, 0);
            }
        }
    }
    flush(&mut groups, &fills, &lines, &mut body);
    let px = |v: i32| v as f32 / 20.0;
    Ok(Shape { id, defs, body, bounds: [px(x0), px(y0), px(x1), px(y1)], colors: b.colors })
}

fn version(code: u16) -> Option<u8> {
    match code { 2 => Some(1), 22 => Some(2), 32 => Some(3), 83 => Some(4), _ => None }
}

fn name(id: u16) -> String { format!("shape_{id}.svg") }

/// Objeto en pantalla: personaje y matriz SVG.
type Display = BTreeMap<u16, (u16, String)>;

/// Los cuadros de un DefineSprite (los datos empiezan con id y número de cuadros).
fn timeline(data: &[u8]) -> Res<Vec<Display>> {
    let (mut frames, mut list, mut p) = (vec![], Display::new(), 4);
    while p + 2 <= data.len() {
        let head = u16::from_le_bytes([data[p], data[p + 1]]);
        let (code, mut len) = (head >> 6, usize::from(head & 63));
        p += 2;
        if len == 63 {
            let l = data.get(p..p + 4).ok_or("Sprite dañado")?;
            len = u32::from_le_bytes([l[0], l[1], l[2], l[3]]) as usize;
            p += 4;
        }
        let tag = data.get(p..p.saturating_add(len)).ok_or("Sprite dañado")?;
        p += len;
        match code {
            0 => break,
            1 => frames.push(list.clone()),
            28 => { list.remove(&Bits { d: tag, bit: 0, colors: vec![] }.u16()?); }
            26 | 70 => {
                let mut b = Bits { d: tag, bit: 0, colors: vec![] };
                let flags = b.u8()?;
                let more = if code == 70 { b.u8()? } else { 0 };
                let depth = b.u16()?;
                if more & 8 != 0 || (more & 16 != 0 && flags & 2 != 0) { while b.u8()? != 0 {} }
                let id = if flags & 2 != 0 { Some(b.u16()?) } else { None };
                let matrix = if flags & 4 != 0 { Some(b.matrix()?) } else { None };
                // las máscaras de recorte no se dibujan
                if flags & 0x40 != 0 { continue; }
                let old = list.get(&depth).cloned();
                let Some(id) = id.or(old.as_ref().map(|o| o.0)) else { continue };
                let matrix = matrix.or(old.map(|o| o.1)).unwrap_or_else(|| "matrix(1 0 0 1 0 0)".into());
                list.insert(depth, (id, matrix));
            }
            _ => {}
        }
    }
    Ok(frames)
}

struct Movie { shapes: BTreeMap<u16, Shape>, sprites: BTreeMap<u16, Vec<Display>> }

impl Movie {
    /// Dibuja el cuadro `frame` de un personaje y amplía `bounds` con lo que ocupa.
    fn draw(&self, id: u16, frame: usize, depth: u8, at: &[[f32; 6]], out: &mut (String, BTreeMap<u16, String>, [f32; 4])) {
        if let Some(s) = self.shapes.get(&id) {
            out.0 += &s.body;
            out.1.insert(id, s.defs.clone());
            let [x0, y0, x1, y1] = s.bounds;
            for (mut x, mut y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
                for m in at.iter().rev() { (x, y) = (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]); }
                out.2 = [out.2[0].min(x), out.2[1].min(y), out.2[2].max(x), out.2[3].max(y)];
            }
        } else if let Some(frames) = self.sprites.get(&id) {
            // límite de anidado: un SWF dañado podría contenerse a sí mismo
            if depth > 8 || frames.is_empty() || out.0.len() > 4_000_000 { return; }
            for (child, matrix) in frames[frame % frames.len()].values() {
                let mut numbers = matrix.trim_start_matches("matrix(").trim_end_matches(')').split(' ').map(|v| v.parse().unwrap_or(0.0));
                let m: [f32; 6] = std::array::from_fn(|_| numbers.next().unwrap_or(0.0));
                let _ = write!(out.0, "<g transform=\"{matrix}\">");
                self.draw(*child, frame, depth + 1, &[at, &[m]].concat(), out);
                out.0 += "</g>";
            }
        }
    }
}

const MAX_FRAMES: usize = 2000;

/// Como los archivos de un ZIP: (nombre, SVG). Primero las animaciones, después las shapes.
pub fn svgs(bytes: &[u8]) -> Res<Vec<(String, Vec<u8>)>> {
    let swf = Swf::read(bytes)?;
    let mut movie = Movie { shapes: BTreeMap::new(), sprites: BTreeMap::new() };
    for (code, range) in swf.tag_ranges()? {
        let data = &swf.body()[range];
        if let Some(v) = version(code) {
            let s = shape(data, v)?;
            movie.shapes.insert(s.id, s);
        } else if code == 39 && data.len() >= 4 {
            movie.sprites.insert(u16::from_le_bytes([data[0], data[1]]), timeline(data)?);
        }
    }
    let mut out = vec![];
    for (id, frames) in movie.sprites.iter().filter(|s| s.1.len() > 1) {
        if out.len() + frames.len() > MAX_FRAMES { continue; }
        // mismo encuadre en todos los cuadros para que la animación no salte
        let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let drawn: Vec<_> = (0..frames.len()).map(|i| {
            let mut part = (String::new(), BTreeMap::new(), bounds);
            movie.draw(*id, i, 0, &[], &mut part);
            bounds = part.2;
            (part.0, part.1.into_values().collect::<String>())
        }).collect();
        if bounds[0] > bounds[2] { continue; }
        for (i, (body, defs)) in drawn.into_iter().enumerate() {
            out.push((format!("anim_{id}/{}.svg", i + 1), document(&defs, &body, bounds).into_bytes()));
        }
    }
    for s in movie.shapes.values() {
        out.push((name(s.id), document(&s.defs, &s.body, s.bounds).into_bytes()));
    }
    Ok(out)
}

#[cfg(test)]
/// El mismo SWF con los colores de la paleta cambiados; las shapes en `skip` no se tocan.
pub fn recolor(bytes: &[u8], seed: &[u32], now: &[u32], skip: &HashSet<String>) -> Res<Vec<u8>> {
    recolor_over(bytes, seed, now, skip, &Default::default())
}

pub fn recolor_over(bytes: &[u8], seed: &[u32], now: &[u32], skip: &HashSet<String>, over: &crate::sprite::Over) -> Res<Vec<u8>> {
    let mut swf = Swf::read(bytes)?;
    for (code, range) in swf.tag_ranges()? {
        let Some(v) = version(code) else { continue };
        let Shape { id, colors, .. } = shape(&swf.body()[range.clone()], v)?;
        if skip.contains(&name(id)) { continue; }
        for at in colors {
            let at = range.start + at;
            let body = swf.body_mut();
            let mut pixel = [body[at], body[at + 1], body[at + 2], 255];
            match over.get(&name(id)).and_then(|m| m.get(&u32::from_be_bytes([0, pixel[0], pixel[1], pixel[2]]))) {
                Some(new) => pixel[..3].copy_from_slice(&new.to_be_bytes()[1..]),
                None => crate::sprite::recolor_vector(&mut pixel, seed, now),
            }
            body[at..at + 3].copy_from_slice(&pixel[..3]);
        }
    }
    swf.write()
}

/// Aplica el mismo cambio de color a otro SWF, solo en las shapes (mismo ID) que estén en `only`.
pub fn recolor_into(target: &[u8], seed: &[u32], now: &[u32], only: &HashSet<String>, over: &crate::sprite::Over) -> Res<Vec<u8>> {
    let skip: HashSet<String> = svgs(target)?.into_iter().map(|f| f.0).filter(|n| !only.contains(n)).collect();
    recolor_over(target, seed, now, &skip, over)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// DefineShape3 de un cuadrado de 10x10 px, escrito bit a bit según la especificación.
    fn square() -> Vec<u8> {
        let mut bits = String::new();
        let mut put = |v: i32, n: usize| for i in (0..n).rev() { bits.push(if v >> i & 1 == 1 { '1' } else { '0' }); };
        put(7, 8); put(0, 8); // id 7 (little endian)
        put(9, 5); for v in [0, 200, 0, 200] { put(v, 9); } put(0, 7);
        put(1, 8); put(0, 8); for v in [255, 0, 0, 255] { put(v, 8); } put(0, 8);
        put(1, 4); put(0, 4);
        put(0, 1); put(4, 5); put(1, 1); // fill1 = 1
        for (vertical, d) in [(0, 200), (1, 200), (0, -200), (1, -200)] {
            put(1, 1); put(1, 1); put(7, 4); put(0, 1); put(vertical, 1); put(d, 9);
        }
        put(0, 6);
        while bits.len() % 8 != 0 { bits.push('0'); }
        bits.as_bytes().chunks(8).map(|c| u8::from_str_radix(std::str::from_utf8(c).unwrap(), 2).unwrap()).collect()
    }

    #[test]
    fn sprite_frames_share_the_frame_box() {
        // sprite 9: la shape 7 en el origen y luego movida 20 px a la derecha
        let mut sprite = vec![9, 0, 2, 0];
        let place = |flags: u8, id: &[u8], matrix: &[u8]| {
            let body = [&[flags, 1, 0][..], id, matrix].concat();
            [&((26u16 << 6) | body.len() as u16).to_le_bytes()[..], &body].concat()
        };
        sprite.extend(place(2, &[7, 0], &[]));
        sprite.extend([0x40, 0]);
        // matriz: sin escala ni giro, traslación (400, 0) en 10 bits
        sprite.extend(place(5, &[], &[0x14, 0xC8, 0x00, 0x00]));
        sprite.extend([0x40, 0, 0, 0]);
        let mut file = b"FWS\x0a\0\0\0\0\0\0\x0c\x01\0".to_vec();
        for (code, data) in [(32u16, square()), (39, sprite)] {
            file.extend(((code << 6) | data.len() as u16).to_le_bytes());
            file.extend(data);
        }
        file.extend([0, 0]);
        let out = svgs(&file).unwrap();
        assert_eq!(out.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["anim_9/1.svg", "anim_9/2.svg", "shape_7.svg"]);
        for frame in &out[..2] { assert!(String::from_utf8_lossy(&frame.1).contains("viewBox=\"0 0 30 10\""), "{}", String::from_utf8_lossy(&frame.1)); }
        assert!(String::from_utf8_lossy(&out[1].1).contains("matrix(1 0 0 1 20 0)"));
    }

    #[test]
    fn shape_to_svg_and_recolor() {
        let data = square();
        let mut file = b"FWS\x0a\0\0\0\0\0\0\x0c\x01\0".to_vec();
        file.extend(((32u16 << 6) | data.len() as u16).to_le_bytes());
        file.extend(&data);
        file.extend([0, 0]);
        let len = (file.len() as u32).to_le_bytes();
        file[4..8].copy_from_slice(&len);
        let svg = |f: &[u8]| String::from_utf8(svgs(f).unwrap()[0].1.clone()).unwrap();
        assert!(svg(&file).contains("fill=\"#ff0000\""));
        assert!(svg(&file).contains("M0 0L10 0L10 10L0 10L0 0"), "{}", svg(&file));
        let out = recolor(&file, &[0xFF0000], &[0x00FF00], &HashSet::new()).unwrap();
        assert!(svg(&out).contains("fill=\"#00ff00\""));
        assert_eq!(out.len(), file.len());
        let skip = HashSet::from(["shape_7.svg".to_string()]);
        assert_eq!(recolor(&file, &[0xFF0000], &[0x00FF00], &skip).unwrap(), file);
    }
}
