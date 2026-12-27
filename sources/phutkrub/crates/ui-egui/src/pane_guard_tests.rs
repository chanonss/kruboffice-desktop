//! The side panes draw with the controls and colours the three KrubOffice apps share
//! (`krub_icons::kit`), so one design holds in all of them (owner, 2026-12-22). A pane with a
//! colour of its own or a plain egui button fails here.
#![allow(clippy::unwrap_used)]

use std::path::Path;

/// Panes that still have plain colours or controls, and how many: they wait for the next rounds.
/// Never add to this list or raise a number; lower it as a pane moves over. (Numbers rose once, on
/// 2026-12-22, when the check began to count plain links, text boxes and folding headings.)
const NOT_YET: &[(&str, usize)] = &[];

/// A pane's source file, by its path in `src`.
fn is_pane(f: &str) -> bool {
    !f.contains("test") && (f.starts_with("panels") || matches!(f, "ribbon/side_panels.rs" | "ribbon/smartart.rs" | "ribbon/table.rs" | "sorter.rs"))
}

#[test]
fn the_panes_use_the_shared_controls_and_colours() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    if let Err(e) = krub_icons::pane_guard::check(&src, &is_pane, NOT_YET) {
        panic!("{e}");
    }
}

/// Every colour to choose is round (`krub_icons::swatch`), in the ribbon, the panes, the menus and
/// the dialogs (owner, 2026-12-23).
#[test]
fn every_colour_to_choose_is_round() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    if let Err(e) = krub_icons::pane_guard::check_swatches(&src) {
        panic!("{e}");
    }
}

/// Every row of a right-click menu has an icon (owner, 2026-12-25), or a check mark. Listed here:
/// names that are data, with a part of their line.
const WITHOUT_ICON: &[(&str, &str)] = &[
    // Spelling suggestions.
    ("canvas/context_menu.rs", "RichText::new(to)"),
    // The names of the layouts.
    ("canvas/context_menu.rs", "ui.button(n)"),
    // The names of the layouts.
    ("panels/thumbs.rs", "tl!(&n)"),
    // The button under the choices of Compress Pictures.
    ("ribbon/picture_format.rs", "Compress"),
    // Spelling suggestions.
    ("status.rs", "RichText::new(to)"),
];

#[test]
fn every_right_click_menu_row_has_an_icon() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    if let Err(e) = krub_icons::pane_guard::check_menus(&src, &[], WITHOUT_ICON) {
        panic!("{e}");
    }
}
