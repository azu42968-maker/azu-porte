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

/// Colores #RRGGBB de los SVG, por familia y de claro a oscuro; las familias más usadas primero.
/// La más llamativa de las secundarias va aparte, bajo "Special".
pub fn colors(files: &[(String, Vec<u8>)]) -> String {
    let mut found = BTreeMap::<u32, usize>::new();
    for (_, data) in files.iter().filter(|f| is_svg(&f.0)) {
        for part in String::from_utf8_lossy(data).split('#').skip(1) {
            let hex: String = part.chars().take_while(char::is_ascii_hexdigit).take(7).collect();
            if hex.len() != 6 { continue; }
            if let Ok(color) = u32::from_str_radix(&hex, 16) { *found.entry(color).or_default() += 1; }
        }
    }
    let mut families: [(usize, Vec<u32>); 9] = Default::default();
    for (color, uses) in found {
        let f = &mut families[family(color)];
        f.0 += uses;
        f.1.push(color);
    }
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
        .map(|i| groups.remove(i).1);

    let block = |mut list: Vec<u32>| {
        list.sort_by_key(|&c| std::cmp::Reverse(luma(c)));
        list.iter().map(|c| format!("#{c:06X}")).collect::<Vec<_>>().join("\n")
    };
    let mut out: Vec<String> = groups.into_iter().map(|g| block(g.1)).collect();
    if let Some(list) = special { out.push(format!("Special\n{}", block(list))); }
    if !neutral.is_empty() { out.push(block(neutral)); }
    out.join("\n\n")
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
    fn rewrites_only_svg() {
        let files = vec![("a.svg".to_string(), b"<p fill=\"#ff0000\"/>".to_vec()), ("n.txt".to_string(), b"#ff0000".to_vec())];
        assert_eq!(colors(&files), "#FF0000");
        let out = read(&rewrite(&files, |_, t| t.replace("ff0000", "00ff00")).unwrap()).unwrap();
        assert_eq!(colors(&out), "#00FF00");
        assert_eq!(out[1].1, b"#ff0000");
    }
}
