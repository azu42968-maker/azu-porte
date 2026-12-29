//! ZIP de SVGs exportados por FFDec: vista previa, lista de colores y ZIP recoloreado.
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

const MAX_ENTRY: u64 = 25 * 1024 * 1024;
const MAX_TOTAL: u64 = 500 * 1024 * 1024;

/// (nombre, contenido) de cada archivo, con límite de tamaño real al descomprimir.
pub fn read(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("ZIP inválido: {e}"))?;
    let (mut out, mut total) = (vec![], 0);
    for i in 0..zip.len() {
        let file = zip.by_index(i).map_err(|e| e.to_string())?;
        if file.is_dir() { continue; }
        let name = file.name().to_string();
        let mut data = vec![];
        file.take(MAX_ENTRY + 1).read_to_end(&mut data).map_err(|e| e.to_string())?;
        total += data.len() as u64;
        if data.len() as u64 > MAX_ENTRY || total > MAX_TOTAL { return Err("El ZIP es demasiado grande".into()); }
        out.push((name, data));
    }
    Ok(out)
}

pub fn is_svg(name: &str) -> bool { name.to_lowercase().ends_with(".svg") }

pub fn is_swf(path: &Path) -> bool { path.extension().is_some_and(|e| e.eq_ignore_ascii_case("swf")) }

/// Un ZIP de SVG, o las shapes de un SWF como si fueran uno.
pub fn open(path: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if is_swf(path) { crate::swfshapes::svgs(&bytes) } else { read(&bytes) }
}

/// Familia por tono: 0 = grises, blancos y negros.
fn family(color: u32) -> usize {
    let (h, s, v) = crate::color::to_hsv(color);
    if s < 0.15 || v < 0.12 { return 0; }
    // rojo, naranja, amarillo, verde, cian, azul, morado, rosa
    [15.0, 45.0, 70.0, 170.0, 200.0, 250.0, 300.0, 345.0].iter().position(|&end| h < end).map_or(1, |i| i + 1)
}

type Groups = (Vec<Vec<u32>>, Vec<u32>, Vec<u32>);

/// Veces que aparece cada #RRGGBB en los SVG.
fn count(files: &[(String, Vec<u8>)]) -> BTreeMap<u32, usize> {
    let mut found = BTreeMap::new();
    for (_, data) in files.iter().filter(|f| is_svg(&f.0)) {
        for part in String::from_utf8_lossy(data).split('#').skip(1) {
            let hex: String = part.chars().take_while(char::is_ascii_hexdigit).take(7).collect();
            if hex.len() != 6 { continue; }
            if let Ok(color) = u32::from_str_radix(&hex, 16) { *found.entry(color).or_default() += 1; }
        }
    }
    found
}

/// (familias por uso, la llamativa, grises), cada una de claro a oscuro.
fn groups(found: BTreeMap<u32, usize>) -> Groups {
    let mut families: [(usize, Vec<u32>); 9] = Default::default();
    for (color, uses) in found {
        let f = &mut families[family(color)];
        f.0 += uses;
        f.1.push(color);
    }
    for f in &mut families { f.1.sort_by_key(|&c| std::cmp::Reverse(luma(c))); }
    let neutral = std::mem::take(&mut families[0]).1;
    let mut groups: Vec<(usize, Vec<u32>)> = families.into_iter().filter(|f| !f.1.is_empty()).collect();
    groups.sort_by(|a, b| b.0.cmp(&a.0));

    // principales: las dos más usadas (una si solo hay dos familias)
    let mains = if groups.len() > 2 { 2 } else { 1 };
    let hues: Vec<f64> = groups.iter().take(mains).map(|g| f64::from(crate::color::to_hsv(vivid(&g.1)).0)).collect();
    // llamativo = vivo y de tono lejano a los principales
    let score = |g: &(usize, Vec<u32>)| {
        let c = vivid(&g.1);
        let h = f64::from(crate::color::to_hsv(c).0);
        let far = hues.iter().map(|m| { let d = (h - m).abs(); d.min(360.0 - d) }).fold(180.0, f64::min);
        strength(c) * far
    };
    let special = (mains..groups.len()).max_by(|&a, &b| score(&groups[a]).total_cmp(&score(&groups[b])))
        .map(|i| groups.remove(i).1).unwrap_or_default();
    (groups.into_iter().map(|g| g.1).collect(), special, neutral)
}

/// Lista de colores para copiar, con la llamativa bajo "Special".
pub fn colors(files: &[(String, Vec<u8>)]) -> String {
    let (main, special, neutral) = groups(count(files));
    let block = |list: &Vec<u32>| list.iter().map(|c| format!("#{c:06X}")).collect::<Vec<_>>().join("\n");
    let mut out: Vec<String> = main.iter().map(block).collect();
    if !special.is_empty() { out.push(format!("Special\n{}", block(&special))); }
    if !neutral.is_empty() { out.push(block(&neutral)); }
    out.join("\n\n")
}

/// Junta tonos parecidos, cada vez con más margen, hasta que quepan en `max`.
fn reduce(found: BTreeMap<u32, usize>, max: usize) -> BTreeMap<u32, usize> {
    let mut sorted: Vec<(u32, usize)> = found.into_iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(&a.1));
    let mut tolerance = 18.0;
    loop {
        let mut kept: Vec<(u32, usize)> = vec![];
        for &(c, n) in &sorted {
            match kept.iter_mut().find(|k| distance(k.0, c) <= tolerance) {
                Some(k) => k.1 += n,
                None => kept.push((c, n)),
            }
        }
        if kept.len() <= max { return kept.into_iter().collect(); }
        tolerance += 6.0;
    }
}

/// Distancia "redmean", la misma del original.
fn distance(a: u32, b: u32) -> f64 {
    let [a, b] = [a, b].map(|c| c.to_be_bytes().map(f64::from));
    let mean = (a[1] + b[1]) / 2.0;
    ((2.0 + mean / 256.0) * (a[1] - b[1]).powi(2) + 4.0 * (a[2] - b[2]).powi(2) + (2.0 + (255.0 - mean) / 256.0) * (a[3] - b[3]).powi(2)).sqrt()
}

/// Cuadrícula con los colores del SWF: la llamativa en Special, cada familia en sus filas.
pub fn palette(files: &[(String, Vec<u8>)]) -> Option<[[Option<u32>; 6]; 6]> {
    const SPECIAL: usize = 3;
    let cells = |r: usize| (0..6).filter(move |&c| !crate::grid::is_extra(r, c)).map(move |c| (r, c));
    let total = (0..6).flat_map(cells).count();
    let found = count(files);
    if found.is_empty() { return None; }
    let (main, mut special, neutral) = groups(reduce(found, total));
    let mut out = [[None; 6]; 6];
    let rest = special.split_off(special.len().min(cells(SPECIAL).count()));
    for ((r, c), color) in cells(SPECIAL).zip(special) { out[r][c] = Some(color); }
    let mut free: Vec<(usize, usize)> = [0, 1, 2, 4, 5].into_iter().flat_map(cells).collect();
    let mut last = None;
    for list in main.into_iter().chain([rest, neutral]) {
        // cada familia empieza en una fila nueva si queda sitio
        if let Some(i) = last.and_then(|row| free.iter().position(|f| f.0 != row)) {
            if free.len() - i >= list.len() { free.drain(..i); }
        }
        for color in list {
            if free.is_empty() { break; }
            let (r, c) = free.remove(0);
            last = Some(r);
            out[r][c] = Some(color);
        }
    }
    // lo que sobra lleva un color que no usa ningún sprite; lo que no cupo entra en esos huecos
    let used: Vec<u32> = out.iter().flatten().flatten().copied().collect();
    let mut left = reduce(count(files), total).into_keys().filter(|c| !used.contains(c));
    let mut filler = 0x01FE01;
    for (r, c) in (0..6).flat_map(cells) {
        if out[r][c].is_none() {
            out[r][c] = left.next().or_else(|| { filler += 1; Some(filler) });
        }
    }
    Some(out)
}

/// Saturación por brillo.
fn strength(color: u32) -> f64 {
    let (_, s, v) = crate::color::to_hsv(color);
    f64::from(s) * f64::from(v)
}

/// El color más vivo de una familia.
fn vivid(list: &[u32]) -> u32 {
    list.iter().copied().max_by(|&a, &b| strength(a).total_cmp(&strength(b))).unwrap_or(0)
}

fn luma(color: u32) -> u32 {
    let [_, r, g, b] = color.to_be_bytes().map(u32::from);
    r * 299 + g * 587 + b * 114
}

/// Mismo ZIP con los SVG cambiados; lo demás se copia igual.
pub fn rewrite(files: &[(String, Vec<u8>)], mut change: impl FnMut(&str, &str) -> String) -> Result<Vec<u8>, String> {
    let mut zip = ZipWriter::new(Cursor::new(vec![]));
    for (name, data) in files {
        zip.start_file(name.as_str(), SimpleFileOptions::default()).map_err(|e| e.to_string())?;
        let new = match std::str::from_utf8(data) {
            Ok(text) if is_svg(name) => change(name, text).into_bytes(),
            _ => data.clone(),
        };
        zip.write_all(&new).map_err(|e| e.to_string())?;
    }
    zip.finish().map(Cursor::into_inner).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn striking_colour_is_special() {
        let svg = "#8000FF #8000FF #400080 #0040FF #0040FF #20FF40".as_bytes().to_vec();
        assert_eq!(colors(&[("a.svg".into(), svg)]), "#8000FF\n#400080\n\n#0040FF\n\nSpecial\n#20FF40");
    }
    #[test]
    fn palette_keeps_every_colour() {
        let text: String = (0..30u32).map(|i| format!("#{:06X} ", i * 0x0A0511 + 0x102030)).collect();
        let files = [("a.svg".to_string(), text.into_bytes())];
        let grid = palette(&files).unwrap();
        let got: std::collections::BTreeSet<u32> = grid.iter().flatten().flatten().copied().collect();
        assert!(reduce(count(&files), 30).keys().all(|c| got.contains(c)));
        assert_eq!(grid.iter().flatten().flatten().count(), 30);
    }
    #[test]
    fn rewrites_only_svg() {
        let files = vec![("a.svg".to_string(), b"<p fill=\"#ff0000\"/>".to_vec()), ("n.txt".to_string(), b"#ff0000".to_vec())];
        assert_eq!(colors(&files), "#FF0000");
        let out = read(&rewrite(&files, |_, t| t.replace("ff0000", "00ff00")).unwrap()).unwrap();
        assert_eq!(colors(&out), "#00FF00");
        assert_eq!(out[1].1, b"#ff0000");
    }
}
