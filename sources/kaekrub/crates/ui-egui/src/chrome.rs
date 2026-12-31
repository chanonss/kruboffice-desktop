//! Window composition: the shell's title bar, mode bar, view rail, dock and page area.

use craft::ui::contract::{Bind, ShowContainer as _};
use craft::ui::popover::DropVeil;
use craft::ui::runtime::env::WindowKey;
use craft::ui::shell::{AppShell, Slot, TitleBar};

use crate::{PdfCraftApp, side_panels};

mod bar;
pub(crate) mod doc_tabs;
pub(crate) mod file;
pub(crate) mod glass;
mod mode_bar;
pub(crate) use mode_bar::find_in_document;
mod palette;
pub(crate) mod ribbon;
pub(crate) mod status_bar;
pub(crate) mod view_rail;

/// The top bar's height: the numbered tabs' row, the same in every KrubOffice app.
pub(crate) const TITLE_H: f32 = krub_icons::chrome::TITLE_H;
/// The ribbon's height: a row of capsules with the same room over and under it.
pub(crate) const RIBBON_H: f32 = krub_icons::chrome::CAPSULE_RIBBON_H;

/// Compose the window: title bar, mode bar, view rail and the dock, whose document panel holds the
/// pages.
///
/// The shell carries out every screen-mode change; the mode it ends the pass with goes back to the
/// app, which does the presentation work in one place.
pub(crate) fn shell(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    // KaeKrub: picking a Fill & Sign text or comment tool opens the right-hand panel once on its style controls (the
    // quick bar's); closed again, it stays closed until the tool goes and comes back.
    let style = app.active.is_some() && crate::hotbar::styled_tool_in_hand(app);
    if style && !app.style_controls_shown && !app.left_open() {
        app.set_left_open(true);
    }
    app.style_controls_shown = style;
    // Production's dialogs end with their buttons: no close x in the title row.
    craft::ui::dialog::set_close_button(ui.ctx(), false);
    let hidden = app.hidden_interface();
    // KaeKrub: the start page has no ribbon (`01-start`), so its row shows there only for the command palette.
    let modes_visible = !hidden.mode_bar(app.native_menu.is_some()) && (app.active.is_some() || app.palette_open);
    let window_ui = !hidden.window_ui;
    // KaeKrub: the status bar sits under the page area only, between the side panels, as KhianKrub's
    // (`side_panels::document_view` draws it); the shell's own full-width status slot stays empty.
    let status = false;
    let fallback_rail = window_ui && !status_bar_shown(app) && app.active.is_some();
    glass::begin(app, ui.ctx());
    let out = AppShell::new(WindowKey::main())
        .toast_alignment(egui::Align2::CENTER_BOTTOM)
        .screen_mode(Bind::given(app.screen_mode))
        // A presentation shows the page and nothing else, so no reveal brings the bars back.
        .allow_reveal(false)
        // macOS with a right-to-left system language puts the traffic lights at the right: the title bar mirrors
        // with them, Home beside the lights and the tabs reading from the right (production 4448ee940).
        .title_follows_lights(true)
        // KaeKrub: the bar and the ribbon are glass over the document, whose pages run on beneath them.
        .title_bar(|ui, _, app: &mut PdfCraftApp| glass::bar(app, ui, glass::TITLE, ui.max_rect(), title_bar))
        .top(Slot::new("modes").visible(modes_visible), |ui, _, app: &mut PdfCraftApp| {
            glass::bar(app, ui, glass::RIBBON, ui.max_rect(), mode_bar::show);
        })
        .start(
            Slot::new("view-rail-start").visible(fallback_rail && app.rail_side == craft::behavior::DockSide::Start),
            |ui, _, app: &mut PdfCraftApp| view_rail::show(app, ui),
        )
        .end(Slot::new("view-rail").visible(fallback_rail && app.rail_side == craft::behavior::DockSide::End), |ui, _, app: &mut PdfCraftApp| {
            view_rail::show(app, ui)
        })
        // KaeKrub: the KrubOffice status bar under the document (page, paper size, display and zoom).
        .status(status, |ui, _, app: &mut PdfCraftApp| status_bar::show(app, ui))
        .body(|ui, _, app: &mut PdfCraftApp| window_body(app, ui))
        .show(ui, app);
    file::show(app, ui);
    glass::keep_below(ui);
    // PLAN: assumed `set_screen_mode(&mut self, ScreenMode)` (pdf-shell-w8)
    app.set_screen_mode(out.screen_mode);
}

/// KaeKrub: whether the status bar shows (a document in a window that shows its controls). It holds the view controls
/// (page box, zoom, display) then, in place of the rail's column and the bar above the document.
pub(crate) fn status_bar_shown(app: &PdfCraftApp) -> bool {
    !app.hidden_interface().window_ui && app.active_ids().is_some() && !app.full_screen_document()
}

/// The dock, under the veil that shows files held over the window. Files dropped on the window open as
/// documents; the Combine files tab takes its own through its veil.
fn window_body(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    let mut dropped = None;
    let organize = app.active_ids().is_some_and(|(index, id)| {
        app.session.get(id).is_some_and(|doc| doc.allows_assembly()) && app.views.get(index).is_some_and(|view| view.organize)
    });
    let veil = DropVeil::new(tl!("Drop to open the files"));
    let veil = if organize { veil.positional() } else { veil };
    let _ = veil.show_with_files(ui, |ui, files| {
        if let Some(files) = files {
            dropped = Some(files.files.clone());
        }
        side_panels::dock(app, ui);
    });
    if let Some(files) = dropped
        && !app.combine_showing()
    {
        // While the page grid shows, it takes files dropped anywhere in the window: one let go off the grid goes
        // in after the last page, as there is no gap under the pointer to say where.
        let grid = app.active_ids().filter(|(_, id)| app.session.get(*id).is_some_and(|doc| doc.allows_assembly())).map(|(index, _)| index);
        match grid.and_then(|index| app.views.get_mut(index)).filter(|view| view.organize) {
            Some(view) => view.dropped_files = Some((usize::MAX, files)),
            None => {
                let ctx = ui.ctx().clone();
                app.open_dropped(&ctx, files);
            }
        }
    }
}

/// The title bar: KrubOffice's one bar (`chrome/bar.rs`), the right panel's button and the account circle. The window's
/// caption buttons are the bar's own.
fn title_bar(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    // KaeKrub: the author's initials end the bar, as KrubOffice's account circle; a click opens Preferences.
    let author = app.comment_prefs.author.clone();
    let avatar_clicked = std::cell::Cell::new(false);
    let right_toggle_cmd = std::cell::Cell::new(None);
    let swapped = crate::side_panels::panels_swapped(app);
    let right_panel_shown = if swapped { app.right().is_some() } else { app.left_open() };
    // KaeKrub: the bar is clear, over the glass it is drawn on.
    let out = TitleBar::new()
        .surface(craft::ui::style::SurfaceKind::Clear)
        .trailing(|ui, _| {
            ui.horizontal_centered(|ui| {
                // KaeKrub: keep the trailing strip identical to KhianKrub, KhitKrub and PhutKrub
                // (right panel toggle + gold profile avatar only; Help/Theme/Settings live in File/Options).
                if let Some(cmd) = bar::panel_toggle_button(ui, true, swapped, right_panel_shown) {
                    right_toggle_cmd.set(Some(cmd));
                }
                if bar::avatar(ui, &author) {
                    avatar_clicked.set(true);
                }
            });
        })
        .show(ui, |ui, _| {
            // KaeKrub: KrubOffice's one bar (`chrome/bar.rs`); the File button holds the File menu.
            bar::show(app, ui);
        })
        .output;
    if let Some(cmd) = right_toggle_cmd.get() {
        app.run_command(&ctx, cmd);
    }
    if avatar_clicked.get() {
        app.run_command(&ctx, "app.preferences");
    }
    if out.close_requested {
        app.request_quit(&ctx);
    }
}

/// What the rail shows under the page box: the page count, or, when the current page's label is
/// not its physical number (front matter numbered i, ii, …), its position as "3/180" (#2834).
fn page_position(current: usize, count: usize, label: &str) -> String {
    let number = current.saturating_add(1).to_string();
    if label.is_empty() || label == number || current >= count { count.to_string() } else { format!("{number}/{count}") }
}

#[cfg(test)]
mod page_position_tests {
    use super::page_position;

    #[test]
    fn position_shows_only_when_the_label_is_not_the_page_number() {
        assert_eq!(page_position(0, 180, "i"), "1/180");
        assert_eq!(page_position(2, 180, "1"), "3/180");
        assert_eq!(page_position(2, 180, "3"), "180");
        assert_eq!(page_position(2, 180, ""), "180");
        assert_eq!(page_position(0, 0, "i"), "0");
        assert_eq!(page_position(usize::MAX, 3, "x"), "3");
    }
}
