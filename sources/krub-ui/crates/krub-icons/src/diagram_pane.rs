//! The diagram pane KhianKrub and PhutKrub share (owner, 2026-12-22): Layout and Style, and Text
//! (which took over their SmartArt Text Panes). The app gives its layouts, colours and commands;
//! the text's lines, keys and buttons are here.

use egui::{Color32, Key, Rect, Response, Ui, pos2, vec2};

use crate::kit::{self, Colors, GAP, Pic, Pill, Tile};
use crate::table_pane::shown_styles;

/// The sub-panels, in the segmented control's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Layout,
    Text,
}

impl Tab {
    pub const ALL: [Tab; 2] = [Tab::Layout, Tab::Text];
}

/// The English names the module shows, for the apps' translation tables.
pub const NAMES: [&str; 10] =
    ["Layout and Style", "Text", "Items", "Diagram text", "Add", "Remove", "Promote", "Demote", "More Layouts", "More Colors"];

fn tab_id() -> egui::Id {
    crate::pane_ui::id("krub_diagram_tab")
}

/// Shows sub-panel `tab` next time (as a click on it does).
pub fn set_tab(ctx: &egui::Context, tab: Tab) {
    let i = Tab::ALL.iter().position(|t| *t == tab).unwrap_or(0);
    ctx.data_mut(|d| d.insert_persisted(tab_id(), i));
}

/// The segmented control; the sub-panel to show.
pub fn tabs(ui: &mut Ui, tr: &dyn Fn(&str) -> String) -> Tab {
    let segments = [("layout", "Layout and Style"), ("fontcolor", "Text")].map(|(icon, name)| crate::pane_ui::Segment { icon, label: tr(name) });
    let i = crate::pane_ui::segmented(ui, tab_id(), &segments, 0);
    Tab::ALL.get(i).copied().unwrap_or(Tab::Layout)
}

/// A section of the pane, open at first; its folding is kept under `key`.
pub fn section(ui: &mut Ui, key: &str, title: &str, add: impl FnOnce(&mut Ui)) {
    crate::pane_ui::section(ui, crate::pane_ui::id(("krub_diagram_section", key)), title, true, add);
}

/// Tiles in `columns` columns, a picture over a name; `draw` paints item `i` in its place. The one
/// clicked, unless it is the `current` one.
pub fn tiles(
    ui: &mut Ui,
    columns: usize,
    items: &[(usize, String)],
    current: Option<usize>,
    draw: &mut dyn FnMut(&Ui, Rect, usize),
) -> Option<usize> {
    let w = kit::col_w(ui, columns);
    let draw = std::cell::RefCell::new(draw);
    let mut picked = None;
    kit::grid(ui, |ui| {
        for (i, name) in items {
            let pic = |ui: &Ui, r: Rect, _: Color32| (*draw.borrow_mut())(ui, Rect::from_center_size(r.center(), vec2(44.0, 28.0)), *i);
            if Tile::new(name, Pic::Draw(&pic)).on(current == Some(*i)).width(w).show(ui).clicked() && current != Some(*i) {
                picked = Some(*i);
            }
        }
    });
    picked
}

/// The first of `names` as [`tiles`], three across, and a button called `more` for the app's menu
/// of them all when there are others.
pub fn gallery(
    ui: &mut Ui,
    names: &[String],
    current: Option<usize>,
    more: (&str, &str),
    draw: &mut dyn FnMut(&Ui, Rect, usize),
) -> (Option<usize>, Option<Response>) {
    let shown: Vec<(usize, String)> = shown_styles(names.len(), current).into_iter().filter_map(|i| Some((i, names.get(i)?.clone()))).collect();
    let picked = tiles(ui, 3, &shown, current, draw);
    let (icon, label) = more;
    let button = (names.len() > shown.len()).then(|| Pill::new(label).icon(icon).menu().show(ui));
    (picked, button)
}

/// The colours `colors` as a row of circles in `r`, as a colour tile's picture.
pub fn swatches(ui: &Ui, r: Rect, colors: &[Color32]) {
    crate::swatch::dots(ui, Rect::from_center_size(r.center(), vec2(r.width().min(60.0), 14.0)), colors);
}

/// What the person asked for in the text: about line `.0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// A new line after it (Enter, or Add).
    Add(usize),
    /// Without it (Backspace in an empty line, or Remove).
    Remove(usize),
    /// Up a level (Shift+Tab, or Promote).
    Promote(usize),
    /// Down a level (Tab, or Demote).
    Demote(usize),
}

/// This frame's changes in the text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// The line typed in.
    pub changed: Option<usize>,
    /// The line the keyboard left.
    pub left: Option<usize>,
    pub act: Option<Act>,
}

/// The diagram's text: a line for each item, set in by its level, and the buttons for the line last
/// typed in (`current`).
pub struct Outline<'a> {
    /// Tells this diagram's lines from another's.
    pub key: u64,
    /// The text of each line as shown; typing changes it here.
    pub texts: &'a mut [String],
    pub levels: &'a [u8],
    /// The line to put the keyboard in now; taken once done.
    pub focus: &'a mut Option<usize>,
    pub current: &'a mut Option<usize>,
    /// Whether the diagram can hold another line.
    pub can_add: bool,
}

impl Outline<'_> {
    pub fn show(self, ui: &mut Ui, tr: &dyn Fn(&str) -> String) -> Outcome {
        let mut out = Outcome::default();
        let n = self.texts.len();
        let c = Colors::of(ui);
        let hint = tr("Diagram text");
        let full = ui.available_width();
        for (i, text) in self.texts.iter_mut().enumerate() {
            let id = crate::pane_ui::id(("krub_diagram_line", self.key, i));
            // Deep levels stop moving in, so a line always has room.
            let inset = 14.0 * f32::from(self.levels.get(i).copied().unwrap_or(0).min(6));
            let was_empty = text.is_empty();
            let had_focus = ui.memory(|m| m.focused() == Some(id));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let (r, _) = ui.allocate_exact_size(vec2(inset + 14.0, kit::FIELD_H), egui::Sense::hover());
                let (size, ink) = if *self.current == Some(i) { (3.0, c.gold_border) } else { (2.0, c.muted) };
                ui.painter().circle_filled(pos2(r.right() - 9.0, r.center().y), size, ink);
                let r = kit::text_box(ui, id, &hint, &hint, text, full - inset - 14.0);
                if *self.focus == Some(i) {
                    r.request_focus();
                    r.scroll_to_me(None);
                    *self.focus = None;
                }
                if r.has_focus() || r.gained_focus() {
                    *self.current = Some(i);
                }
                if r.changed() {
                    out.changed = Some(i);
                }
                if r.has_focus() && was_empty && n > 1 && ui.input(|inp| inp.key_pressed(Key::Backspace)) {
                    out.act = Some(Act::Remove(i));
                }
                // Tab and Shift+Tab, read on the frame of the key itself: egui moves the focus back
                // for Shift+Tab one frame later. Shift is the one held with that key.
                let tab = ui.input(|inp| {
                    inp.events.iter().find_map(|e| match e {
                        egui::Event::Key { key: Key::Tab, pressed: true, modifiers, .. } => Some(modifiers.shift),
                        _ => None,
                    })
                });
                if let Some(shift) = tab.filter(|_| had_focus) {
                    out.act = Some(if shift { Act::Promote(i) } else { Act::Demote(i) });
                }
                if r.lost_focus() {
                    out.left = Some(i);
                    if ui.input(|inp| inp.key_pressed(Key::Enter)) && self.can_add {
                        out.act = Some(Act::Add(i));
                    }
                }
            });
        }
        ui.add_space(GAP);
        let at = self.current.filter(|i| *i < n);
        let last = n.saturating_sub(1);
        let w = kit::col_w(ui, 2);
        kit::grid(ui, |ui| {
            for (icon, name, live, act) in [
                ("plus", "Add", self.can_add, Act::Add(at.unwrap_or(last))),
                ("delete", "Remove", n > 1, Act::Remove(at.unwrap_or(last))),
                ("promote", "Promote", n > 0, Act::Promote(at.unwrap_or(last))),
                ("demote", "Demote", n > 0, Act::Demote(at.unwrap_or(last))),
            ] {
                if ui.add_enabled(live, |ui: &mut Ui| Pill::new(&tr(name)).icon(icon).width(w).show(ui)).clicked() {
                    out.act = Some(act);
                }
            }
        });
        out
    }
}
