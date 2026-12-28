//! Port de sync.py (PreRenders): baja solo lo nuevo y nunca pisa archivos del usuario.
use crate::pcode::{read_map, write_json};
use serde_json::{json, Map, Value};
use sha1::{Digest, Sha1};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

const REPO: &str = "azu42968-maker/azu-mod-maker";
const MAX: u64 = 50 * 1024 * 1024;

fn blob_sha(data: &[u8]) -> String {
    let mut h = Sha1::new();
    h.update(format!("blob {}\0", data.len()));
    h.update(data);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Solo rutas relativas dentro de PreRenders/ o SpriteTypes/.
fn dest(root: &Path, repo_path: &str) -> Option<PathBuf> {
    let p = Path::new(repo_path);
    let safe = (p.starts_with("PreRenders") || p.starts_with("SpriteTypes")) && p.components().count() > 1
        && p.components().all(|c| matches!(c, Component::Normal(_)));
    safe.then(|| root.join(p))
}

fn get(url: &str, etag: Option<&str>) -> Result<ureq::Response, String> {
    let mut req = ureq::get(url).set("User-Agent", "AzuModification-Sync/2.0").timeout(std::time::Duration::from_secs(30));
    if url.ends_with("/commits/main") { req = req.set("Accept", "application/vnd.github.sha"); }
    if let Some(tag) = etag { req = req.set("If-None-Match", tag); }
    req.call().map_err(|e| format!("GitHub: {e}"))
}

fn download(url: &str) -> Result<Vec<u8>, String> {
    let mut data = vec![];
    get(url, None)?.into_reader().take(MAX + 1).read_to_end(&mut data).map_err(|e| e.to_string())?;
    if data.len() as u64 > MAX { return Err("Archivo demasiado grande".into()); }
    Ok(data)
}

fn url_path(path: &str) -> String {
    path.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_./".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Un archivo que ya instalamos y falta: el usuario lo borró, aunque cambie en el repo.
fn user_deleted(files: &mut Map<String, Value>, path: &str, sha: &str, file: &Path) -> bool {
    let deleted = files.contains_key(path) && !file.exists();
    if deleted { files.insert(path.to_string(), json!(sha)); }
    deleted
}

/// Devuelve cuántos archivos bajó.
pub fn run(root: &Path) -> Result<usize, String> {
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let state = root.join("content_manifest_rs.json");
    let mut manifest = read_map(&state).unwrap_or_default();
    // la primera vez se hereda lo que instaló la app en Python
    let mut files: Map<String, Value> = manifest.get("files").or(read_map(&root.join("content_manifest.json")).unwrap_or_default().get("files"))
        .and_then(Value::as_object).cloned().unwrap_or_default();
    files.retain(|p, _| dest(root, p).is_some());
    let have_all = manifest.contains_key("commit") && manifest.contains_key("sprite_types");

    let api = format!("https://api.github.com/repos/{REPO}");
    let res = get(&format!("{api}/commits/main"), manifest.get("etag").and_then(Value::as_str).filter(|_| have_all))?;
    if res.status() == 304 { return Ok(0); }
    let etag = res.header("ETag").map(str::to_string);
    let commit = res.into_string().map_err(|e| e.to_string())?.trim().to_string();
    if commit.len() != 40 || !commit.bytes().all(|b| b.is_ascii_hexdigit()) { return Err("Respuesta inesperada de GitHub".into()); }

    let tree: Value = get(&format!("{api}/git/trees/{commit}?recursive=1"), None)?.into_json().map_err(|e| e.to_string())?;
    if tree["truncated"] == true { return Err("El repo es demasiado grande para listarlo".into()); }
    let remote: Vec<(String, String)> = tree["tree"].as_array().ok_or("Lista vacía")?.iter()
        .filter(|e| e["type"] == "blob")
        .filter_map(|e| Some((e["path"].as_str()?.to_string(), e["sha"].as_str()?.to_string())))
        .filter(|(p, _)| dest(root, p).is_some()).collect();

    let mut wanted = vec![];
    for (path, sha) in &remote {
        let Some(file) = dest(root, path) else { continue };
        // ya se bajó esta versión: si no está, el usuario la borró
        if files.get(path).and_then(Value::as_str) == Some(sha) { continue; }
        if user_deleted(&mut files, path, sha, &file) { continue; }
        if !files.contains_key(path) && file.exists() {
            if std::fs::read(&file).is_ok_and(|d| blob_sha(&d) == *sha) { files.insert(path.clone(), json!(sha)); }
            continue; // distinto y no es nuestro: es del usuario
        }
        wanted.push((path, sha, file));
    }

    let queue = Mutex::new(wanted.into_iter());
    let results = Mutex::new(vec![]);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let Some((path, sha, file)) = queue.lock().ok().and_then(|mut q| q.next()) else { break };
                let done = download(&format!("https://raw.githubusercontent.com/{REPO}/{commit}/{}", url_path(path)))
                    .and_then(|data| {
                        if blob_sha(&data) != *sha { return Err("SHA distinto".into()); }
                        let part = file.with_extension("part");
                        std::fs::create_dir_all(file.parent().unwrap_or(root))
                            .and_then(|_| std::fs::write(&part, data))
                            .and_then(|_| std::fs::rename(&part, &file)).map_err(|e| e.to_string())
                    });
                if let Ok(mut r) = results.lock() { r.push(done.map(|_| (path.clone(), sha.clone()))); }
            });
        }
    });
    let mut count = 0;
    let mut failed = 0;
    for r in results.into_inner().map_err(|e| e.to_string())? {
        match r {
            Ok((path, sha)) => { files.insert(path, json!(sha)); count += 1; }
            Err(_) => failed += 1,
        }
    }
    // borra solo lo que instalamos nosotros y ya no está en el repo
    let gone: Vec<String> = files.keys().filter(|p| !remote.iter().any(|r| &r.0 == *p)).cloned().collect();
    for p in gone {
        if let Some(d) = dest(root, &p) { let _ = std::fs::remove_file(d); }
        files.remove(&p);
    }
    manifest = Map::new();
    manifest.insert("files".into(), files.into());
    if failed == 0 {
        manifest.insert("commit".into(), commit.into());
        manifest.insert("sprite_types".into(), true.into());
        if let Some(tag) = etag { manifest.insert("etag".into(), tag.into()); }
    }
    write_json(&state, &manifest)?;
    if failed > 0 { Err(format!("Fallaron {failed} descargas")) } else { Ok(count) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safe_paths() {
        let r = Path::new("/r");
        assert!(dest(r, "PreRenders/color/a.svg").is_some());
        assert!(dest(r, "PreRenders/../x").is_none() && dest(r, "src/a.py").is_none() && dest(r, "/etc/passwd").is_none());
        assert_eq!(url_path("a (1).png"), "a%20%281%29.png");
    }
    #[test]
    fn deleted_stays_deleted_after_repo_update() {
        let mut files = Map::new();
        let gone = Path::new("/no/existe.png");
        assert!(!user_deleted(&mut files, "PreRenders/color/a.png", "v1", gone));
        files.insert("PreRenders/color/a.png".into(), json!("v1"));
        assert!(user_deleted(&mut files, "PreRenders/color/a.png", "v2", gone));
        assert_eq!(files["PreRenders/color/a.png"], "v2");
    }
    #[test]
    #[ignore]
    fn real_download() {
        let root = std::env::temp_dir().join(format!("azu-sync-{}", std::process::id()));
        let first = run(&root).unwrap();
        println!("bajados {first}");
        assert_eq!(run(&root).unwrap(), 0);
        std::fs::remove_dir_all(root).unwrap();
    }
}
