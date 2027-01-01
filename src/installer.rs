//! Instalación sin FFDec: lee el juego, parchea UI_MainMenu.swf y guarda la lista.
use crate::abc::{self, Res, Swf, CLASS};
use crate::discover::{self, team_slots};
use crate::grid::History;
use crate::pcode;
use serde_json::{json, Map, Value};
use sha1::{Digest, Sha1};
use std::path::{Path, PathBuf};

const SWF: &str = "UI_MainMenu.swf";
const AIR: &str = "BrawlhallaAir.swf";

pub enum Change { Add(Box<History>, u64), Remove(String), AddTeam(Box<History>, String), RemoveTeam(String), Update }

/// Carpetas que Epic anota en sus manifiestos, estén en el disco que estén.
fn epic_games(manifests: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(manifests).into_iter().flatten().flatten()
        .filter(|f| f.path().extension().is_some_and(|e| e == "item"))
        .filter_map(|f| serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(f.path()).ok()?).ok())
        .filter_map(|v| v["InstallLocation"].as_str().map(PathBuf::from))
        .collect()
}

pub fn find_game() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let mut libs: Vec<PathBuf> = if cfg!(windows) {
        [r"C:\Program Files (x86)\Steam", r"C:\Program Files\Steam"].map(PathBuf::from).to_vec()
    } else {
        [".local/share/Steam", ".steam/steam", ".var/app/com.valvesoftware.Steam/.local/share/Steam"].map(|p| home.join(p)).to_vec()
    };
    for root in libs.clone() {
        let vdf = std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
        libs.extend(vdf.lines().filter_map(|l| {
            let value = l.trim().strip_prefix("\"path\"")?.trim().trim_matches('"');
            Some(PathBuf::from(value.replace(r"\\", r"\")))
        }));
    }
    let mut games: Vec<PathBuf> = libs.iter().map(|l| l.join("steamapps/common/Brawlhalla")).collect();
    if cfg!(windows) {
        games.push(r"C:\Program Files\Epic Games\Brawlhalla".into());
        let data = std::env::var_os("ProgramData").map(PathBuf::from).unwrap_or_else(|| r"C:\ProgramData".into());
        games.extend(epic_games(&data.join(r"Epic\EpicGamesLauncher\Data\Manifests")));
    }
    games.into_iter().find(|g| g.join(SWF).is_file())
}

fn backup_path(swf: &Path) -> PathBuf { swf.with_extension("swf.bak") }

struct Installed { pushbyte: Option<u64>, team_prop: Option<String>, colors: Vec<u32> }

/// Colores que ya trae el mainmenu (vacío si es el original).
fn read_installed(bytes: &[u8]) -> Res<Vec<Installed>> {
    let mut out = vec![];
    for (_, abc) in Swf::read(bytes)?.abcs()? {
        let Some(body) = abc.constructor(CLASS) else { continue };
        let ins = abc.disassemble(&abc.bodies[body])?;
        let (mut pushbyte, mut team_prop, mut colors) = (None, None, vec![]);
        for (i, &(op, a)) in ins.iter().enumerate() {
            match op {
                0x24 => pushbyte = Some(u64::from(a[0])),
                // getlocal 5; getproperty X; coerce  => team color
                0x66 if i > 0 && ins[i - 1].0 == 0x62 && ins[i - 1].1[0] == 5 && ins.get(i + 1).is_some_and(|n| n.0 == 0x80) =>
                    team_prop = Some(abc.name(a[0]).to_string()),
                0x2e => colors.push(*abc.uints.get(a[0] as usize).ok_or("uint inválido")?),
                0x68 if colors.len() == 35 => out.push(Installed { pushbyte: pushbyte.take(), team_prop: team_prop.take(), colors: std::mem::take(&mut colors) }),
                _ => {}
            }
        }
    }
    Ok(out)
}

/// Pasa a la lista lo que hay en el SWF, para no borrar colores compartidos.
fn merge(found: Vec<Installed>, ids: &[Value], normal: &mut Map<String, Value>, team: &mut Map<String, Value>) -> Res<()> {
    let old_team: Vec<String> = team_slots().filter(|s| team.contains_key(s)).collect();
    let mut team_index = 0;
    for item in found {
        if let Some(prop) = item.team_prop {
            let slot = ids.iter().find_map(|i| team_slots().find(|s| i["team"][s.as_str()] == prop.as_str()))
                .or_else(|| old_team.get(team_index).cloned())
                .ok_or("No sé a qué equipo pertenece un team color; copia installed_team_schemes.json")?;
            team_index += 1;
            team.entry(slot).or_insert_with(|| json!({}))["colors"] = json!(item.colors);
        } else if let Some(pushbyte) = item.pushbyte {
            match normal.values_mut().find(|e| e["pushbyte"].as_u64() == Some(pushbyte)) {
                Some(entry) => entry["colors"] = json!(item.colors),
                None => {
                    let name = pcode::targets(pcode::dev_mode()).into_iter().find(|t| t.0 == pushbyte).map_or(format!("Slot {pushbyte}"), |t| t.1.to_string());
                    insert_free(normal, &name, json!({ "colors": item.colors, "pushbyte": pushbyte }));
                }
            }
        }
    }
    Ok(())
}

/// Guarda sin pisar otra entrada que ya use ese nombre.
fn insert_free(map: &mut Map<String, Value>, name: &str, value: Value) {
    let mut key = name.to_string();
    let mut n = 2;
    while map.contains_key(&key) {
        key = format!("{name} ({n})");
        n += 1;
    }
    map.insert(key, value);
}

/// Huella del último SWF que escribió la app.
const MARK: &str = "written.sha1";

fn written_by_us(root: &Path, data: &[u8]) -> bool {
    std::fs::read(root.join(MARK)).is_ok_and(|m| m == Sha1::digest(data).to_vec())
}

/// Escribe el SWF nuevo con copia previa. Si el actual es el original, refresca el .bak.
fn write_swf(swf: &Path, root: &Path, current: &[u8], patched: &[u8]) -> Res<()> {
    let io = |e: std::io::Error| format!("No pude escribir en la carpeta del juego: {e}");
    let atomic = |path: &Path, data: &[u8]| {
        let part = path.with_extension("part");
        std::fs::write(&part, data).and_then(|_| std::fs::rename(&part, path))
    };
    // un .pcode suelto puede no dejar colores detectables: la huella evita tomarlo por original
    if !backup_path(swf).exists() || (!written_by_us(root, current) && read_installed(current)?.is_empty()) {
        atomic(&backup_path(swf), current).map_err(io)?;
    }
    atomic(swf, patched).map_err(io)?;
    std::fs::create_dir_all(root).and_then(|_| std::fs::write(root.join(MARK), Sha1::digest(patched))).map_err(io)
}

pub fn apply(game: &Path, root: &Path, change: Change) -> Res<()> { apply_to(game, game, root, change) }

pub fn gamebanana_dir(root: &Path) -> PathBuf { root.join("GameBananaBuild") }

/// El mainmenu original: el del juego si está limpio; si no, la copia.
fn clean_source(game: &Path, root: &Path) -> Res<Vec<u8>> {
    let swf = game.join(SWF);
    let current = std::fs::read(&swf).map_err(|e| e.to_string())?;
    if !written_by_us(root, &current) && read_installed(&current)?.is_empty() { return Ok(current); }
    let backup = std::fs::read(backup_path(&swf)).map_err(|_| "El juego está modificado y no hay copia limpia; verifica los archivos en Steam")?;
    if !read_installed(&backup)?.is_empty() { return Err("La copia también tiene colores; verifica los archivos en Steam".into()); }
    Ok(backup)
}

/// Build aislado: se rehace desde un original limpio cada vez, sin tocar el juego.
pub fn apply_gamebanana(game: &Path, root: &Path, change: Change) -> Res<PathBuf> {
    let dir = gamebanana_dir(root);
    let out = dir.join(SWF);
    let clean = clean_source(game, root)?;
    std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&out, clean)).map_err(|e| e.to_string())?;
    // si falla, que no quede un SWF sin colores con pinta de build terminado
    apply_to(game, &dir, &dir, change).inspect_err(|_| { let _ = std::fs::remove_file(&out); })?;
    Ok(out)
}

fn apply_to(game: &Path, target: &Path, root: &Path, change: Change) -> Res<()> {
    let io = |e: std::io::Error| e.to_string();
    let swf = target.join(SWF);
    let current = std::fs::read(&swf).map_err(io)?;
    let ids = discover::identifiers(&std::fs::read(game.join(AIR)).map_err(io)?)?;
    let defaults: Value = serde_json::from_str(include_str!("identifiers.json")).map_err(|e| e.to_string())?;
    let saved = Value::Object(pcode::read_map(&root.join("identifiers.json"))?);

    let (normal_path, team_path) = (root.join("installed_schemes.json"), root.join("installed_team_schemes.json"));
    let mut normal = pcode::read_map(&normal_path)?;
    let mut team = pcode::read_map(&team_path)?;
    let found = read_installed(&current)?;
    merge(found, &[ids.clone(), saved, defaults], &mut normal, &mut team)?;

    match change {
        Change::Add(history, pushbyte) => {
            // los mismos destinos que muestra la lista (con modo developer, todos)
            let name = pcode::targets(pcode::dev_mode()).into_iter().find(|t| t.0 == pushbyte).ok_or("Destino no permitido")?.1;
            normal.retain(|_, e| e["pushbyte"].as_u64() != Some(pushbyte));
            insert_free(&mut normal, name, json!({ "colors": pcode::colors(&history).to_vec(), "pushbyte": pushbyte }));
        }
        Change::Remove(name) => { normal.shift_remove(&name).ok_or("No está instalado")?; }
        Change::AddTeam(history, slot) => {
            if !team_slots().any(|s| s == slot) { return Err("Equipo no válido".into()); }
            team.insert(slot, json!({ "colors": pcode::colors(&history).to_vec() }));
        }
        Change::RemoveTeam(slot) => { team.shift_remove(&slot).ok_or("No está instalado")?; }
        Change::Update => if normal.is_empty() && team.is_empty() { return Err("No hay colores que actualizar".into()) },
    }

    let patched = abc::patch(&current, &pcode::build(&ids, &normal, &team)?)?;
    std::fs::create_dir_all(root).map_err(io)?;
    write_swf(&swf, root, &current, &patched)?;
    pcode::write_json(&root.join("identifiers.json"), &ids)?;
    pcode::write_json(&normal_path, &normal)?;
    if !team.is_empty() || team_path.exists() { pcode::write_json(&team_path, &team)?; }
    Ok(())
}

/// false si el mainmenu sigue siendo el que escribió la app.
pub fn replaced(game: &Path, root: &Path) -> bool {
    std::fs::read(game.join(SWF)).is_ok_and(|d| !written_by_us(root, &d))
}

/// Devuelve el mensaje para el usuario.
pub fn restore(game: &Path, root: &Path) -> Res<&'static str> {
    let swf = game.join(SWF);
    let backup = std::fs::read(backup_path(&swf)).map_err(|_| "No hay copia de seguridad")?;
    let current = std::fs::read(&swf).map_err(|e| e.to_string())?;
    // si no lo escribimos nosotros y no trae colores, el juego ya lo reemplazó: la copia es vieja
    let replaced = current != backup && !written_by_us(root, &current) && read_installed(&current)?.is_empty();
    if !replaced { std::fs::write(&swf, &backup).map_err(|e| e.to_string())?; }
    for name in ["installed_schemes.json", "installed_team_schemes.json", MARK] {
        match std::fs::remove_file(root.join(name)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
            _ => {}
        }
    }
    Ok(if replaced { "El juego ya tenía un SWF sin colores; no se restauró la copia vieja" } else { "Restaurado" })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SWF mínimo válido sin código; `fps` sirve para distinguir versiones.
    fn blank(fps: u8) -> Vec<u8> {
        let mut v = b"FWS\x0a".to_vec();
        v.extend(15u32.to_le_bytes());
        v.extend([0, 0, fps, 1, 0, 0, 0]);
        v
    }

    #[test]
    fn backup_follows_game_updates() {
        let dir = std::env::temp_dir().join(format!("azu-bak-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let swf = dir.join(SWF);
        let bak = || std::fs::read(backup_path(&swf)).unwrap();
        std::fs::write(&swf, blank(1)).unwrap();
        write_swf(&swf, &dir, &blank(1), &blank(2)).unwrap();
        // lo que escribió la app no pasa a ser la copia, aunque no tenga colores
        write_swf(&swf, &dir, &blank(2), &blank(3)).unwrap();
        assert_eq!(bak(), blank(1));
        assert_eq!(restore(&dir, &dir).unwrap(), "Restaurado");
        assert_eq!(std::fs::read(&swf).unwrap(), blank(1));
        // el juego se actualiza: restaurar no lo devuelve a la versión vieja
        std::fs::write(&swf, blank(9)).unwrap();
        assert_ne!(restore(&dir, &dir).unwrap(), "Restaurado");
        assert_eq!(std::fs::read(&swf).unwrap(), blank(9));
        write_swf(&swf, &dir, &blank(9), &blank(10)).unwrap();
        assert_eq!(bak(), blank(9));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn gamebanana_uses_the_updated_game() {
        let dir = std::env::temp_dir().join(format!("azu-gb-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let swf = dir.join(SWF);
        std::fs::write(backup_path(&swf), blank(1)).unwrap();
        std::fs::write(&swf, blank(2)).unwrap();
        // juego actualizado y limpio: gana sobre la copia vieja
        assert_eq!(clean_source(&dir, &dir).unwrap(), blank(2));
        std::fs::write(dir.join(MARK), Sha1::digest(blank(2))).unwrap();
        assert_eq!(clean_source(&dir, &dir).unwrap(), blank(1));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn repeated_name_keeps_both() {
        let mut map = Map::new();
        insert_free(&mut map, "Soul Fire", json!(1));
        insert_free(&mut map, "Soul Fire", json!(2));
        assert_eq!(map.len(), 2);
        assert_eq!(map["Soul Fire (2)"], 2);
    }

    #[test]
    fn reads_epic_manifests() {
        let dir = std::env::temp_dir().join(format!("azu-epic-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.item"), r#"{"InstallLocation":"D:\\Juegos\\Brawlhalla"}"#).unwrap();
        std::fs::write(dir.join("roto.item"), "{").unwrap();
        assert_eq!(epic_games(&dir), vec![PathBuf::from(r"D:\Juegos\Brawlhalla")]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Necesita los SWF reales en la carpeta de AZU_GAME.
    #[test]
    #[ignore]
    fn real_game_files() {
        let source = PathBuf::from(std::env::var("AZU_GAME").expect("AZU_GAME"));
        let dir = std::env::temp_dir().join(format!("azu-real-{}", std::process::id()));
        let (game, mine, friend) = (dir.join("game"), dir.join("mine"), dir.join("friend"));
        std::fs::create_dir_all(&game).unwrap();
        for f in [SWF, AIR] { std::fs::copy(source.join(f), game.join(f)).unwrap(); }
        let original = std::fs::read(game.join(SWF)).unwrap();

        apply(&game, &mine, Change::Add(Box::default(), 32)).unwrap();
        apply(&game, &mine, Change::Add(Box::default(), 40)).unwrap();
        assert_eq!(read_installed(&std::fs::read(game.join(SWF)).unwrap()).unwrap().len(), 2);
        std::fs::copy(game.join(SWF), dir.join("two.swf")).unwrap();
        // otra persona sin nada instalado actualiza el mainmenu compartido
        apply(&game, &friend, Change::Update).unwrap();
        assert_eq!(pcode::installed(&friend).len(), 2);
        apply(&game, &friend, Change::Remove("Soul Fire".into())).unwrap();
        assert_eq!(read_installed(&std::fs::read(game.join(SWF)).unwrap()).unwrap().len(), 1);
        restore(&game, &friend).unwrap();
        assert!(pcode::installed(&friend).is_empty());
        assert_eq!(std::fs::read(game.join(SWF)).unwrap(), original);
    }
}
