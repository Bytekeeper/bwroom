//! Shows a replay as the original draws it.
//! Native: bw-viewer [--mute] [<data-dir>...] <replay> [start-frame], where a data dir holds the
//! classic archives or is a remastered install. In a browser, the game's files are dropped or
//! chosen on the page, since they must not be shipped with it.
#[cfg(target_arch = "wasm32")]
mod folder;
mod sound;
#[cfg(target_arch = "wasm32")]
mod storage;
mod viewer;

use bw_formats::game_data::DataFiles;
use bw_formats::mpq::Archive;
use bw_formats::replay::is_remastered;
use eframe::egui;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use viewer::{NEEDS_REMASTERED, Viewer};

type Files = Rc<RefCell<HashMap<String, Vec<u8>>>>;
type Remastered = Rc<RefCell<Option<HashMap<String, Vec<u8>>>>>;

/// The files a user has given so far. Browsers deliver the bytes later, so they are filled in
/// from background tasks.
#[derive(Default)]
struct Dropped {
    /// Archives and replays by lower-case name.
    files: Files,
    /// True while files stored in the browser are being read back.
    restoring: Rc<Cell<bool>>,
    /// The files copied out of a remastered install, until the viewer takes them.
    remastered: Remastered,
    /// How far reading the install is, or why it failed.
    install_status: Rc<RefCell<Option<String>>>,
}

enum App {
    Waiting(Dropped, Option<String>),
    /// The files hold replays given while viewing, until their bytes arrive.
    Viewing(Box<Viewer>, Dropped),
}

const ARCHIVES: [&str; 3] = ["patch_rt.mpq", "broodat.mpq", "stardat.mpq"];

/// The files a dialog offers: on the start screen the archives too, later only replays.
const START_FILES: &[&str] = &["rep", "mpq"];
const VIEWING_FILES: &[&str] = &["rep"];

/// Keeps a dropped or chosen file; a newer replay replaces one still waiting, for example for
/// the remastered install.
fn store(files: &Files, name: String, bytes: Vec<u8>) {
    #[cfg(target_arch = "wasm32")]
    if ARCHIVES.contains(&name.as_str()) {
        // A copy outside the program's memory, which can move while the browser stores it.
        let copy = js_sys::Uint8Array::from(&bytes[..]);
        let name = name.clone();
        wasm_bindgen_futures::spawn_local(async move { storage::save(&name, copy).await });
    }
    let mut files = files.borrow_mut();
    if name.ends_with(".rep") {
        files.retain(|n, _| !n.ends_with(".rep"));
    }
    files.insert(name, bytes);
}

/// Copies what the viewer needs out of a remastered install folder that a page was given.
#[cfg(target_arch = "wasm32")]
fn read_install(
    remastered: Remastered,
    status: Rc<RefCell<Option<String>>>,
    ctx: egui::Context,
    files: folder::FolderFiles,
) {
    let source = match folder::BrowserSource::new(files) {
        Ok(source) => source,
        Err(e) => {
            *status.borrow_mut() = Some(e);
            ctx.request_repaint();
            return;
        }
    };
    *status.borrow_mut() = Some("Reading the remastered install…".into());
    wasm_bindgen_futures::spawn_local(async move {
        let progress = |done: usize, total: usize| {
            if done.is_multiple_of(50) {
                *status.borrow_mut() = Some(format!(
                    "Reading the remastered install: {done} of {total} files…"
                ));
                ctx.request_repaint();
            }
        };
        let result = bw_formats::game_data::extract_remastered(&source, progress).await;
        match result {
            Ok(files) => {
                *status.borrow_mut() = None;
                let saving = storage::save_remastered(&files);
                *remastered.borrow_mut() = Some(files);
                ctx.request_repaint();
                saving.await;
            }
            Err(e) => {
                *status.borrow_mut() = Some(format!("Cannot read the remastered install: {e}"));
                ctx.request_repaint();
            }
        }
    });
}

/// Copies what the viewer needs out of a remastered install on the disk.
#[cfg(not(target_arch = "wasm32"))]
fn read_install_dir(dir: &std::path::Path) -> Result<HashMap<String, Vec<u8>>, String> {
    let source = bw_formats::casc::DirSource(dir.to_path_buf());
    bw_formats::casc::block_on(bw_formats::game_data::extract_remastered(
        &source,
        |_, _| {},
    ))
    .map_err(|e| format!("Cannot read the remastered install: {e}"))
}

impl Dropped {
    fn has(&self, name: &str) -> bool {
        self.files.borrow().contains_key(name)
    }

    fn has_archives(&self) -> bool {
        ARCHIVES.iter().all(|a| self.has(a))
    }

    fn has_remastered(&self) -> bool {
        self.remastered.borrow().is_some()
    }

    fn take_replay(&self) -> Option<Vec<u8>> {
        let mut files = self.files.borrow_mut();
        let name = files.keys().find(|n| n.ends_with(".rep"))?.clone();
        files.remove(&name)
    }

    fn has_replay(&self) -> bool {
        self.files.borrow().keys().any(|n| n.ends_with(".rep"))
    }

    /// A remastered replay waits until the install has been read, unless `have` says the
    /// viewer holds it already.
    fn replay_needs_remastered(&self, have: bool) -> bool {
        let files = self.files.borrow();
        !have
            && !self.has_remastered()
            && files
                .iter()
                .any(|(name, data)| name.ends_with(".rep") && is_remastered(data))
    }

    fn ready(&self) -> bool {
        self.has_replay()
            && (self.has_archives() || self.has_remastered())
            && !self.replay_needs_remastered(false)
    }

    fn start(&mut self) -> Result<Viewer, String> {
        let replay = self.take_replay().unwrap();
        let mut files = DataFiles::default();
        if self.has_archives() {
            let mut archives = Vec::new();
            for name in ARCHIVES {
                let data = self.files.borrow_mut().remove(name).unwrap();
                archives.push(Archive::from_bytes(data).map_err(|e| format!("{name}: {e}"))?);
            }
            files = DataFiles::from_archives(archives);
        }
        if let Some(remastered) = self.remastered.borrow_mut().take() {
            files.add_remastered(remastered);
        }
        Viewer::new(files, &replay, 50)
    }

    /// Reads back the game files an earlier visit stored in the browser.
    #[cfg(target_arch = "wasm32")]
    fn restore(&self, ctx: &egui::Context) {
        let (files, restoring, ctx) = (self.files.clone(), self.restoring.clone(), ctx.clone());
        let remastered = self.remastered.clone();
        restoring.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            for name in ARCHIVES {
                if let Some(bytes) = storage::load(name).await {
                    files.borrow_mut().entry(name.into()).or_insert(bytes);
                }
            }
            if let Some(stored) = storage::load_remastered().await {
                remastered.borrow_mut().get_or_insert(stored);
            }
            restoring.set(false);
            ctx.request_repaint();
        });
    }

    fn add(&self, file: std::sync::Arc<dyn egui::DroppedFile + Send + Sync>, ctx: &egui::Context) {
        let name = file
            .path()
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if !name.ends_with(".rep") && !ARCHIVES.contains(&name.as_str()) {
            return;
        }
        let files = self.files.clone();
        #[cfg(target_arch = "wasm32")]
        {
            let ctx = ctx.clone();
            wasm_bindgen_futures::spawn_local(async move {
                if let Ok(bytes) = file.bytes_async().await {
                    store(&files, name, bytes);
                    ctx.request_repaint();
                }
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = ctx;
            if let Ok(bytes) = file.bytes() {
                store(&files, name, bytes);
            }
        }
    }

    /// Opens the system's file dialog; the files arrive as if dropped.
    #[cfg(not(target_arch = "wasm32"))]
    fn choose(&self, _ctx: &egui::Context, extensions: &[&str]) {
        // Some installs and replays have upper-case extensions.
        let upper: Vec<String> = extensions.iter().map(|e| e.to_uppercase()).collect();
        let all: Vec<&str> = extensions
            .iter()
            .copied()
            .chain(upper.iter().map(|e| e.as_str()))
            .collect();
        let Some(paths) = rfd::FileDialog::new()
            .add_filter("game files and replays", &all)
            .pick_files()
        else {
            return;
        };
        for path in paths {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if let Ok(bytes) = std::fs::read(&path) {
                store(&self.files, name, bytes);
            }
        }
    }

    /// Clicks a file input; browsers allow that only shortly after the user clicked something.
    #[cfg(target_arch = "wasm32")]
    fn choose(&self, ctx: &egui::Context, extensions: &[&str]) {
        use eframe::wasm_bindgen::{JsCast, closure::Closure};
        let Some(input) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.create_element("input").ok())
            .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
        else {
            return;
        };
        input.set_type("file");
        input.set_multiple(true);
        let accept: Vec<String> = extensions.iter().map(|e| format!(".{e}")).collect();
        input.set_accept(&accept.join(","));
        let (files, ctx, chosen) = (self.files.clone(), ctx.clone(), input.clone());
        let on_change = Closure::once_into_js(move || {
            wasm_bindgen_futures::spawn_local(async move {
                let Some(list) = chosen.files() else {
                    return;
                };
                for file in (0..list.length()).filter_map(|i| list.get(i)) {
                    let Ok(buffer) =
                        wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await
                    else {
                        continue;
                    };
                    let bytes = js_sys::Uint8Array::new(&buffer).to_vec();
                    store(&files, file.name().to_lowercase(), bytes);
                    ctx.request_repaint();
                }
            });
        });
        input.set_onchange(Some(on_change.unchecked_ref()));
        input.click();
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn choose_install(&self, _ctx: &egui::Context) {
        let Some(dir) = rfd::FileDialog::new()
            .set_title("The remastered install folder")
            .pick_folder()
        else {
            return;
        };
        match read_install_dir(&dir) {
            Ok(files) => {
                *self.remastered.borrow_mut() = Some(files);
                *self.install_status.borrow_mut() = None;
            }
            Err(e) => *self.install_status.borrow_mut() = Some(e),
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn choose_install(&self, ctx: &egui::Context) {
        let (remastered, status) = (self.remastered.clone(), self.install_status.clone());
        let ctx = ctx.clone();
        folder::choose(move |files| read_install(remastered, status, ctx, files));
    }

    /// Lets a remastered install folder be dropped onto the page.
    #[cfg(target_arch = "wasm32")]
    fn listen_for_folders(&self, canvas: &web_sys::HtmlCanvasElement, ctx: &egui::Context) {
        let (remastered, status) = (self.remastered.clone(), self.install_status.clone());
        let ctx = ctx.clone();
        folder::listen_for_drops(
            canvas,
            Rc::new(move |files| {
                read_install(remastered.clone(), status.clone(), ctx.clone(), files)
            }),
        );
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        match self {
            App::Viewing(viewer, dropped) => {
                for file in ui.input(|i| i.raw.dropped_files.clone()) {
                    dropped.add(file, ui.ctx());
                }
                if std::mem::take(&mut viewer.open_clicked) {
                    dropped.choose(ui.ctx(), VIEWING_FILES);
                }
                if std::mem::take(&mut viewer.folder_clicked) {
                    dropped.choose_install(ui.ctx());
                }
                if !viewer.has_remastered()
                    && let Some(files) = dropped.remastered.borrow_mut().take()
                {
                    viewer.add_remastered(files);
                }
                if dropped.replay_needs_remastered(viewer.has_remastered()) {
                    viewer.error = Some(NEEDS_REMASTERED.into());
                } else if let Some(bytes) = dropped.take_replay() {
                    viewer.open_replay(&bytes);
                }
                if let Some(status) = dropped.install_status.borrow().as_ref() {
                    egui::Panel::bottom("install").show(ui, |ui| ui.label(status));
                }
                viewer.ui(ui)
            }
            App::Waiting(dropped, error) => {
                for file in ui.input(|i| i.raw.dropped_files.clone()) {
                    dropped.add(file, ui.ctx());
                }
                if dropped.ready() {
                    match dropped.start() {
                        Ok(viewer) => {
                            *self = App::Viewing(Box::new(viewer), std::mem::take(dropped));
                        }
                        Err(e) => *error = Some(e),
                    }
                    return;
                }
                egui::CentralPanel::default().show(ui, |ui| start_screen(ui, dropped, error));
            }
        }
    }
}

fn start_screen(ui: &mut egui::Ui, dropped: &Dropped, error: &Option<String>) {
    let mark = |done: bool| if done { "✔" } else { "…" };
    ui.heading("bwroom viewer");
    ui.label("Drop the game's files and a replay here, or choose them.");
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if ui.button("choose files…").clicked() {
            dropped.choose(ui.ctx(), START_FILES);
        }
        ui.label("the classic archives (exact for classic replays), and replays");
    });
    for name in ARCHIVES {
        ui.label(format!("    {} {name}", mark(dropped.has(name))));
    }
    ui.horizontal(|ui| {
        if ui.button("choose folder…").clicked() {
            dropped.choose_install(ui.ctx());
        }
        ui.label("or the remastered install folder (needed for remastered replays)");
    });
    ui.label(format!(
        "    {} the folder with .build.info and Data",
        mark(dropped.has_remastered())
    ));
    if let Some(status) = dropped.install_status.borrow().as_ref() {
        ui.label(format!("    {status}"));
    }
    ui.add_space(8.0);
    ui.label(format!("{} a replay (.rep)", mark(dropped.has_replay())));
    if dropped.replay_needs_remastered(false) {
        ui.colored_label(egui::Color32::YELLOW, NEEDS_REMASTERED);
    }
    if dropped.restoring.get() {
        ui.label("Reading the game files stored in this browser…");
    }
    #[cfg(target_arch = "wasm32")]
    {
        ui.add_space(8.0);
        ui.label("The game files stay stored in this browser after the first time.");
        if ui.button("Forget the stored game files").clicked() {
            dropped
                .files
                .borrow_mut()
                .retain(|n, _| n.ends_with(".rep"));
            *dropped.remastered.borrow_mut() = None;
            wasm_bindgen_futures::spawn_local(storage::forget());
        }
    }
    if let Some(e) = error {
        ui.colored_label(egui::Color32::RED, e.as_str());
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let usage = || -> ! {
        eprintln!("usage: bw-viewer [--mute] [<data-dir>... <replay> [start-frame]]");
        eprintln!("a data dir holds the classic archives or is a remastered install");
        std::process::exit(2);
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    // --mute starts without sound, for tests and unattended runs.
    let mute = args.iter().any(|a| a == "--mute");
    let args: Vec<&String> = args.iter().filter(|a| *a != "--mute").collect();
    let dirs: Vec<&std::path::Path> = args
        .iter()
        .map(|a| std::path::Path::new(a.as_str()))
        .take_while(|p| p.is_dir())
        .collect();
    let app = match &args[dirs.len()..] {
        [] if dirs.is_empty() => App::Waiting(Dropped::default(), None),
        [replay, rest @ ..] if rest.len() <= 1 && !dirs.is_empty() => {
            let mut files = DataFiles::default();
            for dir in &dirs {
                if dir.join(".build.info").exists() {
                    files.add_remastered(read_install_dir(dir).unwrap_or_else(|e| panic!("{e}")));
                } else {
                    let remastered = files;
                    files = DataFiles::open(dir).expect("cannot open archives");
                    files.add_remastered(remastered.take_remastered());
                }
            }
            let bytes = std::fs::read(replay).expect("cannot read replay");
            let volume = if mute { 0 } else { 50 };
            let mut viewer = Viewer::new(files, &bytes, volume).expect("cannot start the replay");
            if let Some(frame) = rest.first() {
                viewer.seek(frame.parse().expect("bad start frame"));
            }
            App::Viewing(Box::new(viewer), Dropped::default())
        }
        _ => usage(),
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]),
        ..Default::default()
    };
    eframe::run_native("bwroom viewer", options, Box::new(|_| Ok(Box::new(app))))
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast;
    wasm_bindgen_futures::spawn_local(async {
        let canvas = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("viewer"))
            .and_then(|c| c.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            .expect("the page has no canvas with id viewer");
        let page_canvas = canvas.clone();
        eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(move |cc| {
                    let dropped = Dropped::default();
                    dropped.restore(&cc.egui_ctx);
                    dropped.listen_for_folders(&page_canvas, &cc.egui_ctx);
                    Ok(Box::new(App::Waiting(dropped, None)))
                }),
            )
            .await
            .expect("cannot start the viewer");
    });
}
