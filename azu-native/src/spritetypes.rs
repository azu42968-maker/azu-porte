//! SpriteTypes propios: un XML por tipo en <datos>/AzuModification/SpriteTypes, como en la app en Python.
use crate::grid::History;
use std::io::Write;
use std::path::{Path, PathBuf};

pub fn dir() -> PathBuf { crate::pcode::data_root().join("SpriteTypes") }

pub fn list(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder).into_iter().flatten().flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter_map(|n| n.strip_suffix(".xml").map(str::to_string))
        .collect();
    names.sort();
    names
}

pub fn load(folder: &Path, name: &str) -> Result<History, String> {
    let text = std::fs::read_to_string(folder.join(format!("{name}.xml"))).map_err(|e| e.to_string())?;
    let mut h = History::default();
    h.extend();
    crate::io::import(&mut h, &text)?;
    Ok(History::with(h.now))
}

/// Nunca pisa otro tipo: "nombre (1)", etc.
pub fn save(folder: &Path, name: &str, h: &History) -> Result<String, String> {
    let clean: String = name.chars().filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c)).collect();
    let clean = clean.trim().trim_end_matches('.');
    if clean.is_empty() { return Err("Escribe un nombre".into()); }
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    for i in 0.. {
        let candidate = if i == 0 { clean.to_string() } else { format!("{clean} ({i})") };
        match std::fs::OpenOptions::new().write(true).create_new(true).open(folder.join(format!("{candidate}.xml"))) {
            Ok(mut f) => return f.write_all(crate::io::xml(h).as_bytes()).map(|_| candidate).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn save_keeps_duplicates_and_loads() {
        let folder = std::env::temp_dir().join(format!("azu-types-{}", std::process::id()));
        let mut h = History::default();
        h.extend();
        assert_eq!(save(&folder, "a/b", &h).unwrap(), "ab");
        assert_eq!(save(&folder, "ab", &h).unwrap(), "ab (1)");
        assert_eq!(list(&folder), ["ab", "ab (1)"]);
        assert!(load(&folder, "ab").unwrap().now == h.now);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
