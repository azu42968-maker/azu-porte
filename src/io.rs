use crate::grid::{History, COLS, ROWS};

fn cells(h: &History) -> impl Iterator<Item = (usize, usize, String, u32)> + '_ {
    ROWS.iter().enumerate().flat_map(move |(r, row)| {
        COLS.iter().enumerate().filter_map(move |(c, (suffix, _))| {
            h.now[r][c].map(|rgb| (r, c, format!("{row}{suffix}"), rgb))
        })
    })
}

pub fn xml(h: &History) -> String {
    let body: String = cells(h)
        .map(|(_, _, name, rgb)| format!("\t<{name}_Swap>0x{rgb:06X}</{name}_Swap>\n"))
        .collect();
    format!("<ColorSchemeType>\n{body}</ColorSchemeType>")
}

pub fn wcolor(h: &History) -> String {
    cells(h).map(|(_, _, name, rgb)| format!("{name}=#{rgb:06X}")).collect::<Vec<_>>().join("\n")
}

const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
#[cfg(test)]
const SHARE: &str = "https://talafhah1.github.io/ColourGuyElfOnline/";
/// Posición de cada color dentro del array de 35 del pcode.
const SLOTS: std::ops::Range<usize> = 1..35;

#[cfg(test)]
/// Mismo enlace que la app en Python: base64 de los 180 caracteres hex.
pub fn share_link(h: &History) -> String {
    let hex: String = crate::sprite::flat(h).iter().map(|c| format!("{c:06X}")).collect();
    let code: String = hex.as_bytes().chunks(3).flat_map(|b| {
        let n = u32::from_be_bytes([0, b[0], b[1], b[2]]);
        [18, 12, 6, 0].map(|s| B64[((n >> s) & 63) as usize] as char)
    }).collect();
    format!("{SHARE}?colour={}", code.replace('+', "%2B").replace('/', "%2F"))
}

fn from_link(text: &str) -> Option<Vec<u32>> {
    let code = text.split_once("colour=").or_else(|| text.split_once("color="))?.1.split('&').next()?;
    let code = code.trim().replace("%2B", "+").replace("%2F", "/").replace("%3D", "=");
    let (mut bits, mut n, mut hex) = (0u32, 0, String::new());
    for ch in code.trim_end_matches('=').bytes() {
        bits = (bits << 6) | B64.iter().position(|a| *a == ch)? as u32;
        n += 6;
        if n >= 8 { n -= 8; hex.push(char::from((bits >> n) as u8)); }
    }
    if hex.len() != 180 || !hex.is_ascii() { return None; }
    (0..30).map(|i| u32::from_str_radix(&hex[i * 6..i * 6 + 6], 16).ok()).collect()
}

/// Los 30 colores de un pcode descompilado.
fn from_pcode(text: &str) -> Option<Vec<u32>> {
    let mut words = text.split_whitespace();
    let mut all = vec![];
    while let Some(w) = words.next() {
        if w == "pushuint" { all.push(words.next()?.parse::<u32>().ok()?); }
    }
    if all.len() < 35 { return None; }
    Some(SLOTS.filter(|i| !(22..26).contains(i)).map(|i| all[i] & 0xFF_FFFF).collect())
}

/// Acepta XML, wcolor, INI, JSON, pcode o enlace de Share. Si falta un color, no cambia nada.
pub fn import(h: &mut History, text: &str) -> Result<(), String> {
    if text.trim().starts_with("AZ1:") {
        crate::az1::decode(text).ok_or("Código AZ1 inválido")?;
        crate::schemes::apply_scheme(h, text);
        return Ok(());
    }
    let list = if text.contains("colour=") || text.contains("color=") {
        Some(from_link(text).ok_or("Enlace inválido")?)
    } else if text.contains("pushuint") {
        Some(from_pcode(text).ok_or("Pcode incompleto")?)
    } else {
        None
    };
    if let Some(list) = list {
        let mut next = list.into_iter();
        h.edit(|r, c, rgb| if crate::grid::is_extra(r, c) { rgb } else { next.next().unwrap_or(rgb) });
        return Ok(());
    }
    let json: Option<serde_json::Value> = serde_json::from_str(text).ok();
    let json = json.as_ref().map(|j| j.get("colors").or_else(|| j.get("palette")).unwrap_or(j));
    let mut values = [[0u32; 6]; 6];
    for (r, c, name, current) in cells(h) {
        let tag = format!("<{name}_Swap>");
        let raw = match text.split_once(&tag) {
            _ if json.is_some() => json.and_then(|j| j[name.as_str()].as_str()),
            Some((_, rest)) => rest.split('<').next(),
            None => text.lines().find_map(|l| {
                let (key, v) = l.split_once('=')?;
                (key.trim() == name).then_some(v)
            }),
        };
        // las celdas extra son opcionales
        if raw.is_none() && crate::grid::is_extra(r, c) { values[r][c] = current; continue; }
        let raw = raw.ok_or_else(|| format!("Falta {name}"))?.trim();
        let hex = raw.trim_start_matches('#').trim_start_matches("0x");
        values[r][c] = u32::from_str_radix(hex, 16)
            .ok()
            .filter(|v| *v <= 0xFF_FFFF)
            .ok_or_else(|| format!("Color inválido en {name}"))?;
    }
    h.edit(|r, c, _| values[r][c]);
    Ok(())
}

/// Lo que el usuario puede importar: solo AZ1 y wcolor.
pub fn import_user(h: &mut History, text: &str) -> Result<(), String> {
    let text = text.trim().trim_start_matches('\u{feff}');
    let lines = || text.lines().map(str::trim).filter(|l| !l.is_empty());
    let wcolor = lines().next().is_some() && lines().all(|l| l.split_once("=#").is_some());
    if !text.starts_with("AZ1:") && !wcolor { return Err("Solo se acepta AZ1 o wcolor".into()); }
    import(h, text)
}

/// Guarda en Descargas (o en la carpeta actual) sin sobrescribir.
pub fn save(ext: &str, content: impl AsRef<[u8]>) -> std::io::Result<std::path::PathBuf> {
    save_as("ColourScheme", ext, content)
}

/// Guarda en Descargas sin sobrescribir.
pub fn save_as(stem: &str, ext: &str, content: impl AsRef<[u8]>) -> std::io::Result<std::path::PathBuf> {
    use std::io::Write;
    let dir = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(|d| std::path::PathBuf::from(d).join("Downloads"))
        .filter(|d| d.is_dir())
        .unwrap_or_default();
    let mut n = 0;
    loop {
        let name = if n == 0 { format!("{stem}.{ext}") } else { format!("{stem}-{n}.{ext}") };
        let path = dir.join(name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => return f.write_all(content.as_ref()).map(|_| path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn link_json_pcode() {
        let mut a = History::default();
        a.edit(|_, _, rgb| !rgb & 0xFF_FFFF);
        let pcode = crate::pcode::colors(&a).map(|c| format!("pushuint {c}")).join("\n");
        let json: Vec<String> = cells(&a).map(|(_, _, n, c)| format!("\"{n}\":\"#{c:06X}\"")).collect();
        for text in [share_link(&a), pcode, format!("{{\"colors\":{{{}}}}}", json.join(","))] {
            let mut b = History::default();
            b.extend();
            import(&mut b, &text).unwrap();
            assert_eq!(crate::sprite::flat(&a), crate::sprite::flat(&b));
        }
    }
    #[test]
    fn roundtrip() {
        for export in [xml, wcolor] {
            let mut a = History::default();
            a.edit(|_, _, rgb| !rgb & 0xFF_FFFF);
            let mut b = History::default();
            import(&mut b, &export(&a)).unwrap();
            assert_eq!(a.now, b.now);
        }
        assert!(import(&mut History::default(), "Hair=#000000").is_err());
    }
}

#[cfg(test)]
mod user_tests {
    use super::*;
    #[test]
    fn only_az1_and_wcolor() {
        let mut a = History::default();
        a.edit(|_, _, rgb| !rgb & 0xFF_FFFF);
        let mut b = History::default();
        for other in [xml(&a), share_link(&a), "<svg/>".to_string(), String::new()] {
            assert!(import_user(&mut b, &other).is_err());
        }
        import_user(&mut b, &wcolor(&a)).unwrap();
        assert!(a.now == b.now);
    }
}
