
pub const COLS: [(&str, &str); 6] = [("VL", "Very Light"), ("Lt", "Light"), ("", "Base"), ("Dk", "Dark"), ("VD", "Very Dark"), ("Acc", "Accent")];
pub const ROWS: [&str; 6] = ["Hair", "Body1", "Body2", "Special", "Cloth", "Weapon"];
// None = celda que no existe en el tipo "color". Valores base: Bifrost.
const SEED: [[Option<u32>; 6]; 6] = [
    [None, Some(0xFFFAC1), Some(0xE3FF8B), Some(0xA8FFC3), None, None],
    [Some(0xFBFF9C), Some(0xCFFFAB), Some(0x94FFF6), Some(0x94BFFF), Some(0x8F7BF7), Some(0xD9BEFF)],
    [Some(0x6FFFCF), Some(0x51E6FF), Some(0x5193FF), Some(0x6E51FF), Some(0x7D00DD), Some(0xBF52FF)],
    [Some(0xF8FFCC), Some(0xFFEB99), Some(0xFF9189), Some(0xFF619B), Some(0xD62CEC), Some(0xE087FF)],
    [Some(0xFCFFB9), Some(0xFFE5B9), Some(0xFFBCAD), Some(0xE096DF), None, None],
    [Some(0xCDFFF2), Some(0xFFF376), Some(0xFFC676), Some(0xFF83E4), None, Some(0xEDB3FF)],
];

/// Celdas que solo existen en Dash, GC y Last Jump.
pub fn is_extra(r: usize, c: usize) -> bool { SEED[r][c].is_none() }

type Palette = [[Option<u32>; 6]; 6];

#[derive(Clone, PartialEq)]
pub struct History { past: Vec<Palette>, pub now: Palette, future: Vec<Palette> }

impl Default for History {
    fn default() -> Self { Self { past: vec![], now: SEED, future: vec![] } }
}

impl History {
    /// Historial nuevo que arranca en una paleta AZ1.
    pub fn from_code(code: &str) -> Self {
        let mut h = Self::default();
        crate::schemes::apply_scheme(&mut h, code);
        h.past.clear();
        h
    }
    /// Activa las 6 celdas extra con el color base de su fila.
    pub fn extend(&mut self) {
        for r in 0..6 { for c in 0..6 { if is_extra(r, c) { self.now[r][c] = self.now[r][2]; } } }
    }
    /// Paleta sin historial previo.
    pub fn with(now: Palette) -> Self { Self { past: vec![], now, future: vec![] } }
    /// Intercambia dos celdas en todo el historial: reordena sin crear un paso.
    pub fn reorder(&mut self, a: (usize, usize), b: (usize, usize)) {
        for p in self.past.iter_mut().chain(self.future.iter_mut()).chain([&mut self.now]) {
            let (x, y) = (p[a.0][a.1], p[b.0][b.1]);
            p[a.0][a.1] = y;
            p[b.0][b.1] = x;
        }
    }
    pub fn past(&self) -> &[Palette] { &self.past }
    /// La paleta de antes del último cambio, sin tocar nada.
    pub fn previous(&self) -> Option<History> { self.past.last().map(|p| Self::with(*p)) }
    /// Vuelve al paso `i` del historial (deshace hasta llegar).
    pub fn jump(&mut self, i: usize) {
        while self.past.len() > i { self.undo(); }
    }
    pub fn remove(&mut self, i: usize) {
        if i < self.past.len() { self.past.remove(i); }
    }
    /// Deja las filas bloqueadas como estaban en `before`, sin crear pasos vacíos.
    pub fn keep_locked(&mut self, before: Palette, locked: [bool; 6]) {
        if self.now == before { return; }
        for r in 0..6 { if locked[r] { self.now[r] = before[r]; } }
        if self.now == before { self.undo(); self.future.pop(); }
    }
    /// Funde los pasos posteriores a `len` en uno: deshacer vuelve a como estaba antes del arrastre.
    pub fn squash(&mut self, len: usize) { self.past.truncate(len); }
    pub fn can_undo(&self) -> bool { !self.past.is_empty() }
    pub fn can_redo(&self) -> bool { !self.future.is_empty() }
    pub fn set(&mut self, r: usize, c: usize, rgb: u32) {
        if self.now[r][c].is_none() || self.now[r][c] == Some(rgb) { return; }
        self.past.push(self.now);
        self.future.clear();
        self.now[r][c] = Some(rgb);
    }
    /// Cambia todas las celdas como un solo paso de deshacer.
    pub fn edit(&mut self, mut f: impl FnMut(usize, usize, u32) -> u32) {
        let mut next = self.now;
        for (r, row) in next.iter_mut().enumerate() {
            for (c, cell) in row.iter_mut().enumerate() {
                if let Some(rgb) = cell { *rgb = f(r, c, *rgb); }
            }
        }
        if next != self.now {
            self.past.push(std::mem::replace(&mut self.now, next));
            self.future.clear();
        }
    }
    pub fn undo(&mut self) {
        if let Some(p) = self.past.pop() { self.future.push(std::mem::replace(&mut self.now, p)); }
    }
    pub fn redo(&mut self) {
        if let Some(p) = self.future.pop() { self.past.push(std::mem::replace(&mut self.now, p)); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drag_is_one_step() {
        let mut h = History::default();
        let start = h.now;
        for rgb in 1..20 { h.set(0, 2, rgb); h.squash(1); }
        assert_eq!(h.past().len(), 1);
        h.undo();
        assert!(h.now == start);
    }

    #[test]
    fn undo_redo() {
        let mut h = History::default();
        h.set(0, 2, 0x112233);
        h.undo();
        assert_eq!(h.now, SEED);
        h.redo();
        assert_eq!(h.now[0][2], Some(0x112233));
    }
    #[test]
    fn locked_rows_and_jump() {
        let mut h = History::default();
        let start = h.now;
        h.edit(|r, _, rgb| if r == 0 { 1 } else { rgb });
        h.keep_locked(start, [true, false, false, false, false, false]);
        assert!(h.now == start && !h.can_undo() && !h.can_redo());
        h.edit(|_, _, _| 2);
        h.jump(0);
        assert!(h.now == start);
    }
}

#[cfg(test)]
mod extended {
    #[test]
    fn extra_cells_stay_out_of_codes_and_install() {
        let base = super::History::default();
        let mut full = base.clone();
        full.extend();
        assert_eq!(full.now.into_iter().flatten().flatten().count(), 36);
        assert_eq!(crate::sprite::flat(&full), crate::sprite::flat(&base));
        assert_eq!(crate::pcode::colors(&full), crate::pcode::colors(&base));
    }
}
