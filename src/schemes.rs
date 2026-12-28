use crate::az1::decode;
use crate::grid::History;

/// Aplica una paleta AZ1 como un solo paso de deshacer.
pub fn apply_scheme(h: &mut History, code: &str) {
    let Some(colors) = decode(code) else { return };
    let mut next = colors.into_iter();
    h.edit(|r, c, rgb| if crate::grid::is_extra(r, c) { rgb } else { next.next().unwrap_or(rgb) });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palettes::GAME;
    #[test]
    fn applies_and_undoes() {
        let mut h = History::default();
        let start = h.now;
        apply_scheme(&mut h, GAME[0].1);
        assert_eq!(h.now[0][1], decode(GAME[0].1).map(|c| c[0]));
        h.undo();
        assert_eq!(h.now, start);
    }
}
