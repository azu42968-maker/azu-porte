#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod abc;
mod anim;
mod appearance;
mod cvd;
mod ziptools;
mod az1;
mod discover;
mod color;
mod extras;
mod fx;
mod gallery;
mod gifout;
mod grid;
mod installer;
mod io;
mod lang;
mod palettes;
mod pcode;
mod pop;
mod prerenders;
mod preview;
mod schemes;
mod session;
mod sprite;
mod spritetypes;
mod coloredit;
mod svg;
mod swfshapes;
mod sync;
mod tools;
mod updater;

use crate::lang::tr;
use eframe::egui::{self, Color32};
use grid::{History, COLS, ROWS};
use palettes::{GAME, ORG, SEEDS};
use tools::{apply, apply_scoped, Mask, Scope, Tool};

const KINDS: [&str; 4] = ["Color", "Dash", "Gravity Cancel", "Last Jump"];

#[derive(Default)]
struct View { sprite: Option<image::RgbaImage>, svg: Option<String>, zoom: f32, frames: Vec<anim::Frame>, frame: usize, zip: Option<std::path::PathBuf>, names: Vec<String>, skip: std::collections::HashSet<String>, over: sprite::Over }

/// SpriteType propio: `seed` son los colores que trae el sprite.
struct Custom { name: String, seed: Vec<u32>, h: History }

struct Tab { kind: usize, custom: Option<Custom>, palettes: Vec<History>, name: String, view: View }

impl Tab {
    fn new() -> Self { Self { name: String::new(), view: View { zoom: 1.0, ..View::default() }, kind: 0, custom: None, palettes: SEEDS.iter().enumerate().map(|(i, s)| {
        let mut h = History::from_code(s.1);
        if i > 0 { h.extend(); }
        h
    }).collect() } }
    fn history(&mut self) -> &mut History {
        match &mut self.custom { Some(c) => &mut c.h, None => &mut self.palettes[self.kind] }
    }
    fn seed(&self) -> Vec<u32> {
        self.custom.as_ref().map_or_else(|| sprite::flat(&History::from_code(SEEDS[self.kind].1)), |c| c.seed.clone())
    }
}

/// Cuadro a todo el ancho del panel.
fn card(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::group(ui.style()).fill(ui.visuals().faint_bg_color).corner_radius(10).inner_margin(8).show(ui, |ui| {
        ui.set_width(ui.available_width());
        content(ui);
    });
}

/// Una sección con su título, dentro de un cuadro.
fn group(ui: &mut egui::Ui, title: &str, content: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(appearance::text2(), tr(title));
        content(ui);
    });
}

/// Botones que aplican una herramienta al momento sobre el alcance elegido.
fn run(ui: &mut egui::Ui, h: &mut History, at: (Scope, (usize, usize), Mask, [bool; 6]), tools: &[(&str, Tool)]) {
    for &(name, tool) in tools {
        if ui.button(tr(name)).clicked() { apply_scoped(h, tool, at.0, at.1, &at.2, at.3); }
    }
}

/// La siguiente celda con color en esa dirección; da la vuelta al llegar al borde.
fn step(grid: &[[Option<u32>; 6]; 6], (r, c): (usize, usize), dr: usize, dc: usize) -> (usize, usize) {
    (1..=6).map(|i| ((r + dr * i) % 6, (c + dc * i) % 6)).find(|&(r, c)| grid[r][c].is_some()).unwrap_or((r, c))
}

/// Herramientas que después piden elegir celdas.
fn pick(ui: &mut egui::Ui, picking: &mut Option<(Tool, Option<(usize, usize)>)>, name: &str, tool: Tool) {
    let on = picking.is_some_and(|p| std::mem::discriminant(&p.0) == std::mem::discriminant(&tool));
    if ui.selectable_label(on, tr(name)).clicked() { *picking = (!on).then_some((tool, None)); }
}

fn matches(name: &str, query: &str) -> bool { name.to_lowercase().contains(query.trim().to_lowercase().as_str()) }

/// ComboBox con buscador arriba. Devuelve el índice elegido de `names`.
fn search_combo(ui: &mut egui::Ui, combo: egui::ComboBox, id: &str, selected: String, names: &[&str], current: Option<usize>) -> Option<usize> {
    let key = egui::Id::new(("search", id));
    let mut picked = None;
    // sin esto, el clic en el buscador cerraría la lista
    combo.selected_text(selected).height(320.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show_ui(ui, |ui| {
        let mut query = ui.data_mut(|d| d.get_temp::<String>(key)).unwrap_or_default();
        ui.add(egui::TextEdit::singleline(&mut query).hint_text(tr("Search")).desired_width(150.0)).request_focus();
        // altura fija: si no, al filtrar la lista se encoge y ya no vuelve a crecer
        egui::ScrollArea::vertical().min_scrolled_height(260.0).max_height(260.0).auto_shrink([false, false]).show(ui, |ui| {
            for (i, name) in names.iter().enumerate().filter(|n| matches(n.1, &query)) {
                if ui.selectable_label(current == Some(i), *name).clicked() {
                    picked = Some(i);
                    ui.memory_mut(|m| m.close_popup());
                }
            }
        });
        if picked.is_some() { query.clear(); }
        ui.data_mut(|d| d.insert_temp(key, query));
    });
    picked
}

/// Shapes marcables de la exportación rápida.
struct Fast { view: preview::Preview, files: Vec<(String, Vec<u8>)>, names: Vec<String>, frames: Vec<anim::Frame>, skip: std::collections::HashSet<String> }

/// Las shapes originales de varios SWF, con sus miniaturas.
fn fast_open(paths: &[std::path::PathBuf]) -> Result<Fast, String> {
    let (mut files, mut names, mut frames) = (Vec::<(String, Vec<u8>)>::new(), vec![], vec![]);
    for path in paths {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        for (name, data) in ziptools::open(path)?.into_iter().filter(|f| f.0.starts_with("shape_")) {
            let mut full = if paths.len() > 1 { format!("{stem}/{name}") } else { name.clone() };
            // dos SWF con el mismo nombre
            let mut n = 1;
            while names.contains(&full) { full = format!("{stem} ({n})/{name}"); n += 1; }
            let text = String::from_utf8_lossy(&data).into_owned();
            let Ok(img) = svg::raster_scaled(&text, 1.0, 104.0) else { continue };
            frames.push(anim::Frame { img, svg: Some(text) });
            names.push(full.clone());
            files.push((full, data));
        }
    }
    if files.is_empty() { return Err("No hay shapes para exportar".into()); }
    let mut view = preview::Preview::default();
    (view.open, view.export) = (true, true);
    Ok(Fast { view, files, names, frames, skip: Default::default() })
}

fn fast_save(fast: &Fast) -> Result<String, String> {
    let picked: Vec<_> = fast.files.iter().filter(|f| !fast.skip.contains(&f.0)).cloned().collect();
    let out = ziptools::rewrite(&picked, |_, text| text.to_string())?;
    io::save("zip", out).map(|p| p.display().to_string()).map_err(|e| e.to_string())
}

/// Cambia de celda un color. En un tipo propio se mueve también su referencia,
/// así el sprite se sigue viendo igual.
fn move_cell(tab: &mut Tab, a: (usize, usize), b: (usize, usize)) {
    if let Some(c) = &mut tab.custom {
        // las referencias salen de las celdas que no son extra
        if grid::is_extra(a.0, a.1) || grid::is_extra(b.0, b.1) { return; }
        let before = c.h.clone();
        let mut refs = History::with([[None; 6]; 6]);
        let mut seed = c.seed.iter();
        for i in 0..36 {
            let (r, col) = (i / 6, i % 6);
            if !grid::is_extra(r, col) && before.now[r][col].is_some() { refs.now[r][col] = seed.next().copied(); }
        }
        c.h.reorder(a, b);
        refs.reorder(a, b);
        c.seed = sprite::flat(&refs);
    } else {
        let h = tab.history();
        let (Some(x), Some(y)) = (h.now[a.0][a.1], h.now[b.0][b.1]) else { return };
        h.edit(|r, col, old| if (r, col) == a { y } else if (r, col) == b { x } else { old });
    }
}

fn recent_file() -> std::path::PathBuf { pcode::data_root().join("recent.json") }

fn recent() -> Vec<std::path::PathBuf> {
    std::fs::read_to_string(recent_file()).ok().and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
        .unwrap_or_default().into_iter().map(Into::into).filter(|p: &std::path::PathBuf| p.is_file()).collect()
}

/// El último abierto queda primero; se guardan 8.
fn remember(path: &std::path::Path) {
    let mut list = recent();
    list.retain(|p| p != path);
    list.insert(0, path.to_path_buf());
    list.truncate(8);
    let list: Vec<String> = list.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    let _ = std::fs::create_dir_all(pcode::data_root());
    let _ = pcode::write_json(&recent_file(), &serde_json::json!(list));
}

/// Copia en el primer nombre libre (.swf.bak, .swf.bak2, ...): la primera siempre es la original.
fn backup(path: &std::path::Path) -> std::io::Result<()> {
    let target = (1..).map(|i| path.with_extension(if i == 1 { "swf.bak".to_string() } else { format!("swf.bak{i}") }))
        .find(|p| !p.exists()).unwrap();
    std::fs::copy(path, target).map(|_| ())
}

/// Recolorea varios SWF hacia una carpeta, sin pisar ningún archivo.
fn batch_recolor(paths: &[std::path::PathBuf], folder: &std::path::Path, seed: &[u32], now: &[u32], step: impl Fn(usize)) -> String {
    let (mut done, mut failed) = (0, vec![]);
    for (i, path) in paths.iter().enumerate() {
        step(i + 1);
        let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let result = std::fs::read(path).map_err(|e| e.to_string())
            .and_then(|b| swfshapes::recolor_over(&b, seed, now, &Default::default(), &Default::default()))
            .and_then(|out| {
                let target = (0..).map(|i| folder.join(if i == 0 { format!("{stem}.swf") } else { format!("{stem} ({i}).swf") }))
                    .find(|p| !p.exists()).unwrap();
                std::fs::write(target, out).map_err(|e| e.to_string())
            });
        match result { Ok(()) => done += 1, Err(_) => failed.push(stem) }
    }
    if failed.is_empty() { format!("{done} SWF recoloreados") } else { format!("{done} recoloreados; fallaron: {}", failed.join(", ")) }
}

/// ZIP o SWF ya leído y rasterizado, listo para mostrar.
struct Loaded { files: Vec<(String, Vec<u8>)>, frames: Vec<anim::Frame>, names: Vec<String>, total: usize }

/// Lo que corre fuera del hilo de la interfaz.
enum Task {
    Open(std::path::PathBuf, std::sync::mpsc::Receiver<Result<Loaded, String>>),
    /// (mensaje, terminado)
    Batch(std::sync::mpsc::Receiver<(String, bool)>),
}

/// Los SVG del ZIP como animación (hasta 500 cuadros).
fn read_zip(path: &std::path::Path) -> Result<Loaded, String> {
    let files = ziptools::open(path)?;
    let mut sorted: Vec<std::path::PathBuf> = files.iter().filter(|f| ziptools::is_svg(&f.0)).map(|f| f.0.clone().into()).collect();
    anim::sort(&mut sorted);
    let total = sorted.len();
    let (mut frames, mut names) = (vec![], vec![]);
    for name in sorted.iter().take(500) {
        let Some((_, data)) = files.iter().find(|f| std::path::Path::new(&f.0) == name) else { continue };
        let text = String::from_utf8(data.clone()).map_err(|e| e.to_string())?;
        frames.push(anim::Frame { img: svg::raster(&text)?, svg: Some(text) });
        names.push(name.to_string_lossy().into_owned());
    }
    if frames.is_empty() { return Err("El ZIP no tiene SVG".into()); }
    Ok(Loaded { files, frames, names, total })
}

struct App {
    next_tab: bool,
    /// Espacio pulsado: se muestra la paleta anterior.
    peek: bool,
    original: bool,
    /// Lo último que se autoguardó.
    saved: serde_json::Value,
    task: Option<Task>,
    progress: String,
    tabs: Vec<Tab>,
    current: usize,
    selected: (usize, usize),
    picking: Option<(Tool, Option<(usize, usize)>)>,
    tint: [u8; 3],
    intensity: f32,
    code: String,
    status: String,
    sprite: Option<image::RgbaImage>,
    texture: Option<egui::TextureHandle>,
    shown: Vec<u32>,
    zoom: f32,
    /// Ampliación con la que se rasteriza el SVG.
    sharp: f32,
    outline: u32,
    svg: Option<String>,
    job: Option<std::sync::mpsc::Receiver<String>>,
    target: u64,
    locked: [bool; 6],
    sync: Option<std::sync::mpsc::Receiver<String>>,
    update: Option<std::sync::mpsc::Receiver<String>>,
    notice: String,
    fit: bool,
    glow: Option<(usize, usize)>,
    renaming: Option<String>,
    scope: Scope,
    marked: Mask,
    gallery: Option<gallery::Gallery>,
    /// Título de la ventana del sprite; None si está cerrada.
    chosen: Option<String>,
    type_name: String,
    gamebanana: bool,
    frames: Vec<anim::Frame>,
    frame: usize,
    playing: bool,
    fps: u32,
    ticked: f64,
    cache: Vec<Option<egui::TextureHandle>>,
    zip: Option<std::path::PathBuf>,
    names: Vec<String>,
    skip: std::collections::HashSet<String>,
    preview: preview::Preview,
    dev_code: String,
    team: usize,
    look: appearance::Appearance,
    fast: Option<Fast>,
    edit: coloredit::ColorEdit,
}

impl Default for App {
    fn default() -> Self {
        Self { next_tab: false, peek: false, original: false, saved: Default::default(), task: None, progress: String::new(), tabs: vec![Tab::new()], current: 0, selected: (0, 2), picking: None, tint: [78, 150, 171],
            intensity: 1.0, code: String::new(), status: String::new(), sprite: None, texture: None,
            shown: vec![], zoom: 1.0, sharp: 1.0, outline: 0, svg: None, job: None, target: 32, locked: [false; 6], sync: None, update: None, notice: String::new(), fit: false, glow: None, renaming: None, scope: Scope::All, marked: [[false; 6]; 6], gallery: None, chosen: None, type_name: String::new(), gamebanana: false, frames: vec![], frame: 0, playing: false, fps: 8, ticked: 0.0, cache: vec![], zip: None, names: vec![], skip: Default::default(), preview: Default::default(), look: Default::default(), fast: None, edit: Default::default(), dev_code: String::new(), team: 0 }
    }
}

fn pick_png() -> Option<std::path::PathBuf> { rfd::FileDialog::new().add_filter("PNG", &["png"]).pick_file() }

fn game_dir() -> Option<std::path::PathBuf> {
    // se recuerda la carpeta elegida
    let saved = pcode::data_root().join("brawlhalla.txt");
    let valid = |p: &std::path::PathBuf| p.join("UI_MainMenu.swf").is_file();
    if let Some(dir) = std::fs::read_to_string(&saved).ok().map(std::path::PathBuf::from).filter(valid) { return Some(dir); }
    if let Some(dir) = installer::find_game() { return Some(dir); }
    let dir = rfd::FileDialog::new().set_title("Brawlhalla").pick_folder().filter(valid)?;
    let _ = std::fs::create_dir_all(pcode::data_root()).and_then(|_| std::fs::write(saved, dir.to_string_lossy().as_bytes()));
    Some(dir)
}

fn open_folder(dir: std::path::PathBuf) -> Result<(), String> {
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let cmd = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    std::process::Command::new(cmd).arg(dir).spawn().map(drop).map_err(|e| e.to_string())
}

fn read_frame(path: &std::path::Path) -> Result<anim::Frame, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) {
        return sprite::open_image(&bytes).map(|img| anim::Frame { img, svg: None });
    }
    let text = String::from_utf8(bytes).map_err(|e| e.to_string())?;
    Ok(anim::Frame { img: svg::raster(&text)?, svg: Some(text) })
}

fn rgb32(c: u32) -> Color32 { let [_, r, g, b] = c.to_be_bytes(); Color32::from_rgb(r, g, b) }

fn session_file() -> std::path::PathBuf { pcode::data_root().join("session.json") }

impl App {
    /// Flechas o IJKL: mover. H/S/B: tono, saturación y brillo (con Shift, al revés). G: gris. N: invertir (negativo). 1/2/3: alcance.
    fn color_keys(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        let pressed = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        for (arrow, letter, dr, dc) in [(Key::ArrowUp, Key::I, 5, 0), (Key::ArrowDown, Key::K, 1, 0), (Key::ArrowLeft, Key::J, 0, 5), (Key::ArrowRight, Key::L, 0, 1)] {
            if pressed(Modifiers::NONE, arrow) || pressed(Modifiers::NONE, letter) {
                self.selected = step(&self.tabs[self.current].history().now, self.selected, dr, dc);
            }
        }
        for (key, scope) in [(Key::Num1, Scope::Selected), (Key::Num2, Scope::Row), (Key::Num3, Scope::All)] {
            if pressed(Modifiers::NONE, key) { self.scope = scope; }
        }
        let k = f64::from(self.intensity);
        // Shift primero: consume_key sin modificadores también acepta Shift
        let tools = [
            (Modifiers::SHIFT, Key::H, Tool::Hue(-15.0)), (Modifiers::NONE, Key::H, Tool::Hue(15.0)),
            (Modifiers::SHIFT, Key::S, Tool::Sat(-15.0 * k)), (Modifiers::NONE, Key::S, Tool::Sat(15.0 * k)),
            (Modifiers::SHIFT, Key::B, Tool::Bright(-18.0 * k)), (Modifiers::NONE, Key::B, Tool::Bright(18.0 * k)),
            (Modifiers::NONE, Key::G, Tool::GreyCol), (Modifiers::NONE, Key::N, Tool::Invert),
        ];
        for (m, key, tool) in tools {
            if pressed(m, key) {
                let (scope, sel, marked, locked) = (self.scope, self.selected, self.marked, self.locked);
                apply_scoped(self.tabs[self.current].history(), tool, scope, sel, &marked, locked);
            }
        }
    }

    fn restore_session(&mut self) {
        let Some((tabs, current, locked)) = std::fs::read_to_string(session_file()).ok()
            .and_then(|t| serde_json::from_str(&t).ok()).and_then(|v| session::parse(&v)) else { return };
        (self.tabs, self.current, self.locked) = (tabs, current, locked);
    }

    /// Escribe solo si algo cambió, y nunca a mitad de un arrastre.
    fn autosave(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.any_down()) { return; }
        let now = session::snapshot(&self.tabs, self.current, self.locked);
        if now == self.saved { return; }
        let _ = std::fs::create_dir_all(pcode::data_root());
        if pcode::write_json(&session_file(), &now).is_ok() { self.saved = now; }
    }

    fn export_gif(&mut self) {
        let tab = &mut self.tabs[self.current];
        let (seed, now) = (tab.seed(), sprite::flat(tab.history()));
        let frames: Vec<_> = self.frames.iter().enumerate().map(|(i, f)| {
            let over = self.zip.as_ref().and_then(|_| self.names.get(i)).and_then(|n| self.preview.over.get(n)).cloned();
            (f.img.clone(), f.svg.clone(), over)
        }).collect();
        let (outline, fps) = (self.outline, self.fps);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let total = frames.len();
            let done = frames.into_iter().enumerate().map(|(i, (mut img, svg, over))| {
                let _ = tx.send((format!("GIF {}/{total}", i + 1), false));
                match svg {
                    Some(text) => img = svg::raster(&sprite::recolor_svg_over(&text, &seed, &now, over.as_ref()))?,
                    None => sprite::recolor(&mut img, &seed, &now),
                }
                sprite::outline(&mut img, outline);
                Ok(img)
            }).collect::<Result<Vec<_>, String>>()
                .and_then(|images| gifout::encode(&images, fps))
                .and_then(|data| io::save_as("animacion", "gif", data).map_err(|e| e.to_string()));
            let _ = tx.send((done.map_or_else(|e| e, |p| format!("{} {}", tr("Saved"), p.display())), true));
        });
        self.progress.clear();
        self.task = Some(Task::Batch(rx));
    }

    /// Intercambia el sprite activo con el guardado en la tab actual.
    fn swap_view(&mut self) {
        let view = &mut self.tabs[self.current].view;
        std::mem::swap(&mut self.sprite, &mut view.sprite);
        std::mem::swap(&mut self.svg, &mut view.svg);
        std::mem::swap(&mut self.zoom, &mut view.zoom);
        std::mem::swap(&mut self.frames, &mut view.frames);
        std::mem::swap(&mut self.frame, &mut view.frame);
        std::mem::swap(&mut self.zip, &mut view.zip);
        std::mem::swap(&mut self.names, &mut view.names);
        std::mem::swap(&mut self.skip, &mut view.skip);
        std::mem::swap(&mut self.preview.over, &mut view.over);
        self.preview.reset();
    }

    /// Carga la tab `i` (la anterior ya tiene que estar guardada).
    fn enter(&mut self, i: usize) {
        self.current = i;
        self.swap_view();
        self.texture = None;
        self.shown.clear();
        self.renaming = None;
        self.gallery = None;
        self.chosen = self.sprite.is_some().then(|| "Sprite".into());
        self.marked = Default::default();
    }

    /// Uno: sprite suelto. Varios: animación en orden natural.
    fn open_files(&mut self, mut paths: Vec<std::path::PathBuf>) {
        if let [p] = paths.as_slice() {
            if ziptools::is_swf(p) || p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
                self.open_zip(p.clone());
                return;
            }
        }
        if paths.len() < 2 {
            if let Some(p) = paths.first() { self.load(p); }
            return;
        }
        anim::sort(&mut paths);
        let mut frames = vec![];
        for path in &paths {
            // si un cuadro falla, se queda lo que ya estaba abierto
            match read_frame(path) {
                Ok(f) => frames.push(f),
                Err(e) => { self.status = format!("{}: {e}", path.display()); return; }
            }
        }
        self.zip = None;
        self.play(frames);
    }

    fn play(&mut self, frames: Vec<anim::Frame>) {
        self.frames = frames;
        self.status.clear();
        self.playing = true;
        self.fit = true;
        self.chosen = Some("Sprite".into());
        self.show_frame(0);
    }

    /// Los colores del archivo pasan a ser el tipo de la pestaña.
    fn load_colors(&mut self, files: &[(String, Vec<u8>)], path: &std::path::Path) {
        let Some(grid) = ziptools::palette(files) else { self.status = "No se encontraron colores".into(); return };
        let h = History::with(grid);
        let name = path.file_stem().map_or_else(|| "SWF".into(), |n| n.to_string_lossy().into_owned());
        self.type_name = name.clone();
        self.tabs[self.current].custom = Some(Custom { name, seed: sprite::flat(&h), h });
        self.status = "Colores cargados".into();
    }

    /// Las shapes que cambian con el tipo actual.
    fn changing(&self, files: &[(String, Vec<u8>)]) -> std::collections::HashSet<String> {
        let seed = self.tabs[self.current].seed();
        let probe: Vec<u32> = seed.iter().map(|c| c ^ 0x010101).collect();
        files.iter().filter(|f| ziptools::is_svg(&f.0)).filter(|f| {
            let text = String::from_utf8_lossy(&f.1);
            sprite::recolor_svg(&text, &seed, &probe, &[]) != text
        }).map(|f| f.0.clone()).collect()
    }

    fn open_zip(&mut self, path: std::path::PathBuf) {
        let (tx, rx) = std::sync::mpsc::channel();
        let source = path.clone();
        std::thread::spawn(move || { let _ = tx.send(read_zip(&source)); });
        self.progress = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        self.task = Some(Task::Open(path, rx));
    }

    fn show_zip(&mut self, path: &std::path::Path, loaded: Loaded) {
        let Loaded { files, frames, names: shown_names, total } = loaded;
        self.zip = Some(path.to_path_buf());
        self.names = shown_names;
        self.skip.clear();
        self.preview.over.clear();
        self.preview.reset();
        self.preview.open = true;
        self.play(frames);
        self.preview.swf = ziptools::is_swf(path);
        if self.preview.swf {
            // la ventana Sprite taparía los colores
            self.chosen = None;
            // si el tipo actual no toca ninguna shape, se usan los colores del SWF
            let seed = self.tabs[self.current].seed();
            let exact = files.iter().any(|f| {
                let text = String::from_utf8_lossy(&f.1).to_uppercase();
                seed.iter().any(|c| text.contains(&format!("#{c:06X}")))
            });
            if !exact { self.load_colors(&files, path); }
            let relevant = self.changing(&files);
            self.preview.only_changing = !relevant.is_empty();
            self.preview.relevant = relevant;
        }
        if total > 500 { self.status = format!("Vista previa: 500 de {total}; Export ZIP incluye todos"); }
    }

    fn poll_task(&mut self) {
        use std::sync::mpsc::TryRecvError::{Disconnected, Empty};
        match self.task.take() {
            Some(Task::Open(path, rx)) => match rx.try_recv() {
                Ok(Ok(loaded)) => { self.show_zip(&path, loaded); remember(&path); }
                Ok(Err(e)) => self.status = e,
                Err(Empty) => self.task = Some(Task::Open(path, rx)),
                Err(Disconnected) => self.status = "No se pudo abrir el archivo".into(),
            },
            Some(Task::Batch(rx)) => loop {
                match rx.try_recv() {
                    Ok((msg, true)) => { self.status = msg; break; }
                    Ok((msg, false)) => self.progress = msg,
                    Err(Empty) => { self.task = Some(Task::Batch(rx)); break; }
                    Err(Disconnected) => { self.status = "El lote se interrumpió".into(); break; }
                }
            },
            None => {}
        }
    }

    fn export_zip(&mut self) -> Result<String, String> {
        let path = self.zip.clone().ok_or("No hay ZIP abierto")?;
        let tab = &mut self.tabs[self.current];
        let (seed, now) = (tab.seed(), sprite::flat(tab.history()));
        if ziptools::is_swf(&path) {
            let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
            let out = swfshapes::recolor_over(&bytes, &seed, &now, &self.skip, &self.preview.over)?;
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            return io::save_as(&format!("{stem}-recolor"), "swf", out).map(|p| format!("{} {}", tr("Saved"), p.display())).map_err(|e| e.to_string());
        }
        let files = ziptools::open(&path)?;
        let out = ziptools::rewrite(&files, |name, text| {
            if self.skip.contains(name) { text.to_string() } else { sprite::recolor_svg_over(text, &seed, &now, self.preview.over.get(name)) }
        })?;
        io::save("zip", out).map(|p| p.display().to_string()).map_err(|e| e.to_string())
    }

    /// `changed`: solo las shapes que cambian de color. Si no, las marcadas tal como están.
    fn export_shapes(&mut self, changed: bool) -> Result<String, String> {
        let path = self.zip.clone().ok_or("No hay SWF abierto")?;
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        let tab = &mut self.tabs[self.current];
        let (seed, now) = (tab.seed(), sprite::flat(tab.history()));
        let old = swfshapes::svgs(&bytes)?;
        let mut files = if changed { swfshapes::svgs(&swfshapes::recolor_over(&bytes, &seed, &now, &self.skip, &self.preview.over)?)? } else { old.clone() };
        files.retain(|f| f.0.starts_with("shape_") && !self.skip.contains(&f.0) && (!changed || !old.contains(f)));
        if files.is_empty() { return Err("No hay shapes para exportar".into()); }
        let out = ziptools::rewrite(&files, |_, text| text.to_string())?;
        io::save("zip", out).map(|p| p.display().to_string()).map_err(|e| e.to_string())
    }

    fn inject(&mut self) -> Result<String, String> {
        let target = rfd::FileDialog::new().add_filter("SWF", &["swf"]).pick_file().ok_or("Cancelado")?;
        let only = self.names.iter().filter(|n| !self.skip.contains(*n)).cloned().collect();
        let tab = &mut self.tabs[self.current];
        let (seed, now) = (tab.seed(), sprite::flat(tab.history()));
        let bytes = std::fs::read(&target).map_err(|e| e.to_string())?;
        let out = swfshapes::recolor_into(&bytes, &seed, &now, &only, &self.preview.over)?;
        if out == bytes { return Err("Ninguna shape cambió".into()); }
        // copia previa: se escribe sobre el SWF elegido
        backup(&target).map_err(|e| e.to_string())?;
        std::fs::write(&target, out).map_err(|e| e.to_string())?;
        Ok(format!("Inyectado en {}", target.display()))
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        ui.collapsing(tr("Settings"), |ui| {
            let saved = pcode::data_root().join("brawlhalla.txt");
            let now = std::fs::read_to_string(&saved).ok().or_else(|| installer::find_game().map(|p| p.display().to_string()));
            ui.label(now.unwrap_or_else(|| tr("Brawlhalla no encontrado")));
            ui.horizontal(|ui| {
                if ui.button(tr("Change folder")).clicked() {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.status = if !dir.join("UI_MainMenu.swf").is_file() { "Esa carpeta no tiene UI_MainMenu.swf".into() } else {
                            std::fs::create_dir_all(pcode::data_root()).and_then(|_| std::fs::write(&saved, dir.to_string_lossy().as_bytes()))
                                .map_or_else(|e| e.to_string(), |_| "Carpeta guardada".into())
                        };
                    }
                }
                if ui.button(tr("Auto-detect")).clicked() { let _ = std::fs::remove_file(&saved); }
            });
            ui.horizontal(|ui| {
                for (title, dir) in [("SpriteTypes", spritetypes::dir()), ("GameBanana", installer::gamebanana_dir(&pcode::data_root()))] {
                    if ui.button(format!("{} {title}", tr("Open"))).clicked() { if let Err(e) = open_folder(dir) { self.status = e; } }
                }
            });
            if pcode::dev_mode() { ui.weak(tr("Developer mode")); } else {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.dev_code).password(true).desired_width(90.0));
                    if ui.button(tr("Unlock")).clicked() {
                        self.status = pcode::unlock_dev(&self.dev_code).err().unwrap_or_else(|| "Modo developer activado".into());
                        self.dev_code.clear();
                    }
                });
            }
        });
    }

    fn team_panel(&mut self, ui: &mut egui::Ui) {
        ui.collapsing(tr("Team colors"), |ui| {
            let slots: Vec<String> = discover::team_slots().collect();
            egui::ComboBox::from_id_salt("team").selected_text(&slots[self.team]).show_ui(ui, |ui| {
                for (i, s) in slots.iter().enumerate() { ui.selectable_value(&mut self.team, i, s); }
            });
            let slot = slots[self.team].clone();
            ui.horizontal(|ui| {
                ui.menu_button(tr("Install"), |ui| if ui.button(tr("Confirm")).clicked() {
                    let palette = Box::new(self.tabs[self.current].palettes[0].clone());
                    self.run_change(installer::Change::AddTeam(palette, slot.clone()));
                    ui.close_menu();
                });
                ui.menu_button(tr("Remove"), |ui| if ui.button(tr("Confirm")).clicked() {
                    self.run_change(installer::Change::RemoveTeam(slot.clone()));
                    ui.close_menu();
                });
            });
        });
    }

    fn show_frame(&mut self, i: usize) {
        let Some(f) = self.frames.get(i) else { return };
        self.sprite = Some(f.img.clone());
        self.svg = f.svg.clone();
        self.frame = i;
    }

    fn load(&mut self, path: &std::path::Path) {
        match read_frame(path) {
            Ok(f) => { remember(path); self.frames.clear(); self.zip = None; self.frame = 0; self.svg = f.svg; self.sprite = Some(f.img); self.shown.clear(); self.status.clear(); self.fit = true; self.chosen = path.file_name().map(|n| n.to_string_lossy().into_owned()) }
            Err(e) => self.status = e,
        }
    }

    fn rendered(&mut self) -> Option<image::RgbaImage> { self.paint(None) }

    /// `flip` cambia a propósito un color, para saber qué píxeles lo usan.
    fn paint(&mut self, flip: Option<usize>) -> Option<image::RgbaImage> {
        let mut img = self.sprite.clone()?;
        let tab = &mut self.tabs[self.current];
        let seed = tab.seed();
        let peek = self.peek;
        let mut now = if self.original { seed.clone() } else {
            let h = tab.history();
            match h.previous().filter(|_| peek) { Some(old) => sprite::flat(&old), None => sprite::flat(h) }
        };
        if let Some(c) = flip.and_then(|i| now.get_mut(i)) { *c ^= 0x808080; }
        match &self.svg {
            // en SVG se cambian los colores del texto antes de rasterizar
            Some(text) => img = {
                let over = self.zip.as_ref().filter(|_| !self.original).and_then(|_| self.names.get(self.frame)).and_then(|n| self.preview.over.get(n));
                svg::raster_scaled(&sprite::recolor_svg_over(text, &seed, &now, over), self.sharp, self.sharp_limit()).ok()?
            },
            None => sprite::recolor(&mut img, &seed, &now),
        }
        let grown = img.width() as f32 / self.sprite.as_ref()?.width() as f32;
        sprite::outline(&mut img, (self.outline as f32 * grown).round() as u32);
        Some(img)
    }

    /// El sprite, la animación o el PreRender abierto, con paleta, contorno y brillo.
    fn chosen_window(&mut self, ctx: &egui::Context) {
        let (Some(name), Some(texture)) = (&self.chosen, &self.texture) else { return };
        let Some(natural) = self.sprite.as_ref().map(|s| egui::vec2(s.width() as f32, s.height() as f32)) else { return };
        // un vector puede crecer sin pixelarse; un PNG no
        let most = if self.svg.is_some() { 4.0 } else { 1.0 };
        let mut clicked = None;
        let (mut open, zoom, fit, outline) = (true, &mut self.zoom, &mut self.fit, &mut self.outline);
        let before = (*zoom, *outline);
        pop::window(ctx, "chosen-prerender", name, [420.0, 460.0], &mut open, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::Slider::new(zoom, 0.05..=4.0).text(tr("Zoom")));
                    if ui.button(tr("Fit")).clicked() { *fit = true; }
                    ui.end_row();
                    ui.add(egui::Slider::new(outline, 0..=3).text(tr("Outline")));
                });
                ui.separator();
                if *fit {
                    let room = ui.available_size();
                    *zoom = (room.x / natural.x).min(room.y / natural.y).clamp(0.05, most);
                    *fit = false;
                }
                egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
                    let image = ui.add(egui::Image::new((texture.id(), natural * *zoom)).sense(egui::Sense::click()));
                    if let Some(at) = image.interact_pointer_pos().filter(|_| image.clicked()) {
                        let at = (at - image.rect.min) / *zoom;
                        clicked = Some((at.x.max(0.0) as u32, at.y.max(0.0) as u32));
                    }
                });
            });
        // la textura ya se pintó: otro fotograma para que tome el cambio
        if before != (*zoom, *outline) { ctx.request_repaint(); }
        if !open { self.chosen = None; }
        if let Some((x, y)) = clicked { self.pick_from_sprite(x, y); ctx.request_repaint(); }
    }

    /// Las animaciones guardan una textura por cuadro: se les limita el tamaño.
    fn sharp_limit(&self) -> f32 { if self.frames.len() > 1 { 1024.0 } else { 2048.0 } }

    /// Clic en el sprite: selecciona en la cuadrícula el color de ese punto (coordenadas originales).
    fn pick_from_sprite(&mut self, x: u32, y: u32) {
        let Some(original) = &self.sprite else { return };
        if x >= original.width() || y >= original.height() { return; }
        let tab = &mut self.tabs[self.current];
        let seed = tab.seed();
        let [a, b] = sprite::markers(seed.len()).map(|now| match &self.svg {
            Some(text) => svg::raster(&sprite::recolor_svg(text, &seed, &now, &[])).ok().and_then(|i| i.get_pixel_checked(x, y).map(|p| p.0)),
            None => { let mut px = original.get_pixel(x, y).0; sprite::recolor(&mut px, &seed, &now); Some(px) }
        });
        let slot = a.zip(b).and_then(|(a, b)| sprite::slot_of(&a, &b));
        match slot.and_then(|s| (0..36).filter(|i| !grid::is_extra(i / 6, i % 6)).nth(s)) {
            Some(i) => {
                self.selected = (i / 6, i % 6);
                self.glow = Some(self.selected);
                self.marked = Default::default();
                self.status.clear();
            }
            None => self.status = "Ese punto no usa ningún color de la paleta".into(),
        }
    }

    fn install_panel(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        if let Some(rx) = &self.job {
            match rx.try_recv() {
                Ok(msg) => { self.status = msg; self.job = None; }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.status = "La instalación se interrumpió sin terminar".into();
                    self.job = None;
                }
                Err(_) => { ui.spinner(); ui.ctx().request_repaint_after(std::time::Duration::from_millis(200)); return; }
            }
        }
            let targets = pcode::targets(pcode::dev_mode());
            let target = targets.iter().find(|t| t.0 == self.target).map_or("", |t| t.1);
            ui.checkbox(&mut self.gamebanana, tr("GameBanana build"));
            let root = self.root();
            let names: Vec<&str> = targets.iter().map(|t| t.1).collect();
            let current = targets.iter().position(|t| t.0 == self.target);
            if let Some(i) = search_combo(ui, egui::ComboBox::from_label(tr("Target")), "target", target.to_string(), &names, current) {
                self.target = targets[i].0;
            }
            let used = pcode::installed(&root).iter().any(|i| i.1 == self.target);
            if used { ui.colored_label(ui.visuals().warn_fg_color, tr("This slot already has a color and will be replaced")); }
            // un clic: instala la paleta de la pestaña que se está viendo
            if ui.button(tr(if used { "Replace color" } else { "Install palette" })).clicked() {
                let palette = Box::new(self.tabs[self.current].palettes[0].clone());
                self.run_change(installer::Change::Add(palette, self.target));
            }
            ui.menu_button(tr("Update Color Values"), |ui| {
                if ui.button(tr("Confirm")).clicked() { self.run_change(installer::Change::Update); ui.close_menu(); }
            });
            if pcode::dev_mode() { self.team_panel(ui); }
            ui.collapsing(tr("Installed"), |ui| {
                let key = egui::Id::new("search-installed");
                let mut query = ui.data_mut(|d| d.get_temp::<String>(key)).unwrap_or_default();
                ui.add(egui::TextEdit::singleline(&mut query).hint_text(tr("Search")));
                ui.data_mut(|d| d.insert_temp(key, query.clone()));
                for (name, _) in pcode::installed(&root).into_iter().filter(|i| matches(&i.0, &query)) {
                    ui.horizontal(|ui| {
                        ui.label(&name);
                        ui.menu_button(tr("Remove"), |ui| {
                            if ui.button(tr("Confirm")).clicked() {
                                self.run_change(installer::Change::Remove(name.clone()));
                                ui.close_menu();
                            }
                        });
                    });
                }
            });
            ui.horizontal(|ui| {
                if self.gamebanana {
                    ui.menu_button(tr("Reset build"), |ui| {
                        if ui.button(tr("Confirm")).clicked() {
                            self.status = match std::fs::remove_dir_all(&root) {
                                Err(e) if e.kind() != std::io::ErrorKind::NotFound => e.to_string(),
                                _ => "Build borrado".into(),
                            };
                            ui.close_menu();
                        }
                    });
                    return;
                }
                if ui.button(tr("Restore backup")).clicked() {
                    if let Some(g) = game_dir() { self.status = installer::restore(&g, &pcode::data_root()).map_or_else(|e| e, String::from); }
                }
            });
    }

    /// Carpeta de las listas según el modo.
    fn root(&self) -> std::path::PathBuf {
        let root = pcode::data_root();
        if self.gamebanana { installer::gamebanana_dir(&root) } else { root }
    }

    fn run_change(&mut self, change: installer::Change) {
        let Some(game) = game_dir() else { return };
        let (tx, rx) = std::sync::mpsc::channel();
        let gamebanana = self.gamebanana;
        std::thread::spawn(move || {
            let root = pcode::data_root();
            let msg = if gamebanana {
                installer::apply_gamebanana(&game, &root, change).map_or_else(|e| e, |p| format!("Build listo: {}", p.display()))
            } else {
                installer::apply(&game, &root, change).map_or_else(|e| e, |_| "Listo".into())
            };
            let _ = tx.send(msg);
        });
        self.job = Some(rx);
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Azu Modification").size(17.0).strong());
            ui.add_space(16.0);
            let mut go = None;
            for i in 0..self.tabs.len() {
                if self.current == i {
                    if let Some(text) = &mut self.renaming {
                        let edit = ui.add(egui::TextEdit::singleline(text).desired_width(90.0));
                        edit.request_focus();
                        if ui.input(|x| x.key_pressed(egui::Key::Enter)) || edit.clicked_elsewhere() {
                            self.tabs[i].name = text.trim().to_string();
                            self.renaming = None;
                        }
                        continue;
                    }
                }
                let name = &self.tabs[i].name;
                let title = if name.is_empty() { tr(&format!("Tab {}", i + 1)) } else { name.clone() };
                let tab = ui.selectable_label(self.current == i, title).on_hover_text(tr("Double click to rename"));
                if tab.double_clicked() { self.renaming = Some(self.tabs[i].name.clone()); }
                else if tab.clicked() && self.current != i { go = Some(i); }
            }
            if ui.button("+").clicked() { self.tabs.push(Tab::new()); go = Some(self.tabs.len() - 1); }
            if self.tabs.len() > 1 && ui.button("×").clicked() {
                self.swap_view();
                self.tabs.remove(self.current);
                self.enter(self.current.min(self.tabs.len() - 1));
            } else if let Some(i) = go {
                self.swap_view();
                self.enter(i);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button(tr("Donate"), |ui| { ui.hyperlink_to("PayPal ↗", "https://www.paypal.com/paypalme/osoreo"); });
                self.look.menu(ui);
                let guide = if lang::ENGLISH.load(std::sync::atomic::Ordering::Relaxed) { "blob/main/README.en.md" } else { "#readme" };
                let sep = if guide.starts_with('#') { "" } else { "/" };
                ui.hyperlink_to(tr("Feel lost? Check the tutorial"), format!("https://github.com/azu42968-maker/azu-porte{sep}{guide}"));
            });
        });
    }

    /// Todos los controles de color, juntos; "Aplicar a" va arriba porque manda sobre los demás.
    fn color_panel(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| { ui.push_id(4, |ui| self.block(ui, 4)); });
        self.picker(ui);
        // Ajustar, Generar, Preajustes, Daltonismo, Intercambiar
        card(ui, |ui| {
            for block in [5, 2, 1, 3, 6] {
                ui.push_id(block, |ui| self.block(ui, block));
                ui.separator();
            }
            let at = coloredit::At { sel: self.selected, marked: self.marked, scope: self.scope, locked: self.locked };
            self.edit.show(ui, self.tabs[self.current].history(), at);
        });
    }

    fn block(&mut self, ui: &mut egui::Ui, id: u8) {
        let (sel, k, locked) = (self.selected, f64::from(self.intensity), self.locked);
        let tint = u32::from_be_bytes([0, self.tint[0], self.tint[1], self.tint[2]]);
        let at = (self.scope, sel, self.marked, locked);
        let scope = &mut self.scope;
        let (type_name, status) = (&mut self.type_name, &mut self.status);
        let (tab, picking) = (&mut self.tabs[self.current], &mut self.picking);
        let (color, shading) = (&mut self.tint, &mut self.intensity);
        match id {
            0 => {
                group(ui, "Type", |ui| {
                    let selected = tab.custom.as_ref().map_or_else(|| tr(KINDS[tab.kind]), |c| c.name.clone());
                    egui::ComboBox::from_id_salt("kind").selected_text(selected).show_ui(ui, |ui| {
                        for (i, n) in KINDS.iter().enumerate() {
                            if ui.selectable_label(tab.custom.is_none() && tab.kind == i, tr(n)).clicked() {
                                tab.kind = i;
                                tab.custom = None;
                            }
                        }
                        let folder = spritetypes::dir();
                        for name in spritetypes::list(&folder) {
                            if ui.selectable_label(tab.custom.as_ref().is_some_and(|c| c.name == name), &name).clicked() {
                                match spritetypes::load(&folder, &name) {
                                    Ok(h) => tab.custom = Some(Custom { name, seed: sprite::flat(&h), h }),
                                    Err(e) => *status = e,
                                }
                            }
                        }
                    });
                    ui.add(egui::TextEdit::singleline(type_name).hint_text(tr("Nombre")).desired_width(90.0));
                    if ui.button(tr("Save as type")).clicked() {
                        *status = spritetypes::save(&spritetypes::dir(), type_name, tab.history())
                            .map_or_else(|e| e, |n| format!("SpriteType guardado: {n}"));
                    }
                });
            }
            1 => {
                let h = tab.history();
                group(ui, "Presets", |ui| {
                    for (title, list) in [("Game Schemes", GAME), ("Org Colors", ORG)] {
                        let names: Vec<&str> = list.iter().map(|p| p.0).collect();
                        if let Some(i) = search_combo(ui, egui::ComboBox::from_id_salt(title), title, tr(title), &names, None) {
                            let code = list[i].1;
                            if let Some(colors) = az1::decode(code) {
                                // el preset también respeta el alcance
                                let mut full = h.clone();
                                schemes::apply_scheme(&mut full, code);
                                if at.0 == Scope::All && locked == [false; 6] { *h = full; }
                                else if !colors.is_empty() {
                                    h.edit(|r, c, rgb| {
                                        let inside = !locked[r] && match at.0 {
                                            Scope::Selected => at.2[r][c] || (r, c) == sel,
                                            Scope::Row => r == sel.0,
                                            Scope::All => true,
                                        };
                                        if inside { full.now[r][c].unwrap_or(rgb) } else { rgb }
                                    });
                                }
                            }
                        }
                    }
                });
            }
            2 => {
                let h = tab.history();
                group(ui, "Generate", |ui| {
                    run(ui, h, at, &[("Randomise", Tool::Randomise(k)), ("Auto Shade", Tool::AutoShade(k))]);
                    pick(ui, picking, "Gradient", Tool::Gradient);
                    // en su propia línea: el slider no se parte y ensancharía el panel
                    ui.end_row();
                    ui.add(egui::Slider::new(shading, 0.0..=2.0).text(tr("Shading")));
                });
            }
            3 => {
                ui.menu_button(tr("Colour blindness"), |ui| {
                    for (mode, name) in cvd::MODES.iter().enumerate() {
                        if ui.button(tr(name)).clicked() {
                            let zone = coloredit::At { sel, marked: at.2, scope: at.0, locked };
                            tab.history().edit(|r, c, rgb| if zone.inside(r, c) { cvd::correct(rgb, mode) } else { rgb });
                            ui.close_menu();
                        }
                    }
                });
            }
            4 => {
                group(ui, "Apply to", |ui| {
                    for (value, name) in [(Scope::Selected, "Selected"), (Scope::Row, "Row"), (Scope::All, "All")] {
                        ui.selectable_value(scope, value, tr(name));
                    }
                });
            }
            5 => {
                let h = tab.history();
                group(ui, "Adjust", |ui| {
                    run(ui, h, at, &[("Hue −", Tool::Hue(-15.0)), ("Hue +", Tool::Hue(15.0)),
                        ("Bright −", Tool::Bright(-18.0 * k)), ("Bright +", Tool::Bright(18.0 * k)),
                        ("Sat −", Tool::Sat(-15.0 * k)), ("Sat +", Tool::Sat(15.0 * k)),
                        ("Grey", Tool::GreyCol), ("Invert", Tool::Invert), ("Tint", Tool::Tint(tint))]);
                    ui.color_edit_button_srgb(color);
                });
            }
            _ => {
                group(ui, "Swap", |ui| {
                    pick(ui, picking, "Rows", Tool::SwapRow);
                    pick(ui, picking, "Cells", Tool::SwapCell);
                });
            }
        }
    }

    fn grid(&mut self, ui: &mut egui::Ui) {
        let side = ((ui.available_width() - 150.0) / 6.0).min((ui.available_height() - 140.0) / 4.8).clamp(44.0, 104.0);
        let mut moved = None;
        let h = self.tabs[self.current].history();
        let shown = h.previous().filter(|_| self.peek).map_or(h.now, |old| old.now);
        let pad = ((ui.available_width() - 110.0 - 6.0 * (side + 8.0)) / 2.0).max(0.0);
        ui.horizontal(|ui| { ui.add_space(pad); egui::Grid::new("grid").spacing([8.0, 8.0]).show(ui, |ui| {
            ui.label("");
            for (_, label) in COLS { ui.label(tr(label)); }
            ui.end_row();
            for (r, row) in ROWS.iter().enumerate() {
                ui.toggle_value(&mut self.locked[r], tr(row)).on_hover_text(tr("Lock row"));
                for c in 0..6 {
                    let Some(rgb) = shown[r][c] else { ui.label(""); continue };
                    let width = if self.selected == (r, c) { 3.0 } else if self.marked[r][c] { 2.0 } else if self.picking.is_some_and(|p| p.1 == Some((r, c))) { 1.0 } else { 0.0 };
                    let cell = egui::Button::new("").fill(rgb32(rgb)).min_size(egui::vec2(side, side * 0.8))
                        .stroke(egui::Stroke::new(width, ui.visuals().strong_text_color()))
                        .sense(egui::Sense::click_and_drag());
                    let response = ui.add(cell).on_hover_text(format!("#{rgb:06X}"));
                    if !self.locked[r] {
                        response.dnd_set_drag_payload((r, c));
                        if let Some(from) = response.dnd_release_payload::<(usize, usize)>() {
                            if *from != (r, c) && !self.locked[from.0] { moved = Some((*from, (r, c))); }
                        }
                    }
                    if ui.style().animation_time > 0.0 { fx::cell(ui, &response, rgb32(rgb), self.selected == (r, c)); }
                    if response.double_clicked() && self.picking.is_none() && !self.locked[r] {
                        let metal = ui.input(|i| i.modifiers.shift);
                        extras::fill_row(h, r, rgb, metal, self.intensity);
                    }
                    if response.clicked() {
                        if self.picking.is_none() && ui.input(|i| i.modifiers.command) {
                            // la primera celda ya elegida también se queda
                            let (pr, pc) = self.selected;
                            if (pr, pc) != (r, c) {
                                self.marked[pr][pc] = true;
                                self.marked[r][c] = true;
                                self.selected = (r, c);
                            }
                            continue;
                        }
                        self.marked = Default::default();
                        match self.picking {
                            Some((tool, None)) => self.picking = Some((tool, Some((r, c)))),
                            Some((tool, Some(first))) => {
                                let before = h.now;
                                apply(h, tool, (r, c), first);
                                h.keep_locked(before, self.locked);
                                self.picking = None;
                            }
                            None => {}
                        }
                        if self.picking.is_none() { self.glow = (self.glow != Some((r, c))).then_some((r, c)); }
                        self.selected = (r, c);
                    }
                }
                ui.end_row();
            }
        }); });
        ui.horizontal(|ui| {
            ui.add_space(pad);
            if ui.add_enabled(h.can_undo(), egui::Button::new(tr("Undo"))).clicked() { h.undo(); }
            if ui.add_enabled(h.can_redo(), egui::Button::new(tr("Redo"))).clicked() { h.redo(); }
        });
        // miniaturas de los últimos pasos
        let (mut back, mut gone) = (None, None);
        ui.horizontal_wrapped(|ui| {
            for (i, old) in h.past().iter().enumerate().rev().take(12) {
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::click());
                for r in 0..6 {
                    for c in 0..6 {
                        let Some(rgb) = old[r][c] else { continue };
                        let at = rect.min + egui::vec2(c as f32 * 6.0, r as f32 * 6.0);
                        ui.painter().rect_filled(egui::Rect::from_min_size(at, egui::vec2(6.0, 6.0)), 0.0, rgb32(rgb));
                    }
                }
                if resp.secondary_clicked() { gone = Some(i); }
                if resp.on_hover_text(tr("Right click: delete")).clicked() { back = Some(i); }
            }
        });
        if let Some(i) = back { h.jump(i); }
        if let Some(i) = gone { h.remove(i); }
        if let Some((a, b)) = moved {
            move_cell(&mut self.tabs[self.current], a, b);
            self.selected = b;
            ui.ctx().request_repaint();
        }
    }

    fn picker(&mut self, ui: &mut egui::Ui) {
        let (r, c) = self.selected;
        let h = self.tabs[self.current].history();
        // un arrastre (o clic) en el selector cuenta como un solo paso
        let gesture = egui::Id::new(("gesture", self.current, r, c));
        let held = ui.input(|i| i.pointer.any_down() || i.pointer.any_released());
        let start = ui.data_mut(|d| {
            if !held { d.remove::<usize>(gesture); }
            *d.get_temp_mut_or(gesture, h.past().len())
        });
        if let Some(rgb) = h.now[r][c] {
            let mut color = rgb32(rgb);
            if egui::color_picker::color_picker_color32(ui, &mut color, egui::color_picker::Alpha::Opaque) {
                h.set(r, c, u32::from_be_bytes([0, color.r(), color.g(), color.b()]));
            }
            let (mut hue, s, v) = color::to_hsv(rgb);
            let (mut s, mut v) = (s * 100.0, v * 100.0);
            let mut moved = ui.add(egui::Slider::new(&mut hue, 0.0..=359.0).text("H")).changed();
            moved |= ui.add(egui::Slider::new(&mut s, 0.0..=100.0).text("S")).changed();
            moved |= ui.add(egui::Slider::new(&mut v, 0.0..=100.0).text("B")).changed();
            if moved { h.set(r, c, color::from_hsv(hue, s / 100.0, v / 100.0)); }
            let id = egui::Id::new(("hex", r, c, rgb));
            let mut hex = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| format!("{rgb:06X}"));
            let edit = ui.add(egui::TextEdit::singleline(&mut hex).char_limit(7).desired_width(80.0));
            if edit.lost_focus() {
                let t = hex.trim().trim_start_matches('#');
                if let (6, Ok(n)) = (t.len(), u32::from_str_radix(t, 16)) { h.set(r, c, n); }
            }
            ui.data_mut(|d| d.insert_temp(id, hex));
        }
        if held { h.squash(start + 1); }
    }

    fn share(&mut self, ui: &mut egui::Ui) {
        let h = self.tabs[self.current].history();
        ui.add(egui::TextEdit::multiline(&mut self.code).hint_text("AZ1 / wcolor").desired_rows(3));
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Paste")).clicked() {
                let before = h.now;
                self.status = io::import_user(h, &self.code).err().unwrap_or_default();
                h.keep_locked(before, self.locked);
            }
            if ui.button(tr("Import file")).clicked() {
                let types = ["wcolor", "txt"];
                if let Some(path) = rfd::FileDialog::new().add_filter("Palette", &types).pick_file() {
                    let before = h.now;
                    self.status = std::fs::read_to_string(path).map_err(|e| e.to_string())
                        .and_then(|text| io::import_user(h, &text)).err().unwrap_or_default();
                    h.keep_locked(before, self.locked);
                }
            }
            if ui.button(tr("Share")).clicked() {
                ui.ctx().copy_text(az1::encode(&sprite::flat(h)));
                self.status = "Código AZ1 copiado".into();
            }
            if ui.button(tr("Copy XML")).clicked() { ui.ctx().copy_text(io::xml(h)); }
            for (name, ext, text) in [("Save XML", "xml", io::xml(h)), ("Save .wcolor", "wcolor", io::wcolor(h))] {
                if ui.button(tr(name)).clicked() {
                    self.status = io::save(ext, text).map_or_else(|e| e.to_string(), |p| p.display().to_string());
                }
            }
            if ui.button(tr("Image")).clicked() { self.status = extras::save_image(h, if self.type_name.is_empty() { "Azu Modification" } else { &self.type_name }); }
        });
    }

    fn sprite_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Open")).clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("Sprite", &["png", "svg", "zip", "swf"]).pick_files() { self.open_files(p); }
            }
            let folder = prerenders::dir(self.tabs[self.current].kind);
            if ui.button(tr("PreRenders")).clicked() { self.gallery = Some(gallery::Gallery::open(folder, ui.ctx().clone())); }
            if ui.button(tr("Copy PNG")).clicked() {
                if let Some(img) = self.rendered() {
                    let size = [img.width() as usize, img.height() as usize];
                    ui.ctx().copy_image(egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()));
                }
            }
            ui.menu_button(tr("Recent"), |ui| {
                for p in recent() {
                    let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    if ui.button(name).on_hover_text(p.display().to_string()).clicked() {
                        self.open_files(vec![p]);
                        ui.close_menu();
                    }
                }
            });
            if ui.button(tr("Batch recolor")).clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("SWF", &["swf"]).pick_files() {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        let tab = &mut self.tabs[self.current];
                        let (seed, now) = (tab.seed(), sprite::flat(tab.history()));
                        let (tx, rx) = std::sync::mpsc::channel();
                        std::thread::spawn(move || {
                            let msg = batch_recolor(&p, &folder, &seed, &now, |i| { let _ = tx.send((format!("{i}/{}", p.len()), false)); });
                            let _ = tx.send((msg, true));
                        });
                        self.progress.clear();
                        self.task = Some(Task::Batch(rx));
                    }
                }
            }
            if ui.button(tr("Fast export")).clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("SWF", &["swf"]).pick_files() { match fast_open(&p) { Ok(f) => self.fast = Some(f), Err(e) => self.status = e } }
            }
            if ui.button(tr("Add PreRender")).clicked() {
                if let Some(p) = pick_png() {
                    let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    self.status = std::fs::read(&p).map_err(|e| e.to_string())
                        .and_then(|b| prerenders::add(&prerenders::dir(self.tabs[self.current].kind), &name, &b))
                        .map_or_else(|e| e, |n| n);
                }
            }
            if let Some(path) = self.zip.clone() {
                if ui.button(tr("Preview")).clicked() { self.preview.open = true; }
                if ui.button(tr(if ziptools::is_swf(&path) { "Save SWF" } else { "Export ZIP" })).clicked() { self.status = self.export_zip().unwrap_or_else(|e| e); }
                ui.end_row();
                ui.collapsing(tr("More options"), |ui| {
                if ziptools::is_swf(&path) {
                    for (label, changed) in [("Changed SVG", true), ("Original SVG", false)] {
                        if ui.button(tr(label)).clicked() { self.status = self.export_shapes(changed).unwrap_or_else(|e| e); }
                    }
                    if ui.button(tr("Inject into SWF")).clicked() { self.status = self.inject().unwrap_or_else(|e| e); }
                }
                if ui.button(tr(if ziptools::is_swf(&path) { "SWF colours" } else { "ZIP colours" })).clicked() {
                    match ziptools::open(&path) {
                        Ok(mut files) => {
                            // solo lo marcado; las animaciones repiten las shapes, así que no cuentan si se quitó alguna
                            let partial = !self.skip.is_empty();
                            files.retain(|f| !self.skip.contains(&f.0) && !(partial && f.0.starts_with("anim_")));
                            self.preview.open = true;
                            ui.ctx().copy_text(ziptools::colors(&files));
                            self.load_colors(&files, &path);
                        }
                        Err(e) => self.status = e,
                    }
                }
                });
            }
            if self.sprite.is_some() { ui.toggle_value(&mut self.original, tr("Show original")); }
            if self.frames.len() > 1 && ui.button(tr("Export GIF")).clicked() { self.export_gif(); }
            if ui.button(tr("Clear")).clicked() { self.sprite = None; self.svg = None; self.texture = None; self.frames.clear(); self.zip = None; self.frame = 0; self.shown.clear(); self.chosen = None; }
        });

        if self.frames.len() > 1 {
            ui.horizontal(|ui| {
                if ui.button(tr(if self.playing { "Pause" } else { "Play" })).clicked() { self.playing = !self.playing; }
                let mut i = self.frame;
                let last = self.frames.len() - 1;
                if ui.add(egui::Slider::new(&mut i, 0..=last).text(format!("/ {last}"))).changed() {
                    self.playing = false;
                    self.show_frame(i);
                }
                egui::ComboBox::from_id_salt("fps").selected_text(format!("{} fps", self.fps)).show_ui(ui, |ui| {
                    for n in anim::FPS { ui.selectable_value(&mut self.fps, n, format!("{n} fps")); }
                });
            });
            if self.playing {
                let (now, step) = (ui.input(|x| x.time), 1.0 / f64::from(self.fps));
                if now - self.ticked >= step {
                    self.ticked = now;
                    // con 2 o más elegidos en la vista previa solo se animan esos
                    let next = self.preview.next(self.frame, self.frames.len());
                    self.show_frame(next);
                }
                ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(step));
            }
        }

        let mut key = sprite::flat(self.tabs[self.current].history());
        key.extend([self.outline, self.tabs[self.current].kind as u32, self.preview.rev]);
        key.extend(self.tabs[self.current].seed());
        // las celdas extra no pintan nada en el sprite
        let slot = self.glow.filter(|&(r, c)| !self.original && !self.peek && !grid::is_extra(r, c))
            .map(|(r, c)| (0..r * 6 + c).filter(|i| !grid::is_extra(i / 6, i % 6)).count());
        key.push(slot.map_or(0, |i| i as u32 + 1));
        // en pasos de 0,5 para no volver a rasterizar con cada movimiento del zoom
        self.sharp = if self.playing && self.frames.len() > 1 { 1.0 } else {
            (self.zoom * ui.ctx().pixels_per_point() * 2.0).ceil().clamp(2.0, 16.0) / 2.0
        };
        key.push(self.sharp.to_bits());
        key.push(u32::from(self.original));
        key.push(u32::from(self.peek));
        // cada cuadro se pinta una vez; cualquier cambio de paleta vacía la caché
        if key != self.shown { self.cache.clear(); self.shown = key; }
        let at = if self.frames.is_empty() { 0 } else { self.frame };
        self.cache.resize(self.frames.len().max(1), None);
        if self.sprite.is_some() && self.cache[at].is_none() {
            if let Some(mut img) = self.rendered() {
                // el brillo es solo de la vista previa: no sale en Copy PNG
                if let Some(i) = slot {
                    let color = sprite::contrast(sprite::flat(self.tabs[self.current].history())[i]);
                    if let Some(other) = self.paint(Some(i)) { sprite::glow(&mut img, &other, color); }
                }
                let size = [img.width() as usize, img.height() as usize];
                let pixels = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
                self.cache[at] = Some(ui.ctx().load_texture(format!("sprite{at}"), pixels, egui::TextureOptions::LINEAR));
            }
        }
        self.texture = self.sprite.as_ref().and(self.cache[at].clone());
        if self.zip.is_some() {
            let tab = &mut self.tabs[self.current];
            let (seed, now) = (tab.seed(), sprite::flat(tab.history()));
            let palette = preview::Palette { key: &now, seed: &seed, now: &now };
            let mut save = false;
            if let Some(click) = self.preview.show(ui.ctx(), &self.names, &self.frames, &mut self.skip, palette) {
                match click {
                    preview::Click::Show(i) => { self.playing = false; self.show_frame(i); }
                    preview::Click::Play(i) => { self.playing = true; self.show_frame(i); }
                    preview::Click::Export => save = true,
                }
                ui.ctx().request_repaint();
            }
            if save { self.status = self.export_zip().unwrap_or_else(|e| e); }
        }
        if self.sprite.is_none() {
            ui.label(tr("Drop a PNG or SVG here"));
        } else if self.chosen.is_none() && ui.button(tr("Show sprite")).clicked() {
            self.chosen = Some("Sprite".into());
        }
    }
}

impl eframe::App for App {
    /// Ctrl+Tab se quita antes de que egui lo use para mover el foco (eso bloquearía los demás atajos).
    fn raw_input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        input.events.retain(|e| {
            let tab = matches!(e, egui::Event::Key { key: egui::Key::Tab, pressed: true, modifiers, .. } if modifiers.command);
            self.next_tab |= tab;
            !tab
        });
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if let Some(msg) = self.sync.as_ref().and_then(|rx| rx.try_recv().ok()) {
            if !msg.is_empty() { self.status = msg; }
            self.sync = None;
        }
        if let Some(msg) = self.update.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.notice = msg;
            self.update = None;
        }
        self.poll_task();
        if self.task.is_some() {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.centered_and_justified(|ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(ui.available_height() / 2.0 - 30.0);
                        ui.spinner();
                        ui.label(&self.progress);
                    });
                });
            });
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
            return;
        }
        let typing = ctx.wants_keyboard_input();
        let mut forwarded = pop::take_keys();
        // Ctrl+Tab no se reenvía como tecla: egui lo usaría para mover el foco
        forwarded.retain(|e| {
            let tab = matches!(e, egui::Event::Key { key: egui::Key::Tab, .. });
            if let egui::Event::Key { modifiers, .. } = e { self.next_tab |= tab && modifiers.command; }
            !tab
        });
        if !typing { ctx.input_mut(|i| i.events.append(&mut forwarded)); }
        // se consume la pulsación para que no active el botón que tenga el foco
        let here = !typing && ctx.input_mut(|i| { i.consume_key(egui::Modifiers::NONE, egui::Key::Space); i.key_down(egui::Key::Space) });
        let other = pop::space_held();
        // al soltarlo en otra ventana hace falta un fotograma más para volver
        if other { ctx.request_repaint(); }
        self.peek = here || other;
        if !typing {
            use egui::{Key, Modifiers};
            let (redo, undo) = ctx.input_mut(|i| (
                i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || i.consume_key(Modifiers::COMMAND, Key::Y),
                i.consume_key(Modifiers::COMMAND, Key::Z)));
            if redo { self.tabs[self.current].history().redo(); }
            if undo { self.tabs[self.current].history().undo(); }
            let next = std::mem::take(&mut self.next_tab);
            let [open, gallery, new_tab, close] = ctx.input_mut(|i| [Key::O, Key::P, Key::T, Key::W].map(|k| i.consume_key(Modifiers::COMMAND, k)));
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::O)) && self.sprite.is_some() { self.original = !self.original; }
            if open {
                if let Some(p) = rfd::FileDialog::new().add_filter("Sprite", &["png", "svg", "zip", "swf"]).pick_files() { self.open_files(p); }
            }
            if gallery { self.gallery = Some(gallery::Gallery::open(prerenders::dir(self.tabs[self.current].kind), ctx.clone())); }
            if new_tab { self.swap_view(); self.tabs.push(Tab::new()); self.enter(self.tabs.len() - 1); }
            if close && self.tabs.len() > 1 {
                self.swap_view();
                self.tabs.remove(self.current);
                self.enter(self.current.min(self.tabs.len() - 1));
            }
            if next && self.tabs.len() > 1 { self.swap_view(); self.enter((self.current + 1) % self.tabs.len()); }
            // con Ctrl no: esas combinaciones son otros atajos
            if !ctx.input(|i| i.modifiers.command) { self.color_keys(ctx); }
            let (r, c) = self.selected;
            let (marked, locked) = (self.marked, self.locked);
            let h = self.tabs[self.current].history();
            for event in ctx.input(|i| i.events.clone()) {
                match event {
                    egui::Event::Copy => if let Some(rgb) = h.now[r][c] { ctx.copy_text(format!("#{rgb:06X}")); },
                    egui::Event::Paste(text) => {
                        let hex = text.trim().trim_start_matches('#');
                        if let (6, Ok(new)) = (hex.len(), u32::from_str_radix(hex, 16)) {
                            h.edit(|y, x, old| if !locked[y] && (marked[y][x] || (y, x) == (r, c)) { new } else { old });
                        }
                    }
                    _ => {}
                }
            }
        }
        let dropped: Vec<_> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if !dropped.is_empty() { self.open_files(dropped); }
        if let Some(mut gallery) = self.gallery.take() {
            let same = gallery.folder == prerenders::dir(self.tabs[self.current].kind);
            if same {
                let tab = &mut self.tabs[self.current];
                let (seed, now) = (tab.seed(), sprite::flat(tab.history()));
                let (open, picked) = gallery.show(ctx, &seed, &now);
                if open { self.gallery = Some(gallery); }
                if let Some(path) = picked { self.load(&path); }
            }
        }
        self.look.background(ctx);
        egui::TopBottomPanel::top("top").show(ctx, |ui| { ui.add_space(4.0); self.header(ui); ui.add_space(4.0); });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.weak(concat!("v", env!("CARGO_PKG_VERSION")));
                ui.separator();
                ui.add(egui::Label::new(tr(&self.status)).truncate());
                ui.label(tr(&self.notice));
            });
        });
        egui::SidePanel::left("picker").default_width(250.0).show(ctx, |ui| {
            let id = egui::Id::new("section");
            let mut section = ui.data(|d| d.get_temp::<u8>(id)).unwrap_or(0);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for (i, name) in ["Color", "Share", "Install", "Settings"].into_iter().enumerate() {
                    ui.selectable_value(&mut section, i as u8, tr(name));
                }
            });
            ui.data_mut(|d| d.insert_temp(id, section));
            ui.separator();
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match section {
                0 => self.color_panel(ui),
                1 => self.share(ui),
                2 => self.install_panel(ui),
                _ => self.settings(ui),
            });
        });
        egui::SidePanel::right("sprite").default_width(360.0).width_range(300.0..=380.0).show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                self.sprite_panel(ui);
                ui.separator();
                card(ui, |ui| self.block(ui, 0));
            });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| self.grid(ui));
        });
        self.chosen_window(ctx);
        self.autosave(ctx);
        if let Some(fast) = &mut self.fast {
            // sin paleta: se ven con sus colores originales
            let palette = preview::Palette { key: &[], seed: &[], now: &[] };
            if let Some(preview::Click::Export) = fast.view.show(ctx, &fast.names, &fast.frames, &mut fast.skip, palette) {
                self.status = fast_save(fast).unwrap_or_else(|e| e);
                fast.view.open = false;
            }
            if !fast.view.open { self.fast = None; }
        }
    }
}

/// Los fallos de red en palabras normales; el resto se muestra tal cual.
fn friendly(e: String) -> String {
    if !e.contains("https://") { e }
    else if e.contains("status code 403") || e.contains("status code 429") { tr("GitHub is busy, try again later") }
    else { tr("Could not connect to GitHub") }
}

fn main() -> eframe::Result {
    // modo sin ventana: reinstala solo si el juego reemplazó el mainmenu
    if std::env::args().any(|a| a == "--update") {
        let root = pcode::data_root();
        if let Some(game) = game_dir().filter(|g| installer::replaced(g, &root)) {
            if let Err(e) = installer::apply(&game, &root, installer::Change::Update) { eprintln!("{e}"); }
        }
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]),
        ..Default::default()
    };
    eframe::run_native("Azu Modification", options, Box::new(|cc| {
        let ctx = cc.egui_ctx.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let msg = sync::run(&pcode::data_root())
                .map_or_else(friendly, |n| if n > 0 { format!("{n} PreRenders nuevos") } else { String::new() });
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
        let ctx = cc.egui_ctx.clone();
        let (up_tx, up_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let msg = match updater::run() {
                Ok(Some(v)) => format!("Versión {v} lista: reinicia la app"),
                Ok(None) => String::new(),
                Err(e) => friendly(e),
            };
            let _ = up_tx.send(msg);
            ctx.request_repaint();
        });
        let mut app = App { look: appearance::Appearance::load(&cc.egui_ctx), sync: Some(rx), update: Some(up_rx), ..App::default() };
        app.restore_session();
        Ok(Box::new(app))
    }))
}

#[cfg(test)]
mod moving {
    use super::*;
    #[test]
    fn custom_type_keeps_its_references_paired() {
        let h = History::with(History::default().now);
        let mut tab = Tab::new();
        tab.custom = Some(Custom { name: "x".into(), seed: sprite::flat(&h), h });
        let pairs = |t: &mut Tab| { let mut v: Vec<(u32, u32)> = t.seed().into_iter().zip(sprite::flat(t.history())).collect(); v.sort(); v };
        let before = pairs(&mut tab);
        move_cell(&mut tab, (0, 1), (3, 2));
        assert_eq!(pairs(&mut tab), before);
        assert_eq!(tab.history().now[3][2], Some(0xFFFAC1));
    }
}

#[cfg(test)]
mod backups {
    use super::*;
    #[test]
    fn second_backup_keeps_the_original() {
        let dir = std::env::temp_dir().join(format!("azu-inject-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let swf = dir.join("a.swf");
        std::fs::write(&swf, "original").unwrap();
        backup(&swf).unwrap();
        std::fs::write(&swf, "inyectado").unwrap();
        backup(&swf).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("a.swf.bak")).unwrap(), "original");
        assert_eq!(std::fs::read_to_string(dir.join("a.swf.bak2")).unwrap(), "inyectado");
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
mod keys {
    #[test]
    fn arrows_skip_empty_cells() {
        let mut g = [[Some(1); 6]; 6];
        (g[0][0], g[0][4], g[0][5]) = (None, None, None);
        assert_eq!(super::step(&g, (0, 3), 0, 1), (0, 1));
        assert_eq!(super::step(&g, (0, 1), 0, 5), (0, 3));
        assert_eq!(super::step(&g, (0, 1), 1, 0), (1, 1));
    }
}
