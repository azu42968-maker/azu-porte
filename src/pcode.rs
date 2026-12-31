//! Port de pcode.py, identifiers.py y el almacén de schemes.py.
use crate::grid::{History, COLS, ROWS};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// Destinos permitidos (pushbyte, nombre), igual que la app sin modo developer.
pub const TARGETS: [(u64, &str); 16] = [(32, "Soul Fire"), (33, "Synthwave"), (34, "Frozen Forest"), (35, "Coat of Lions"),
    (36, "Starlight"), (37, "Willow Leaves"), (38, "Pact of Poison"), (39, "Darkheart"), (40, "Armageddon"), (41, "Kira-kira"),
    (42, "Ancient Curse"), (43, "Neon Hanafuda"), (44, "Dragonfire"), (45, "Stained Glass"), (51, "RGB"), (52, "CMYK")];

/// Todos los colores del juego; el pushbyte es la posición + 1.
pub const ALL: [&str; 64] = ["Blue", "Yellow", "Green", "Brown", "Purple", "Orange", "Cyan", "Sunset", "Grey", "Pink", "Red", "Lovestruck", "Heartfelt", "Lucky Clover", "Clover Patch", "Verdant Bloom", "Hibiscus", "Charged OG", "Raven's Honor", "Bifrost", "Art Deco", "Blood Moon", "Heatwave", "Pool Party", "Home Team", "Home Team Reunion", "Haunting", "Ghoulish", "Gala", "Winter Holiday", "Holly Jolly", "Soul Fire", "Synthwave", "Frozen Forest", "Coat of Lions", "Starlight", "Willow Leaves", "Pact of Poison", "Darkheart", "Armageddon", "Kira-kira", "Ancient Curse", "Neon Hanafuda", "Dragonfire", "Stained Glass", "White", "Black", "Skyforged", "Goldforged", "Crystalforged", "RGB", "CMYK", "Blacklight", "Community Colors", "Community Colors v.2", "Community Colors v.3", "Esports", "Esports v.2", "Esports v.3", "Esports v.4", "Esports v.5", "Esports v.6", "Esports v.7", "Guild Colors"];

/// SHA-1 del código. El archivo guarda el código escrito: así no valen los flags antiguos.
const DEV_HASH: &str = "72b4bd52586e8ff88c3102413dc9ab21de4f1aa5";

fn is_code(text: &str) -> bool {
    use sha1::{Digest, Sha1};
    Sha1::digest(text.trim()).iter().map(|b| format!("{b:02x}")).collect::<String>() == DEV_HASH
}

pub fn dev_mode() -> bool { std::fs::read_to_string(data_root().join("dev_mode.flag")).is_ok_and(|t| is_code(&t)) }

pub fn unlock_dev(code: &str) -> Result<(), String> {
    if !is_code(code) { return Err("Código incorrecto".into()); }
    std::fs::create_dir_all(data_root()).and_then(|_| std::fs::write(data_root().join("dev_mode.flag"), code.trim())).map_err(|e| e.to_string())
}

/// Destinos que se pueden elegir: con modo developer, todos.
pub fn targets(dev: bool) -> Vec<(u64, &'static str)> {
    // 0 es el color por defecto del juego; solo con modo developer
    if dev { std::iter::once((0, "Default")).chain((1..).zip(ALL)).collect() } else { TARGETS.to_vec() }
}

pub fn data_root() -> PathBuf {
    crate::prerenders::dir(0).ancestors().nth(2).map(Path::to_path_buf).unwrap_or_default()
}

/// Índice de cada celda en el array de 35 (21..=25 y 0 no se usan).
pub fn colors(h: &History) -> [u32; 35] {
    const START: [[usize; 6]; 6] = [[0, 1, 2, 3, 0, 0], [4, 5, 6, 7, 8, 9], [10, 11, 12, 13, 14, 15],
        [16, 17, 18, 19, 20, 21], [26, 27, 28, 29, 0, 0], [30, 31, 32, 33, 0, 34]];
    let mut out = [0; 35];
    for r in 0..ROWS.len() {
        for c in 0..COLS.len() {
            if let Some(rgb) = h.now[r][c].filter(|_| !crate::grid::is_extra(r, c)) { out[START[r][c]] = rgb; }
        }
    }
    out
}

const HEAD: &str = include_str!("head.pcode");

fn store_block(out: &mut String, colors: &[u64], arr: &str) {
    out.push_str("        getlocal 13\n");
    for c in colors { out.push_str(&format!("            pushuint {c}\n")); }
    out.push_str(&format!("            newarray 35\n            coerce QName(PackageNamespace(\"\",\"4\"),\"Array\")\n            initproperty QName(PackageNamespace(\"\",\"4\"),\"{arr}\")\n\n"));
}

fn list(entry: &Value) -> Option<Vec<u64>> {
    entry.get("colors")?.as_array()?.iter().map(Value::as_u64).collect()
}

pub fn build(ids: &Value, normal: &Map<String, Value>, team: &Map<String, Value>) -> Result<String, String> {
    let id = |k: &str| ids[k].as_str().ok_or_else(|| format!("Falta el identificador {k}"));
    let (cls, vec, arr) = (id("class")?, id("vector")?, id("array")?);
    let join = |c: &[u64]| c.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
    let mut datos: Vec<String> = normal.values()
        .filter_map(|e| Some(format!("{}={}", e.get("pushbyte")?.as_u64()?, join(&list(e)?)))).collect();
    datos.extend(team.iter().filter_map(|(slot, e)| Some(format!("{slot}={}", join(&list(e)?)))));
    // AzuColores aplica los colores; lo que sigue al returnvoid no se ejecuta,
    // queda como registro para que read_installed recupere lo instalado.
    let call = format!("constructsuper 0\n            getlex QName(PackageNamespace(\"\"),\"AzuColores\")\n            pushstring \"{}\"\n            callproperty QName(PackageNamespace(\"\"),\"aplicar\"), 1\n            pop\n            returnvoid\n", datos.join(";"));
    let mut out = HEAD.replace("{cls}", cls).replacen("constructsuper 0\n", &call, 1);
    out.push_str(&format!("            getlocal 5\n            getproperty QName(PackageNamespace(\"\",\"4\"),\"{vec}\")\n            setlocal 7\n"));
    let mut entries: Vec<(&String, u64, Vec<u64>)> =
        normal.iter().filter_map(|(n, e)| Some((n, e.get("pushbyte")?.as_u64()?, list(e)?))).collect();
    entries.sort_by_key(|e| e.1);
    for (name, pushbyte, colors) in entries {
        out.push_str(&format!("            ; ---- {name} (pushbyte {pushbyte}) ----\n            getlocal 7\n            pushbyte {pushbyte}\n            getproperty MultinameL([PackageNamespace(\"\",\"3\")])\n            coerce QName(PackageNamespace(\"\",\"4\"),\"{cls}\")\n            setlocal 13\n"));
        store_block(&mut out, &colors, arr);
    }
    // los team colors ya instalados se conservan
    for slot in ["Red", "Blue", "Yellow", "Purple"].iter().flat_map(|t| (1..=4).map(move |i| format!("Team{t}{i}"))) {
        let (Some(colors), Some(prop)) = (team.get(&slot).and_then(list), ids["team"][slot.as_str()].as_str()) else { continue };
        out.push_str(&format!("            ; ---- {slot} ({prop}) - acceso directo por nombre, no por indice ----\n            getlocal 5\n            getproperty QName(PackageNamespace(\"\",\"4\"),\"{prop}\")\n            coerce QName(PackageNamespace(\"\",\"4\"),\"{cls}\")\n            setlocal 13\n"));
        store_block(&mut out, &colors, arr);
    }
    out.push_str("InvalidClass:\n            returnvoid\n        end ; code\n    end ; body\nend ; method");
    Ok(out)
}

pub fn read_map(path: &Path) -> Result<Map<String, Value>, String> {
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Map::new()),
        Err(e) => Err(e.to_string()),
        Ok(text) => serde_json::from_str(&text).map_err(|e| format!("{} dañado: {e}", path.display())),
    }
}

pub fn write_json(path: &Path, value: &impl serde::Serialize) -> Result<(), String> {
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, path)).map_err(|e| e.to_string())
}

/// Instalados: (nombre, pushbyte).
pub fn installed(root: &Path) -> Vec<(String, u64)> {
    read_map(&root.join("installed_schemes.json")).unwrap_or_default().into_iter()
        .filter_map(|(n, e)| Some((n, e["pushbyte"].as_u64()?))).collect()
}

#[cfg(test)]
mod compare {
    #[test]
    #[ignore]
    fn same_as_python() {
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string("/tmp/in.json").unwrap()).unwrap();
        let out = super::build(&v[0], v[1].as_object().unwrap(), v[2].as_object().unwrap()).unwrap();
        assert_eq!(out, std::fs::read_to_string("/tmp/py.pcode").unwrap());
    }
}

#[cfg(test)]
mod dev_code {
    #[test]
    fn old_flags_no_longer_unlock() {
        assert!(!super::is_code("1"));
        assert!(!super::is_code(""));
        assert!(!super::is_code(super::DEV_HASH));
    }
}

#[cfg(test)]
mod default_slot {
    #[test]
    fn only_developers_get_pushbyte_zero() {
        assert_eq!(super::targets(true)[0], (0, "Default"));
        assert_eq!(super::targets(true)[1], (1, "Blue"));
        assert!(super::targets(false).iter().all(|t| t.0 != 0));
    }
}
