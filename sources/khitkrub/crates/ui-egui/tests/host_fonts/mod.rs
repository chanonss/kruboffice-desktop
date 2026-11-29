//! For the suites that need the host's fonts (Arabic: the pinned test set has none without
//! `CRAFT_FONTS_DIR`), so they keep the production font setup instead of `common`'s.
//!
//! That setup scans the machine's fonts in the background. The frame after the scan finishes binds
//! the workbook's fonts, and that frame paints nothing, so a key press, copy or paste sent then is
//! dropped. Whether a test sent one then depended on how long the scan took on that machine.

use gridcraft_ui_egui::SheetApp;

/// Runs frames until the host font scan is over and its font rebind has settled. At most about a
/// minute (12 000 × 5 ms); the scan takes well under a second on a typical machine.
pub fn settle(h: &mut egui_kittest::Harness<'static, SheetApp>) {
    for _ in 0..12_000 {
        if gridcraft_ui_egui::fonts::scan_done() {
            break;
        }
        h.run_steps(1);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(gridcraft_ui_egui::fonts::scan_done(), "the host font scan finished");
    // The frame that binds the fonts, the one that skips its paint, and settling.
    h.run_steps(4);
}
