//! Misma carpeta que la app en Python: <datos>/AzuModification/PreRenders/<tipo>/
use std::path::{Path, PathBuf};

pub const TYPES: [&str; 4] = ["color", "dash", "gc", "lastjump"];
const MAX_BYTES: usize = 25 * 1024 * 1024;

pub fn dir(kind: usize) -> PathBuf {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let home = env("HOME").or_else(|| env("USERPROFILE")).unwrap_or_default();
    let base = if cfg!(windows) {
        env("APPDATA").unwrap_or(home)
    } else if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else {
        env("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"))
    };
    base.join("AzuModification/PreRenders").join(TYPES[kind])
}

fn supported(name: &str) -> bool {
    let n = name.to_lowercase();
    n.ends_with(".png") || n.ends_with(".svg")
}

pub fn list(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_file())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| supported(n))
        .collect();
    names.sort();
    names
}

/// Guarda sin sobrescribir: "nombre (1).png", etc.
pub fn add(folder: &Path, name: &str, bytes: &[u8]) -> Result<String, String> {
    use std::io::Write;
    let file = Path::new(name).file_name().and_then(|n| n.to_str()).ok_or("Nombre inválido")?;
    if !supported(file) { return Err("Usa SVG o PNG".into()); }
    if bytes.len() > MAX_BYTES { return Err("El archivo es demasiado grande".into()); }
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let (stem, ext) = file.rsplit_once('.').ok_or("Nombre inválido")?;
    for i in 0.. {
        let candidate = if i == 0 { file.to_string() } else { format!("{stem} ({i}).{ext}") };
        match std::fs::OpenOptions::new().write(true).create_new(true).open(folder.join(&candidate)) {
            Ok(mut f) => return f.write_all(bytes).map(|_| candidate).map_err(|e| e.to_string()),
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
    fn add_and_list() {
        let folder = std::env::temp_dir().join(format!("azu-test-{}", std::process::id()));
        assert_eq!(add(&folder, "../a.png", b"1").unwrap(), "a.png");
        assert_eq!(add(&folder, "a.png", b"2").unwrap(), "a (1).png");
        assert!(add(&folder, "x.exe", b"3").is_err());
        assert_eq!(list(&folder), ["a (1).png", "a.png"]);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
