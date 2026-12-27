//! The macOS menu bar as AppKit sees it, on the main thread (`harness = false`): install it through
//! the real backend (`krub-mac-menu`) and read NSApp back. The Window menu must be NSApp's
//! `windowsMenu`: that is where macOS adds Move & Resize, Fill and Center, the targets of the system
//! window tiling shortcuts (Fn+Ctrl+arrows, Fn+F), and lists the open windows (#716).

#[cfg(target_os = "macos")]
fn main() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;

    let mtm = MainThreadMarker::new().expect("harness = false runs on the main thread");
    let nsapp = NSApplication::sharedApplication(mtm);
    nsapp.finishLaunching();

    let mut session = gridcraft_engine::Session::new();
    session.new_workbook();
    let mut app = gridcraft_ui_egui::SheetApp::new(session, Default::default());
    app.ui.language = gridcraft_ui_egui::i18n::Language::En;
    let ctx = egui::Context::default();
    let mut menu = krub_mac_menu::MacMenu::install(&ctx, gridcraft_ui_egui::mac_menu::bar(&app)).expect("AppKit takes the menus");

    let titles = || -> Vec<String> {
        let bar = nsapp.mainMenu().expect("a main menu");
        (0..bar.numberOfItems()).filter_map(|i| bar.itemAtIndex(i)?.submenu()).map(|m| m.title().to_string()).collect()
    };
    assert_eq!(titles(), ["KhitKrub", "File", "Edit", "View", "Insert", "Format", "Formulas", "Data", "Tools", "Window", "Help"]);
    let windows_menu = nsapp.windowsMenu().expect("AppKit knows the Window menu");
    let open = app.open_windows();
    assert_eq!(open.len(), 1, "one workbook window");
    let listed = (0..windows_menu.numberOfItems()).filter_map(|i| windows_menu.itemAtIndex(i)).any(|i| i.title().to_string() == open[0].label());
    assert!(listed, "the Window menu lists the open workbook");

    // The menus follow the interface's language.
    app.ui.language = gridcraft_ui_egui::i18n::Language::Th;
    menu.show(gridcraft_ui_egui::mac_menu::bar(&app));
    assert!(titles().contains(&"ไฟล์".to_string()), "{:?}", titles());

    println!("mac_menu_appkit: ok");
}

#[cfg(not(target_os = "macos"))]
fn main() {}
