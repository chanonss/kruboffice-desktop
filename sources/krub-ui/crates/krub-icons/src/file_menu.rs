//! The menu the File button drops (owner, 2026-12-24), the same in every KrubOffice app: rows with
//! an icon, a name and a shortcut, and submenus. The app says which rows, and does what they say.

use egui::{Align2, Color32, FontId, Painter, Popup, Rect, Response, Shape, Stroke, Ui, Vec2, pos2, vec2};

use crate::compat::Role;
use crate::file_panel::Paint;
use crate::kit::Colors;

/// A row's least size, so the menu and its submenus are as wide in every app.
pub const ROW: Vec2 = vec2(236.0, 28.0);
/// The room of a row's icon.
const ICON: Vec2 = vec2(22.0, 20.0);

/// The menu under `button`, opened by a click on it, or by `open` (a key, a script). Returns
/// whether it shows, and what `add` returned.
pub fn show<R>(button: &Response, open: bool, add: impl FnOnce(&mut Ui) -> R) -> (bool, Option<R>) {
    let ctx = &button.ctx;
    // Not the button's own popup id: that one is its context menu's, which closes on a click.
    let id = button.id.with("file menu");
    if open {
        Popup::open_id(ctx, id);
    }
    let room = (ctx.content_rect().max.y - button.rect.max.y - 28.0).max(120.0);
    let shown = Popup::menu(button).id(id).show(|ui| scrolled(ui, room, add));
    (Popup::is_id_open(ctx, id), shown.map(|r| r.inner))
}

/// A small window scrolls the menu.
fn scrolled<R>(ui: &mut Ui, room: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.set_max_height(room);
    egui::ScrollArea::vertical().max_height(room).show(ui, add).inner
}

/// A row: `icon` (a name for `paint`), its name and its shortcut. A click closes the menu.
pub fn row(ui: &mut Ui, paint: Paint, icon: &str, label: &str, shortcut: &str) -> bool {
    row_with(ui, true, label, shortcut, |ui, r| coloured(ui, paint, r, icon))
}

/// [`row`], greyed out while there is nothing for it to act on.
pub fn row_if(ui: &mut Ui, live: bool, paint: Paint, icon: &str, label: &str, shortcut: &str) -> bool {
    row_with(ui, live, label, shortcut, |ui, r| coloured(ui, paint, r, icon))
}

/// A row with a picture `draw` paints.
pub fn row_with(ui: &mut Ui, live: bool, label: &str, shortcut: &str, draw: impl FnOnce(&Ui, Rect)) -> bool {
    entry(ui, live, label, shortcut, draw).clicked()
}

/// [`row_with`], for an app that says more about the row: its tip, its role for screen readers.
pub fn entry(ui: &mut Ui, live: bool, label: &str, shortcut: &str, draw: impl FnOnce(&Ui, Rect)) -> Response {
    ui.add_enabled_ui(live, |ui| {
        let atom = crate::compat::atom_id("file menu icon");
        let button = egui::Button::new((egui::Atom::custom(atom, ICON), label)).shortcut_text(shortcut).min_size(ROW).atom_ui(ui);
        if let Some(r) = button.rect(atom) {
            draw(ui, r);
        }
        button.response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, live, label));
        if button.response.clicked() {
            ui.close();
        }
        button.response
    })
    .inner
}

/// A row of Export: `label`, with a page in the format's `colour` and its `tag`, and the file
/// name's `ending` at the right.
pub fn format_row(ui: &mut Ui, colour: Color32, tag: &str, font: fn(f32) -> FontId, label: &str, ending: &str) -> bool {
    row_with(ui, true, label, ending, |ui, r| file_type(ui.painter(), Rect::from_center_size(r.center(), vec2(16.0, 20.0)), colour, tag, font))
}

/// A page with a folded corner in a file format's `colour`, and its `tag`.
pub fn file_type(p: &Painter, r: Rect, colour: Color32, tag: &str, font: fn(f32) -> FontId) {
    let fold = r.width() * 0.32;
    let (top, side) = (pos2(r.max.x - fold, r.min.y), pos2(r.max.x, r.min.y + fold));
    p.add(Shape::convex_polygon(vec![r.left_top(), top, side, r.right_bottom(), r.left_bottom()], colour, Stroke::NONE));
    let corner = vec![top, pos2(r.max.x - fold, r.min.y + fold), side];
    p.add(Shape::convex_polygon(corner, Color32::from_white_alpha(110), Stroke::NONE));
    let size = (r.width() * 0.36).clamp(5.0, 9.0);
    p.text(pos2(r.center().x, r.max.y - size * 0.75), Align2::CENTER_CENTER, tag, font(size), Color32::WHITE);
}

/// A row that opens a menu beside it.
pub fn submenu(ui: &mut Ui, live: bool, paint: Paint, icon: &str, label: &str, add: impl FnOnce(&mut Ui)) {
    submenu_entry(ui, live, paint, icon, label, add);
}

/// [`submenu`], returning its row. An empty `icon` leaves the icon's room empty.
pub fn submenu_entry(ui: &mut Ui, live: bool, paint: Paint, icon: &str, label: &str, add: impl FnOnce(&mut Ui)) -> Response {
    use egui::containers::menu::SubMenuButton;
    ui.add_enabled_ui(live, |ui| {
        let atom = crate::compat::atom_id("file menu icon");
        let button = crate::compat::right_arrow(egui::Button::new((egui::Atom::custom(atom, ICON), label)).min_size(ROW));
        let (resp, _) = SubMenuButton::from_button(button).ui(ui, |ui| {
            let room = (ui.ctx().content_rect().height() - 40.0).max(120.0);
            scrolled(ui, room, add);
        });
        resp.widget_info(|| egui::WidgetInfo::labeled(Role::Button, live, label));
        // The submenu button doesn't hand back its atoms' rects: the icon is its first, one button
        // padding in from the left.
        let left = resp.rect.left() + ui.spacing().button_padding.x;
        let r = Rect::from_min_size(pos2(left, resp.rect.center().y - ICON.y / 2.0), ICON);
        if !icon.is_empty() {
            coloured(ui, paint, r, icon);
        }
        resp
    })
    .inner
}

/// A line of text where there are no rows to show.
pub fn nothing(ui: &mut Ui, text: &str) {
    ui.add_enabled(false, egui::Button::new(text).min_size(ROW));
}

fn coloured(ui: &Ui, paint: Paint, r: Rect, icon: &str) {
    let ink = Colors::of(ui).icon;
    crate::tabler_colour::with_colour(ui.ctx(), true, || {
        paint(ui.painter(), Rect::from_center_size(r.center(), vec2(18.0, 18.0)), icon, ink);
    });
}

/// `name` with its middle cut out when it is longer than `most` characters, so its end shows.
pub fn shorten(name: &str, most: usize) -> String {
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= most {
        return name.to_string();
    }
    let end = most / 3;
    let start = most.saturating_sub(end + 1);
    chars.iter().take(start).chain(std::iter::once(&'…')).chain(chars.iter().skip(chars.len().saturating_sub(end))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_names_lose_their_middle() {
        assert_eq!(shorten("short.docx", 20), "short.docx");
        assert_eq!(shorten(&"ก".repeat(100), 20).chars().count(), 20);
        assert!(shorten(&format!("{}.docx", "a".repeat(60)), 20).ends_with(".docx"));
        assert_eq!(shorten("abc", 0), "…");
    }
}
