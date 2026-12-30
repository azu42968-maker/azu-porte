//! Autoguardado: pestañas, paletas y filas bloqueadas (el historial de deshacer no).
use crate::{grid::History, Custom, Tab};
use serde_json::{json, Value};

type Grid = [[Option<u32>; 6]; 6];

pub fn snapshot(tabs: &[Tab], current: usize, locked: [bool; 6]) -> Value {
    let tabs: Vec<Value> = tabs.iter().map(|t| json!({
        "name": t.name, "kind": t.kind,
        "palettes": t.palettes.iter().map(|h| h.now).collect::<Vec<Grid>>(),
        "custom": t.custom.as_ref().map(|c| json!({ "name": c.name, "seed": c.seed, "now": c.h.now })),
    })).collect();
    json!({ "tabs": tabs, "current": current, "locked": locked })
}

fn tab(v: &Value) -> Option<Tab> {
    let mut t = Tab::new();
    t.name = v["name"].as_str()?.to_string();
    t.kind = usize::try_from(v["kind"].as_u64()?).ok().filter(|k| *k < t.palettes.len())?;
    let palettes: Vec<Grid> = serde_json::from_value(v["palettes"].clone()).ok()?;
    if palettes.len() != t.palettes.len() { return None; }
    t.palettes = palettes.into_iter().map(History::with).collect();
    let c = &v["custom"];
    if !c.is_null() {
        t.custom = Some(Custom {
            name: c["name"].as_str()?.to_string(),
            seed: serde_json::from_value(c["seed"].clone()).ok()?,
            h: History::with(serde_json::from_value(c["now"].clone()).ok()?),
        });
    }
    Some(t)
}

/// None si el archivo no sirve: se arranca de cero.
pub fn parse(v: &Value) -> Option<(Vec<Tab>, usize, [bool; 6])> {
    let tabs = v["tabs"].as_array()?.iter().map(tab).collect::<Option<Vec<_>>>()?;
    let current = usize::try_from(v["current"].as_u64()?).ok().filter(|c| *c < tabs.len())?;
    Some((tabs, current, serde_json::from_value(v["locked"].clone()).ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn survives_a_restart() {
        let mut tabs = vec![Tab::new(), Tab::new()];
        tabs[1].name = "mía".into();
        tabs[1].history().set(0, 2, 0x112233);
        let saved = snapshot(&tabs, 1, [true, false, false, false, false, false]);
        let (mut back, current, locked) = parse(&serde_json::from_str(&saved.to_string()).unwrap()).unwrap();
        assert_eq!((current, locked[0], back[1].name.as_str()), (1, true, "mía"));
        assert_eq!(back[1].history().now[0][2], Some(0x112233));
        assert!(parse(&json!({ "tabs": [], "current": 0 })).is_none());
    }
}
