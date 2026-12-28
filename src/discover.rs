//! discovery.py sin decompilar: lee los identificadores directo del bytecode.
use crate::abc::{Abc, Res, Swf};
use serde_json::{json, Map, Value};

pub fn team_slots() -> impl Iterator<Item = String> {
    ["Red", "Blue", "Yellow", "Purple"].into_iter().flat_map(|t| (1..=4).map(move |i| format!("Team{t}{i}")))
}

/// En el código: `<Clase>.<campo> = "TeamRed1" in StringMap.reserved ? ...`
fn from_abc(abc: &Abc) -> Res<Option<Value>> {
    if !abc.strings.iter().any(|s| s == "TeamRed1") { return Ok(None); }
    for body in &abc.bodies {
        let ins = abc.disassemble(body)?;
        let pushes = |i: usize, s: &str| ins[i].0 == 0x2c && abc.strings.get(ins[i].1[0] as usize).is_some_and(|x| x == s);
        if !(0..ins.len()).any(|i| pushes(i, "TeamRed1")) { continue; }
        let (mut team, mut class) = (Map::new(), None);
        for slot in team_slots() {
            let at = (0..ins.len()).find(|&i| pushes(i, &slot)).ok_or(format!("No encontré {slot}"))?;
            let owner = ins[..at].iter().rev().find(|x| x.0 == 0x60 && abc.name(x.1[0]) != "StringMap").ok_or("Sin clase")?;
            let field = ins[at..].iter().find(|x| matches!(x.0, 0x61 | 0x68)).ok_or("Sin campo")?;
            class = Some(owner.1[0]);
            team.insert(slot, abc.name(field.1[0]).into());
        }
        let name = abc.name(class.ok_or("Sin clase")?);
        let class = abc.classes.iter().find(|c| abc.name(c.name) == name).ok_or("No encontré la clase de colores")?;
        // tipo de un campo: "Array", o el genérico "Vector.<T>" (multiname 0x1D)
        let vector = class.statics.iter().rfind(|t| {
            abc.multinames.get(t.type_name as usize).is_some_and(|m| m.kind == 0x1d && abc.name(m.name) == "Vector")
        });
        let array = class.fields.iter().rfind(|t| abc.name(t.type_name) == "Array");
        return Ok(Some(json!({ "class": name, "vector": abc.name(vector.ok_or("Falta el vector")?.name),
            "array": abc.name(array.ok_or("Falta el array")?.name), "team": team })));
    }
    Ok(None)
}

pub fn identifiers(air: &[u8]) -> Res<Value> {
    for (_, abc) in Swf::read(air)?.abcs()? {
        if let Some(ids) = from_abc(&abc)? { return Ok(ids); }
    }
    Err("No encontré los colores en BrawlhallaAir.swf (¿cambió el juego?)".into())
}
