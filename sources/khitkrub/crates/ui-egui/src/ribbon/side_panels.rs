//! The side panes of the one-line ribbon (owner, 2026-12-06): what the Home and Data tabs no
//! longer show on their line. Format Cells is open from the start; the ribbon's pane buttons and
//! the pane's title menu switch between them.

use krub_icons::kit::{self, Pic, Pill, Slot, Tile};
use krub_icons::parts::Num;

use super::controls::{act, run_menu_item};
use super::{Icon, SheetApp, Ui, json};

/// Format Cells: number, alignment, font, border, fill and protection.
pub const FORMAT_PANE: &str = "fmtCells";
/// Cell styles, Format as Table and Conditional Formatting.
pub const STYLES_PANE: &str = "cellStyles";
/// Insert, delete, size and hide rows, columns and sheets.
pub const ROWS_PANE: &str = "rowsCols";
/// The Data tab's less used tools.
pub const DATA_PANE: &str = "dataTools";

/// Every side pane, in the order of the pane title's menu.
pub const SIDE_PANES: [&str; 4] = [FORMAT_PANE, STYLES_PANE, ROWS_PANE, DATA_PANE];

/// A side pane's English title, `None` for any other pane.
pub fn pane_title(id: &str) -> Option<&'static str> {
    Some(match id {
        FORMAT_PANE => "Format Cells",
        STYLES_PANE => "Styles",
        ROWS_PANE => "Rows, Columns & Sheets",
        DATA_PANE => "Data Tools",
        _ => return None,
    })
}

/// A side pane's icon, in the panel title's menu.
pub fn pane_icon(id: &str) -> Option<Icon> {
    Some(match id {
        FORMAT_PANE => Icon::Format,
        STYLES_PANE => Icon::CellStyles,
        ROWS_PANE => Icon::Insert,
        DATA_PANE => Icon::TextColumns,
        _ => return None,
    })
}

/// Draws side pane `id`'s body.
pub fn show_pane(app: &mut SheetApp, ui: &mut Ui, id: &str) {
    match id {
        FORMAT_PANE => super::format_cells_pane::show(app, ui),
        STYLES_PANE => styles(app, ui),
        ROWS_PANE => rows_columns(app, ui),
        DATA_PANE => super::data_tools_pane::data_tools_pane(app, ui),
        _ => {}
    }
}

fn styles(app: &mut SheetApp, ui: &mut Ui) {
    crate::widgets::pane_section(ui, "Conditional Formatting", |ui| conditional_formatting(app, ui));
    crate::widgets::pane_section(ui, "Cell Styles", |ui| super::galleries::cell_style_gallery(app, ui, true));
    crate::widgets::pane_section(ui, "Format as Table", |ui| super::galleries::table_gallery(app, ui, "home.formatAsTable", true));
}

/// A command of a side pane: its picture, short name, full name (the tooltip and accessible name),
/// id and parameters.
type Item<'a> = (Picture, &'a str, &'a str, &'a str, serde_json::Value);

fn rows_columns(app: &mut SheetApp, ui: &mut Ui) {
    use Picture::{I, L};
    let lang = app.ui.language;
    let protect = if app.active_sheet_protected() { "Unprotect Sheet…" } else { "Protect Sheet…" };
    // Numbers'-inspector-like rows (owner, 2026-12-06): the size as numbers with Fit, insert and
    // delete as tiles, hide and unhide as joined pairs.
    let (height, width) = app
        .session
        .active()
        .and_then(|d| {
            let sh = d.wb.active()?;
            let a = d.selection.active;
            Some((f64::from(sh.row_height(a.row)) * 0.75, gridcraft_engine::cmd::format::points_to_chars(f64::from(sh.col_width(a.col)))))
        })
        .unwrap_or((15.0, 8.43));
    crate::widgets::pane_section(ui, "Size", |ui| {
        match size_row(ui, lang, "Row height", (height, 1500.0, " pt"), "AutoFit Row Height") {
            Some(SizeEdit::Set(v)) => act(app, "home.rowHeight", json!({"points": v})),
            Some(SizeEdit::Fit) => act(app, "home.autofitRowHeight", json!({})),
            None => {}
        }
        match size_row(ui, lang, "Column width", (width, 255.0, ""), "AutoFit Column Width") {
            Some(SizeEdit::Set(v)) => act(app, "home.columnWidth", json!({"chars": v})),
            Some(SizeEdit::Fit) => act(app, "home.autofitColumnWidth", json!({})),
            None => {}
        }
        if Pill::new(lang.tr("Default Width…")).centred().show(ui).clicked() {
            app.open_dialog("defaultWidth", json!({}));
        }
    });
    crate::widgets::pane_section(ui, "Insert", |ui| {
        tiles(
            app,
            ui,
            &[
                (L("insertAbove"), "Rows", "Insert Sheet Rows", "home.insertRows", json!({})),
                (L("insertLeft"), "Columns", "Insert Sheet Columns", "home.insertColumns", json!({})),
                (L("sel_cell"), "Cells…", "Insert Cells…", "dialog:insertCells", json!({})),
                (I(Icon::Sheet), "Sheet", "Insert Sheet", "home.insertSheet", json!({})),
            ],
        );
    });
    crate::widgets::pane_section(ui, "Delete", |ui| {
        tiles(
            app,
            ui,
            &[
                (L("del_row"), "Rows", "Delete Sheet Rows", "home.deleteRows", json!({})),
                (L("del_column"), "Columns", "Delete Sheet Columns", "home.deleteColumns", json!({})),
                (L("del_cell"), "Cells…", "Delete Cells…", "dialog:deleteCells", json!({})),
                (L("del_table"), "Sheet", "Delete Sheet", "home.deleteSheet", json!({})),
            ],
        );
    });
    crate::widgets::pane_section(ui, "Hide & Unhide", |ui| {
        for (label, hide, unhide) in [
            ("Rows", ("Hide Rows", "home.hideRows"), ("Unhide Rows", "home.unhideRows")),
            ("Columns", ("Hide Columns", "home.hideColumns"), ("Unhide Columns", "home.unhideColumns")),
            ("Sheet", ("Hide Sheet", "sheet.hide"), ("Unhide Sheet…", "sheet.unhide")),
        ] {
            let unhide_name = if unhide.1 == "sheet.unhide" { "Unhide…" } else { "Unhide" };
            let slot = |label, name| Slot { name: lang.tr(name), ..Slot::text(lang.tr(label), false) };
            let slots = [slot("Hide", hide.0), slot(unhide_name, unhide.0)];
            kit::row(ui, lang.tr(label), |ui, _, w| {
                let mut each: Vec<egui::Response> = Vec::with_capacity(2);
                kit::strip_with(ui, egui::Id::unique(("rows_pane_hide", label)), w, &slots, &mut |_, r| each.push(r.clone()));
                for (r, id) in each.iter().zip([hide.1, unhide.1]) {
                    run_menu_item(app, ui, r, id, &json!({}));
                }
            });
        }
    });
    crate::widgets::pane_section(ui, "Sheet", |ui| {
        pills(
            app,
            ui,
            &[
                (I(Icon::Pen), "Rename…", "Rename Sheet", "dialog:renameSheet", json!({})),
                (I(Icon::Copy), "Move or Copy…", "Move or Copy Sheet…", "dialog:moveSheet", json!({})),
                (I(Icon::Lock), protect, protect, "dialog:protectSheet", json!({})),
            ],
        );
    });
}

enum SizeEdit {
    Set(f64),
    Fit,
}

/// A size as a number (Numbers' Row & Column Size) and Fit after it: `(value, most, unit)`.
/// Returns what changed.
fn size_row(ui: &mut Ui, lang: crate::i18n::Language, label: &str, (value, most, unit): (f64, f64, &str), fit: &str) -> Option<SizeEdit> {
    const FIT_W: f32 = 52.0;
    let label = lang.tr(label);
    let steps = ["Increase", "Decrease"].map(|s| format!("{} {label}", lang.tr(s)));
    kit::row(ui, label, |ui, id, w| {
        let num = Num { value, range: 0.0..=most, step: 1.0, unit, steps: [&steps[0], &steps[1]] };
        let set = krub_icons::parts::number_box(ui, id, w - FIT_W - kit::GAP, num).map(SizeEdit::Set);
        ui.add_space(kit::GAP);
        let r = Pill::new(lang.tr("Fit")).name(lang.tr(fit)).centred().width(FIT_W).show(ui).on_hover_text(lang.tr(fit));
        if r.clicked() { Some(SizeEdit::Fit) } else { set }
    })
}

/// Commands as four tiles in a row (insert and delete).
fn tiles(app: &mut SheetApp, ui: &mut Ui, items: &[Item]) {
    let lang = app.ui.language;
    let w = kit::col_w(ui, 4);
    kit::grid(ui, |ui| {
        for (pic, label, tip, id, p) in items {
            let draw = |ui: &Ui, r: egui::Rect, ink: egui::Color32| draw_pic(ui, r, *pic, ink);
            let r = Tile::new(lang.tr(label), Pic::Draw(&draw)).name(lang.tr(tip)).width(w).show(ui).on_hover_text(lang.tr(tip));
            run_menu_item(app, ui, &r, id, p);
        }
    });
}

/// A side pane button's picture: an icon from the set, or a picture from the shared line set.
#[derive(Clone, Copy)]
pub(super) enum Picture {
    I(Icon),
    L(&'static str),
}

fn draw_pic(ui: &Ui, r: egui::Rect, pic: Picture, ink: egui::Color32) {
    match pic {
        Picture::I(icon) => crate::widgets::paint_icon(ui, r, icon, ink),
        Picture::L(name) => {
            if !krub_icons::line::paint(ui.painter(), r, name, ink, !ui.is_enabled()) {
                crate::widgets::paint_icon(ui, r, Icon::Insert, ink);
            }
        }
    }
}

/// Commands as pills in two even columns (owner, 2026-12-06: "equal in length").
pub(super) fn pills(app: &mut SheetApp, ui: &mut Ui, items: &[Item]) {
    let lang = app.ui.language;
    let w = kit::col_w(ui, 2);
    kit::grid(ui, |ui| {
        for (pic, label, tip, id, p) in items {
            let draw = |ui: &Ui, r: egui::Rect, ink: egui::Color32| draw_pic(ui, r, *pic, ink);
            let mut r = Pill::new(lang.tr(label)).name(lang.tr(tip)).pic(Pic::Draw(&draw)).width(w).show(ui);
            if label != tip {
                r = r.on_hover_text(lang.tr(tip));
            }
            run_menu_item(app, ui, &r, id, p);
        }
    });
}

/// Conditional Formatting: the five rule kinds and Clear Rules open their menus, three to a row;
/// New Rule and Manage Rules under them.
fn conditional_formatting(app: &mut SheetApp, ui: &mut Ui) {
    use super::home::{
        cf_clear_items, cf_color_scale_items, cf_data_bar_items, cf_highlight_items, cf_icon_set_items, cf_manage, cf_new_rule, cf_top_bottom_items,
    };
    let lang = app.ui.language;
    type Items = fn(&mut SheetApp, &mut Ui);
    // Short names on the tiles; the full one is the tooltip.
    let kinds: [(&str, &str, &str, Items); 6] = [
        ("highlight", "Highlight", "Highlight Cells Rules", cf_highlight_items),
        ("topBottom", "Top/Bottom", "Top/Bottom Rules", cf_top_bottom_items),
        ("dataBars", "Data Bars", "Data Bars", cf_data_bar_items),
        ("colorScales", "Color Scales", "Color Scales", cf_color_scale_items),
        ("iconSets", "Icon Sets", "Icon Sets", cf_icon_set_items),
        ("clear", "Clear Rules", "Clear Rules", cf_clear_items),
    ];
    let w = kit::col_w(ui, 3);
    kit::grid(ui, |ui| {
        for (pic, label, tip, items) in kinds {
            let draw = |ui: &Ui, r: egui::Rect, ink: egui::Color32| cf_picture(ui, r, pic, ink);
            let r = Tile::new(lang.tr(label), Pic::Draw(&draw)).name(lang.tr(tip)).menu().width(w).show(ui).on_hover_text(lang.tr(tip));
            egui::Popup::menu(&r).show(|ui| items(app, ui));
        }
    });
    ui.add_space(2.0);
    let w = kit::col_w(ui, 2);
    kit::grid(ui, |ui| {
        let icon = |ui: &mut Ui, icon: Icon, name: &str| {
            let draw = |ui: &Ui, r: egui::Rect, ink: egui::Color32| crate::widgets::paint_icon(ui, r, icon, ink);
            Pill::new(lang.tr(name)).pic(Pic::Draw(&draw)).width(w).show(ui).clicked()
        };
        if icon(ui, Icon::Plus, "New Rule…") {
            cf_new_rule(app);
        }
        if icon(ui, Icon::Settings, "Manage Rules…") {
            cf_manage(app);
        }
    });
}

/// The pictures of the Conditional Formatting tiles, drawn here (original).
fn cf_picture(ui: &Ui, r: egui::Rect, kind: &str, ink: egui::Color32) {
    use egui::{Color32, Stroke, pos2, vec2};
    let p = ui.painter();
    let on = ui.is_enabled();
    let c = |rgb: (u8, u8, u8)| if on { Color32::from_rgb(rgb.0, rgb.1, rgb.2) } else { ink }; // pane_guard: a picture's own colours
    let r = r.shrink(1.0);
    let line = Stroke::new(1.2, ink);
    match kind {
        "highlight" => {
            // A column of cells, the middle one lit.
            for i in 0..3 {
                let cell = egui::Rect::from_min_size(pos2(r.left() + 3.0, r.top() + 1.0 + i as f32 * 6.7), vec2(r.width() - 6.0, 6.0));
                if i == 1 {
                    p.rect_filled(cell, 1.0, c((0xF8, 0x69, 0x6B)));
                }
                p.rect_stroke(cell, 1.0, line, egui::StrokeKind::Inside);
            }
        }
        "topBottom" => {
            // Bars, the top one lit.
            for (i, w) in [1.0f32, 0.75, 0.5].into_iter().enumerate() {
                let bar = egui::Rect::from_min_size(pos2(r.left() + 2.0, r.top() + 2.0 + i as f32 * 6.7), vec2((r.width() - 4.0) * w, 4.5));
                p.rect_filled(bar, 1.0, if i == 0 { c((0x0F, 0x6E, 0x56)) } else { ink.gamma_multiply(0.45) });
            }
        }
        "dataBars" => {
            for (i, w) in [0.9f32, 0.55, 0.75].into_iter().enumerate() {
                let bar = egui::Rect::from_min_size(pos2(r.left() + 2.0, r.top() + 2.0 + i as f32 * 6.7), vec2((r.width() - 4.0) * w, 4.5));
                p.rect_filled(bar, 1.0, c((0x63, 0x8E, 0xC6)));
            }
        }
        "colorScales" => {
            for (i, col) in [(0x63, 0xBE, 0x7B), (0xFF, 0xEB, 0x84), (0xF8, 0x69, 0x6B)].into_iter().enumerate() {
                let cell = egui::Rect::from_min_size(pos2(r.left() + 3.0, r.top() + 1.0 + i as f32 * 6.7), vec2(r.width() - 6.0, 6.0));
                p.rect_filled(cell, 1.0, c(col));
            }
        }
        "iconSets" => {
            let x = r.center().x;
            for (i, (col, dir)) in [((0x2E, 0x9E, 0x5B), -1.0f32), ((0xE8, 0xA3, 0x17), 0.0), ((0xD6, 0x3B, 0x3B), 1.0)].into_iter().enumerate() {
                let y = r.top() + 3.5 + i as f32 * 6.7;
                let a = pos2(x - 5.0, y - 2.5 * dir);
                let b = pos2(x + 5.0, y + 2.5 * dir);
                p.arrow(a, b - a, Stroke::new(1.6, c(col)));
            }
        }
        _ => crate::widgets::paint_icon(ui, r, Icon::Eraser, ink),
    }
}
