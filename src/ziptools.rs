//! ZIP de SVGs exportados por FFDec: vista previa, lista de colores y ZIP recoloreado.
use std::collections::BTreeSet;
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

/// Colores #RRGGBB usados en los SVG, uno por línea.
pub fn colors(files: &[(String, Vec<u8>)]) -> String {
    let mut found = BTreeSet::new();
    for (_, data) in files.iter().filter(|f| is_svg(&f.0)) {
        for part in String::from_utf8_lossy(data).split('#').skip(1) {
            let hex: String = part.chars().take_while(char::is_ascii_hexdigit).take(7).collect();
            if hex.len() == 6 { found.insert(format!("#{}", hex.to_uppercase())); }
        }
    }
    found.into_iter().collect::<Vec<_>>().join("\n")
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
    fn rewrites_only_svg() {
        let files = vec![("a.svg".to_string(), b"<p fill=\"#ff0000\"/>".to_vec()), ("n.txt".to_string(), b"#ff0000".to_vec())];
        assert_eq!(colors(&files), "#FF0000");
        let out = read(&rewrite(&files, |_, t| t.replace("ff0000", "00ff00")).unwrap()).unwrap();
        assert_eq!(colors(&out), "#00FF00");
        assert_eq!(out[1].1, b"#ff0000");
    }
}
