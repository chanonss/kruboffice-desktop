//! The Table pane (owner, 2026-12-22): [`krub_icons::table_pane`], shared with KhianKrub (Styles,
//! Borders, Rows and Columns), with PhutKrub's table commands: the former Table Design and Table
//! Layout tabs, and arranging, locking and describing the table like any other object.

use deckcraft_engine::ToolKind;
use deckcraft_engine::tools::{DRAW_TABLE, TABLE_ERASER};
use deckcraft_model::{Shape, ShapeKind, Table};
use egui::Ui;
use krub_icons::kit::{self, Pic};
use krub_icons::line_style::Look;
use krub_icons::shape_pane::Number;
use krub_icons::table_pane::{self as shared, Edit, Place};
use serde_json::{Value, json};

use super::rows::{color_field, command, menu, shown};
use super::shape_pane::{arrange_sections, as_typed, unlocked_by_banner};
use super::{SlideApp, cref_param, run, scheme, widgets};
use crate::ribbon::{border_menu, enabled, paint_table_style, table_style_menu};

/// The pen's lines, by their names in a file, in [`SETUP`]'s order.
const PEN_DASHES: [&str; 5] = ["solid", "dash", "sysDot", "dashDot", "lgDash"];

/// PhutKrub's lines and commands for the shared pane.
const SETUP: shared::Setup = shared::Setup {
    pens: &[(Look::Solid, "Solid"), (Look::Dashed, "Dashed"), (Look::Dotted, "Dotted"), (Look::DashDot, "Dash dot"), (Look::LongDash, "Long dash")],
    deletes: &[
        ("del_row", "Delete Rows", "table.deleteRow"),
        ("del_column", "Delete Columns", "table.deleteColumn"),
        ("del_table", "Delete Table", "edit.delete"),
    ],
    merges: &[("merge", "Merge Cells", "table.merge"), ("splitCells", "Split Cells", "table.split")],
    sizes: &[("distributeRows", "Distribute Rows", "table.distributeRows"), ("distributeCols", "Distribute Columns", "table.distributeColumns")],
};

/// The table the pane works on: the selected one, or the one being typed in.
fn table_shape(app: &SlideApp) -> Option<Shape> {
    let st = app.session.active()?;
    let is_table = |s: &&Shape| matches!(s.kind, ShapeKind::Table(_));
    st.selected_shapes().into_iter().find(is_table).or_else(|| st.shape(st.selection.text.as_ref()?.shape).filter(is_table)).cloned()
}

/// The cell whose size the pane shows: the one being typed in, or the first of those selected.
fn current_cell(app: &SlideApp) -> Option<(usize, usize)> {
    let sel = &app.session.active()?.selection;
    sel.text.as_ref().and_then(|t| t.cell).or(sel.cells.map(|(_, a, b)| (a.0.min(b.0), a.1.min(b.1))))
}

/// PhutKrub's side of the shared Table pane.
struct PhutTable<'a> {
    app: &'a mut SlideApp,
    sh: Shape,
}

impl PhutTable<'_> {
    fn table(&self) -> Option<&Table> {
        match &self.sh.kind {
            ShapeKind::Table(t) => Some(t),
            _ => None,
        }
    }

    fn values(&self, ui: &Ui) -> shared::Values {
        let pen = &self.app.table_pen;
        let dash = pen.get("dash").and_then(Value::as_str).unwrap_or("solid");
        let units = self.app.session.prefs.units;
        let ppu = units.points_per_unit();
        let cell = current_cell(self.app).zip(self.table()).and_then(|((r, c), t)| Some([t.rows.get(r)?.height, *t.cols.get(c)?]));
        let ink = pen_color(self.app).map_or_else(|| kit::Colors::of(ui).text, |c| shown(&c, &scheme(self.app)));
        shared::Values {
            looks: self.table().map(|t| [t.first_row, t.first_col, t.last_row, t.last_col, t.band_row, t.band_col]),
            pen: PEN_DASHES.iter().position(|d| *d == dash),
            pen_width: pen.get("width").and_then(Value::as_f64).unwrap_or(1.0) as f32,
            pen_ink: ink,
            whole_table: self.app.pen_whole_table,
            borders: enabled(self.app, "table.borders"),
            cell: cell.map(|c| c.map(|v| (v / ppu) as f32)),
            // The engine keeps a row or column between 4 and 4000 points.
            cell_range: (4.0 / ppu) as f32..=(4000.0 / ppu) as f32,
            cell_suffix: units.suffix().to_string(),
            locked: self.sh.locked,
        }
    }

    fn apply(&mut self, edit: Edit) {
        let ppu = self.app.session.prefs.units.points_per_unit();
        let id = self.sh.id.0;
        let (row, col) = current_cell(self.app).unwrap_or_default();
        let app = &mut *self.app;
        match edit {
            Edit::Look(key, on) => run(app, "table.options", json!({key: on})),
            Edit::Pen(i) => {
                if let Some(d) = PEN_DASHES.get(i) {
                    app.table_pen["dash"] = json!(d);
                }
            }
            Edit::PenWidth(w) => app.table_pen["width"] = json!(as_typed(w)),
            Edit::WholeTable(whole) => app.pen_whole_table = whole,
            Edit::Lines(which) => {
                let p = pen_params(app, &self.sh, which);
                run(app, "table.borders", p);
            }
            Edit::CellHeight(h) => run(app, "table.rowHeight", json!({"id": id, "row": row, "height": as_typed(h) * ppu})),
            Edit::CellWidth(w) => run(app, "table.columnWidth", json!({"id": id, "col": col, "width": as_typed(w) * ppu})),
        }
    }
}

/// The pen's colour; `None` until one is picked (black).
fn pen_color(app: &SlideApp) -> Option<deckcraft_model::ColorRef> {
    app.table_pen.get("color").and_then(deckcraft_engine::cmd::color_value)
}

/// `table.borders` with the pen on the lines `which`: of the selected cells (every cell when none
/// is), or of the whole table.
fn pen_params(app: &SlideApp, sh: &Shape, which: &str) -> Value {
    let mut p = app.table_pen.clone();
    p["which"] = json!(which);
    if let (true, ShapeKind::Table(t)) = (app.pen_whole_table, &sh.kind) {
        let cells: Vec<[usize; 2]> = (0..t.n_rows()).flat_map(|r| (0..t.n_cols()).map(move |c| [r, c])).collect();
        p["cells"] = json!(cells);
    }
    p
}

impl shared::Host for PhutTable<'_> {
    fn styles(&mut self, ui: &mut Ui) {
        // The two plain ones and the medium styles first, then the rest.
        let mut styles = deckcraft_model::table::table_styles();
        styles.sort_by_key(|(id, _)| !(id == "none" || id == "grid" || id.starts_with("medium2")));
        let current = self.table().and_then(|t| styles.iter().position(|(id, _)| *id == t.style));
        let first: Vec<&(String, String)> = shared::shown_styles(styles.len(), current).into_iter().filter_map(|i| styles.get(i)).collect();
        let names: Vec<String> = first.iter().map(|s| tl!(&s.1).to_string()).collect();
        let now = current.and_then(|i| styles.get(i)).and_then(|c| first.iter().position(|s| s.0 == c.0));
        let sc = scheme(self.app);
        let (picked, more) = shared::gallery(ui, &|s| tl!(s).to_string(), &names, now, &mut |ui, r, i| {
            if let Some((id, _)) = first.get(i) {
                paint_table_style(ui.painter(), r, id, &sc);
            }
        });
        if let Some((id, _)) = picked.and_then(|i| first.get(i)) {
            run(self.app, "table.style", json!({"style": id}));
        }
        egui::Popup::menu(&more).width(360.0).show(|ui| table_style_menu(self.app, ui));
    }

    fn command(&mut self, ui: &mut Ui, (icon, label, id): shared::Command, width: f32) {
        command(self.app, ui, icon, label, width, id, json!({}));
    }

    fn pen_color(&mut self, ui: &mut Ui) {
        let sc = scheme(self.app);
        let now =
            pen_color(self.app).map_or_else(|| shown(&deckcraft_model::ColorRef::rgb(deckcraft_color::Rgba::rgb(0, 0, 0)), &sc), |c| shown(&c, &sc));
        if let Some(Some(c)) = color_field(ui, "Pen Color", Some(now), &sc, None).1 {
            self.app.table_pen["color"] = cref_param(&c);
        }
    }

    fn number(&mut self, ui: &mut Ui, n: Number) -> Option<f32> {
        super::shape_pane::number(ui, n)
    }

    fn extra(&mut self, ui: &mut Ui, place: Place, w: f32) {
        let app = &mut *self.app;
        match place {
            Place::Shading => {
                let on = enabled(app, "table.cellFill");
                let r = ui.add_enabled(on, |ui: &mut Ui| kit::Pill::new(tl!("Shading")).icon("shading").menu().width(w).show(ui));
                let sc = scheme(app);
                let now = match &self.sh.kind {
                    ShapeKind::Table(t) => deckcraft_engine::cmd::table::cell_color(&app.session, t),
                    _ => None,
                };
                let now = now.map(|c| crate::theme::to_color32(c.resolve(&sc, None)).to_opaque());
                widgets::color_popup(&r).show(|ui| match widgets::color_grid(ui, &sc, Some(tl!("No Fill")), now) {
                    Some(Some(c)) => run(app, "table.cellFill", json!({"color": cref_param(&c)})),
                    Some(None) => run(app, "table.cellFill", json!({"none": true})),
                    None => {}
                });
                let on = enabled(app, "table.borders");
                let sh = &self.sh;
                menu(ui, "borders", "Borders", w, on, |ui| {
                    if let Some(which) = border_menu(ui) {
                        let p = pen_params(app, sh, which);
                        run(app, "table.borders", p);
                    }
                });
            }
            // The pencil splits cells along a line, the eraser merges across a border.
            Place::Borders => shared::section(ui, "draw", tl!("Draw Borders"), |ui| {
                let w = kit::col_w(ui, 2);
                kit::grid(ui, |ui| {
                    for (icon, label, preset) in [("drawTable", "Draw Table", DRAW_TABLE), ("eraser", "Table Eraser", TABLE_ERASER)] {
                        let on = matches!(&app.session.tool.kind, ToolKind::Shape { preset: p } if p == preset);
                        if kit::Pill::new(tl!(label)).icon(icon).on(on).width(w).show(ui).clicked() {
                            app.session.set_tool(if on { ToolKind::Select } else { ToolKind::Shape { preset: preset.into() } });
                        }
                    }
                });
            }),
            Place::RowsColumns => shared::section(ui, "alignment", tl!("Alignment"), |ui| alignment(app, ui)),
            Place::Arrange => arrange_sections(app, ui, self.sh.clone()),
            Place::Styles | Place::Pen | Place::Size => {}
        }
    }
}

/// Where the text sits in its cells, across and down, and the room around it.
fn alignment(app: &mut SlideApp, ui: &mut Ui) {
    let full = ui.available_width();
    let strips = [
        [
            ("align-left", "Align Left", "format.alignLeft", json!({})),
            ("align-center", "Center", "format.alignCenter", json!({})),
            ("align-right", "Align Right", "format.alignRight", json!({})),
        ],
        [
            ("align-obj-top", "Top", "table.cellAlign", json!({"anchor": "top"})),
            ("align-obj-middle", "Middle", "table.cellAlign", json!({"anchor": "middle"})),
            ("align-obj-bottom", "Bottom", "table.cellAlign", json!({"anchor": "bottom"})),
        ],
    ];
    for (k, row) in strips.into_iter().enumerate() {
        let names = row.each_ref().map(|(_, l, id, _)| match *id {
            "table.cellAlign" => crate::i18n::fmt(tl!("Align text to the {l} of the cell"), &[("l", tl!(l))]),
            _ => tl!(l).to_string(),
        });
        let slots: Vec<kit::Slot> = row
            .iter()
            .zip(&names)
            .map(|((icon, _, id, _), name)| kit::Slot { enabled: enabled(app, id), ..kit::Slot::icon(Pic::Named(icon), name, false) })
            .collect();
        let clicked = kit::strip(ui, krub_icons::pane_ui::id(("phut_cell_align", k)), full, &slots);
        if let Some((_, _, id, p)) = clicked.and_then(|i| row.into_iter().nth(i)) {
            run(app, id, p);
        }
    }
    let on = enabled(app, "table.cellMargins");
    menu(ui, "cellMargins", "Cell Margins", kit::col_w(ui, 2), on, |ui| {
        for (l, preset) in [("Normal", "normal"), ("None", "none"), ("Narrow", "narrow"), ("Wide", "wide")] {
            if kit::list_row(ui, tl!(l), None, false).clicked() {
                run(app, "table.cellMargins", json!({"preset": preset}));
                ui.close();
            }
        }
    });
}

/// The Table pane for the selected table.
pub(crate) fn table_pane(app: &mut SlideApp, ui: &mut Ui) {
    let Some(sh) = table_shape(app) else { return };
    if unlocked_by_banner(app, ui, sh.locked) {
        return;
    }
    let tr = |s: &str| tl!(s).to_string();
    let tab = shared::tabs(ui, &tr);
    let mut host = PhutTable { app, sh };
    let v = host.values(ui);
    for edit in shared::show(ui, tab, &v, SETUP, &tr, &mut host) {
        host.apply(edit);
    }
}
