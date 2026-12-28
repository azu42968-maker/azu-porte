const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn encode(colors: &[u32]) -> String {
    let data: String = colors.iter()
        .flat_map(|c| [18, 12, 6, 0].map(|s| ABC[((c >> s) & 63) as usize] as char))
        .collect();
    format!("AZ1:{data}")
}

/// 30 colores = 120 caracteres Base64 tras "AZ1:".
pub fn decode(code: &str) -> Option<[u32; 30]> {
    let data = code.trim().strip_prefix("AZ1:")?.as_bytes();
    if data.len() != 120 { return None; }
    let mut out = [0; 30];
    for (color, chunk) in out.iter_mut().zip(data.chunks(4)) {
        for ch in chunk {
            *color = (*color << 6) | ABC.iter().position(|a| a == ch)? as u32;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{grid::History, palettes::*};
    #[test]
    fn palettes_decode() {
        for (name, code) in SEEDS.iter().chain(ORG).chain(GAME) {
            assert!(decode(code).is_some(), "{name}");
        }
        let grid: Vec<u32> = History::default().now.into_iter().flatten().flatten().collect();
        assert_eq!(decode(SEEDS[0].1).unwrap().to_vec(), grid);
    }
    #[test]
    fn encode_roundtrip() {
        let code = SEEDS[1].1;
        assert_eq!(encode(&decode(code).unwrap()), code);
    }
}
