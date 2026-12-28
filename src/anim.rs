//! Animación: varios sprites abiertos a la vez, ordenados como los exporta FFDec.
use std::path::PathBuf;

pub struct Frame { pub img: image::RgbaImage, pub svg: Option<String> }

pub const FPS: [u32; 4] = [4, 8, 12, 24];

/// Orden natural: "2.svg" va antes que "10.svg".
fn key(name: &str) -> Vec<(String, u64, String)> {
    let mut out = vec![];
    let mut rest = name;
    while !rest.is_empty() {
        let split = rest.find(|c: char| c.is_ascii_digit()).unwrap_or(rest.len());
        let (text, tail) = rest.split_at(split);
        let end = tail.find(|c: char| !c.is_ascii_digit()).unwrap_or(tail.len());
        let (digits, next) = tail.split_at(end);
        out.push((text.to_lowercase(), digits.parse().unwrap_or(0), digits.to_string()));
        rest = next;
    }
    out
}

pub fn sort(paths: &mut [PathBuf]) {
    paths.sort_by_cached_key(|p| key(&p.to_string_lossy()));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn natural_order() {
        let mut p: Vec<PathBuf> = ["f10.svg", "F2.svg", "f1.svg"].map(PathBuf::from).to_vec();
        sort(&mut p);
        assert_eq!(p, ["f1.svg", "F2.svg", "f10.svg"].map(PathBuf::from));
    }
}
