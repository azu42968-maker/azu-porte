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
mod grid;
mod installer;
mod io;
mod lang;
mod palettes;
mod pcode;
mod prerenders;
mod preview;
mod schemes;
mod sprite;
mod spritetypes;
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

/// Un bloque de la barra con su título.
fn group(ui: &mut egui::Ui, title: &str, content: impl FnOnce(&mut egui::Ui)) {
    // solo se ve el bloque de la pestaña elegida; "Apply to" vale para todas
    let shown = ui.data(|d| d.get_temp::<u8>(egui::Id::new("ribbon"))).unwrap_or(0);
    let belongs = match title { "Type" | "Presets" => 0, "Generate" => 1, "Adjust" | "Swap" => 2, _ => shown };
    if belongs != shown { return; }
    egui::Frame::group(ui.style()).fill(ui.visuals().faint_bg_color).corner_radius(10).inner_margin(8).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(appearance::text2(), tr(title));
            content(ui);
        });
    });
}

/// Botones que aplican una herramienta al momento sobre el alcance elegido.
fn run(ui: &mut egui::Ui, h: &mut History, at: (Scope, (usize, usize), Mask, [bool; 6]), tools: &[(&str, Tool)]) {
    for &(name, tool) in tools {
        if ui.button(tr(name)).clicked() { apply_scoped(h, tool, at.0, at.1, &at.2, at.3); }
    }
}

/// Herramientas que después piden elegir celdas.
fn pick(ui: &mut egui::Ui, picking: &mut Option<(Tool, Option<(usize, usize)>)>, name: &str, tool: Tool) {
    let on = picking.is_some_and(|p| std::mem::discriminant(&p.0) == std::mem::discriminant(&tool));
    if ui.selectable_label(on, tr(name)).clicked() { *picking = (!on).then_some((tool, None)); }
}

struct App {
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
    outline: u32,
    svg: Option<String>,
    job: Option<std::sync::mpsc::Receiver<String>>,
    pending: Option<(std::path::PathBuf, std::path::PathBuf)>,
    target: u64,
    armed: bool,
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
}

impl Default for App {
    fn default() -> Self {
        Self { tabs: vec![Tab::new()], current: 0, selected: (0, 2), picking: None, tint: [78, 150, 171],
            intensity: 1.0, code: String::new(), status: String::new(), sprite: None, texture: None,
            shown: vec![], zoom: 1.0, outline: 0, svg: None, job: None, pending: None, target: 32, armed: false, locked: [false; 6], sync: None, update: None, notice: String::new(), fit: false, glow: None, renaming: None, scope: Scope::Row, marked: [[false; 6]; 6], gallery: None, type_name: String::new(), gamebanana: false, frames: vec![], frame: 0, playing: false, fps: 8, ticked: 0.0, cache: vec![], zip: None, names: vec![], skip: Default::default(), preview: Default::default(), look: Default::default(), dev_code: String::new(), team: 0 }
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

impl App {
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
        self.marked = Default::default();
    }

    /// Uno: sprite suelto. Varios: animación en orden natural.
    fn open_files(&mut self, mut paths: Vec<std::path::PathBuf>) {
        if let [p] = paths.as_slice() {
            if ziptools::is_swf(p) || p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
                if let Err(e) = self.open_zip(&p.clone()) { self.status = e; }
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
        self.show_frame(0);
    }

    /// Los SVG del ZIP como animación (hasta 500 cuadros).
    fn open_zip(&mut self, path: &std::path::Path) -> Result<(), String> {
        let files = ziptools::open(path)?;
        let mut names: Vec<std::path::PathBuf> = files.iter().filter(|f| ziptools::is_svg(&f.0)).map(|f| f.0.clone().into()).collect();
        anim::sort(&mut names);
        let total = names.len();
        let mut frames = vec![];
        let mut shown_names = vec![];
        for name in names.iter().take(500) {
            let Some((_, data)) = files.iter().find(|f| std::path::Path::new(&f.0) == name) else { continue };
            let text = String::from_utf8(data.clone()).map_err(|e| e.to_string())?;
            frames.push(anim::Frame { img: svg::raster(&text)?, svg: Some(text) });
            shown_names.push(name.to_string_lossy().into_owned());
        }
        if frames.is_empty() { return Err("El ZIP no tiene SVG".into()); }
        self.zip = Some(path.to_path_buf());
        self.names = shown_names;
        self.skip.clear();
        self.preview.over.clear();
        self.preview.reset();
        self.preview.open = true;
        self.play(frames);
        if total > 500 { self.status = format!("Vista previa: 500 de {total}; Export ZIP incluye todos"); }
        Ok(())
    }

    fn export_zip(&mut self) -> Result<String, String> {
        let path = self.zip.clone().ok_or("No hay ZIP abierto")?;
        let tab = &mut self.tabs[self.current];
        let (seed, now) = (tab.seed(), sprite::flat(tab.history()));
        if ziptools::is_swf(&path) {
            let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
            let out = swfshapes::recolor_over(&bytes, &seed, &now, &self.skip, &self.preview.over)?;
            return io::save("swf", out).map(|p| p.display().to_string()).map_err(|e| e.to_string());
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
        std::fs::copy(&target, target.with_extension("swf.bak")).map_err(|e| e.to_string())?;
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
            Ok(f) => { self.frames.clear(); self.zip = None; self.frame = 0; self.svg = f.svg; self.sprite = Some(f.img); self.shown.clear(); self.status.clear(); self.fit = true }
            Err(e) => self.status = e,
        }
    }

    fn rendered(&mut self) -> Option<image::RgbaImage> { self.paint(None) }

    /// `flip` cambia a propósito un color, para saber qué píxeles lo usan.
    fn paint(&mut self, flip: Option<usize>) -> Option<image::RgbaImage> {
        let mut img = self.sprite.clone()?;
        let tab = &mut self.tabs[self.current];
        let seed = tab.seed();
        let mut now = sprite::flat(tab.history());
        if let Some(c) = flip.and_then(|i| now.get_mut(i)) { *c ^= 0x808080; }
        match &self.svg {
            // en SVG se cambian los colores del texto antes de rasterizar
            Some(text) => img = {
                let over = self.zip.as_ref().and_then(|_| self.names.get(self.frame)).and_then(|n| self.preview.over.get(n));
                svg::raster(&sprite::recolor_svg_over(text, &seed, &now, over)).ok()?
            },
            None => sprite::recolor(&mut img, &seed, &now),
        }
        sprite::outline(&mut img, self.outline);
        Some(img)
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
        if let Some((dir, file)) = self.pending.clone() {
            ui.label(format!("{} → {}", file.display(), dir.display()));
            ui.horizontal(|ui| {
                if ui.button(tr("Confirm")).clicked() {
                    self.status = installer::install_file(&dir, &pcode::data_root(), &file).map_or_else(|e| e, |_| "Instalado".into());
                    self.pending = None;
                }
                if ui.button(tr("Cancel")).clicked() { self.pending = None; }
            });
        } else {
            let targets = pcode::targets(pcode::dev_mode());
            let target = targets.iter().find(|t| t.0 == self.target).map_or("", |t| t.1);
            if ui.checkbox(&mut self.gamebanana, tr("GameBanana build")).changed() { self.armed = false; }
            let root = self.root();
            let before = self.target;
            egui::ComboBox::from_label(tr("Target")).selected_text(target).show_ui(ui, |ui| {
                for &(n, name) in &targets { ui.selectable_value(&mut self.target, n, name); }
            });
            // al cambiar de destino hay que volver a confirmar
            if self.target != before { self.armed = false; }
            let used = pcode::installed(&root).iter().any(|i| i.1 == self.target);
            if used { ui.colored_label(ui.visuals().warn_fg_color, tr("This slot already has a color and will be replaced")); }
            let label = match (self.armed, used) {
                (false, _) => "Install palette",
                (true, false) => "Confirm install",
                (true, true) => "Confirm replace",
            };
            if ui.button(tr(label)).clicked() {
                if self.armed {
                    let palette = Box::new(self.tabs[self.current].palettes[0].clone());
                    self.run_change(installer::Change::Add(palette, self.target));
                }
                self.armed = !self.armed;
            }
            ui.menu_button(tr("Update Color Values"), |ui| {
                if ui.button(tr("Confirm")).clicked() { self.run_change(installer::Change::Update); ui.close_menu(); }
            });
            if pcode::dev_mode() { self.team_panel(ui); }
            ui.collapsing(tr("Installed"), |ui| {
                for (name, _) in pcode::installed(&root) {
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
                if ui.button(tr("Install pcode")).clicked() {
                    match (rfd::FileDialog::new().add_filter("pcode", &["pcode"]).pick_file(), game_dir()) {
                        (Some(file), Some(dir)) => self.pending = Some((dir, file)),
                        _ => self.status = "Instalación cancelada".into(),
                    }
                }
                if ui.button(tr("Restore backup")).clicked() {
                    if let Some(g) = game_dir() { self.status = installer::restore(&g, &pcode::data_root()).map_or_else(|e| e, String::from); }
                }
            });
        }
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
            });
        });
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        let id = egui::Id::new("ribbon");
        let mut ribbon = ui.data(|d| d.get_temp::<u8>(id)).unwrap_or(0);
        ui.horizontal(|ui| {
            for (i, name) in ["Palette", "Generate", "Adjust"].into_iter().enumerate() {
                ui.selectable_value(&mut ribbon, i as u8, tr(name));
            }
        });
        ui.data_mut(|d| d.insert_temp(id, ribbon));
        let (sel, k, locked) = (self.selected, f64::from(self.intensity), self.locked);
        let tint = u32::from_be_bytes([0, self.tint[0], self.tint[1], self.tint[2]]);
        let at = (self.scope, sel, self.marked, locked);
        let scope = &mut self.scope;
        let (type_name, status) = (&mut self.type_name, &mut self.status);
        let (tab, picking) = (&mut self.tabs[self.current], &mut self.picking);
        let (color, shading) = (&mut self.tint, &mut self.intensity);

        // fila 1: de dónde sale la paleta
        ui.vertical(|ui| {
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
            let h = tab.history();
            group(ui, "Presets", |ui| {
                for (title, list) in [("Game Schemes", GAME), ("Org Colors", ORG)] {
                    egui::ComboBox::from_id_salt(title).selected_text(tr(title)).show_ui(ui, |ui| {
                        for (name, code) in list {
                            if ui.selectable_label(false, *name).clicked() {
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
            });
            group(ui, "Generate", |ui| {
                run(ui, h, at, &[("Randomise", Tool::Randomise(k)), ("Auto Shade", Tool::AutoShade(k))]);
                pick(ui, picking, "Gradient", Tool::Gradient);
                ui.add(egui::Slider::new(shading, 0.0..=2.0).text(tr("Shading")));
            });
        });
        // fila 2: retoques sobre la paleta actual
        ui.vertical(|ui| {
            ui.menu_button(tr("Colour blindness"), |ui| {
                for (mode, name) in cvd::MODES.iter().enumerate() {
                    if ui.button(tr(name)).clicked() {
                        tab.history().edit(|r, _, rgb| if locked[r] { rgb } else { cvd::correct(rgb, mode) });
                        ui.close_menu();
                    }
                }
            });
            let h = tab.history();
            group(ui, "Apply to", |ui| {
                for (value, name) in [(Scope::Selected, "Selected"), (Scope::Row, "Row"), (Scope::All, "All")] {
                    ui.selectable_value(scope, value, tr(name));
                }
            });
            group(ui, "Adjust", |ui| {
                run(ui, h, at, &[("Hue −", Tool::Hue(-15.0)), ("Hue +", Tool::Hue(15.0)),
                    ("Bright −", Tool::Bright(-18.0 * k)), ("Bright +", Tool::Bright(18.0 * k)),
                    ("Grey", Tool::GreyCol), ("Grey All", Tool::GreyAll), ("Invert", Tool::Invert), ("Tint", Tool::Tint(tint))]);
                ui.color_edit_button_srgb(color);
            });
            group(ui, "Swap", |ui| {
                pick(ui, picking, "Rows", Tool::SwapRow);
                pick(ui, picking, "Cells", Tool::SwapCell);
            });
        });
    }

    fn grid(&mut self, ui: &mut egui::Ui) {
        let side = ((ui.available_width() - 150.0) / 6.0).min((ui.available_height() - 140.0) / 4.8).clamp(44.0, 104.0);
        let h = self.tabs[self.current].history();
        let pad = ((ui.available_width() - 110.0 - 6.0 * (side + 8.0)) / 2.0).max(0.0);
        ui.horizontal(|ui| { ui.add_space(pad); egui::Grid::new("grid").spacing([8.0, 8.0]).show(ui, |ui| {
            ui.label("");
            for (_, label) in COLS { ui.label(tr(label)); }
            ui.end_row();
            for (r, row) in ROWS.iter().enumerate() {
                ui.toggle_value(&mut self.locked[r], tr(row)).on_hover_text(tr("Lock row"));
                for c in 0..6 {
                    let Some(rgb) = h.now[r][c] else { ui.label(""); continue };
                    let width = if self.selected == (r, c) { 3.0 } else if self.marked[r][c] { 2.0 } else if self.picking.is_some_and(|p| p.1 == Some((r, c))) { 1.0 } else { 0.0 };
                    let cell = egui::Button::new("").fill(rgb32(rgb)).min_size(egui::vec2(side, side * 0.8))
                        .stroke(egui::Stroke::new(width, ui.visuals().strong_text_color()));
                    let response = ui.add(cell).on_hover_text(format!("#{rgb:06X}"));
                    fx::cell(ui, &response, rgb32(rgb), self.selected == (r, c));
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
            if ui.button(tr("Image")).clicked() { self.status = extras::save_image(h); }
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
                if ui.button(tr(if ziptools::is_swf(&path) { "Export SWF" } else { "Export ZIP" })).clicked() { self.status = self.export_zip().unwrap_or_else(|e| e); }
                if ziptools::is_swf(&path) {
                    for (label, changed) in [("Changed SVG", true), ("Original SVG", false)] {
                        if ui.button(tr(label)).clicked() { self.status = self.export_shapes(changed).unwrap_or_else(|e| e); }
                    }
                    if ui.button(tr("Inject into SWF")).clicked() { self.status = self.inject().unwrap_or_else(|e| e); }
                }
                if ui.button(tr(if ziptools::is_swf(&path) { "SWF colours" } else { "ZIP colours" })).clicked() {
                    match ziptools::open(&path) {
                        Ok(files) => { ui.ctx().copy_text(ziptools::colors(&files)); self.status = "Colores copiados".into(); }
                        Err(e) => self.status = e,
                    }
                }
            }
            if ui.button(tr("Clear")).clicked() { self.sprite = None; self.svg = None; self.texture = None; self.frames.clear(); self.zip = None; self.frame = 0; self.shown.clear(); }
        });
        ui.add(egui::Slider::new(&mut self.zoom, 0.05..=4.0).text(tr("Zoom")));
        if ui.button(tr("Fit")).clicked() { self.fit = true; }
        ui.add(egui::Slider::new(&mut self.outline, 0..=3).text(tr("Outline")));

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
        let slot = self.glow.filter(|&(r, c)| !grid::is_extra(r, c))
            .map(|(r, c)| (0..r * 6 + c).filter(|i| !grid::is_extra(i / 6, i % 6)).count());
        key.push(slot.map_or(0, |i| i as u32 + 1));
        // cada cuadro se pinta una vez; cualquier cambio de paleta vacía la caché
        if key != self.shown { self.cache.clear(); self.shown = key; }
        let at = if self.frames.is_empty() { 0 } else { self.frame };
        self.cache.resize(self.frames.len().max(1), None);
        if self.sprite.is_some() && self.cache[at].is_none() {
            if let Some(mut img) = self.rendered() {
                // el brillo es solo de la vista previa: no sale en Copy PNG
                if let Some(i) = slot {
                    let color = sprite::flat(self.tabs[self.current].history())[i];
                    if let Some(other) = self.paint(Some(i)) { sprite::glow(&mut img, &other, color); }
                }
                let size = [img.width() as usize, img.height() as usize];
                let pixels = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
                self.cache[at] = Some(ui.ctx().load_texture(format!("sprite{at}"), pixels, egui::TextureOptions::NEAREST));
            }
        }
        self.texture = self.sprite.as_ref().and(self.cache[at].clone());
        if self.zip.is_some() {
            let tab = &mut self.tabs[self.current];
            let (seed, now) = (tab.seed(), sprite::flat(tab.history()));
            let palette = preview::Palette { key: &self.shown, seed: &seed, now: &now };
            if let Some(click) = self.preview.show(ui.ctx(), &self.names, &self.frames, &mut self.skip, palette) {
                match click {
                    preview::Click::Show(i) => { self.playing = false; self.show_frame(i); }
                    preview::Click::Play(i) => { self.playing = true; self.show_frame(i); }
                }
                ui.ctx().request_repaint();
            }
        }
        if let (true, Some(t)) = (self.fit, &self.texture) {
            let (room, size) = (ui.available_size(), t.size_vec2());
            self.zoom = (room.x / size.x).min(room.y / size.y).clamp(0.05, 1.0);
            self.fit = false;
        }
        egui::ScrollArea::both().show(ui, |ui| match &self.texture {
            Some(t) => {
                ui.add(egui::Image::new((t.id(), t.size_vec2() * self.zoom)));
            }
            None => { ui.label(tr("Drop a PNG or SVG here")); }
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if let Some(msg) = self.sync.as_ref().and_then(|rx| rx.try_recv().ok()) {
            if !msg.is_empty() { self.status = msg; }
            self.sync = None;
        }
        if let Some(msg) = self.update.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.notice = msg;
            self.update = None;
        }
        if !ctx.wants_keyboard_input() {
            use egui::{Key, Modifiers};
            let (redo, undo) = ctx.input_mut(|i| (
                i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || i.consume_key(Modifiers::COMMAND, Key::Y),
                i.consume_key(Modifiers::COMMAND, Key::Z)));
            if redo { self.tabs[self.current].history().redo(); }
            if undo { self.tabs[self.current].history().undo(); }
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
                let (open, picked) = gallery.show(ctx);
                if open { self.gallery = Some(gallery); }
                if let Some(path) = picked { self.load(&path); }
            }
        }
        self.look.paint(ctx);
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
            fx::rise(ui, 0.16);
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
                0 => self.picker(ui),
                1 => self.share(ui),
                2 => self.install_panel(ui),
                _ => self.settings(ui),
            });
        });
        egui::SidePanel::right("sprite").default_width(360.0).show(ctx, |ui| { fx::rise(ui, 0.32); self.sprite_panel(ui) });
        egui::CentralPanel::default().show(ctx, |ui| {
            fx::rise(ui, 0.25);
            self.toolbar(ui);
            ui.separator();
            egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| self.grid(ui));
        });
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]),
        ..Default::default()
    };
    eframe::run_native("Azu Modification", options, Box::new(|cc| {
        let ctx = cc.egui_ctx.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let msg = sync::run(&pcode::data_root())
                .map_or_else(|e| e, |n| if n > 0 { format!("{n} PreRenders nuevos") } else { String::new() });
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
        let ctx = cc.egui_ctx.clone();
        let (up_tx, up_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let msg = match updater::run() {
                Ok(Some(v)) => format!("Versión {v} lista: reinicia la app"),
                Ok(None) => String::new(),
                Err(e) => e,
            };
            let _ = up_tx.send(msg);
            ctx.request_repaint();
        });
        Ok(Box::new(App { look: appearance::Appearance::load(&cc.egui_ctx), sync: Some(rx), update: Some(up_rx), ..App::default() }))
    }))
}
