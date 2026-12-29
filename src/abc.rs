//! Lo mínimo de SWF/ABC para cambiar un constructor sin FFDec.
use std::collections::HashMap;
use std::io::{Read, Write};

pub type Res<T> = Result<T, String>;
pub const CLASS: &str = "a_BattlePassSplashArtButton";

struct Cur<'a> { d: &'a [u8], p: usize }
impl<'a> Cur<'a> {
    fn take(&mut self, n: usize) -> Res<&'a [u8]> {
        let s = self.d.get(self.p..self.p.saturating_add(n)).ok_or("SWF truncado o dañado")?;
        self.p += n;
        Ok(s)
    }
    fn u8(&mut self) -> Res<u8> { Ok(self.take(1)?[0]) }
    fn u30(&mut self) -> Res<u32> {
        let mut v = 0u64;
        for i in 0..5 {
            let b = self.u8()?;
            v |= u64::from(b & 127) << (7 * i);
            if b < 128 { break; }
        }
        Ok(v as u32)
    }
    fn skip(&mut self, n: u32) -> Res<()> { for _ in 0..n { self.u30()?; } Ok(()) }
}

fn put(out: &mut Vec<u8>, mut v: u32) {
    while v > 127 { out.push(v as u8 | 128); v >>= 7; }
    out.push(v as u8);
}

// ---------- contenedor SWF ----------

pub struct Swf { version: u8, compressed: bool, body: Vec<u8> }
struct Tag { code: u16, start: usize, data: usize, end: usize }

impl Swf {
    pub fn read(bytes: &[u8]) -> Res<Self> {
        if bytes.len() < 9 { return Err("No es un SWF".into()); }
        let compressed = match &bytes[..3] { b"CWS" => true, b"FWS" => false, _ => return Err("SWF no soportado".into()) };
        let mut body = Vec::new();
        if compressed {
            flate2::read::ZlibDecoder::new(&bytes[8..]).read_to_end(&mut body).map_err(|e| e.to_string())?;
        } else {
            body = bytes[8..].to_vec();
        }
        Ok(Self { version: bytes[3], compressed, body })
    }

    pub fn write(&self) -> Res<Vec<u8>> {
        let mut out = if self.compressed { b"CWS".to_vec() } else { b"FWS".to_vec() };
        out.push(self.version);
        out.extend((self.body.len() as u32 + 8).to_le_bytes());
        if !self.compressed { out.extend(&self.body); return Ok(out); }
        let mut z = flate2::write::ZlibEncoder::new(out, flate2::Compression::best());
        z.write_all(&self.body).and_then(|_| z.finish()).map_err(|e| e.to_string())
    }

    /// (código, rango de datos) de cada tag, sobre `body`.
    pub fn tag_ranges(&self) -> Res<Vec<(u16, std::ops::Range<usize>)>> {
        Ok(self.tags()?.iter().map(|t| (t.code, t.data..t.end)).collect())
    }
    pub fn body(&self) -> &[u8] { &self.body }
    pub fn body_mut(&mut self) -> &mut [u8] { &mut self.body }

    fn tags(&self) -> Res<Vec<Tag>> {
        let bits = (*self.body.first().ok_or("SWF vacío")? >> 3) as usize;
        let mut c = Cur { d: &self.body, p: (5 + bits * 4).div_ceil(8) + 4 };
        let mut tags = vec![];
        while c.p < self.body.len() {
            let start = c.p;
            let head = u16::from_le_bytes([c.u8()?, c.u8()?]);
            let mut len = (head & 63) as usize;
            if len == 63 { len = u32::from_le_bytes([c.u8()?, c.u8()?, c.u8()?, c.u8()?]) as usize; }
            let data = c.p;
            c.take(len)?;
            tags.push(Tag { code: head >> 6, start, data, end: c.p });
            if head >> 6 == 0 { break; }
        }
        Ok(tags)
    }

    /// Todos los bloques ABC: (posición del tag, ABC parseado).
    pub fn abcs(&self) -> Res<Vec<(usize, Abc)>> {
        let mut out = vec![];
        // tag 82 = DoABC (flags + nombre + ABC); tag 72 = ABC a secas
        for (i, t) in self.tags()?.iter().enumerate().filter(|(_, t)| matches!(t.code, 72 | 82)) {
            let data = &self.body[t.data..t.end];
            out.push((i, Abc::parse(&data[abc_header(t.code, data)?..])?));
        }
        Ok(out)
    }

    /// Inserta (o reemplaza) el DoABC de AzuColores antes del tag `before`.
    pub fn add_script(&mut self, mut before: usize, lib: &[u8]) -> Res<()> {
        const NAME: &[u8] = b"AzuColores";
        let ours = |s: &Swf, t: &Tag| t.code == 82 && s.body[t.data..t.end].get(4..).is_some_and(|d| d.starts_with(NAME));
        let lib = Swf::read(lib)?;
        let tag = lib.tags()?.into_iter().find(|t| t.code == 82).ok_or("azucolores.swf sin código")?;
        let mut data = lib.body[tag.data..tag.data + 4].to_vec(); // flags
        data.extend(NAME);
        data.push(0);
        data.extend(&lib.body[tag.data + abc_header(82, &lib.body[tag.data..tag.end])?..tag.end]);
        let mut new = ((82u16 << 6) | 63).to_le_bytes().to_vec();
        new.extend((data.len() as u32).to_le_bytes());
        new.extend(data);
        let tags = self.tags()?;
        if let Some(i) = tags.iter().position(|t| ours(self, t)) {
            self.body.drain(tags[i].start..tags[i].end);
            if i < before { before -= 1; }
        }
        let at = self.tags()?[before].start;
        self.body.splice(at..at, new);
        Ok(())
    }

    pub fn replace_abc(&mut self, index: usize, abc: &[u8]) -> Res<()> {
        let tags = self.tags()?;
        let t = &tags[index];
        let data = &self.body[t.data..t.end];
        let header = abc_header(t.code, data)?;
        let mut tag = ((t.code << 6) | 63).to_le_bytes().to_vec();
        tag.extend(((header + abc.len()) as u32).to_le_bytes());
        tag.extend(&data[..header]);
        tag.extend(abc);
        let range = t.start..t.end;
        self.body.splice(range, tag);
        Ok(())
    }
}

fn abc_header(code: u16, data: &[u8]) -> Res<usize> {
    if code == 72 { return Ok(0); }
    let nul = data.get(4..).and_then(|d| d.iter().position(|b| *b == 0)).ok_or("DoABC dañado")?;
    Ok(4 + nul + 1)
}

// ---------- ABC ----------

#[derive(Clone, Default)]
pub struct Multiname { pub kind: u8, pub ns: u32, pub name: u32, pub params: Vec<u32> }
#[allow(dead_code)]
pub struct Trait { pub name: u32, pub kind: u8, pub type_name: u32 }
pub struct Class { pub name: u32, pub iinit: u32, pub fields: Vec<Trait>, pub statics: Vec<Trait> }
pub struct Body { pub method: u32, start: usize, end: usize, pub code: std::ops::Range<usize> }

pub struct Abc {
    pub data: Vec<u8>,
    // inicio y fin de cada pool: int, uint, double, string, namespace, ns set, multiname
    pools: [(usize, usize, u32); 7],
    added: [Vec<u8>; 7],
    pub uints: Vec<u32>,
    pub strings: Vec<String>,
    pub namespaces: Vec<(u8, u32)>,
    sets: Vec<Vec<u32>>,
    pub multinames: Vec<Multiname>,
    pub classes: Vec<Class>,
    pub bodies: Vec<Body>,
}

fn traits(c: &mut Cur) -> Res<Vec<Trait>> {
    let mut out = vec![];
    for _ in 0..c.u30()? {
        let name = c.u30()?;
        let kind = c.u8()?;
        let mut type_name = 0;
        c.u30()?;
        if matches!(kind & 15, 0 | 6) {
            type_name = c.u30()?;
            if c.u30()? != 0 { c.u8()?; }
        } else {
            c.u30()?;
        }
        if kind & 0x40 != 0 { let n = c.u30()?; c.skip(n)?; }
        out.push(Trait { name, kind: kind & 15, type_name });
    }
    Ok(out)
}

impl Abc {
    fn parse(data: &[u8]) -> Res<Self> {
        let mut c = Cur { d: data, p: 4 };
        let mut pools = [(0, 0, 0u32); 7];
        let (mut uints, mut strings) = (vec![0], vec![String::new()]);
        let (mut namespaces, mut sets, mut multinames) = (vec![(0, 0)], vec![vec![]], vec![Multiname::default()]);
        for (pool, slot) in pools.iter_mut().enumerate() {
            let start = c.p;
            let count = c.u30()?.max(1);
            let entries = c.p;
            for _ in 1..count {
                match pool {
                    0 => { c.u30()?; }
                    1 => uints.push(c.u30()?),
                    2 => { c.take(8)?; }
                    3 => { let n = c.u30()? as usize; strings.push(String::from_utf8_lossy(c.take(n)?).into_owned()); }
                    4 => namespaces.push((c.u8()?, c.u30()?)),
                    5 => { let n = c.u30()?; sets.push((0..n).map(|_| c.u30()).collect::<Res<Vec<_>>>()?); }
                    _ => {
                        let mut m = Multiname { kind: c.u8()?, ..Default::default() };
                        match m.kind {
                            7 | 13 => { m.ns = c.u30()?; m.name = c.u30()?; }
                            9 | 14 => { m.name = c.u30()?; m.ns = c.u30()?; }
                            15 | 16 => m.name = c.u30()?,
                            0x1b | 0x1c => m.ns = c.u30()?,
                            0x1d => { m.name = c.u30()?; let n = c.u30()?; m.params = (0..n).map(|_| c.u30()).collect::<Res<_>>()?; }
                            _ => {}
                        }
                        multinames.push(m);
                    }
                }
            }
            *slot = (start.max(entries), c.p, count);
            slot.0 = start;
        }
        for _ in 0..c.u30()? {
            let params = c.u30()?;
            c.skip(params + 2)?;
            let flags = c.u8()?;
            if flags & 8 != 0 { for _ in 0..c.u30()? { c.u30()?; c.u8()?; } }
            if flags & 0x80 != 0 { c.skip(params)?; }
        }
        for _ in 0..c.u30()? { c.u30()?; let n = c.u30()?; c.skip(n * 2)?; }
        let count = c.u30()?;
        let mut classes = vec![];
        for _ in 0..count {
            let name = c.u30()?;
            c.u30()?;
            if c.u8()? & 8 != 0 { c.u30()?; }
            let n = c.u30()?;
            c.skip(n)?;
            let iinit = c.u30()?;
            classes.push(Class { name, iinit, fields: traits(&mut c)?, statics: vec![] });
        }
        for class in &mut classes { c.u30()?; class.statics = traits(&mut c)?; }
        for _ in 0..c.u30()? { c.u30()?; traits(&mut c)?; }
        let mut bodies = vec![];
        for _ in 0..c.u30()? {
            let start = c.p;
            let method = c.u30()?;
            c.skip(4)?;
            let len = c.u30()? as usize;
            let code = c.p..c.p + len;
            c.take(len)?;
            for _ in 0..c.u30()? { c.skip(5)?; }
            traits(&mut c)?;
            bodies.push(Body { method, start, end: c.p, code });
        }
        Ok(Self { data: data.to_vec(), pools, added: Default::default(), uints, strings, namespaces, sets, multinames, classes, bodies })
    }

    /// Nombre local de un multiname.
    pub fn name(&self, mn: u32) -> &str {
        self.multinames.get(mn as usize).and_then(|m| self.strings.get(m.name as usize)).map_or("", String::as_str)
    }

    pub fn string(&mut self, s: &str) -> u32 {
        if let Some(i) = self.strings.iter().skip(1).position(|x| x == s) { return i as u32 + 1; }
        put(&mut self.added[3], s.len() as u32);
        self.added[3].extend(s.as_bytes());
        self.strings.push(s.into());
        self.strings.len() as u32 - 1
    }
    fn uint(&mut self, v: u32) -> u32 {
        if let Some(i) = self.uints.iter().skip(1).position(|x| *x == v) { return i as u32 + 1; }
        put(&mut self.added[1], v);
        self.uints.push(v);
        self.uints.len() as u32 - 1
    }
    /// PackageNamespace con ese URI (todos los del mismo URI son equivalentes).
    fn namespace(&mut self, uri: &str) -> u32 {
        let name = self.string(uri);
        if let Some(i) = self.namespaces.iter().skip(1).position(|n| *n == (0x16, name)) { return i as u32 + 1; }
        self.added[4].push(0x16);
        put(&mut self.added[4], name);
        self.namespaces.push((0x16, name));
        self.namespaces.len() as u32 - 1
    }
    fn qname(&mut self, ns: &str, name: &str) -> u32 {
        let (ns, name) = (self.namespace(ns), self.string(name));
        if let Some(i) = self.multinames.iter().position(|m| m.kind == 7 && m.ns == ns && m.name == name) { return i as u32; }
        self.added[6].push(7);
        put(&mut self.added[6], ns);
        put(&mut self.added[6], name);
        self.multinames.push(Multiname { kind: 7, ns, name, params: vec![] });
        self.multinames.len() as u32 - 1
    }
    fn runtime_name(&mut self) -> u32 {
        let public = self.namespace("");
        let set = self.sets.iter().skip(1).position(|s| s[..] == [public]).map(|i| i as u32 + 1).unwrap_or_else(|| {
            put(&mut self.added[5], 1);
            put(&mut self.added[5], public);
            self.sets.push(vec![public]);
            self.sets.len() as u32 - 1
        });
        if let Some(i) = self.multinames.iter().position(|m| m.kind == 0x1b && m.ns == set) { return i as u32; }
        self.added[6].push(0x1b);
        put(&mut self.added[6], set);
        self.multinames.push(Multiname { kind: 0x1b, ns: set, ..Default::default() });
        self.multinames.len() as u32 - 1
    }

    fn operand_name(&mut self, text: &str) -> Res<u32> {
        if text.starts_with("MultinameL(") { return Ok(self.runtime_name()); }
        let quoted: Vec<&str> = text.split('"').skip(1).step_by(2).collect();
        // QName(PackageNamespace("ns"[,"n"]),"nombre")
        match quoted[..] {
            [ns, .., name] if text.starts_with("QName(PackageNamespace(") => Ok(self.qname(ns, name)),
            _ => Err(format!("Nombre no soportado: {text}")),
        }
    }

    /// Ensambla el subconjunto de pcode que genera la app.
    pub fn assemble(&mut self, pcode: &str) -> Res<([u32; 4], Vec<u8>)> {
        let mut header = [0; 4];
        let (mut code, mut labels, mut jumps) = (vec![], HashMap::new(), vec![]);
        let mut in_code = false;
        for line in pcode.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';')) {
            let (op, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            let rest = rest.trim();
            if !in_code {
                if let Some(i) = ["maxstack", "localcount", "initscopedepth", "maxscopedepth"].iter().position(|k| *k == op) {
                    header[i] = rest.parse().map_err(|_| format!("Cabecera inválida: {line}"))?;
                }
                in_code = op == "code";
                continue;
            }
            if op == "end" { break; }
            if let Some(label) = line.strip_suffix(':') { labels.insert(label.to_string(), code.len()); continue; }
            let number = |s: &str| s.parse::<i64>().map_err(|_| format!("Número inválido: {line}"));
            match op {
                "getlocal0" => code.push(0xd0),
                "pushscope" => code.push(0x30),
                "coerce_s" => code.push(0x85),
                "returnvoid" => code.push(0x47),
                "pop" => code.push(0x29),
                "pushbyte" => code.extend([0x24, number(rest)? as u8]),
                "constructsuper" | "setlocal" | "getlocal" | "newarray" => {
                    code.push(match op { "constructsuper" => 0x49, "setlocal" => 0x63, "getlocal" => 0x62, _ => 0x56 });
                    put(&mut code, number(rest)? as u32);
                }
                "pushstring" => { let i = self.string(rest.trim_matches('"')); code.push(0x2c); put(&mut code, i); }
                "pushuint" => { let i = self.uint(number(rest)? as u32); code.push(0x2e); put(&mut code, i); }
                "getlex" | "getproperty" | "coerce" | "initproperty" => {
                    let i = self.operand_name(rest)?;
                    code.push(match op { "getlex" => 0x60, "getproperty" => 0x66, "coerce" => 0x80, _ => 0x68 });
                    put(&mut code, i);
                }
                "callproperty" => {
                    let (name, argc) = rest.rsplit_once(", ").ok_or("callproperty sin argumentos")?;
                    let i = self.operand_name(name)?;
                    code.push(0x46);
                    put(&mut code, i);
                    put(&mut code, number(argc)? as u32);
                }
                "iffalse" => { code.push(0x12); jumps.push((code.len(), rest.to_string())); code.extend([0; 3]); }
                _ => return Err(format!("Instrucción no soportada: {op}")),
            }
        }
        if code.is_empty() || header.contains(&0) { return Err("Pcode incompleto".into()); }
        for (at, label) in jumps {
            let target = *labels.get(&label).ok_or(format!("Falta la etiqueta {label}"))?;
            let offset = (target as i32 - (at as i32 + 3)).to_le_bytes();
            code[at..at + 3].copy_from_slice(&offset[..3]);
        }
        Ok((header, code))
    }

    /// Cuerpo del constructor de una clase.
    pub fn constructor(&self, class: &str) -> Option<usize> {
        let init = self.classes.iter().find(|c| self.name(c.name) == class)?.iinit;
        self.bodies.iter().position(|b| b.method == init)
    }

    /// Serializa con las constantes nuevas y, si se pide, un cuerpo reemplazado.
    pub fn write(&self, body: usize, header: [u32; 4], code: &[u8]) -> Vec<u8> {
        let mut out = self.data[..4].to_vec();
        let lens = [0, self.uints.len(), 0, self.strings.len(), self.namespaces.len(), self.sets.len(), self.multinames.len()];
        for (i, &(start, end, count)) in self.pools.iter().enumerate() {
            let mut c = Cur { d: &self.data, p: start };
            let original = c.u30().unwrap_or(0);
            let entries = c.p;
            put(&mut out, if self.added[i].is_empty() { original } else { lens[i].max(count as usize) as u32 });
            out.extend(&self.data[entries..end]);
            out.extend(&self.added[i]);
        }
        let b = &self.bodies[body];
        out.extend(&self.data[self.pools[6].1..b.start]);
        put(&mut out, b.method);
        for v in header { put(&mut out, v); }
        put(&mut out, code.len() as u32);
        out.extend(code);
        out.extend([0, 0]); // sin excepciones ni traits
        out.extend(&self.data[b.end..]);
        out
    }

    /// Instrucciones de un cuerpo: (opcode, operandos).
    pub fn disassemble(&self, body: &Body) -> Res<Vec<(u8, [u32; 2])>> {
        let mut c = Cur { d: &self.data[body.code.clone()], p: 0 };
        let mut out = vec![];
        while c.p < c.d.len() {
            let op = c.u8()?;
            let mut a = [0, 0];
            match op {
                0x04..=0x06 | 0x08 | 0x25 | 0x2c..=0x2f | 0x31 | 0x40..=0x42 | 0x49 | 0x53 | 0x55 | 0x56 | 0x58..=0x5a
                | 0x5d..=0x63 | 0x66 | 0x68 | 0x6a | 0x6c..=0x6f | 0x80 | 0x86 | 0x92 | 0x94 | 0xb2 | 0xc2 | 0xc3
                | 0xf0 | 0xf1 => a[0] = c.u30()?,
                0x32 | 0x43..=0x46 | 0x4a | 0x4c | 0x4e | 0x4f => a = [c.u30()?, c.u30()?],
                0x24 | 0x65 => a[0] = u32::from(c.u8()?),
                0x0c..=0x1a => { c.take(3)?; }
                0x1b => { c.take(3)?; let n = c.u30()?; c.take(3 * (n as usize + 1))?; }
                0xef => { c.u8()?; c.u30()?; c.u8()?; c.u30()?; }
                _ => {}
            }
            out.push((op, a));
        }
        Ok(out)
    }
}

/// Devuelve el SWF con el constructor de `CLASS` sustituido por el pcode.
pub fn patch(swf_bytes: &[u8], pcode: &str) -> Res<Vec<u8>> {
    let mut swf = Swf::read(swf_bytes)?;
    let (tag, mut abc, body) = swf.abcs()?.into_iter()
        .find_map(|(t, a)| a.constructor(CLASS).map(|b| (t, a, b)))
        .ok_or("El mainmenu no tiene la clase esperada (¿cambió el juego?)")?;
    let (header, code) = abc.assemble(pcode)?;
    swf.replace_abc(tag, &abc.write(body, header, &code))?;
    swf.add_script(tag, include_bytes!("azucolores.swf"))?;
    let out = swf.write()?;
    // comprobación: el resultado tiene que poder leerse entero
    let check = Swf::read(&out)?.abcs()?;
    let ok = check.iter().any(|(_, a)| a.constructor(CLASS).is_some_and(|b| a.data[a.bodies[b].code.clone()] == code[..]));
    if ok { Ok(out) } else { Err("El SWF generado no pasó la verificación".into()) }
}
