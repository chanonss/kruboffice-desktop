//! The Quick Access Toolbar at the top left of every KrubOffice app, laid out the same way:
//!
//! `[AutoSave]` · Save · Undo ▾ · Redo · `[the app's own command]` · ⌄
//!
//! AutoSave shows only in an app that has it; the ▾ beside Undo opens the undo history; ⌄ at the
//! end opens the Customize menu. The bar stays on screen while File is open. Each app draws its
//! own buttons with these sizes and the drawings here.

use egui::{Color32, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, pos2, vec2};

/// A command button.
pub const BUTTON: egui::Vec2 = vec2(26.0, 24.0);
/// The undo-history arrow beside Undo.
pub const ARROW: egui::Vec2 = vec2(12.0, 24.0);
/// Space between buttons.
pub const GAP: f32 = 2.0;
/// Space after the AutoSave switch, before the first button.
pub const AFTER_AUTOSAVE: f32 = 8.0;

/// The commands every app's toolbar starts with, in order: only Undo and Redo (RIBBON.2, owner
/// 2026-12-06); Save and the rest come from the Customize menu.
pub const DEFAULTS: [&str; 2] = ["edit.undo", "edit.redo"];

/// A small downward chevron centred in `r` (the undo-history arrow and the Customize button).
pub fn chevron(p: &Painter, r: Rect, size: f32, ink: Color32) {
    let c = r.center();
    let (w, h) = (size * 0.5, size * 0.28);
    let pts: [Pos2; 3] = [pos2(c.x - w, c.y - h * 0.5), pos2(c.x, c.y + h * 0.5), pos2(c.x + w, c.y - h * 0.5)];
    p.add(Shape::line(pts.to_vec(), Stroke::new(1.4, ink)));
}

/// The Customize button at the end of the bar: ⌄, with the hover fill. Returns its response
/// (the app opens its menu from it).
pub fn customize_button(ui: &mut Ui, id: egui::Id, ink: Color32, hover: Color32) -> Response {
    let (r, _) = ui.allocate_exact_size(BUTTON, Sense::hover());
    let resp = ui.interact(r, id, Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, 4.0, hover);
    }
    chevron(ui.painter(), r, 11.0, ink);
    resp
}

/// Undo and its ▾ as one button: `add` draws both and returns their responses, and pointing at
/// either lights one shape behind the two. Undo still undoes; only the ▾ opens the history.
/// Returns Undo's response.
pub fn one_button(ui: &mut Ui, enabled: bool, hover: Color32, add: impl FnOnce(&mut Ui) -> (Response, Response)) -> Response {
    let behind = ui.painter().add(Shape::Noop);
    let (main, arrow) = add(ui);
    if !enabled || !(main.hovered() || arrow.hovered()) {
        return main;
    }
    let mut painter = ui.painter().clone();
    let face = main.rect.union(arrow.rect);
    if !hover.is_opaque() {
        // The half under the pointer has its own fill: a see-through one must not be laid twice.
        let rest = if main.hovered() { face.with_min_x(main.rect.max.x) } else { face.with_max_x(arrow.rect.min.x) };
        painter = painter.with_clip_rect(rest.intersect(ui.clip_rect()));
    }
    painter.set(behind, Shape::rect_filled(face, 4.0, hover));
    main
}

/// The undo-history arrow beside Undo: ▾ with the hover fill. Draw it inside [`one_button`].
pub fn history_arrow(ui: &mut Ui, id: egui::Id, enabled: bool, ink: Color32, disabled: Color32, hover: Color32) -> Response {
    let (r, _) = ui.allocate_exact_size(ARROW, Sense::hover());
    let resp = ui.interact(r, id, if enabled { Sense::click() } else { Sense::hover() });
    if resp.hovered() && enabled {
        ui.painter().rect_filled(r, 4.0, hover);
    }
    chevron(ui.painter(), r, 8.0, if enabled { ink } else { disabled });
    resp
}
