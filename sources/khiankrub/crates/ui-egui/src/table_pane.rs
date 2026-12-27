//! The Table pane (owner, 2026-11-15): while the caret is in a table, a side pane on the right
//! holds every table command that used to be on the Table Design and Table Layout tabs, in
//! sections (styles, borders and shading, rows and columns, merge and split, cell size,
//! alignment, data, table). It opens by itself when the caret enters a table and closes when it
//! leaves; its × hides it until the caret leaves the table. It has the shared pane width
//! ([`crate::panes::PANE_W`]). Owner, 2026-11-18: a segmented control splits it into Styles,
//! Borders, and Rows and Columns.

use egui::{Ui, vec2};
use krub_icons::line_style::Look;
use krub_icons::table_pane as shared;
use serde_json::json;

use crate::WordApp;
use crate::colors::{Remember, Target};
use crate::options::MeasureExt;
use crate::ribbon::{border_items, cell_size_now, pic_item, table_style_menu};

const CLOSED: &str = "table_pane_closed";

/// Whether the pane shows: the caret is in a table and the pane wasn't closed in it.
pub fn wanted(app: &WordApp, ctx: &egui::Context) -> bool {
    follow(ctx, CLOSED, app.session.sel.focus.path.cell().is_some())
}

/// Whether a pane that follows the selection shows: while `active` (the caret in a table, a
/// shape selected…) unless its × closed it (`closed`, cleared once `active` ends). While a mouse
/// button is held, and on the frame it is released, it stays as it was, so a drag that changes
/// the selection doesn't move the page under the pointer.
pub(crate) fn follow(ctx: &egui::Context, closed: &str, active: bool) -> bool {
    let (closed, shown) = (egui::Id::new(closed), egui::Id::new((closed, "shown")));
    let held = ctx.input(|i| i.pointer.any_down() || i.pointer.any_released());
    let before = ctx.data(|d| d.get_temp::<bool>(shown).unwrap_or(false));
    let show = if held && before != active {
        before
    } else if active {
        !ctx.data(|d| d.get_temp::<bool>(closed).unwrap_or(false))
    } else {
        ctx.data_mut(|d| d.remove::<bool>(closed));
        false
    };
    ctx.data_mut(|d| d.insert_temp(shown, show));
    show
}

/// Hide the pane until the caret leaves the table (its ×).
pub fn close(ctx: &egui::Context) {
    close_pane(ctx, CLOSED);
}

/// Hide the pane keyed `closed` until what it follows ends ([`follow`]).
pub(crate) fn close_pane(ctx: &egui::Context, closed: &str) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(closed), true));
}

pub fn show(app: &mut WordApp, ui: &mut Ui) {
    if crate::panes::header(ui, "Table") {
        close(ui.ctx());
        return;
    }
    // One pane for KhianKrub and PhutKrub (owner, 2026-12-22): `krub_icons::table_pane`.
    let tr = |s: &str| tl!(s).to_string();
    let tab = shared::tabs(ui, &tr);
    egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt(("table_pane_scroll", tab as usize)).show(ui, |ui| {
        let values = values(app, ui);
        let mut host = KhianKrub { app: &mut *app };
        let edits = shared::show(ui, tab, &values, SETUP, &tr, &mut host);
        for edit in edits {
            apply(app, edit);
        }
    });
}

/// Space between the buttons of a pane grid, across and down.
pub(crate) const GAP: f32 = 6.0;

/// Draws `add` with the ribbon's button face (owner, 2026-11-22: pane buttons look like the
/// ribbon's).
pub(crate) fn faces<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let faces = egui::UiBuilder::new().ui_stack_info(egui::UiStackInfo::default().with_tag(crate::widgets::RIBBON_CONTROL_TAG));
    ui.scope_builder(faces, add).inner
}

/// The width of one of `cols` equal columns across the pane (owner, 2026-11-22: pane buttons sit
/// in even grids, as Apple Pages' inspectors do, not in ragged rows).
pub(crate) fn col_w(ui: &Ui, cols: u8) -> f32 {
    let n = f32::from(cols.max(1));
    ((ui.available_width() - GAP * (n - 1.0)) / n).floor().max(1.0)
}

/// Buttons of one width ([`col_w`]) laid in rows: they wrap into an even grid.
pub(crate) fn grid(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        add(ui);
    });
}

/// A grid tile that runs `id`: icon over label ([`crate::widgets::pane_tile`]).
pub(crate) fn tile(ui: &mut Ui, app: &mut WordApp, icon: &str, label: &str, id: &str, w: f32) {
    crate::widgets::pane_tile(ui, app, icon, label, id, Some(json!({})), false, false, w);
}

/// A grid button that runs `id`: icon then label, `w` wide.
pub(crate) fn wide(ui: &mut Ui, app: &mut WordApp, icon: &str, label: &str, id: &str, w: f32) {
    crate::widgets::pane_button(ui, app, icon, label, id, Some(json!({})), false, false, w);
}

/// A grid tile that opens the menu `menu`; `id` decides whether it is enabled.
pub(crate) fn tile_menu(ui: &mut Ui, app: &mut WordApp, icon: &str, label: &str, id: &str, w: f32, menu: impl FnOnce(&mut Ui, &mut WordApp)) {
    let resp = crate::widgets::pane_tile(ui, app, icon, label, id, None, false, true, w);
    if crate::widgets::menu_enabled(app, id) {
        egui::Popup::menu(&resp).show(|ui| {
            ui.set_min_width(200.0);
            menu(ui, app);
        });
    }
}

/// A grid button `w` wide that opens the menu `menu`; `id` decides whether it is enabled.
pub(crate) fn wide_menu(ui: &mut Ui, app: &mut WordApp, icon: &str, label: &str, id: &str, w: f32, menu: impl FnOnce(&mut Ui, &mut WordApp)) {
    let resp = crate::widgets::pane_button(ui, app, icon, label, id, None, false, true, w);
    if crate::widgets::menu_enabled(app, id) {
        egui::Popup::menu(&resp).show(|ui| {
            ui.set_min_width(200.0);
            menu(ui, app);
        });
    }
}

/// A section under a hairline ([`krub_icons::pane_ui::section_ruled`]), for the grid layout.
pub(crate) fn ruled(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    krub_icons::pane_ui::section_ruled(ui, egui::Id::new(("side_pane_section", title)), tl!(title), true, add);
}

/// A section under a shaded heading that folds it, open at first (`krub_icons::pane_ui`).
pub(crate) fn section(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    krub_icons::pane_ui::section(ui, egui::Id::new(("side_pane_section", title)), tl!(title), true, add);
}

/// The line styles the pen offers, by their OOXML names in [`SETUP`]'s order.
const PEN_STYLES: [&str; 6] = ["single", "dashed", "dotted", "double", "dotDash", "thick"];

/// KhianKrub's lines and commands for the shared pane.
const SETUP: shared::Setup = shared::Setup {
    pens: &[
        (Look::Solid, "Solid line"),
        (Look::Dashed, "Dashed line"),
        (Look::Dotted, "Dotted line"),
        (Look::Double, "Double line"),
        (Look::DashDot, "Dash-dot line"),
        (Look::Thick, "Thick line"),
    ],
    // Buttons, not a menu, so the grid stays whole (owner, 2026-11-22).
    deletes: &[
        ("del_row", "Delete Rows", "table.deleteRow"),
        ("del_column", "Delete Columns", "table.deleteColumn"),
        ("del_cell", "Delete Cells", "table.deleteCells"),
        ("del_table", "Delete Table", "table.deleteTable"),
    ],
    merges: &[
        ("merge", "Merge Cells", "table.merge"),
        ("splitCells", "Split Cells", "table.split"),
        ("splitTable", "Split Table", "table.splitTable"),
    ],
    sizes: &[("distributeRows", "Distribute Rows", "table.distributeRows"), ("distributeCols", "Distribute Columns", "table.distributeColumns")],
};

/// The caret's table and the pen, as the pane shows them.
fn values(app: &mut WordApp, ui: &Ui) -> shared::Values {
    let story = app.session.sel.focus.story;
    let table = app.session.sel.focus.path.cell().and_then(|(tp, _, _)| app.session.doc.table(story, &tp));
    let looks = table.map(|t| t.props.look).map(|l| [l.header_row, l.first_column, l.total_row, l.last_column, l.banded_rows, l.banded_columns]);
    let k = crate::options::unit().pt_per_unit();
    let cell = cell_size_now(app).map(|(h, w, _)| [h / k, w / k]);
    let pen = &app.border_pen;
    shared::Values {
        looks,
        pen: PEN_STYLES.iter().position(|s| *s == pen.style),
        pen_width: pen.width,
        pen_ink: pen.color.as_deref().and_then(wordcraft_doc::Rgb::parse).map_or_else(|| krub_icons::kit::Colors::of(ui).text, crate::theme::c32),
        whole_table: pen.whole_table,
        borders: crate::widgets::enabled(app, "table.borders"),
        cell,
        cell_range: 0.02..=22.0,
        // The unit is the number box's own ([`crate::numfield::NumField::measure`]).
        cell_suffix: String::new(),
        locked: false,
    }
}

fn apply(app: &mut WordApp, edit: shared::Edit) {
    use shared::Edit;
    let k = crate::options::unit().pt_per_unit();
    match edit {
        Edit::Look(key, on) => {
            let _ = app.run("table.look", json!({ key: on }));
        }
        Edit::Pen(i) => {
            if let Some(style) = PEN_STYLES.get(i) {
                app.border_pen.style = (*style).to_string();
            }
        }
        Edit::PenWidth(w) => app.border_pen.width = w,
        Edit::WholeTable(whole) => app.border_pen.whole_table = whole,
        // The selected cells' edges, or the whole table's.
        Edit::Lines(kind) => {
            let scope = if app.border_pen.whole_table && !kind.starts_with("diag") { "table" } else { "selection" };
            let params = app.border_pen.params(json!({"kind": kind, "scope": scope}));
            if let Err(e) = app.run("table.borders", params) {
                app.status(e);
            }
        }
        Edit::CellHeight(h) => {
            let exact = cell_size_now(app).is_some_and(|c| c.2);
            let _ = app.run("table.rowHeight", json!({"height": h * k, "rule": if exact { "exact" } else { "atLeast" }}));
        }
        Edit::CellWidth(w) => {
            let _ = app.run("table.columnWidth", json!({"width": w * k}));
        }
    }
}

/// KhianKrub's side of the shared Table pane.
struct KhianKrub<'a> {
    app: &'a mut WordApp,
}

impl shared::Host for KhianKrub<'_> {
    fn styles(&mut self, ui: &mut Ui) {
        styles(self.app, ui);
    }

    fn command(&mut self, ui: &mut Ui, (icon, label, id): shared::Command, width: f32) {
        wide(ui, self.app, icon, label, id, width);
    }

    /// Automatic or a colour of the palette.
    fn pen_color(&mut self, ui: &mut Ui) {
        let theme = self.app.session.doc.settings.theme_colors.clone();
        let mut color = self.app.border_pen.color.clone().unwrap_or_default();
        crate::object_pane::pane_color(ui, &theme, "table.pen", &mut color, ("Automatic", ""));
        self.app.border_pen.color = Some(color.trim_start_matches('#').to_string()).filter(|c| !c.is_empty());
    }

    fn number(&mut self, ui: &mut Ui, n: krub_icons::shape_pane::Number) -> Option<f32> {
        let mut v = n.value;
        let field = crate::numfield::NumField::new(&mut v).range(n.range).clamp_existing_to_range(false).max_decimals(2);
        let cell = n.key.starts_with("cell_");
        let field = if cell { field.speed(0.01).measure(crate::options::unit()) } else { field.speed(f64::from(n.speed)).suffix(n.suffix) };
        let r = ui.add_enabled(n.enabled, field.pane(n.width, n.steps)).labelled_by(n.label);
        // Dragging a cell's size is one undo step.
        if cell && r.changed() && r.dragged() && !r.drag_started() {
            self.app.session.join_next_undo();
        }
        r.changed().then_some(v)
    }

    fn extra(&mut self, ui: &mut Ui, place: shared::Place, w: f32) {
        use shared::Place;
        let app = &mut *self.app;
        match place {
            Place::Styles => shared::section(ui, "table", tl!("Table"), |ui| table(app, ui)),
            Place::Shading => shading_and_borders(app, ui, w),
            Place::Pen => {
                let on = app.canvas.table_tool == Some(crate::table_pen::TableTool::Paint);
                crate::widgets::pane_button(ui, app, "borderPainter", "Border Painter", "table.borderPainter", Some(json!({})), on, false, w);
            }
            Place::Size => {
                wide_menu(ui, app, "autofit", "AutoFit", "table.autofit", w, |ui, app| {
                    pic_item(ui, app, "AutoFit Contents", None, "fit_contents", "table.autofit", json!({"mode": "contents"}));
                    pic_item(ui, app, "AutoFit Window", None, "fit_window", "table.autofit", json!({"mode": "window"}));
                    pic_item(ui, app, "Fixed Column Width", None, "fit_fixed", "table.autofit", json!({"mode": "fixed"}));
                });
            }
            Place::RowsColumns => {
                shared::section(ui, "alignment", tl!("Alignment"), |ui| alignment(app, ui));
                shared::section(ui, "data", tl!("Data"), |ui| {
                    let w = col_w(ui, 2);
                    grid(ui, |ui| {
                        wide(ui, app, "sort", "Sort", "table.sort", w);
                        wide(ui, app, "formula", "Formula", "table.formula", w);
                        wide(ui, app, "repeatHeader", "Repeat Header Rows", "table.repeatHeader", w);
                        wide(ui, app, "toText", "Convert to Text", "table.toText", w);
                    });
                });
            }
            Place::Borders | Place::Arrange => {}
        }
    }
}

fn styles(app: &mut WordApp, ui: &mut Ui) {
    let story = app.session.sel.focus.story;
    let table = app.session.sel.focus.path.cell().and_then(|(tp, _, _)| app.session.doc.table(story, &tp));
    let current_id = table.and_then(|t| t.props.style.clone());
    // Ensure imported/restored documents without visible table styles still populate the gallery.
    if !app.session.doc.styles.styles.iter().any(|s| s.kind == wordcraft_doc::StyleKind::Table && s.id != "TableGrid" && !s.hidden) {
        app.session.doc.styles.add_table_gallery();
    }
    // The document's own styles first, so a new one shows without opening the menu.
    let mut styles: Vec<(bool, String, String)> = app
        .session
        .doc
        .styles
        .styles
        .iter()
        .filter(|s| s.kind == wordcraft_doc::StyleKind::Table && !s.hidden)
        .map(|s| (s.builtin, s.id.clone(), crate::i18n::style_name(s)))
        .collect();
    styles.sort_by_key(|(builtin, _, _)| *builtin);
    let builtin = current_id.as_ref().and_then(|id| {
        app.session
            .doc
            .styles
            .get(id)
            .filter(|st| st.kind == wordcraft_doc::StyleKind::Table)
            .map(wordcraft_engine::cmd::table_style::is_builtin_table_style)
    });
    let is_current = |s: &(bool, String, String)| Some(&s.1) == current_id.as_ref();
    let shown: Vec<&(bool, String, String)> =
        shared::shown_styles(styles.len(), styles.iter().position(is_current)).into_iter().filter_map(|i| styles.get(i)).collect();
    let names: Vec<String> = shown.iter().map(|s| s.2.clone()).collect();
    let now = shown.iter().position(|s| is_current(s));
    let (picked, more) = shared::gallery(ui, &|s| tl!(s).to_string(), &names, now, &mut |ui, r, i| {
        if let Some((_, id, _)) = shown.get(i) {
            crate::previews::paint_table_style(ui, app, id, r);
        }
    });
    if let Some((_, id, _)) = picked.and_then(|i| shown.get(i)) {
        let _ = app.run("table.style", json!({"style": id}));
    }
    egui::Popup::menu(&more).show(|ui| table_style_menu(ui, app, &styles, current_id.as_deref(), builtin));
}

/// The Shading and Borders menus side by side.
fn shading_and_borders(app: &mut WordApp, ui: &mut Ui, w: f32) {
    wide_menu(ui, app, "shading", "Shading", "table.shading", w, |ui, app| {
        crate::colors::plain_item(ui, app, "No Color", "table.shading", json!({"color": null}));
        let theme = app.session.doc.settings.theme_colors.clone();
        crate::colors::menu(ui, app, &theme, Target::cmd("table.shading").remember(Remember::Shading));
    });
    wide_menu(ui, app, "borders", "Borders", "table.borders", w, border_items);
}

/// The nine cell alignments, a row for each place down the cell; then the two cell settings.
fn alignment(app: &mut WordApp, ui: &mut Ui) {
    use krub_icons::kit::{Pic, Slot, strip};
    let full = ui.available_width();
    let live = crate::widgets::enabled(app, "table.cellAlign");
    for (k, row) in [
        [("topLeft", "Align Top Left"), ("topCenter", "Align Top Center"), ("topRight", "Align Top Right")],
        [("centerLeft", "Align Center Left"), ("center", "Align Center"), ("centerRight", "Align Center Right")],
        [("bottomLeft", "Align Bottom Left"), ("bottomCenter", "Align Bottom Center"), ("bottomRight", "Align Bottom Right")],
    ]
    .into_iter()
    .enumerate()
    {
        let draw = row.map(|(v, _)| {
            move |ui: &Ui, r: egui::Rect, ink: egui::Color32| crate::icons::paint(ui.painter(), r, &format!("cellAlign_{v}"), ink, ink)
        });
        let slots: Vec<Slot> =
            row.iter().zip(&draw).map(|((_, tip), d)| Slot { enabled: live, ..Slot::icon(Pic::Draw(d), tl!(*tip), false) }).collect();
        if let Some((v, _)) = strip(ui, krub_icons::pane_ui::id(("table_cell_align", k)), full, &slots).and_then(|i| row.get(i)) {
            crate::widgets::run_from_ribbon(app, "table.cellAlign", json!({"value": v}));
        }
    }
    let w = col_w(ui, 2);
    grid(ui, |ui| {
        wide(ui, app, "textDirection", "Text Direction", "table.textDirection", w);
        wide(ui, app, "cellMargins", "Cell Margins", "table.cellMargins", w);
    });
}

/// Styles › Table: drawing and erasing cells, View Gridlines, Select and Table Properties.
fn table(app: &mut WordApp, ui: &mut Ui) {
    use crate::table_pen::TableTool;
    let tool = app.canvas.table_tool;
    let gridlines = app.session.view.table_gridlines;
    let w = col_w(ui, 2);
    grid(ui, |ui| {
        crate::widgets::pane_button(ui, app, "drawTable", "Draw Table", "table.draw", Some(json!({})), tool == Some(TableTool::Draw), false, w);
        crate::widgets::pane_button(ui, app, "eraser", "Eraser", "table.eraser", Some(json!({})), tool == Some(TableTool::Erase), false, w);
        crate::widgets::pane_button(ui, app, "gridlines", "View Gridlines", "table.viewGridlines", Some(json!({})), gridlines, false, w);
        wide_menu(ui, app, "selectTable", "Select", "table.selectTable", w, |ui, app| {
            pic_item(ui, app, "Select Cell", None, "sel_cell", "table.selectCell", json!({}));
            pic_item(ui, app, "Select Column", None, "sel_column", "table.selectColumn", json!({}));
            pic_item(ui, app, "Select Row", None, "sel_row", "table.selectRow", json!({}));
            pic_item(ui, app, "Select Table", None, "sel_table", "table.selectTable", json!({}));
        });
        wide(ui, app, "properties", "Table Properties", "table.properties", w);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use wordcraft_engine::Session;

    type H = egui_kittest::Harness<'static, WordApp>;

    /// Show the pane's sub-panel `i` (0 Styles, 1 Borders, 2 Rows and Columns), as a click on
    /// its slot does.
    fn table_tab(h: &mut H, i: usize) {
        shared::set_tab(&h.ctx, shared::Tab::ALL[i]);
        h.run_steps(3);
    }

    fn window(app: WordApp) -> H {
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
        h.run_steps(4);
        h
    }

    /// The caret in a table opens the Table pane (no Table Design or Layout tab); its × hides it
    /// until the caret leaves the table, and it comes back on the next visit.
    #[test]
    fn the_pane_follows_the_caret_into_tables() {
        let mut app = WordApp::new(Session::new(wordcraft_doc::Document::from_text("Before")), crate::Services::default());
        app.run("caret.docEnd", json!({})).unwrap();
        app.run("insert.table", json!({"rows": 2, "cols": 2})).unwrap();
        let mut h = window(app);
        assert!(h.query_by_label("Rows and Columns").is_some(), "the pane is open in the table");
        assert!(!crate::ribbon::contextual_tabs(&h.state().session).contains(&"Table Design"));
        // A pane button runs its command.
        let rows = |h: &H| h.state().session.doc.body.iter().find_map(|b| b.as_table()).map(|t| t.rows.len());
        table_tab(&mut h, 2);
        h.get_by_label("Insert Below").click();
        h.run_steps(3);
        assert_eq!(rows(&h), Some(3));
        close(&h.ctx);
        h.run_steps(3);
        assert!(h.query_by_label("Rows and Columns").is_none(), "closed");
        h.state_mut().run("caret.docStart", json!({})).unwrap();
        h.run_steps(3);
        assert!(h.query_by_label("Rows and Columns").is_none(), "outside a table");
        h.state_mut().run("caret.docEnd", json!({})).unwrap();
        h.state_mut().run("caret.up", json!({})).unwrap();
        h.run_steps(3);
        assert!(h.state().session.sel.focus.path.cell().is_some());
        assert!(h.query_by_label("Rows and Columns").is_some(), "back in a table, it opens again");
    }

    /// Clicking into a table opens the pane, and the page keeps the keyboard: what is typed next
    /// goes into the cell (the page's widget id used to change when a pane opened).
    #[test]
    fn typing_right_after_clicking_into_a_table_goes_into_the_cell() {
        let mut app = WordApp::new(Session::new(wordcraft_doc::Document::from_text("Before")), crate::Services::default());
        app.run("caret.docEnd", json!({})).unwrap();
        app.run("insert.table", json!({"rows": 2, "cols": 2})).unwrap();
        app.run("caret.docStart", json!({})).unwrap();
        let mut h = window(app);
        assert!(h.query_by_label("Rows and Columns").is_none(), "no pane outside the table");
        let cell = h.state_mut().session.layout().pages[0]
            .items
            .iter()
            .find_map(|it| match it {
                wordcraft_layout::Placed::Cell { rect, row: 0, cell: 0, .. } => Some(*rect),
                _ => None,
            })
            .unwrap();
        let at = crate::canvas::page_to_screen(h.state_mut(), 0, cell.x + cell.w / 2.0, cell.y + cell.h / 2.0).unwrap();
        h.event(egui::Event::PointerMoved(at));
        h.step();
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
            h.step();
        }
        h.run_steps(3);
        assert!(h.query_by_label("Rows and Columns").is_some(), "the pane opened");
        h.event(egui::Event::Text("Hi".into()));
        h.run_steps(2);
        let text = h.state().session.doc.plain_text(wordcraft_doc::StoryRef::Body);
        assert!(text.contains("Hi"), "typed into the cell: {text:?}");
    }

    /// The right panel (owner, 2026-11-24: the Pages-style layout) shows one pane at a time at
    /// the one fixed width: the selection's pane by itself (a table's here); Styles opens the Text
    /// pane on its Styles tab; the title menu picks another pane; a tool (Comments) comes to the
    /// front with ×, which closes it and brings back the selection's pane.
    #[test]
    fn right_panes_share_one_dock() {
        let mut app = WordApp::new(Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        app.run("insert.table", json!({"rows": 2, "cols": 2})).unwrap();
        let mut h = window(app);
        let width = |h: &H, id: &'static str| crate::panes::pane_rect(&h.ctx, id).map(|r| r.width());
        let table_w = width(&h, "right_dock");
        assert!(table_w.is_some_and(|w| (w - crate::panes::PANE_W).abs() < 20.0), "the shared width: {table_w:?}");
        assert_eq!(crate::panes::right_active(&h.ctx), Some("table"));
        h.state_mut().run("view.stylesPane", json!({"value": true})).unwrap();
        h.run_steps(3);
        assert_eq!(crate::panes::right_active(&h.ctx), Some("text"), "Styles opens the Text pane");
        assert!(h.query_by_label("Rows and Columns").is_none(), "one pane at a time");
        assert_eq!(width(&h, "right_dock"), table_w, "the width stays");
        // The title menu brings the selection's pane back.
        h.get_by_label_contains(&format!("{}, {}", tl!("Text"), tl!("panel menu"))).click();
        h.run_steps(3);
        h.get_by_label(tl!("Table")).click();
        h.run_steps(3);
        assert_eq!(crate::panes::right_active(&h.ctx), Some("table"));
        assert!(h.query_by_label("Rows and Columns").is_some());
        // A tool comes to the front; its × closes it and the table's pane is back.
        h.state_mut().run("view.commentsPane", json!({})).unwrap();
        h.run_steps(3);
        assert_eq!(crate::panes::right_active(&h.ctx), Some("comments"));
        assert_eq!(width(&h, "right_dock"), table_w, "every pane at one width");
        h.get_by_label(tl!("Close")).click();
        h.run_steps(3);
        assert_eq!(crate::panes::right_active(&h.ctx), Some("table"));
    }

    /// Everything in the Table pane fits its width (owner, 2026-11-18: the pen's Apply to row
    /// was wider than the pane, pushed its contents past the left edge and cut off "Table").
    #[test]
    fn the_table_pane_fits_the_shared_width() {
        let mut app = WordApp::new(Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        app.run("insert.table", json!({"rows": 2, "cols": 2})).unwrap();
        let mut h = window(app);
        assert_eq!(crate::panes::right_active(&h.ctx), Some("table"));
        let dock = crate::panes::pane_rect(&h.ctx, "right_dock").unwrap();
        for label in ["Table Styles", "Rows and Columns"] {
            let r = h.get_by_label(tl!(label)).rect();
            assert!(r.left() >= dock.left() && r.right() <= dock.right() + 0.5, "{label} at {r:?} is outside the pane {dock:?}");
        }
        table_tab(&mut h, 1);
        for label in ["Shading and Pen", "Line style", "Line weight", "Line color", "Selected cells", "Whole table", "No Border"] {
            let r = h.get_by_label(tl!(label)).rect();
            assert!(r.left() >= dock.left() && r.right() <= dock.right() + 0.5, "{label} at {r:?} is outside the pane {dock:?}");
        }
    }

    /// Rows and Columns sets its buttons in even grids (owner, 2026-11-22): the buttons of a
    /// grid share one width, line up in columns and rows, and stay inside the pane.
    #[test]
    fn rows_and_columns_buttons_sit_in_even_grids() {
        let mut app = WordApp::new(Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        app.run("insert.table", json!({"rows": 2, "cols": 2})).unwrap();
        let mut h = window(app);
        table_tab(&mut h, 2);
        let dock = crate::panes::pane_rect(&h.ctx, "right_dock").unwrap();
        let rect = |h: &H, l: &str| h.get_by_label(tl!(l)).rect();
        let two = [
            ["Insert Above", "Insert Below"],
            ["Insert Left", "Insert Right"],
            ["Delete Rows", "Delete Columns"],
            ["Delete Cells", "Delete Table"],
            ["Merge Cells", "Split Cells"],
            ["Distribute Rows", "Distribute Columns"],
        ];
        let w0 = rect(&h, "Insert Above").width();
        let (l0, l1) = (rect(&h, "Insert Above").left(), rect(&h, "Insert Below").left());
        for row in two {
            let (a, b) = (rect(&h, row[0]), rect(&h, row[1]));
            assert!((a.width() - w0).abs() < 0.5 && (b.width() - w0).abs() < 0.5, "{row:?} share one width");
            assert!((a.left() - l0).abs() < 0.5 && (b.left() - l1).abs() < 0.5, "{row:?} line up in columns");
            assert!((a.top() - b.top()).abs() < 0.5, "{row:?} share a row");
        }
        for l in ["Split Table", "AutoFit"] {
            let r = rect(&h, l);
            assert!((r.width() - w0).abs() < 0.5 && (r.left() - l0).abs() < 0.5, "{l} matches column 0 width");
        }
        for l in two.iter().flatten().copied().chain(["Split Table", "AutoFit"]) {
            let r = rect(&h, l);
            assert!(r.left() >= dock.left() && r.right() <= dock.right() + 0.5, "{l} at {r:?} is outside the pane {dock:?}");
        }
    }

    #[test]
    fn imported_doc_without_visible_table_styles_populates_gallery() {
        let mut doc = wordcraft_doc::Document::new();
        doc.styles.styles.retain(|s| s.kind != wordcraft_doc::StyleKind::Table || s.hidden);
        let mut app = WordApp::new(Session::new(doc), crate::Services::default());
        app.run("insert.table", json!({"rows": 2, "cols": 2})).unwrap();
        let h = window(app);
        let visible_table_styles =
            h.state().session.doc.styles.styles.iter().filter(|s| s.kind == wordcraft_doc::StyleKind::Table && !s.hidden).count();
        assert!(visible_table_styles > 1, "Table Styles gallery must have built-in styles");
    }

    /// The Borders tab's line buttons sit in four even columns, No Border across two of them,
    /// and the two Apply to choices share the width (owner, 2026-11-22).
    #[test]
    fn border_line_buttons_sit_in_an_even_grid() {
        let mut app = WordApp::new(Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        app.run("insert.table", json!({"rows": 2, "cols": 2})).unwrap();
        let mut h = window(app);
        table_tab(&mut h, 1);
        let rect = |h: &H, l: &str| h.get_by_label(tl!(l)).rect();
        let dock = crate::panes::pane_rect(&h.ctx, "right_dock").unwrap();
        let rows = [
            ["Top Border", "Bottom Border", "Left Border", "Right Border"],
            ["Inside Horizontal Border", "Inside Vertical Border", "Outside Borders", "All Borders"],
        ];
        let lefts: Vec<f32> = rows[0].iter().map(|l| rect(&h, l).left()).collect();
        let w = rect(&h, "Top Border").width();
        for row in rows {
            for (i, l) in row.iter().enumerate() {
                let r = rect(&h, l);
                assert!((r.width() - w).abs() < 0.5 && (r.left() - lefts[i]).abs() < 0.5, "{l} sits in column {i}");
                assert!(r.right() <= dock.right() + 0.5, "{l} inside the pane");
            }
        }
        let (down, up, none) = (rect(&h, "Diagonal Down Border"), rect(&h, "Diagonal Up Border"), rect(&h, "No Border"));
        assert!((down.left() - lefts[0]).abs() < 0.5 && (up.left() - lefts[1]).abs() < 0.5);
        assert!(
            (none.left() - lefts[2]).abs() < 0.5 && (none.right() - rect(&h, "Right Border").right()).abs() < 0.5,
            "No Border spans the last two columns"
        );
        let (a, b) = (rect(&h, "Selected cells"), rect(&h, "Whole table"));
        assert!((a.width() - b.width()).abs() < 0.5 && (a.top() - b.top()).abs() < 0.5);
    }

    /// The pen's Line style menu shows drawn lines (owner, 2026-11-19); each keeps its name for
    /// assistive technology, and picking one sets the pen.
    #[test]
    fn the_line_style_menu_picks_by_its_drawn_lines() {
        let mut app = WordApp::new(Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        app.run("insert.table", json!({"rows": 2, "cols": 2})).unwrap();
        let mut h = window(app);
        table_tab(&mut h, 1);
        h.get_by(|n| n.role() == egui::accesskit::Role::ComboBox && n.value().as_deref() == Some("Solid line")).click();
        h.run_steps(3);
        for label in ["Solid line", "Dashed line", "Dotted line", "Double line", "Dash-dot line", "Thick line"] {
            assert!(h.query_by_label(label).is_some(), "{label} is in the menu");
        }
        h.get_by_label("Dotted line").click();
        h.run_steps(3);
        assert_eq!(h.state().border_pen.style, "dotted");
        assert!(h.query_by_label("Dashed line").is_none(), "the menu closes");
        assert!(
            h.query_by(|n| n.role() == egui::accesskit::Role::ComboBox && n.value().as_deref() == Some("Dotted line")).is_some(),
            "the box names the new style"
        );
    }

    /// Navigation is the left panel (owner, 2026-11-24: the Pages-style layout), closed at first
    /// (owner, 2026-11-29) and shown from View; the right panel, shown at first, shows Text while nothing is selected, a table's pane while
    /// the caret is in one, and Text again after. The bar's buttons hide and show each panel; a
    /// hidden right panel stays hidden when an object is selected.
    #[test]
    fn the_dock_stays_with_navigation_and_folds() {
        let mut app = WordApp::new(Session::new(wordcraft_doc::Document::from_text("Before")), crate::Services::default());
        app.show_startup_panels();
        let mut h = window(app);
        let width = |h: &H, id: &'static str| crate::panes::pane_rect(&h.ctx, id).map(|r| r.width());
        let active = |h: &H| crate::panes::right_active(&h.ctx);
        assert!(!h.state().session.view.nav_pane, "Navigation starts closed (Show at start's default)");
        assert!(!crate::panes::right_collapsed(&h.ctx), "the right panel starts open (Show at start's default)");
        h.state_mut().run("view.navigationPane", json!({"value": true})).unwrap();
        h.run_steps(3);
        assert_eq!(width(&h, "left_nav"), width(&h, "right_dock"), "both panels share one width");
        assert_eq!(active(&h), Some("text"), "Text while nothing is selected");
        h.state_mut().run("caret.docEnd", json!({})).unwrap();
        h.state_mut().run("insert.table", json!({"rows": 2, "cols": 2})).unwrap();
        h.run_steps(3);
        assert_eq!(active(&h), Some("table"));
        assert!(h.state().session.view.nav_pane, "Navigation stays in its own panel");
        h.state_mut().run("caret.docStart", json!({})).unwrap();
        h.run_steps(3);
        assert_eq!(active(&h), Some("text"), "out of the table, back to Text");
        // Hide the right panel: a selection doesn't bring it back; its button does.
        h.get_by_label(tl!("Hide Side Panel")).click();
        h.run_steps(3);
        assert!(crate::panes::right_collapsed(&h.ctx));
        h.state_mut().run("caret.docEnd", json!({})).unwrap();
        h.state_mut().run("caret.up", json!({})).unwrap();
        h.run_steps(3);
        assert!(crate::panes::right_collapsed(&h.ctx), "a selection doesn't show the panel");
        assert!(h.query_by_label("Rows and Columns").is_none());
        h.get_by_label(tl!("Show Side Panel")).click();
        h.run_steps(3);
        assert!(!crate::panes::right_collapsed(&h.ctx));
        assert_eq!(active(&h), Some("table"));
        // The left panel's button hides Navigation.
        h.get_by_label(tl!("Hide Navigation Panel")).click();
        h.run_steps(3);
        assert!(!h.state().session.view.nav_pane);
        assert!(width(&h, "left_nav").is_none() || h.query_by_label(tl!("Show Navigation Panel")).is_some());
    }

    /// File › Options › General › Side panels (SIDE.1): swapped, Navigation is on the right and
    /// the side panel on the left; the bar's left button hides whichever panel is on the left.
    #[test]
    fn the_side_panels_swap() {
        let app = WordApp::new(Session::new(wordcraft_doc::Document::from_text("Before")), crate::Services::default());
        let mut h = window(app);
        let rect = |h: &H, id: &'static str| crate::panes::pane_rect(&h.ctx, id);
        h.state_mut().run("view.navigationPane", json!({"value": true})).unwrap();
        h.run_steps(3);
        let (nav, dock) = (rect(&h, "left_nav").unwrap(), rect(&h, "right_dock").unwrap());
        assert!(nav.max.x <= dock.min.x, "by default Navigation is left of the side panel");
        assert_eq!(crate::panes::panel_widths(h.state(), &h.ctx), (crate::panes::PANE_W, crate::panes::PANE_W));
        h.state_mut().ui.panels_swapped = true;
        h.run_steps(3);
        let (nav, dock) = (rect(&h, "left_nav").unwrap(), rect(&h, "right_dock").unwrap());
        assert!(dock.max.x <= nav.min.x, "swapped, Navigation is right of the side panel");
        // Only the side panel shows: its width is on the left.
        h.state_mut().run("view.navigationPane", json!({"value": false})).unwrap();
        h.run_steps(3);
        assert_eq!(crate::panes::panel_widths(h.state(), &h.ctx), (crate::panes::PANE_W, 0.0));
        h.state_mut().run("view.navigationPane", json!({"value": true})).unwrap();
        h.run_steps(3);
        // The button at the bar's left now hides the side panel, the one at its right Navigation.
        let middle = h.ctx.content_rect().center().x;
        let left = h.get_by_label(tl!("Hide Side Panel"));
        assert!(left.rect().center().x < middle, "the side panel's button is at the bar's left");
        left.click();
        h.run_steps(3);
        assert!(crate::panes::right_collapsed(&h.ctx), "the left button hides the side panel");
        assert!(h.state().session.view.nav_pane, "Navigation stays");
        let right = h.get_by_label(tl!("Hide Navigation Panel"));
        assert!(right.rect().center().x > middle, "Navigation's button is at the bar's right");
        right.click();
        h.run_steps(3);
        assert!(!h.state().session.view.nav_pane);
        assert_eq!(crate::panes::panel_widths(h.state(), &h.ctx), (0.0, 0.0));
    }

    /// File › Options › General › Show at start (SIDE.2): each choice sets both panels at launch,
    /// whatever they were left as; a window under 900 pt starts with neither.
    #[test]
    fn the_panels_start_as_set() {
        use crate::StartupPanels as S;
        for (width, which, nav, side) in [
            (1440.0, S::SidePanelOnly, false, true),
            (1440.0, S::Both, true, true),
            (1440.0, S::NavigationOnly, true, false),
            (1440.0, S::None, false, false),
            (700.0, S::Both, false, false),
        ] {
            let app = WordApp::new(Session::new(wordcraft_doc::Document::from_text("Before")), crate::Services::default());
            let mut h = egui_kittest::Harness::builder().with_size(vec2(width, 900.0)).build_ui_state(
                |ui, app: &mut WordApp| {
                    let ctx = ui.ctx().clone();
                    app.logic(&ctx);
                    app.ui(ui);
                },
                app,
            );
            h.run_steps(2);
            // Last run left them the other way round.
            h.state_mut().session.view.nav_pane = !nav;
            crate::panes::set_right_collapsed(&h.ctx, side);
            h.state_mut().ui.startup_panels = which;
            h.state_mut().show_startup_panels();
            h.run_steps(3);
            assert_eq!(h.state().session.view.nav_pane, nav, "{which:?} at {width}: Navigation");
            assert_eq!(!crate::panes::right_collapsed(&h.ctx), side, "{which:?} at {width}: side panel");
            // Only at launch: the bar's buttons change them freely afterwards.
            h.state_mut().run("view.navigationPane", json!({"value": !nav})).unwrap();
            h.run_steps(3);
            assert_eq!(h.state().session.view.nav_pane, !nav, "{which:?} at {width}: Navigation follows the user");
        }
    }
}
