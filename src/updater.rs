//! Auto-update: baja la versión nueva, verifica la firma y reemplaza el ejecutable.
use minisign_verify::{PublicKey, Signature};
use std::io::Read;

/// Segunda línea de azu-update.pub. Vacía = updater apagado.
pub const PUBLIC_KEY: &str = "RWT5jjsepxz/siL9+utQakqxXbvRP8/nzBW+di5cQMVkw6Lcj428Y4fX";
/// Release que el workflow actualiza en cada compilación.
const BASE: &str = "https://github.com/azu42968-maker/azu-porte/releases/download/descargas";
const ASSET: &str = if cfg!(windows) { "azu-native.exe" } else { "azu-native" };
const MAX: u64 = 100 * 1024 * 1024;

fn version(text: &str) -> Option<(u32, u32, u32)> {
    let mut p = text.split('.').map(|n| n.parse().ok());
    let v = (p.next()??, p.next()??, p.next()??);
    p.next().is_none().then_some(v)
}

/// La versión firmada en el comentario, solo si es más nueva que la actual.
fn newer<'a>(sig: &'a Signature, current: &str) -> Option<&'a str> {
    let found = sig.trusted_comment().strip_prefix("azu-native ")?;
    (version(found)? > version(current)?).then_some(found)
}

/// Comprueba archivo y comentario contra la clave pública.
fn verify(key: &str, sig: &Signature, data: &[u8]) -> Result<(), String> {
    PublicKey::from_base64(key)
        .and_then(|k| k.verify(data, sig, false))
        .map_err(|e| format!("Firma inválida: {e}"))
}

fn download(name: &str) -> Result<Vec<u8>, String> {
    let res = ureq::get(&format!("{BASE}/{name}"))
        .set("User-Agent", "AzuModification-Updater")
        .timeout(std::time::Duration::from_secs(300))
        .call()
        .map_err(|e| e.to_string())?;
    let mut data = vec![];
    res.into_reader().take(MAX + 1).read_to_end(&mut data).map_err(|e| e.to_string())?;
    if data.len() as u64 > MAX { return Err("Actualización demasiado grande".into()); }
    Ok(data)
}

/// Devuelve la versión instalada, o None si ya está al día.
pub fn run() -> Result<Option<String>, String> {
    if PUBLIC_KEY.is_empty() || cfg!(debug_assertions) { return Ok(None); }
    let text = String::from_utf8(download(&format!("{ASSET}.minisig"))?).map_err(|e| e.to_string())?;
    let sig = Signature::decode(&text).map_err(|e| e.to_string())?;
    let Some(found) = newer(&sig, env!("CARGO_PKG_VERSION")) else { return Ok(None) };
    let data = download(ASSET)?;
    verify(PUBLIC_KEY, &sig, &data)?;

    let part = std::env::current_exe().map_err(|e| e.to_string())?.with_extension("update");
    let done = std::fs::write(&part, &data)
        .and_then(|_| {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o755))?;
            }
            self_replace::self_replace(&part)
        })
        .map_err(|e| format!("No pude actualizar: {e}"));
    let _ = std::fs::remove_file(&part);
    done.map(|_| Some(found.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    const KEY: &str = "RWRp2gJvbyo6Hy6mmPZnhhLja4iVzlX67oPaiv9h0LSXCAPVQxM4LlcE";
    const SIG: &str = "untrusted comment: signature from minisign secret key\nRURp2gJvbyo6HzQHJD6Nn4Q+4GFdIMV2segY7VPfRWr4q45oEGwVEKqV/ADmydKe7Fb/sADK0FxN1VSACmmMMRHxrTaIi62DDA0=\ntrusted comment: azu-native 9.0.0\ntTmyo7ONQwbVYizEi9ZXi6/Frhk+bv0cNb7rZdb7AlDAYFVvTpUgcy2EC74DDOc26G81gGoAg4BQPduv2P+/Dw==\n";

    #[test]
    fn signature_and_version() {
        let sig = Signature::decode(SIG).unwrap();
        assert!(verify(KEY, &sig, b"contenido de prueba").is_ok());
        assert!(verify(KEY, &sig, b"contenido cambiado").is_err());
        assert_eq!(newer(&sig, "0.1.0"), Some("9.0.0"));
        assert_eq!(newer(&sig, "9.0.0"), None);
        assert_eq!(newer(&sig, "10.0.0"), None);
        // cambiar la versión del comentario rompe la firma
        let fake = Signature::decode(&SIG.replace("9.0.0", "9.9.9")).unwrap();
        assert!(verify(KEY, &fake, b"contenido de prueba").is_err());
    }
}
