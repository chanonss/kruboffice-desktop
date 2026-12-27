//! The Selection pane, the same in every KrubOffice app (owner, 2026-12-22): the objects,
//! front-most first with groups opened out, and an Arrange section. Click to select (Ctrl toggles,
//! Shift selects a run), the arrows move through the list, the padlock locks. An app that can also
//! hides (the eye), renames (double-click or F2) and restacks by dragging. The app gives its
//! objects as [`Row`]s and runs the [`Action`]s.

use std::collections::HashSet;

use egui::{CornerRadius, FontId, Id, Key, Popup, Rect, Response, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};

use crate::compat::Role;
use crate::kit::{self, Colors, Pill};

pub const ROW_H: f32 = 28.0;
const INDENT: f32 = 14.0;

/// The English names the module shows, for the apps' translation tables.
pub const NAMES: [&str; 17] = [
    "Show All",
    "Hide All",
    "Show",
    "Hide",
    "Lock",
    "Unlock",
    "Expand",
    "Collapse",
    "Rename",
    "Arrange",
    "Bring to Front",
    "Bring Forward",
    "Send to Back",
    "Send Backward",
    "Group",
    "Ungroup",
    "Delete",
];

/// One object.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    /// What the app knows the object by; the actions carry it.
    pub key: u64,
    pub name: String,
    pub depth: usize,
    pub group: bool,
    pub hidden: bool,
    /// Drawn faint: in a hidden group.
    pub dimmed: bool,
    pub locked: bool,
    pub selected: bool,
    pub parent: Option<u64>,
}

/// What the app can do besides selecting, locking, ordering and deleting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caps {
    /// Several objects can be selected.
    pub many: bool,
    /// Show and hide.
    pub hide: bool,
    pub rename: bool,
    /// Restack by dragging.
    pub drag: bool,
    /// Group and Ungroup.
    pub group: bool,
}

/// What the Arrange section can do to the selection now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Can {
    pub order: bool,
    pub group: bool,
    pub ungroup: bool,
    pub delete: bool,
}

/// A move in the stacking order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Front,
    Forward,
    Backward,
    Back,
}

impl Order {
    /// The moves with their icons and names, as the Arrange grid shows them.
    const ALL: [(Order, &'static str, &'static str); 4] = [
        (Order::Front, "bring-to-front", "Bring to Front"),
        (Order::Forward, "bringForward", "Bring Forward"),
        (Order::Back, "send-to-back", "Send to Back"),
        (Order::Backward, "sendBackward", "Send Backward"),
    ];

    /// The command, the same in the three apps.
    pub fn command(self) -> &'static str {
        match self {
            Order::Front => "arrange.bringToFront",
            Order::Forward => "arrange.bringForward",
            Order::Backward => "arrange.sendBackward",
            Order::Back => "arrange.sendToBack",
        }
    }
}

/// What the person did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Select these; `toggle` turns the one object over, `add` keeps what is selected.
    Select {
        keys: Vec<u64>,
        toggle: bool,
        add: bool,
    },
    ShowAll,
    HideAll,
    Visible(u64, bool),
    Lock(u64, bool),
    Rename(u64, String),
    /// Dropped at this place among its siblings (0 is the back).
    Reorder(u64, usize),
    /// Of the object, or of the selection.
    Order(Order, Option<u64>),
    /// The selection.
    Group,
    Ungroup,
    Delete,
}

/// The pane's own state; nothing of it is in the document.
#[derive(Clone, Debug, Default)]
pub struct State {
    /// Groups folded shut.
    pub collapsed: HashSet<u64>,
    /// Object being renamed and the text typed so far.
    pub renaming: Option<(u64, String)>,
    rename_started: bool,
    /// Last row clicked without Shift (the start of a Shift+click run).
    pub anchor: Option<u64>,
    /// Row being dragged and the drop it would make: (index among siblings, line y).
    pub drag: Option<(u64, Option<(usize, f32)>)>,
    /// Document (by the app's number for it) the state above belongs to.
    owner: Option<u64>,
}

impl State {
    /// Ties the state to a document: objects' keys repeat between documents, so switching
    /// documents drops the pending rename, folds, anchor and drag.
    pub fn bind(&mut self, uid: u64) {
        if self.owner != Some(uid) {
            *self = State { owner: Some(uid), ..State::default() };
        }
    }

    fn rename(&mut self, row: &Row) {
        self.renaming = Some((row.key, row.name.clone()));
        self.rename_started = false;
    }
}

/// What the pane is drawn with.
struct Pane<'a> {
    rows: &'a [Row],
    caps: Caps,
    can: Can,
    st: &'a mut State,
    tr: &'a dyn Fn(&str) -> String,
    out: Vec<Action>,
}

/// Each row is a widget with an id of its own (keyboard focus sits on the selected row).
fn row_id(key: u64) -> Id {
    crate::pane_ui::id(("selection_pane_row", key))
}

/// The pane: the list (`rows` as shown, front-most first, without folded children), or `empty`
/// when there is nothing, then Arrange. Returns what the person did in this frame.
pub fn show(ui: &mut Ui, rows: &[Row], caps: Caps, can: Can, st: &mut State, empty: &str, tr: &dyn Fn(&str) -> String) -> Vec<Action> {
    let mut p = Pane { rows, caps, can, st, tr, out: Vec::new() };
    if caps.hide {
        let w = kit::col_w(ui, 2);
        kit::grid(ui, |ui| {
            if Pill::new(&tr("Show All")).icon("eye").width(w).show(ui).clicked() {
                p.out.push(Action::ShowAll);
            }
            if Pill::new(&tr("Hide All")).icon("eye-off").width(w).show(ui).clicked() {
                p.out.push(Action::HideAll);
            }
        });
        ui.add_space(4.0);
    }
    if rows.is_empty() {
        kit::caption(ui, empty);
    }
    p.list(ui);
    ui.add_space(6.0);
    let title = tr("Arrange");
    crate::pane_ui::section(ui, crate::pane_ui::id("selection_pane_arrange"), &title, true, |ui| p.arrange(ui));
    p.out
}

impl Pane<'_> {
    fn list(&mut self, ui: &mut Ui) {
        // The list has the keyboard while one of its rows has focus.
        let focused = ui.memory(|m| m.focused()).filter(|f| self.rows.iter().any(|r| row_id(r.key) == *f));
        if let Some(f) = focused {
            let filter = egui::EventFilter { tab: false, horizontal_arrows: true, vertical_arrows: true, escape: true };
            ui.memory_mut(|m| m.set_focus_lock_filter(f, filter));
        }
        let gap = std::mem::replace(&mut ui.spacing_mut().item_spacing.y, 2.0);
        let rows = self.rows;
        let rects: Vec<Rect> = rows.iter().enumerate().map(|(i, row)| self.row(ui, i, row)).collect();
        ui.spacing_mut().item_spacing.y = gap;
        self.dragging(ui, &rects);
        if let Some(f) = focused
            && self.st.renaming.is_none()
        {
            self.keys(ui, f);
        }
    }

    fn row(&mut self, ui: &mut Ui, i: usize, row: &Row) -> Rect {
        let c = Colors::of(ui);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::hover());
        let sense = if self.caps.drag { Sense::click_and_drag() } else { Sense::click() };
        let resp = ui.interact(r, row_id(row.key), sense);
        resp.widget_info(|| WidgetInfo::selected(Role::Button, true, row.selected, &row.name));
        if row.selected || resp.hovered() || resp.has_focus() {
            kit::face(ui, r, 14, &resp, row.selected);
        }
        let ink = if row.dimmed || row.hidden { c.muted } else { c.text };
        let x0 = r.left() + 8.0 + INDENT * row.depth.min(8) as f32;
        if row.group {
            self.fold(ui, row, Rect::from_center_size(pos2(x0 + 6.0, r.center().y), vec2(14.0, 14.0)));
        }
        let lock = Rect::from_center_size(pos2(r.right() - 16.0, r.center().y), vec2(16.0, 16.0));
        let eye = lock.translate(vec2(-24.0, 0.0));
        let right = if self.caps.hide { eye.left() } else { lock.left() } - 6.0;
        let name = Rect::from_min_max(pos2(x0 + 16.0, r.top() + 2.0), pos2(right.max(x0 + 17.0), r.bottom() - 2.0));
        if self.st.renaming.as_ref().is_some_and(|(k, _)| *k == row.key) {
            self.rename_box(ui, row, name);
        } else {
            let font = FontId::proportional(12.5);
            let text = egui::RichText::new(&row.name).font(font.clone()).color(ink);
            let g = egui::WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Truncate), name.width(), font);
            ui.painter().galley(pos2(name.left(), r.center().y - g.size().y / 2.0), g, ink);
        }
        let see = self.caps.hide && self.toggle(ui, row, eye, "eye", row.hidden, ["Hide", "Show"]);
        let hold = self.toggle(ui, row, lock, "lock", row.locked, ["Lock", "Unlock"]);
        if see {
            self.out.push(Action::Visible(row.key, row.hidden));
        } else if hold {
            self.out.push(Action::Lock(row.key, !row.locked));
        } else if self.caps.rename && resp.double_clicked() {
            self.st.rename(row);
        } else if resp.clicked() {
            let m = ui.input(|i| i.modifiers);
            self.click(i, m.command || m.ctrl, m.shift);
            ui.memory_mut(|m| m.request_focus(row_id(row.key)));
        }
        if self.caps.drag && resp.drag_started() {
            if !row.selected {
                self.select(row.key);
            }
            self.st.drag = Some((row.key, None));
        }
        self.menu(&resp, row);
        r
    }

    /// The chevron that folds a group.
    fn fold(&mut self, ui: &mut Ui, row: &Row, r: Rect) {
        let open = !self.st.collapsed.contains(&row.key);
        let resp = ui.interact(r, row_id(row.key).with("fold"), Sense::click());
        let label = format!("{} {}", (self.tr)(if open { "Collapse" } else { "Expand" }), row.name);
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
        let icon = if open { "chevron-down" } else { "chevron-right" };
        crate::paint_named(ui.painter(), r, icon, Colors::of(ui).muted, true, false);
        if resp.clicked() {
            if open {
                self.st.collapsed.insert(row.key);
            } else {
                self.st.collapsed.remove(&row.key);
            }
        }
    }

    /// The eye or the padlock at the end of a row, whose name says what a click does: `verbs` for
    /// off and on.
    fn toggle(&self, ui: &mut Ui, row: &Row, r: Rect, what: &'static str, on: bool, verbs: [&str; 2]) -> bool {
        let c = Colors::of(ui);
        let resp = ui.interact(r.expand(4.0), row_id(row.key).with(what), Sense::click());
        let label = format!("{} {}", (self.tr)(verbs[usize::from(on)]), row.name);
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
        let icon = match (what, on) {
            ("eye", false) => "eye",
            ("eye", true) => "eye-off",
            (_, true) => "lock",
            _ => "unlock",
        };
        let ink = if on || resp.hovered() { c.text } else { c.muted };
        crate::paint_named(ui.painter(), r, icon, ink, true, false);
        let clicked = resp.clicked();
        resp.on_hover_text(label);
        clicked
    }

    fn rename_box(&mut self, ui: &mut Ui, row: &Row, r: Rect) {
        let Some((_, mut buf)) = self.st.renaming.clone() else { return };
        let id = row_id(row.key).with("rename");
        ui.painter().rect_filled(r, CornerRadius::same(8), Colors::of(ui).surface);
        // pane_guard: the name is typed in its row, on the row's own face
        let edit = egui::TextEdit::singleline(&mut buf).id(id).frame(egui::Frame::NONE).font(FontId::proportional(12.5)).margin(vec2(4.0, 1.0));
        let resp = ui.put(r, crate::compat::centred(edit));
        if !self.st.rename_started {
            resp.request_focus();
            if let Some(mut s) = egui::TextEdit::load_state(ui.ctx(), id) {
                let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(buf.chars().count()));
                s.cursor.set_char_range(Some(all));
                s.store(ui.ctx(), id);
            }
            self.st.rename_started = true;
        }
        let (enter, esc) = ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
        if resp.lost_focus() || enter || esc {
            self.st.renaming = None;
            self.st.rename_started = false;
            if !esc && buf.trim() != row.name && !buf.trim().is_empty() {
                self.out.push(Action::Rename(row.key, buf.trim().to_string()));
            }
            ui.memory_mut(|m| m.request_focus(row_id(row.key)));
        } else {
            self.st.renaming = Some((row.key, buf));
        }
    }

    fn select(&mut self, key: u64) {
        self.out.push(Action::Select { keys: vec![key], toggle: false, add: false });
        self.st.anchor = Some(key);
    }

    fn click(&mut self, i: usize, ctrl: bool, shift: bool) {
        let Some(row) = self.rows.get(i) else { return };
        let from = self.st.anchor.and_then(|a| self.rows.iter().position(|r| r.key == a));
        match from {
            Some(a) if shift && self.caps.many => {
                // A run of rows of the same kind (top level, or inside groups) from the anchor to here.
                let top = row.parent.is_none();
                let run = self.rows.get(a.min(i)..=a.max(i)).unwrap_or(&[]);
                let keys = run.iter().filter(|r| r.parent.is_none() == top).map(|r| r.key).collect();
                self.out.push(Action::Select { keys, toggle: false, add: ctrl });
            }
            _ => {
                self.out.push(Action::Select { keys: vec![row.key], toggle: ctrl && self.caps.many, add: false });
                self.st.anchor = Some(row.key);
            }
        }
    }

    /// The insertion line among the dragged row's siblings, and the drop.
    fn dragging(&mut self, ui: &mut Ui, rects: &[Rect]) {
        let Some((dragged, _)) = self.st.drag else { return };
        let (pointer, released) = ui.input(|i| (i.pointer.interact_pos(), i.pointer.any_released() || !i.pointer.any_down()));
        let parent = self.rows.iter().find(|r| r.key == dragged).map(|r| r.parent);
        let target = pointer.zip(parent).and_then(|(p, parent)| drop_target(dragged, &sibling_blocks(self.rows, rects, parent), p.y));
        self.st.drag = Some((dragged, target));
        if let Some((_, y)) = target {
            let c = Colors::of(ui);
            let x = ui.min_rect().x_range();
            let s = Stroke::new(2.0, c.gold_border);
            ui.painter().hline(x, y, s);
            for x in [x.min, x.max] {
                ui.painter().vline(x, (y - 4.0)..=(y + 4.0), s);
            }
        }
        if released {
            self.st.drag = None;
            if let Some((index, _)) = target {
                self.out.push(Action::Reorder(dragged, index));
            }
        }
    }

    /// The keys while the list has focus.
    fn keys(&mut self, ui: &Ui, focused: Id) {
        let last = self.rows.len().saturating_sub(1);
        let now = self.rows.iter().position(|r| r.selected && row_id(r.key) == focused).or_else(|| self.rows.iter().position(|r| r.selected));
        let hit = |k| ui.input(|i| i.key_pressed(k));
        let to = if hit(Key::ArrowUp) {
            Some(now.map_or(0, |c| c.saturating_sub(1)))
        } else if hit(Key::ArrowDown) {
            Some(now.map_or(0, |c| (c + 1).min(last)))
        } else if hit(Key::Home) {
            Some(0)
        } else if hit(Key::End) {
            Some(last)
        } else {
            None
        };
        if let Some(r) = to.filter(|t| Some(*t) != now).and_then(|t| self.rows.get(t)) {
            self.select(r.key);
            ui.memory_mut(|m| m.request_focus(row_id(r.key)));
        }
        let mut picked = self.rows.iter().filter(|r| r.selected);
        if self.caps.rename
            && hit(Key::F2)
            && let (Some(one), None) = (picked.next(), picked.next())
        {
            self.st.rename(one);
        }
        if hit(Key::Escape) {
            ui.memory_mut(|m| m.surrender_focus(focused));
        }
    }

    /// The right-click menu of a row: the order, Rename, Show or Hide, Lock.
    fn menu(&mut self, resp: &Response, row: &Row) {
        Popup::context_menu(resp).show(|ui| {
            ui.set_min_width(180.0);
            for (order, icon, name) in Order::ALL {
                if item(ui, icon, &(self.tr)(name)) {
                    self.out.push(Action::Order(order, Some(row.key)));
                }
            }
            ui.separator();
            if self.caps.rename && item(ui, "pencil", &(self.tr)("Rename")) {
                self.st.rename(row);
            }
            if self.caps.hide && item(ui, if row.hidden { "eye" } else { "eye-off" }, &(self.tr)(if row.hidden { "Show" } else { "Hide" })) {
                self.out.push(Action::Visible(row.key, row.hidden));
            }
            if item(ui, if row.locked { "unlock" } else { "lock" }, &(self.tr)(if row.locked { "Unlock" } else { "Lock" })) {
                self.out.push(Action::Lock(row.key, !row.locked));
            }
        });
    }

    fn arrange(&mut self, ui: &mut Ui) {
        let can = self.can;
        let w = kit::col_w(ui, 2);
        ui.add_enabled_ui(can.order, |ui| {
            kit::grid(ui, |ui| {
                for (order, icon, name) in Order::ALL {
                    if Pill::new(&(self.tr)(name)).icon(icon).width(w).show(ui).clicked() {
                        self.out.push(Action::Order(order, None));
                    }
                }
            });
        });
        if self.caps.group {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = kit::GAP;
                if self.pill(ui, can.group, "group", "Group", w) {
                    self.out.push(Action::Group);
                }
                if self.pill(ui, can.ungroup, "ungroup", "Ungroup", w) {
                    self.out.push(Action::Ungroup);
                }
            });
        }
        let w = ui.available_width();
        if self.pill(ui, can.delete, "delete", "Delete", w) {
            self.out.push(Action::Delete);
        }
    }

    fn pill(&self, ui: &mut Ui, on: bool, icon: &str, name: &str, w: f32) -> bool {
        ui.add_enabled_ui(on, |ui| Pill::new(&(self.tr)(name)).icon(icon).width(w).show(ui).clicked()).inner
    }
}

/// An object's kind as words, to name one that has no name of its own: `RoundedRectangle` is
/// "Rounded Rectangle".
pub fn words(kind: &str) -> String {
    let mut out = String::new();
    for c in kind.chars() {
        if c.is_uppercase() && !out.is_empty() {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// A line of the right-click menu; a click closes it.
fn item(ui: &mut Ui, icon: &str, name: &str) -> bool {
    let clicked = kit::menu_item(ui, kit::Pic::Named(icon), name, false).clicked();
    if clicked {
        ui.close();
    }
    clicked
}

/// Each sibling of `parent`'s block (its row plus its shown children), top to bottom.
fn sibling_blocks(rows: &[Row], rects: &[Rect], parent: Option<u64>) -> Vec<(u64, Rect)> {
    let depth = parent.and_then(|p| rows.iter().find(|r| r.key == p)).map_or(0, |r| r.depth + 1);
    let mut out: Vec<(u64, Rect)> = Vec::new();
    // Whether the rows met now belong to the last block.
    let mut inside = false;
    for (row, rect) in rows.iter().zip(rects) {
        if row.parent == parent {
            out.push((row.key, *rect));
            inside = true;
        } else if row.depth <= depth {
            inside = false;
        } else if inside && let Some((_, r)) = out.last_mut() {
            *r = r.union(*rect);
        }
    }
    out
}

/// Where a dragged row would land: among the rows sharing its parent (`siblings`: each one's
/// block, the group's children included, top to bottom), the gap nearest `y`. Returns the index
/// among the siblings in the file's order (0 = back) and the y of the insertion line.
pub fn drop_target(dragged: u64, siblings: &[(u64, Rect)], y: f32) -> Option<(usize, f32)> {
    let others: Vec<&(u64, Rect)> = siblings.iter().filter(|(k, _)| *k != dragged).collect();
    let first = others.first()?;
    let gaps = std::iter::once(first.1.top()).chain(others.iter().map(|(_, r)| r.bottom()));
    let (g, gy) = gaps.enumerate().min_by(|a, b| (a.1 - y).abs().total_cmp(&(b.1 - y).abs()))?;
    // `g` siblings sit above the line; the dragged object goes behind them.
    Some((others.len() - g, gy))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_document_drops_a_pending_rename() {
        let mut s = State::default();
        s.bind(1);
        s.renaming = Some((5, "draft".to_string()));
        s.collapsed.insert(2);
        s.bind(1);
        assert!(s.renaming.is_some(), "same document keeps the draft");
        s.bind(2);
        assert!(s.renaming.is_none() && s.collapsed.is_empty());
    }

    fn r(key: u64, top: f32) -> (u64, Rect) {
        (key, Rect::from_min_size(pos2(0.0, top), vec2(100.0, 24.0)))
    }

    #[test]
    fn drop_target_picks_the_nearest_gap() {
        // Rows top to bottom: 4 (front), 3, 2, 1 (back); dragging 1.
        let sib = [r(4, 0.0), r(3, 24.0), r(2, 48.0), r(1, 72.0)];
        // Above everything: in front of all three others.
        assert_eq!(drop_target(1, &sib, -5.0), Some((3, 0.0)));
        // Between 4 and 3: one sibling above → index 2.
        assert_eq!(drop_target(1, &sib, 22.0), Some((2, 24.0)));
        // Below the last other row: the back.
        assert_eq!(drop_target(1, &sib, 500.0), Some((0, 72.0)));
        // Nothing else to drop among.
        assert_eq!(drop_target(1, &[r(1, 0.0)], 10.0), None);
    }

    #[test]
    fn a_groups_block_takes_in_its_children() {
        let row = |key, depth, parent| Row { key, depth, parent, ..Row::default() };
        let rows = [row(1, 0, None), row(2, 1, Some(1)), row(3, 1, Some(1)), row(4, 0, None)];
        let rects: Vec<Rect> = (0..4).map(|i| r(0, i as f32 * 24.0).1).collect();
        let top = sibling_blocks(&rows, &rects, None);
        assert_eq!(top.iter().map(|(k, r)| (*k, r.height())).collect::<Vec<_>>(), [(1, 72.0), (4, 24.0)]);
        assert_eq!(sibling_blocks(&rows, &rects, Some(1)).iter().map(|b| b.0).collect::<Vec<_>>(), [2, 3]);
    }

    /// An app that can neither hide nor rename shows no eye, and nothing selected greys Arrange.
    #[test]
    fn the_list_shows_only_what_the_app_can_do() {
        let ctx = egui::Context::default();
        let rows = [Row { key: 7, name: "Box".into(), selected: true, ..Row::default() }];
        for caps in [Caps::default(), Caps { many: true, hide: true, rename: true, drag: true, group: true }] {
            let mut texts = Vec::new();
            let mut st = State::default();
            // The first frame only measures what is new.
            for _ in 0..2 {
                ctx.run_ui(egui::RawInput::default(), |ui| {
                    show(ui, &rows, caps, Can::default(), &mut st, "Nothing", &|s| s.to_string());
                })
                .textures_delta
                .clear();
            }
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                assert!(show(ui, &rows, caps, Can::default(), &mut st, "Nothing", &|s| s.to_string()).is_empty());
            });
            out.textures_delta.clear();
            for s in &out.shapes {
                if let egui::Shape::Text(t) = &s.shape {
                    texts.push(t.galley.text().to_string());
                }
            }
            assert!(texts.iter().any(|t| t == "Box") && !texts.iter().any(|t| t == "Nothing"));
            assert_eq!(texts.iter().any(|t| t == "Hide All"), caps.hide, "{texts:?}");
            assert!(texts.iter().any(|t| t == "Send Backward"), "{texts:?}");
            assert_eq!(texts.iter().any(|t| t == "Ungroup"), caps.group, "{texts:?}");
        }
    }
}
