//! The table pane KhianKrub and PhutKrub share (owner, 2026-12-22): Styles, Borders, Rows and
//! Columns. The app gives its own colour menus, style previews and extra commands through
//! [`Host`]. KhitKrub's pane is a spreadsheet's own and takes the parts: [`gallery`] and [`looks`].

use egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};

use crate::kit::{self, Choice, Colors, GAP, Pic, Pill};
use crate::line_style::Look;
use crate::shape_pane::Number;

/// The sub-panels, in the segmented control's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Styles,
    Borders,
    RowsColumns,
}

impl Tab {
    pub const ALL: [Tab; 3] = [Tab::Styles, Tab::Borders, Tab::RowsColumns];

    fn icon(self) -> &'static str {
        match self {
            Tab::Styles => "table",
            Tab::Borders => "borders",
            Tab::RowsColumns => "insertBelow",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Tab::Styles => "Styles",
            Tab::Borders => "Borders",
            Tab::RowsColumns => "Rows and Columns",
        }
    }
}

/// The style options, as `(name, key)`: rows at the left, columns at the right.
pub const LOOKS: [(&str, &str); 6] = [
    ("Header Row", "headerRow"),
    ("First Column", "firstColumn"),
    ("Total Row", "totalRow"),
    ("Last Column", "lastColumn"),
    ("Banded Rows", "bandedRows"),
    ("Banded Columns", "bandedColumns"),
];

/// The lines the pen can be put on, as `(kind, name)`: the edges, the insides, the diagonals.
pub const LINES: [(&str, &str); 10] = [
    ("top", "Top Border"),
    ("bottom", "Bottom Border"),
    ("left", "Left Border"),
    ("right", "Right Border"),
    ("insideH", "Inside Horizontal Border"),
    ("insideV", "Inside Vertical Border"),
    ("outside", "Outside Borders"),
    ("all", "All Borders"),
    ("diagDown", "Diagonal Down Border"),
    ("diagUp", "Diagonal Up Border"),
];

/// The widths a pen can have, in points.
pub const WIDTHS: std::ops::RangeInclusive<f32> = 0.25..=6.0;

/// The English names the module shows, for the apps' translation tables (with the names of
/// [`LOOKS`] and [`LINES`]).
pub const NAMES: [&str; 24] = [
    "Styles",
    "Borders",
    "Rows and Columns",
    "Table Styles",
    "More Styles",
    "Shading and Pen",
    "Line style:",
    "Line weight:",
    "Line color:",
    "Selected cells",
    "Whole table",
    "No Border",
    "Click a line to give it the pen's line",
    "Insert",
    "Insert Above",
    "Insert Below",
    "Insert Left",
    "Insert Right",
    "Delete",
    "Merge and Size",
    "Height:",
    "Width:",
    "Increase",
    "Decrease",
];

/// A command of the pane: its picture, English name and command id.
pub type Command = (&'static str, &'static str, &'static str);

const INSERTS: [Command; 4] = [
    ("insertAbove", "Insert Above", "table.insertRowAbove"),
    ("insertBelow", "Insert Below", "table.insertRowBelow"),
    ("insertLeft", "Insert Left", "table.insertColumnLeft"),
    ("insertRight", "Insert Right", "table.insertColumnRight"),
];

/// The commands and lines an app has.
#[derive(Clone, Copy)]
pub struct Setup<'a> {
    /// The pen's line styles: how each looks and its English name.
    pub pens: &'a [(Look, &'a str)],
    pub deletes: &'a [Command],
    /// Merging and splitting.
    pub merges: &'a [Command],
    /// Making rows and columns the same size.
    pub sizes: &'a [Command],
}

/// What the pane shows now.
#[derive(Clone, Debug)]
pub struct Values {
    /// The [`LOOKS`]; `None` hides them.
    pub looks: Option<[bool; 6]>,
    /// The pen: its place in [`Setup::pens`], width in points and colour.
    pub pen: Option<usize>,
    pub pen_width: f32,
    pub pen_ink: Color32,
    /// The pen draws the whole table's lines, not only the selected cells'.
    pub whole_table: bool,
    /// Whether borders can be changed now.
    pub borders: bool,
    /// The current cell's height and width in the app's unit; `None` when no cell is chosen.
    pub cell: Option<[f32; 2]>,
    pub cell_range: std::ops::RangeInclusive<f32>,
    pub cell_suffix: String,
    /// Greys everything but what the app draws at [`Place::Arrange`].
    pub locked: bool,
}

/// A change made in the pane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edit {
    /// One of [`LOOKS`], by its key.
    Look(&'static str, bool),
    /// A place in [`Setup::pens`].
    Pen(usize),
    PenWidth(f32),
    WholeTable(bool),
    /// Put the pen on these lines: a kind of [`LINES`], or `"none"`.
    Lines(&'static str),
    CellHeight(f32),
    CellWidth(f32),
}

/// Where the app adds its own controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Sections after Table Styles.
    Styles,
    /// The Shading and Borders menus, two pills of a grid (`width` each).
    Shading,
    /// Rows under the pen's lines.
    Pen,
    /// Sections after Shading and Pen.
    Borders,
    /// Pills of the size grid, after the shared ones.
    Size,
    /// Sections between Merge and Size and the end (alignment, data).
    RowsColumns,
    /// The last sections, never greyed: arranging and locking the table.
    Arrange,
}

/// The app's side of the pane.
pub trait Host {
    /// The style tiles ([`gallery`]).
    fn styles(&mut self, ui: &mut Ui);
    /// A pill `width` wide that runs a command; greyed when it isn't available.
    fn command(&mut self, ui: &mut Ui, command: Command, width: f32);
    /// The pen's colour field.
    fn pen_color(&mut self, ui: &mut Ui);
    fn number(&mut self, ui: &mut Ui, n: Number) -> Option<f32>;
    /// The app's own controls at `place`; `width` is a column of the grid there.
    fn extra(&mut self, _ui: &mut Ui, _place: Place, _width: f32) {}
}

fn tab_id() -> egui::Id {
    crate::pane_ui::id("krub_table_tab")
}

/// Shows sub-panel `tab` next time (as a click on it does).
pub fn set_tab(ctx: &egui::Context, tab: Tab) {
    let i = Tab::ALL.iter().position(|t| *t == tab).unwrap_or(0);
    ctx.data_mut(|d| d.insert_persisted(tab_id(), i));
}

/// The segmented control; the sub-panel to show. The app scrolls what [`show`] draws under it.
pub fn tabs(ui: &mut Ui, tr: &dyn Fn(&str) -> String) -> Tab {
    let segments = Tab::ALL.map(|t| crate::pane_ui::Segment { icon: t.icon(), label: tr(t.name()) });
    let i = crate::pane_ui::segmented(ui, tab_id(), &segments, 0);
    Tab::ALL.get(i).copied().unwrap_or(Tab::Styles)
}

/// A section of the pane, open at first; its folding is kept under `key`.
pub fn section(ui: &mut Ui, key: &str, title: &str, add: impl FnOnce(&mut Ui)) {
    crate::pane_ui::section(ui, crate::pane_ui::id(("krub_table_section", key)), title, true, add);
}

/// The sections of sub-panel `tab`; this frame's edits.
pub fn show(ui: &mut Ui, tab: Tab, v: &Values, setup: Setup, tr: &dyn Fn(&str) -> String, host: &mut dyn Host) -> Vec<Edit> {
    let mut edits = Vec::new();
    ui.add_enabled_ui(!v.locked, |ui| match tab {
        Tab::Styles => {
            section(ui, "styles", &tr("Table Styles"), |ui| {
                host.styles(ui);
                if let Some(on) = v.looks
                    && let Some((key, on)) = looks(ui, tr, on)
                {
                    edits.push(Edit::Look(key, on));
                }
            });
            host.extra(ui, Place::Styles, 0.0);
        }
        Tab::Borders => {
            section(ui, "pen", &tr("Shading and Pen"), |ui| pen(ui, v, setup, tr, host, &mut edits));
            host.extra(ui, Place::Borders, 0.0);
        }
        Tab::RowsColumns => rows_columns(ui, v, setup, tr, host, &mut edits),
    });
    if tab == Tab::RowsColumns {
        host.extra(ui, Place::Arrange, 0.0);
    }
    edits
}

/// The six style options, two to a line; `on` in the order of [`LOOKS`]. The key and new state of
/// the one clicked.
pub fn looks(ui: &mut Ui, tr: &dyn Fn(&str) -> String, on: [bool; 6]) -> Option<(&'static str, bool)> {
    let names = LOOKS.map(|(n, _)| tr(n));
    let items: Vec<(&str, bool)> = names.iter().map(String::as_str).zip(on).collect();
    let (i, on) = kit::checks(ui, &items)?;
    LOOKS.get(i).map(|(_, key)| (*key, on))
}

/// How many styles [`gallery`] shows before More Styles.
pub const SHOWN: usize = 6;

/// The styles to show of `all`: the first ones, with the `current` one last when it is further
/// down.
pub fn shown_styles(all: usize, current: Option<usize>) -> Vec<usize> {
    let mut v: Vec<usize> = (0..all.min(SHOWN)).collect();
    if let Some(c) = current.filter(|c| *c < all && !v.contains(c)) {
        v.pop();
        v.push(c);
    }
    v
}

/// Style tiles in three columns and the More Styles button under them. `names` are the styles
/// shown, `current` the one the table has, `draw` paints one in its place. Returns the one clicked
/// and the button, for the app's menu of them all.
pub fn gallery(
    ui: &mut Ui,
    tr: &dyn Fn(&str) -> String,
    names: &[String],
    current: Option<usize>,
    draw: &mut dyn FnMut(&mut Ui, Rect, usize),
) -> (Option<usize>, egui::Response) {
    let w = kit::col_w(ui, 3);
    let mut picked = None;
    kit::grid(ui, |ui| {
        for (i, name) in names.iter().enumerate() {
            if kit::picture_tile(ui, w, name, current == Some(i), |ui, r| draw(ui, r, i)).clicked() {
                picked = Some(i);
            }
        }
    });
    (picked, Pill::new(&tr("More Styles")).icon("table").menu().show(ui))
}

fn commands(ui: &mut Ui, host: &mut dyn Host, list: &[Command], width: f32) {
    for c in list {
        host.command(ui, *c, width);
    }
}

fn number(
    ui: &mut Ui,
    tr: &dyn Fn(&str) -> String,
    host: &mut dyn Host,
    (label, key): (&str, &'static str),
    value: f32,
    range: std::ops::RangeInclusive<f32>,
    (speed, suffix): (f32, &str),
) -> Option<f32> {
    let text = tr(label);
    let name = text.trim_end_matches(':');
    let steps = [tr("Increase"), tr("Decrease")];
    kit::row(ui, name, |ui, label, width| {
        host.number(ui, Number { key, label, name, value, range, speed, suffix, enabled: true, width, steps: [&steps[0], &steps[1]] })
    })
}

/// Shading, then the pen: its line, width and colour, what it draws on, and its lines.
fn pen(ui: &mut Ui, v: &Values, setup: Setup, tr: &dyn Fn(&str) -> String, host: &mut dyn Host, edits: &mut Vec<Edit>) {
    let w = kit::col_w(ui, 2);
    kit::grid(ui, |ui| host.extra(ui, Place::Shading, w));
    ui.add_enabled_ui(v.borders, |ui| {
        let label = tr("Line style:");
        let label = label.trim_end_matches(':');
        let names: Vec<String> = setup.pens.iter().map(|(_, n)| tr(n)).collect();
        let items: Vec<Choice<usize>> =
            setup.pens.iter().zip(&names).enumerate().map(|(value, ((look, _), name))| Choice { value, name, line: Some(*look) }).collect();
        kit::row(ui, label, |ui, id, w| {
            let (resp, picked) = kit::choose(ui, label, w, v.pen, "", &items);
            let _ = resp.labelled_by(id);
            edits.extend(picked.map(Edit::Pen));
        });
        edits.extend(number(ui, tr, host, ("Line weight:", "pen_width"), v.pen_width, WIDTHS, (0.25, " pt")).map(Edit::PenWidth));
        kit::row(ui, tr("Line color:").trim_end_matches(':'), |ui, _, _| host.pen_color(ui));
        let (cells, table) = (tr("Selected cells"), tr("Whole table"));
        let slots = [kit::Slot::text(&cells, !v.whole_table), kit::Slot::text(&table, v.whole_table)];
        let full = ui.available_width();
        if let Some(i) = kit::strip(ui, crate::pane_ui::id("krub_table_pen_on"), full, &slots) {
            edits.push(Edit::WholeTable(i == 1));
        }
        let look = v.pen.and_then(|i| setup.pens.get(i)).map_or(Look::Solid, |p| p.0);
        edits.extend(preview(ui, v, look, &tr("Click a line to give it the pen's line")).map(Edit::Lines));
        // The lines in four columns; No Border takes the last two of the third row.
        let w = kit::col_w(ui, 4);
        kit::grid(ui, |ui| {
            for (kind, name) in LINES {
                if line_pill(ui, kind, &tr(name), "", w) {
                    edits.push(Edit::Lines(kind));
                }
            }
            let none = tr("No Border");
            if line_pill(ui, "none", &none, &none, 2.0 * w + GAP) {
                edits.push(Edit::Lines("none"));
            }
        });
        host.extra(ui, Place::Pen, kit::col_w(ui, 2));
    });
}

/// A pill with the picture of the lines `kind`, called `name`.
fn line_pill(ui: &mut Ui, kind: &str, name: &str, label: &str, width: f32) -> bool {
    let accent = Colors::of(ui).gold_border;
    let draw = |ui: &Ui, r: Rect, ink: Color32| crate::menu::paint(ui.painter(), r.expand2(vec2(2.0, 0.5)), &format!("tb_{kind}"), ink, accent);
    let r = Pill::new(label).name(name).pic(Pic::Draw(&draw)).width(width).show(ui);
    let r = if label.is_empty() { r.on_hover_text(name) } else { r };
    r.clicked()
}

/// A small table of three rows and columns; a click on one of its lines (an edge or an inside
/// one) is that line's button. The line under the pointer shows in the pen.
fn preview(ui: &mut Ui, v: &Values, look: Look, tip: &str) -> Option<&'static str> {
    let c = Colors::of(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 84.0), Sense::click());
    let enabled = ui.is_enabled();
    let p = ui.painter_at(r.expand(4.0));
    let inner = r.shrink(8.0);
    let at = |i: usize, from: f32, len: f32| from + len * i as f32 / 3.0;
    let xs: [f32; 4] = std::array::from_fn(|i| at(i, inner.left(), inner.width()));
    let ys: [f32; 4] = std::array::from_fn(|i| at(i, inner.top(), inner.height()));
    p.rect_filled(inner, 0.0, c.surface);
    if !v.whole_table {
        // The selected cells: the middle column, tinted.
        p.rect_filled(Rect::from_x_y_ranges(xs[1]..=xs[2], inner.y_range()), 0.0, c.gold.gamma_multiply(0.6));
    }
    let kind = |i: usize, first: &'static str, last: &'static str, inside: &'static str| match i {
        0 => first,
        3 => last,
        _ => inside,
    };
    let across = ys.iter().enumerate().map(|(i, y)| (kind(i, "top", "bottom", "insideH"), pos2(xs[0], *y), pos2(xs[3], *y)));
    let down = xs.iter().enumerate().map(|(i, x)| (kind(i, "left", "right", "insideV"), pos2(*x, ys[0]), pos2(*x, ys[3])));
    let lines: Vec<(&'static str, Pos2, Pos2)> = across.chain(down).collect();
    let hot = resp.hover_pos().filter(|_| enabled).and_then(|q| lines.iter().find(|(_, a, b)| Rect::from_two_pos(*a, *b).expand(5.0).contains(q)));
    let hot = hot.map(|h| h.0);
    let pen = Stroke::new((v.pen_width * 1.5).clamp(1.0, 6.0), v.pen_ink);
    for (kind, a, b) in &lines {
        if Some(*kind) == hot {
            pen_line(&p, *a, *b, pen, look);
        } else {
            p.line_segment([*a, *b], Stroke::new(1.0, c.border));
        }
    }
    let resp = resp.on_hover_text(tip);
    if hot.is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() { hot } else { None }
}

/// A line from `a` to `b` (across or down) that looks like `look`.
fn pen_line(p: &egui::Painter, a: Pos2, b: Pos2, s: Stroke, look: Look) {
    match look {
        Look::Dashed => {
            p.extend(egui::Shape::dashed_line(&[a, b], s, 6.0, 4.0));
        }
        Look::Dotted => {
            p.extend(egui::Shape::dotted_line(&[a, b], s.color, 4.0, s.width / 2.0 + 0.5));
        }
        Look::DashDot | Look::DashDotDot => {
            p.extend(egui::Shape::dashed_line_with_offset(&[a, b], s, &[8.0, 2.0], &[3.0, 3.0], 0.0));
        }
        Look::LongDash => {
            p.extend(egui::Shape::dashed_line(&[a, b], s, 11.0, 4.0));
        }
        Look::Double => {
            let off = if a.x == b.x { vec2(1.8, 0.0) } else { vec2(0.0, 1.8) };
            let thin = Stroke::new((s.width / 2.0).max(1.0), s.color);
            p.line_segment([a - off, b - off], thin);
            p.line_segment([a + off, b + off], thin);
        }
        _ => {
            p.line_segment([a, b], s);
        }
    }
}

fn rows_columns(ui: &mut Ui, v: &Values, setup: Setup, tr: &dyn Fn(&str) -> String, host: &mut dyn Host, edits: &mut Vec<Edit>) {
    for (key, title, list) in [("insert", "Insert", INSERTS.as_slice()), ("delete", "Delete", setup.deletes)] {
        section(ui, key, &tr(title), |ui| {
            let w = kit::col_w(ui, 2);
            kit::grid(ui, |ui| commands(ui, host, list, w));
        });
    }
    section(ui, "size", &tr("Merge and Size"), |ui| {
        let w = kit::col_w(ui, 2);
        kit::grid(ui, |ui| commands(ui, host, setup.merges, w));
        if let Some([height, width]) = v.cell {
            let look = (0.1, v.cell_suffix.as_str());
            edits.extend(number(ui, tr, host, ("Height:", "cell_height"), height, v.cell_range.clone(), look).map(Edit::CellHeight));
            edits.extend(number(ui, tr, host, ("Width:", "cell_width"), width, v.cell_range.clone(), look).map(Edit::CellWidth));
        }
        kit::grid(ui, |ui| {
            commands(ui, host, setup.sizes, w);
            host.extra(ui, Place::Size, w);
        });
    });
    host.extra(ui, Place::RowsColumns, 0.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_current_style_is_always_among_those_shown() {
        assert_eq!(shown_styles(3, None), [0, 1, 2]);
        assert_eq!(shown_styles(40, Some(2)), [0, 1, 2, 3, 4, 5]);
        assert_eq!(shown_styles(40, Some(17)), [0, 1, 2, 3, 4, 17]);
        assert_eq!(shown_styles(4, Some(9)), [0, 1, 2, 3], "a style that isn't there");
        assert!(shown_styles(0, Some(0)).is_empty());
    }

    #[test]
    fn every_name_can_be_translated() {
        for t in Tab::ALL {
            assert!(NAMES.contains(&t.name()));
        }
        for (_, name, _) in INSERTS {
            assert!(NAMES.contains(&name));
        }
    }
}
