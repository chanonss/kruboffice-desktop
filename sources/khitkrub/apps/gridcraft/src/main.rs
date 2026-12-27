//! GridCraft desktop app.
//!
//! Usage: `gridcraft [--control <port> [--control-token <token>]] [--sample <name>] [files…]`
//!
//! `--control <port>` (or `GRIDCRAFT_CONTROL_PORT`) starts a localhost JSON-lines control
//! server: `{"id":1,"method":"ui.inspect","params":{}}` → `{"id":1,"ok":true,"result":…}`.
//! The first line of each connection must carry the token (`docs/control-protocol.md`).
//! See `gridcraft_ui_egui::control` and `docs/control-protocol.md` for the methods.
#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod animations;
#[cfg(target_os = "macos")]
mod apple_events;
mod control_server;
#[cfg(any(target_os = "windows", target_os = "macos", test))]
mod graphics;
mod logging;
mod opener;
mod print;
#[cfg(target_os = "macos")]
mod traffic_lights;

use std::cell::RefCell;
use std::rc::Rc;

use gridcraft_engine::Session;
use gridcraft_ui_egui::doc_windows::DocWindows;
use gridcraft_ui_egui::{Services, SheetApp};
use serde_json::json;

/// The files this copy of the app has open, and those of its other running copies (SAMEFILE.1).
type OpenFiles = Rc<RefCell<krub_open_files::OpenFiles>>;

/// The app, its native window per workbook window, the open files, and (macOS) the menu bar and
/// Finder events.
struct App(SheetApp, DocWindows, Option<OpenFiles>, #[cfg(target_os = "macos")] MenuBar, #[cfg(target_os = "macos")] fmv_macos_events::Inbox);

/// The macOS menu bar (`None` when AppKit refused it, or `GRIDCRAFT_NO_NATIVE_MENU` is set) and
/// the shortcuts it takes from the windows.
#[cfg(target_os = "macos")]
struct MenuBar(Option<krub_mac_menu::MacMenu>, MenuKeys);

#[cfg(target_os = "macos")]
#[derive(Clone, Default)]
struct MenuKeys(std::sync::Arc<std::sync::Mutex<krub_mac_menu::Keys>>);

#[cfg(target_os = "macos")]
impl MenuKeys {
    fn with(&self, f: impl FnOnce(&mut krub_mac_menu::Keys)) {
        f(&mut self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
    }
}

/// Every workbook window gets its keys back: `raw_input_hook` runs for the first window only.
#[cfg(target_os = "macos")]
impl eframe::ViewportHooks for MenuKeys {
    fn raw_input(&self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.with(|keys| keys.feed(raw));
    }
}

impl App {
    /// Show the workbooks other copies of the app were asked to open, and list the ones open here.
    fn share_open_files(&mut self) {
        let Some(open) = &self.2 else { return };
        let requested = open.borrow().requested();
        for path in requested {
            self.0.show_requested(&path.to_string_lossy());
        }
        open.borrow_mut().set(self.0.session.documents().iter().filter_map(|d| d.path.as_deref()).map(std::path::Path::new));
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        #[cfg(target_os = "macos")]
        {
            // In line with the one bar's tabs and buttons (AppKit puts them higher).
            traffic_lights::centre_at(f64::from(gridcraft_ui_egui::ribbon::MAC_LIGHTS_CENTRE_Y));
            let MenuBar(menu, keys) = &mut self.3;
            if let Some(menu) = menu {
                keys.with(|keys| {
                    for picked in menu.picked(keys) {
                        gridcraft_ui_egui::mac_menu::act(&mut self.0, ctx, self.1.focused_viewport(), picked, keys);
                    }
                });
            }
            apple_events::poll(&self.4, &mut self.0, ctx);
        }
        self.share_open_files();
        self.0.logic(ctx);
        self.1.logic(&mut self.0, ctx);
        #[cfg(target_os = "macos")]
        if let Some(menu) = &mut self.3.0 {
            menu.show(gridcraft_ui_egui::mac_menu::bar(&self.0));
        }
        if ctx.input(|input| input.viewport().close_requested()) && self.0.printing.busy() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
    }
    /// Forwards raw input to the shared app, then opens every non-empty dropped file path as a workbook.
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.0.raw_input_hook(ctx, raw);
        // Files dropped on the window: images insert as cell-anchored pictures, others open as workbooks.
        for f in std::mem::take(&mut raw.dropped_files) {
            if let Some(p) = f.path().to_str().map(str::to_string).filter(|p| !p.is_empty()) {
                let lp = p.to_ascii_lowercase();
                if [".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp"].iter().any(|e| lp.ends_with(e)) {
                    self.0.run_or_alert("insert.picture", serde_json::json!({"path": p, "mode": "moveAndSize"}));
                } else {
                    self.0.open_path(&p);
                }
            }
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.1.show(&mut self.0, ui);
    }
    fn on_exit(&mut self) {
        print::finish_pending_jobs();
        gridcraft_engine::recovery::clean(&self.0.session);
        save_prefs(&self.0);
        // A ready update installs once the process has exited. The macOS exit below skips
        // dropping the app, so the helper is started here.
        self.0.start_pending_update();
        // macOS (#117): end the process here, before eframe tears the window down. AccessKit's
        // macOS adapter subclasses the window's content view and restores its class on teardown;
        // AppKit's Touch Bar support observes that view (KVO), so in the next display cycle
        // `-[_NSTouchBarFinderObservation invalidate]` throws "not registered" and the quit ends
        // in a crash report. eframe calls `on_exit` on every way of quitting (Quit/⌘Q, the Dock,
        // the close button, `app.quit`), and nothing after it is needed: the preferences are
        // saved and the log file is unbuffered. eframe does the same when it doesn't
        // run-and-return. `on_exit` only runs once the app exists, never on a failed start.
        #[cfg(target_os = "macos")]
        std::process::exit(0);
    }
}

/// The settings folder: preferences, logs and recovery copies. In portable mode it is
/// [`portable_dir`]; otherwise the platform's per-user folder.
fn config_dir() -> Option<std::path::PathBuf> {
    if let Some(dir) = portable_dir() {
        return Some(dir);
    }
    if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join("Library/Application Support/KhitKrub"))
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("KhitKrub"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
            .map(|c| c.join("khitkrub"))
    }
}

/// Portable mode (Windows, the portable zip): with a file named `portable` next to the
/// program, every setting lives in `data\KhitKrub` beside it instead of `%APPDATA%`, so the app
/// runs from a USB stick and leaves nothing on the computer. Each KrubOffice program has its own
/// folder under `data`, since the KrubOffice portable zip puts all three in one folder (the Start
/// Center reads them there). The installed version has no marker and is unchanged.
fn portable_dir() -> Option<std::path::PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    portable_dir_beside(exe.parent()?)
}

fn portable_dir_beside(program_dir: &std::path::Path) -> Option<std::path::PathBuf> {
    program_dir.join("portable").is_file().then(|| program_dir.join("data").join("KhitKrub"))
}

/// Runs without preferences (`GRIDCRAFT_NO_PREFS`, agents' test runs) neither read nor write
/// them, and keep no log file.
fn prefs_enabled() -> bool {
    std::env::var_os("GRIDCRAFT_NO_PREFS").is_none()
}

/// Where the log files live: `logs` in the settings folder, next to `ui.json` (see `logging`).
fn log_dir() -> Option<std::path::PathBuf> {
    Some(config_dir()?.join("logs"))
}

fn load_prefs(app: &mut SheetApp) {
    if !prefs_enabled() {
        return;
    }
    // First run (or a ui.json without a usable language): Thai, as on the web; English is one
    // click away.
    app.ui.language = gridcraft_ui_egui::i18n::Language::Th;
    // ...and its light or dark appearance (#239), until a theme is chosen and saved in ui.json.
    app.ui.system_theme = true;
    let Some(dir) = config_dir() else { return };
    if let Ok(b) = std::fs::read(dir.join("ui.json"))
        && let Ok(ui) = serde_json::from_slice::<gridcraft_ui_egui::UiState>(&b)
    {
        let saved = serde_json::from_slice(&b).ok().and_then(|v| gridcraft_ui_egui::i18n::saved_language(&v));
        let language = saved.unwrap_or(app.ui.language);
        app.ui = ui.at_startup();
        app.ui.language = language;
    }
    if let Ok(b) = std::fs::read(dir.join("prefs.json"))
        && let Ok(p) = serde_json::from_slice(&b)
    {
        app.session.prefs = p;
    }
}

fn save_prefs(app: &SheetApp) {
    if !prefs_enabled() {
        return;
    }
    let Some(dir) = config_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(b) = serde_json::to_vec_pretty(&app.ui) {
        let _ = std::fs::write(dir.join("ui.json"), b);
    }
    if let Ok(b) = serde_json::to_vec_pretty(&app.session.prefs) {
        let _ = std::fs::write(dir.join("prefs.json"), b);
    }
}

/// Read the system clipboard through the shared handle, creating it on first use.
fn read_clipboard<T>(
    handle: &RefCell<Option<arboard::Clipboard>>,
    read: impl FnOnce(&mut arboard::Clipboard) -> Result<T, arboard::Error>,
) -> Option<T> {
    let mut clipboard = handle.try_borrow_mut().ok()?;
    if clipboard.is_none() {
        *clipboard = arboard::Clipboard::new().ok();
    }
    read(clipboard.as_mut()?).ok()
}

/// Read a picture from the Wayland clipboard when `arboard` (PNG only) finds none.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
fn read_wayland_image() -> Option<image::RgbaImage> {
    use std::io::Read;
    use wl_clipboard_rs::paste::{ClipboardType, MimeType, Seat, get_contents, get_mime_types_ordered};

    const MAX_BYTES: u64 = 64 * 1024 * 1024;
    const MIMES: [&str; 6] = ["image/png", "image/jpeg", "image/gif", "image/webp", "image/bmp", "image/x-bmp"];
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return None;
    }
    let offered = get_mime_types_ordered(ClipboardType::Regular, Seat::Unspecified).ok()?;
    let mime = MIMES.into_iter().find(|m| offered.iter().any(|o| o == m))?;
    let (pipe, _) = get_contents(ClipboardType::Regular, Seat::Unspecified, MimeType::Specific(mime)).ok()?;
    let mut bytes = Vec::new();
    pipe.take(MAX_BYTES.saturating_add(1)).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MAX_BYTES {
        return None;
    }
    image::load_from_memory(&bytes).ok().map(image::DynamicImage::into_rgba8)
}

#[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
fn read_wayland_image() -> Option<image::RgbaImage> {
    None
}

/// Remember `picked`'s folder for the next save dialog of a new workbook.
fn remember_folder(last: &RefCell<Option<std::path::PathBuf>>, picked: &std::path::Path) {
    if let Some(dir) = picked.parent().filter(|d| !d.as_os_str().is_empty()) {
        *last.borrow_mut() = Some(dir.to_path_buf());
    }
}

fn services() -> Services {
    // Keep the owner alive: X11/Wayland serve clipboard data from this handle.
    let clipboard: Rc<RefCell<Option<arboard::Clipboard>>> = Rc::default();
    let (html_clipboard, text_clipboard, image_clipboard) = (clipboard.clone(), clipboard.clone(), clipboard.clone());
    // The folder of the workbook last opened or saved through a dialog, where a new workbook's
    // Save As opens.
    let last_folder: Rc<RefCell<Option<std::path::PathBuf>>> = Rc::default();
    let (opened_in, saved_in) = (last_folder.clone(), last_folder.clone());
    Services {
        copy_html: Some(Box::new(move |html, text| {
            let mut clipboard = clipboard.borrow_mut();
            if clipboard.is_none() {
                *clipboard = Some(arboard::Clipboard::new().map_err(|e| e.to_string())?);
            }
            clipboard.as_mut().ok_or("clipboard unavailable")?.set_html(html, Some(text)).map_err(|e| e.to_string())
        })),
        paste_html: Some(Box::new(move || read_clipboard(&html_clipboard, |clipboard| clipboard.get().html()))),
        paste_text: Some(Box::new(move || read_clipboard(&text_clipboard, |clipboard| clipboard.get_text()))),
        paste_image: Some(Box::new(move || {
            if let Some(image) = read_clipboard(&image_clipboard, |clipboard| clipboard.get_image())
                && let (Ok(w), Ok(h)) = (u32::try_from(image.width), u32::try_from(image.height))
                && let Some(rgba) = image::RgbaImage::from_raw(w, h, image.bytes.into_owned())
            {
                return Some(rgba);
            }
            read_wayland_image()
        })),
        pick_open: Some(Box::new(move || {
            rfd::FileDialog::new()
                .add_filter("Spreadsheets", &["xlsx", "xlsm", "xls", "xlsb", "ods", "csv", "tsv", "txt", "slk", "json"])
                .add_filter("Excel Workbook", &["xlsx", "xlsm"])
                .add_filter("Excel 97-2003 Workbook (import)", &["xls"])
                .add_filter("Excel Binary Workbook (data import)", &["xlsb"])
                .add_filter("OpenDocument Spreadsheet (data import)", &["ods"])
                .add_filter("CSV", &["csv"])
                .pick_file()
                .inspect(|p| remember_folder(&opened_in, p))
                .and_then(|p| p.to_str().map(str::to_string))
        })),
        pick_folder: Some(Box::new(|| rfd::FileDialog::new().pick_folder().and_then(|p| p.to_str().map(str::to_string)))),
        pick_picture: Some(Box::new(|| {
            rfd::FileDialog::new()
                .add_filter("Pictures (PNG, JPEG)", &["png", "jpg", "jpeg"])
                .pick_file()
                .and_then(|p| p.to_str().map(str::to_string))
        })),
        pick_save: Some(Box::new(move |suggested: &str| {
            let path = std::path::Path::new(suggested);
            // A saved workbook's own folder (the suggestion is a path in it), otherwise the folder
            // last used for a workbook in this window, so the dialog doesn't open somewhere else.
            let folder = path
                .parent()
                .filter(|d| !d.as_os_str().is_empty())
                .map(std::path::Path::to_path_buf)
                .or_else(|| last_folder.borrow().clone())
                .filter(|d| d.is_dir());
            let stem = path.file_stem().and_then(std::ffi::OsStr::to_str).unwrap_or("Book1").to_string();
            const IMAGE_TYPES: [(&str, &str); 4] = [
                ("PNG Image (.png)", "png"),
                ("SVG Image (.svg)", "svg"),
                ("JPEG Image (.jpg)", "jpg"),
                ("WebP Image (.webp)", "webp"),
            ];
            let raw_ext = path.extension().and_then(std::ffi::OsStr::to_str).map(str::to_ascii_lowercase);
            if let Some(img_ext) = raw_ext.as_deref()
                && let Some((label, x)) = IMAGE_TYPES.iter().find(|(_, x)| *x == img_ext)
            {
                let mut dialog = rfd::FileDialog::new().set_file_name(format!("{stem}.{x}")).add_filter(*label, &[*x]);
                if let Some(folder) = folder {
                    dialog = dialog.set_directory(folder);
                }
                return dialog.save_file().inspect(|p| remember_folder(&saved_in, p)).and_then(|p| p.to_str().map(str::to_string));
            }
            // The suggested name's type (an export asks for .pdf, .csv or .html) comes first.
            const TYPES: [(&str, &str); 5] = [
                ("Excel Workbook (.xlsx)", "xlsx"),
                ("Excel Macro-Enabled Workbook (.xlsm)", "xlsm"),
                ("CSV UTF-8 (.csv)", "csv"),
                ("Web Page (.html)", "html"),
                ("PDF (.pdf)", "pdf"),
            ];
            let ext = raw_ext.filter(|e| TYPES.iter().any(|(_, x)| x == e));
            let ext = ext.unwrap_or_else(|| "xlsx".to_string());
            let mut dialog = rfd::FileDialog::new().set_file_name(format!("{stem}.{ext}"));
            if let Some(folder) = folder {
                dialog = dialog.set_directory(folder);
            }
            for (label, x) in TYPES.iter().filter(|(_, x)| *x == ext).chain(TYPES.iter().filter(|(_, x)| *x != ext)) {
                dialog = dialog.add_filter(*label, &[*x]);
            }
            dialog.save_file().inspect(|p| remember_folder(&saved_in, p)).and_then(|p| p.to_str().map(str::to_string))
        })),
        open_url: Some(Box::new(|url: &str| open_with_system(url))),
        printers: Some(print::discover()),
        print_native: Some(print::submit()),
        ..Default::default()
    }
}

/// Opens a URL or file with the system's default application.
fn open_with_system(target: &str) {
    // Last line of defence behind `link.open` and the click prompt: the system only ever gets
    // http, https and mailto addresses.
    let gridcraft_engine::links::LinkKind::External(target) = gridcraft_engine::links::classify(target) else {
        log::warn!("refused to open {target:?}: only http, https and mailto links are opened");
        return;
    };
    // By absolute path where the platform has one (#2176): a bare `explorer` would be looked up
    // in the application's directory first.
    let env = |key: &str| std::env::var(key).ok();
    let (system_root, windir) = (env("SystemRoot"), env("windir"));
    let Some((program, arg)) = opener::opener_command(opener::Os::current(), &target, system_root.as_deref(), windir.as_deref()) else {
        log::warn!("refused to open {target:?}: it could be read as an option");
        return;
    };
    if let Err(e) = std::process::Command::new(&program).arg(&arg).spawn() {
        log::warn!("{} {arg}: {e}", program.display());
    }
}

fn icon() -> Option<egui::IconData> {
    // KhitKrub's own glass ค (the window, taskbar and Dock icon); the upstream GridCraft art is not used.
    let bytes = include_bytes!("../../../assets/app-icon/khitkrub-512.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    // Match KhianKrub's macOS icon: the artwork occupies 824/1024 of the icon canvas.
    #[cfg(target_os = "macos")]
    let img = {
        let artwork = image::imageops::resize(&img, 412, 412, image::imageops::FilterType::Lanczos3);
        let mut canvas = image::RgbaImage::new(512, 512);
        image::imageops::overlay(&mut canvas, &artwork, 50, 50);
        canvas
    };
    Some(egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() })
}

fn main() -> eframe::Result<()> {
    // A confined launcher run (`gridcraft_sandbox::launch_command`) comes before everything else:
    // it opens no window, writes no log, and becomes the program it confines.
    let raw: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if let Some(code) = gridcraft_sandbox::handle_args(&raw) {
        std::process::exit(code);
    }
    // First, so the panic hook and every start-up warning are recorded (`logging`).
    let logger = logging::install();
    // Commands catch their panics (`Session::execute`), but the default hook only prints to
    // standard error; this one sends every panic, caught or not, to the log file too, with a
    // backtrace when RUST_BACKTRACE is set.
    std::panic::set_hook(Box::new(|info| {
        let trace = std::backtrace::Backtrace::capture();
        let report = if trace.status() == std::backtrace::BacktraceStatus::Captured {
            format!("internal error: {info}\n{trace}")
        } else {
            format!("internal error: {info}")
        };
        // Standard error and the log file; standard error alone when RUST_LOG turned errors off.
        if log::log_enabled!(log::Level::Error) {
            log::error!("{report}");
        } else {
            // `eprintln!` panics on a broken stderr pipe, and a panic inside the panic hook aborts.
            let _ = std::io::Write::write_fmt(&mut std::io::stderr(), format_args!("gridcraft: {report}\n"));
        }
    }));
    let args: Vec<String> = std::env::args().skip(1).collect();
    // The restart helper a self-update spawns: it finishes the swap and relaunches, then exits.
    if let Some(done) = craft_update::self_update::finish(&gridcraft_ui_egui::UPDATE_APP, &std::env::args_os().skip(1).collect::<Vec<_>>()) {
        if let Err(e) = done {
            eprintln!("KhitKrub update helper failed: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("KhitKrub {}", gridcraft_ui_egui::APP_VERSION);
        return Ok(());
    }
    let mut control_port: Option<u16> = std::env::var("GRIDCRAFT_CONTROL_PORT").ok().and_then(|p| p.parse().ok());
    let mut control_token: Option<String> = std::env::var("GRIDCRAFT_CONTROL_TOKEN").ok();
    let mut sample: Option<String> = None;
    let mut files: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--control" => {
                i += 1;
                control_port = args.get(i).and_then(|p| p.parse().ok());
            }
            "--control-token" => {
                i += 1;
                control_token = args.get(i).cloned();
            }
            "--sample" => {
                i += 1;
                sample = Some(args.get(i).cloned().unwrap_or_else(|| "sales".into()));
            }
            a if a.starts_with("-psn_") => {}
            a => files.push(a.to_string()),
        }
        i += 1;
    }
    // The log file lives in the settings folder, next to the preferences; opened after the
    // arguments, so `--version` leaves no file behind. Records logged until now are written to it
    // first. Runs without preferences (agents' test runs) log to standard error only, so they
    // don't rotate away the user's own logs.
    if let Some(logger) = logger {
        match log_dir().filter(|_| prefs_enabled()) {
            Some(dir) => match logger.attach_dir(&dir) {
                Ok(path) => log::info!("KhitKrub {}, log file {}", gridcraft_ui_egui::APP_VERSION, path.display()),
                // Standard error only by now (`attach_dir` gave up on the file); unlike `eprintln!`, never panics.
                Err(e) => log::warn!("no log file: {e}"),
            },
            None => logger.no_file(),
        }
    }
    // A file another running copy has open is shown there, and this copy ends before it opens a
    // window when that was all it was started for (SAMEFILE.1).
    let mut open_files = config_dir().filter(|_| prefs_enabled()).and_then(|dir| krub_open_files::OpenFiles::start(&dir));
    if let Some(open) = &mut open_files
        && !files.is_empty()
    {
        files.retain(|f| !open.claim(std::path::Path::new(f)));
        if files.is_empty() && sample.is_none() {
            log::info!("already open in another window");
            return Ok(());
        }
    }
    let mut session = Session::new();
    if prefs_enabled() {
        session.recovery_dir = config_dir().map(|dir| dir.join("Recovery"));
    }
    if let Some(s) = &sample
        && let Err(e) = session.execute("file.new", json!({"sample": s}))
    {
        log::warn!("sample {s}: {e}");
    }
    let mut app = SheetApp::new(session, services());
    let open_files = open_files.map(|open| OpenFiles::new(open.into()));
    if let Some(open) = open_files.clone() {
        app.services.show_open_file = Some(Box::new(move |path| open.borrow().show_elsewhere(std::path::Path::new(path))));
    }
    app.open_default_pane();
    app.watch_desktop_theme();
    // No automatic update check: it would offer upstream GridCraft releases. KrubOffice will tell
    // people about new versions itself (kruboffice-desktop).
    let control_port = control_port;
    load_prefs(&mut app);
    app.session.system_day_month = gridcraft_ui_egui::system_dates::day_month();
    // Stamp the startup workbook's author from the persisted user name.
    if app.session.documents().is_empty() {
        app.session.new_workbook();
    }
    app.after_engine(); // Show warnings from the sample.
    // Files named on the command line (a double-click on Windows and Linux) open as File › Open
    // opens them: a password-protected one asks for its password, and errors are shown, not
    // only logged. Each replaces the untouched blank Book1, as a file opened from Finder does.
    for f in &files {
        app.open_path(f);
    }
    if app.session.recovery_dir.as_ref().is_some_and(|dir| gridcraft_engine::recovery::list(&app.session, dir).is_ok_and(|v| !v.is_empty())) {
        app.open_backstage(gridcraft_ui_egui::backstage::Page::Recover);
    }
    // Linux/BSD: Excel's layout — no window-manager title bar above ours; our title bar carries the
    // window controls. `GRIDCRAFT_SYSTEM_TITLEBAR=1` keeps the system frame.
    app.window_controls = cfg!(not(any(target_os = "macos", target_os = "windows"))) && std::env::var_os("GRIDCRAFT_SYSTEM_TITLEBAR").is_none();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("KhitKrub")
        .with_inner_size([1440.0, 900.0])
        .with_min_inner_size([640.0, 420.0])
        .with_app_id("ai.storyteller.gridcraft")
        .with_drag_and_drop(true)
        .with_decorations(!app.window_controls);
    if cfg!(target_os = "macos") {
        viewport = viewport.with_fullsize_content_view(true).with_titlebar_shown(false).with_title_shown(false);
    }
    if let Some(i) = icon() {
        viewport = viewport.with_icon(i);
    }
    let window_builder = viewport.clone();
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    #[cfg(target_os = "macos")]
    let menu_keys = MenuKeys::default();
    #[cfg(unix)]
    let mut options = options;
    #[cfg(target_os = "macos")]
    {
        options.viewport_hooks = Some(std::sync::Arc::new(menu_keys.clone()));
    }
    // Intel Macs: Metal's compiler aborts on wgpu's indirect-validation shaders (see graphics.rs).
    #[cfg(target_os = "macos")]
    graphics::configure_indirect_validation(&mut options, graphics::skips_indirect_validation(true, cfg!(target_arch = "x86_64")));
    // winit has no file drag-and-drop on Wayland (only on X11), so dropping files from the file
    // manager showed a "no" cursor. Run through XWayland when it's there; GRIDCRAFT_WAYLAND=1
    // keeps the native Wayland backend.
    #[cfg(all(unix, not(target_os = "macos")))]
    if std::env::var_os("DISPLAY").is_some_and(|d| !d.is_empty()) && std::env::var_os("GRIDCRAFT_WAYLAND").is_none() {
        options.event_loop_builder = Some(Box::new(|b| {
            use winit::platform::x11::EventLoopBuilderExtX11;
            b.with_x11();
        }));
    }
    // Before eframe creates the wgpu instance: Windows starts on DirectX 12, or OpenGL when
    // DirectX 12 has no GPU driver, and never touches Vulkan unless asked (see graphics.rs).
    #[cfg(target_os = "windows")]
    let backend_override = eframe::wgpu::Backends::from_env();
    #[cfg(target_os = "windows")]
    let (options, first_backends) = {
        let mut options = options;
        let backends = graphics::configure(&mut options, backend_override);
        (options, backends)
    };
    #[cfg(target_os = "windows")]
    let retry_options = options.clone();
    // Registered before the event loop starts, so it catches the Finder event that launched us as
    // well as later ones. Lives until the event loop returns; the app creator only borrows it.
    #[cfg(target_os = "macos")]
    let apple_events = apple_events::AppleEvents::install();
    #[cfg(target_os = "macos")]
    let apple_events = &apple_events;
    // The app waits here until a start gets as far as creating it; a start that fails before
    // (no graphics adapter, device or surface) leaves it here for the next attempt.
    let pending = std::cell::Cell::new(Some(app));
    let run = |options: eframe::NativeOptions| {
        eframe::run_native(
            "KhitKrub",
            options,
            Box::new(|cc| {
                let Some(mut app) = pending.take() else {
                    return Err("the app was already created".into());
                };
                if let Some(open) = &open_files {
                    let ctx = cc.egui_ctx.clone();
                    open.borrow().on_request(move || ctx.request_repaint());
                }
                app.glass = krub_glass::Glass::new(cc.wgpu_render_state.clone());
                app.services.animations_enabled = Some(animations::hook(&cc.egui_ctx));
                SheetApp::setup_context_for_language(&cc.egui_ctx, app.ui.dark, app.ui.language);
                if let Some(port) = control_port {
                    match control_server::start(port, control_token.clone(), cc.egui_ctx.clone()) {
                        Ok(rx) => app.control_rx = Some(rx),
                        Err(e) => log::error!("control channel on port {port}: {e}"),
                    }
                }
                #[cfg(target_os = "macos")]
                let menu = std::env::var_os("GRIDCRAFT_NO_NATIVE_MENU")
                    .is_none()
                    .then(|| krub_mac_menu::MacMenu::install(&cc.egui_ctx, gridcraft_ui_egui::mac_menu::bar(&app)))
                    .flatten();
                let windows = DocWindows::new(&mut app, window_builder.clone(), DocWindows::platform_quits_with_last_window());
                Ok(Box::new(App(
                    app,
                    windows,
                    open_files.clone(),
                    #[cfg(target_os = "macos")]
                    MenuBar(menu, menu_keys.clone()),
                    #[cfg(target_os = "macos")]
                    apple_events.connect(&cc.egui_ctx),
                )))
            }),
        )
    };
    let result = run(options);
    // A graphics error before the app existed: start once more with the other backend (eframe
    // reuses its event loop for the second run). Errors after that, or from winit, are returned.
    #[cfg(target_os = "windows")]
    if let Err(eframe::Error::Wgpu(e)) = &result
        && let Some(app) = pending.take()
        && let Some(backends) = graphics::fallback_backends(backend_override, first_backends)
    {
        log::error!("graphics: the renderer didn't start on {first_backends:?} ({e}); trying {backends:?}");
        pending.set(Some(app));
        let mut options = retry_options;
        graphics::configure_backends(&mut options, backends);
        return run(options);
    }
    result
}

#[cfg(test)]
mod packaging_tests {
    use gridcraft_engine::io::FileKind;

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_runtime_icon_has_a_transparent_margin() {
        let icon = super::icon().expect("the bundled icon decodes");
        assert_eq!((icon.width, icon.height), (512, 512));
        assert!(icon.rgba.as_chunks::<4>().0.iter().enumerate().all(|(i, pixel)| {
            let (x, y) = (i % 512, i / 512);
            (50..462).contains(&x) && (50..462).contains(&y) || pixel[3] == 0
        }));
        assert!(icon.rgba.as_chunks::<4>().0.iter().any(|pixel| pixel[3] != 0));
    }

    /// Portable mode: only a file named `portable` beside the program moves the settings into
    /// `data\KhitKrub` next to it.
    #[test]
    fn portable_marker_keeps_settings_beside_the_program() {
        let root = std::env::temp_dir().join(format!("khitkrub-portable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("portable")).unwrap();
        assert_eq!(super::portable_dir_beside(&root), None);
        std::fs::remove_dir_all(root.join("portable")).unwrap();
        std::fs::write(root.join("portable"), "").unwrap();
        assert_eq!(super::portable_dir_beside(&root), Some(root.join("data").join("KhitKrub")));
        let _ = std::fs::remove_dir_all(&root);
        if !cfg!(windows) {
            assert_eq!(super::portable_dir(), None);
        }
    }

    /// The text between `start` and `end` that follows each `marker` in `text`, sorted (e.g. the
    /// `xlsb` in `Classes\.xlsb\OpenWithProgids`).
    fn extensions(text: &str, marker: &str, start: &str, end: char) -> Vec<String> {
        let mut v: Vec<String> = text.split(marker).skip(1).filter_map(|s| s.split_once(start)?.1.split(end).next()).map(str::to_string).collect();
        v.sort();
        v
    }

    /// macOS Open With (`CFBundleDocumentTypes`) offers GridCraft for the same files as Windows
    /// Open with, and GridCraft opens each of them. #321 added `.xlsb` and `.ods` on Windows and
    /// Linux only.
    #[test]
    fn macos_and_windows_offer_the_same_file_types() {
        let plist = include_str!("../../../packaging/macos/Info.plist.in");
        let wxs = include_str!("../../../packaging/windows/gridcraft.wxs");
        let mac = extensions(plist, "<key>CFBundleTypeExtensions</key>", "<string>", '<');
        let win = extensions(wxs, "Key=\"Software\\Classes\\.", "", '\\');
        assert!(mac.iter().any(|e| e == "xlsx"), "Info.plist.in extensions not found: {mac:?}");
        assert_eq!(mac, win);
        for ext in &mac {
            assert!(FileKind::from_path(&format!("book.{ext}")).is_some(), "GridCraft doesn't open .{ext}");
        }
    }
}
