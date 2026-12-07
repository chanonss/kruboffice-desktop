//! The side panes of the one-line ribbon (owner, 2026-12-06): what the Home and Data tabs no
//! longer show on their line. Format Cells is open from the start; the ribbon's pane buttons and
//! the pane's title menu switch between them.

use super::controls::{act, run_menu_item};
use super::home::{alignment_extras, font_combo, font_style, size_combo};
use super::{HAlign, Icon, SheetApp, Ui, color_palette, json, small_button, toggle_button, vec2};
use gridcraft_engine::model::BorderStyle;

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

/// The page the Format Cells pane shows, kept between frames.
fn page_id() -> egui::Id {
    egui::Id::unique("format_cells_pane_page")
}

const PAGES: [(&str, Icon); 6] = [
    ("Number", Icon::Currency),
    ("Alignment", Icon::AlignLeft),
    ("Font", Icon::FontColor),
    ("Border", Icon::Borders),
    ("Fill", Icon::Fill),
    ("Protection", Icon::Lock),
];

/// A page tile of the Format Cells pane: the icon over the name, lit while its page shows.
fn page_tile(ui: &mut Ui, icon: Icon, label: &str, on: bool, width: f32) -> egui::Response {
    let t = crate::theme::Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(width, 48.0), egui::Sense::click());
    let fill = if on {
        t.selected
    } else if resp.hovered() {
        t.hover
    } else {
        t.window
    };
    let border = if on { t.accent } else { t.separator };
    ui.painter().rect(r.shrink(0.5), 4.0, fill, egui::Stroke::new(if on { 1.0 } else { 0.75 }, border), egui::StrokeKind::Inside);
    crate::widgets::paint_icon(ui, egui::Rect::from_center_size(egui::pos2(r.center().x, r.top() + 16.0), vec2(20.0, 20.0)), icon, t.text);
    let job = egui::text::LayoutJob {
        wrap: egui::text::TextWrapping::truncate_at_width((width - 6.0).max(1.0)),
        ..egui::text::LayoutJob::simple_singleline(label.to_string(), crate::theme::ui_font(11.5), t.text)
    };
    let galley = ui.painter().layout_job(job);
    let gs = galley.size();
    ui.painter().galley(egui::pos2(r.center().x - gs.x / 2.0, r.top() + 30.0), galley, t.text);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, label));
    resp
}

/// Draws side pane `id`'s body.
pub fn show_pane(app: &mut SheetApp, ui: &mut Ui, id: &str) {
    match id {
        FORMAT_PANE => format_cells(app, ui),
        STYLES_PANE => styles(app, ui),
        ROWS_PANE => rows_columns(app, ui),
        DATA_PANE => super::data::data_tools_pane(app, ui),
        _ => {}
    }
}

fn format_cells(app: &mut SheetApp, ui: &mut Ui) {
    let lang = app.ui.language;
    let mut page: String = ui.data(|d| d.get_temp(page_id())).unwrap_or_else(|| "Number".to_string());
    // The pages as tiles, icon over name, three to a row (KhianKrub's pane tabs).
    let w = ((ui.available_width() - 2.0 * 6.0) / 3.0).floor().max(40.0);
    for row in PAGES.chunks(3) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (name, icon) in row {
                if page_tile(ui, *icon, lang.tr(name), page == *name, w).clicked() {
                    page = (*name).to_string();
                }
            }
        });
        ui.add_space(6.0);
    }
    ui.data_mut(|d| d.insert_temp(page_id(), page.clone()));
    ui.add_space(6.0);
    let st = font_style(app);
    crate::widgets::in_pane(|| match page.as_str() {
        "Alignment" => {
            heading(ui, "Alignment");
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                for (icon, h, id, tip) in [
                    (Icon::AlignLeft, HAlign::Left, "home.alignLeft", "Align Left"),
                    (Icon::AlignCenter, HAlign::Center, "home.alignCenter", "Center"),
                    (Icon::AlignRight, HAlign::Right, "home.alignRight", "Align Right"),
                ] {
                    if toggle_button(ui, icon, st.align.h == h, tip).clicked() {
                        act(app, id, json!({}));
                    }
                }
                if toggle_button(ui, Icon::Wrap, st.align.wrap, "Wrap Text").clicked() {
                    act(app, "home.wrapText", json!({}));
                }
            });
            alignment_extras(app, ui);
            heading(ui, "Merge");
            buttons(
                app,
                ui,
                &[
                    (Pic::I(Icon::Merge), "Merge & Center", "Merge & Center", "home.mergeCenter", json!({})),
                    (Pic::I(Icon::Merge), "Merge Across", "Merge Across", "home.mergeAcross", json!({})),
                    (Pic::I(Icon::Merge), "Merge Cells", "Merge Cells", "home.mergeCells", json!({})),
                    (Pic::I(Icon::Ungroup), "Unmerge Cells", "Unmerge Cells", "home.unmergeCells", json!({})),
                ],
            );
            more(app, ui, "Format Cell Alignment…", "Alignment");
        }
        "Font" => {
            heading(ui, "Font");
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                font_combo(app, ui, &st);
                size_combo(app, ui, &st);
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                for (icon, on, id, tip) in [
                    (Icon::Bold, st.font.bold, "home.bold", "Bold"),
                    (Icon::Italic, st.font.italic, "home.italic", "Italic"),
                    (Icon::Strike, st.font.strike, "home.strikethrough", "Strikethrough"),
                ] {
                    if toggle_button(ui, icon, on, tip).clicked() {
                        act(app, id, json!({}));
                    }
                }
                if small_button(ui, Icon::Plus, "", "Increase Font Size", false).clicked() {
                    act(app, "home.increaseFontSize", json!({}));
                }
                if small_button(ui, Icon::Minus, "", "Decrease Font Size", false).clicked() {
                    act(app, "home.decreaseFontSize", json!({}));
                }
            });
            heading(ui, "Underline");
            buttons(
                app,
                ui,
                &[
                    (Pic::I(Icon::Underline), "Underline", "Underline", "home.underline", json!({"style": "single"})),
                    (Pic::I(Icon::Underline), "Double Underline", "Double Underline", "home.underline", json!({"style": "double"})),
                ],
            );
            heading(ui, "Font Color");
            let colors = super::theme_colors_for(app);
            if let Some(c) = color_palette(ui, &colors, "Automatic") {
                if c != "none" {
                    app.grid.last_font_color = c.clone();
                }
                act(app, "home.fontColor", json!({"color": if c == "none" { "auto".to_string() } else { c }}));
            }
            more(app, ui, "Format Cells…", "Font");
        }
        "Border" => {
            heading(ui, "Border");
            border_page(app, ui);
            more(app, ui, "More Borders…", "Border");
        }
        "Fill" => {
            heading(ui, "Fill Color");
            let colors = super::theme_colors_for(app);
            if let Some(c) = color_palette(ui, &colors, "No Fill") {
                if c != "none" {
                    app.grid.last_fill = c.clone();
                }
                act(app, "home.fillColor", json!({"color": c}));
            }
            more(app, ui, "Format Cells…", "Fill");
        }
        "Protection" => {
            heading(ui, "Protection");
            let protect = if app.active_sheet_protected() { "Unprotect Sheet…" } else { "Protect Sheet…" };
            buttons(
                app,
                ui,
                &[
                    (Pic::I(Icon::Lock), "Lock Cell", "Lock Cell", "home.lockCell", json!({})),
                    (Pic::I(Icon::Sheet), protect, protect, "dialog:protectSheet", json!({})),
                    (Pic::I(Icon::Book), "Protect Workbook…", "Protect Workbook…", "dialog:protectWorkbook", json!({})),
                ],
            );
            more(app, ui, "Format Cells…", "Protection");
        }
        _ => number(app, ui, &st),
    });
}

/// The Number page: every format with the active cell's value in it, then the decimals.
fn number(app: &mut SheetApp, ui: &mut Ui, st: &gridcraft_engine::model::Style) {
    let lang = app.ui.language;
    heading(ui, "Number Format");
    let code = st.num_fmt.as_str().to_string();
    let sample = app.session.active().and_then(|d| d.wb.active().map(|sh| sh.value(d.selection.active))).unwrap_or_default();
    // An empty cell shows each format with a sample number (a date's serial, so dates show too).
    let sample = if sample.is_empty() { gridcraft_engine::core::Value::from(46362.5) } else { sample };
    for name in [
        "General",
        "Number",
        "Currency",
        "Accounting",
        "Short Date",
        "Long Date",
        "Thai Long Date",
        "Time",
        "Percentage",
        "Fraction",
        "Scientific",
        "Text",
    ] {
        let fmt = gridcraft_engine::cmd::format::format_code_for(name);
        let preview = app.session.active().map(|d| gridcraft_engine::display::format(&sample, fmt, &d.wb).text).unwrap_or_default();
        // A preview the interface font can't draw (Thai months without a Thai face) is left out.
        let font = crate::theme::ui_font(12.5);
        let preview = if ui.ctx().fonts_mut(|f| f.has_glyphs(&font, &preview)) { preview } else { String::new() };
        let w = ui.available_width();
        let row = ui.add(egui::Button::selectable(fmt == code, lang.tr(name)).right_text(preview).min_size(vec2(w, 24.0)));
        if row.clicked() {
            act(app, "home.numberFormat", json!({"format": name}));
        }
    }
    heading(ui, "Decimals");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for (icon, id, tip) in [
            (Icon::Currency, "home.accounting", "Accounting Number Format"),
            (Icon::Percent, "home.percent", "Percent Style"),
            (Icon::Comma, "home.comma", "Comma Style"),
            (Icon::DecInc, "home.increaseDecimal", "Increase Decimal"),
            (Icon::DecDec, "home.decreaseDecimal", "Decrease Decimal"),
        ] {
            if small_button(ui, icon, "", tip, false).clicked() {
                act(app, id, json!({}));
            }
        }
    });
    more(app, ui, "More Number Formats…", "Number");
}

fn styles(app: &mut SheetApp, ui: &mut Ui) {
    crate::widgets::pane_section(ui, "Conditional Formatting", |ui| conditional_formatting(app, ui));
    crate::widgets::in_pane(|| {
        crate::widgets::pane_section(ui, "Cell Styles", |ui| super::galleries::cell_style_gallery(app, ui));
        crate::widgets::pane_section(ui, "Format as Table", |ui| super::galleries::table_gallery(app, ui, "home.formatAsTable"));
    });
}

fn rows_columns(app: &mut SheetApp, ui: &mut Ui) {
    let lang = app.ui.language;
    let protect = if app.active_sheet_protected() { "Unprotect Sheet…" } else { "Protect Sheet…" };
    // Numbers'-inspector-like rows (owner, 2026-12-06): the size as numbers with Fit, insert and
    // delete as joined icon strips named underneath, hide and unhide as joined pairs.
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
        if let Some(v) = size_row(ui, lang.tr("Row height"), height, " pt", 1.0, "AutoFit Row Height", app) {
            match v {
                SizeEdit::Set(v) => act(app, "home.rowHeight", json!({"points": v})),
                SizeEdit::Fit => act(app, "home.autofitRowHeight", json!({})),
            }
        }
        if let Some(v) = size_row(ui, lang.tr("Column width"), width, "", 1.0, "AutoFit Column Width", app) {
            match v {
                SizeEdit::Set(v) => act(app, "home.columnWidth", json!({"chars": v})),
                SizeEdit::Fit => act(app, "home.autofitColumnWidth", json!({})),
            }
        }
        if ui.link(lang.tr("Default Width…")).clicked() {
            app.open_dialog("defaultWidth", json!({}));
        }
    });
    crate::widgets::pane_section(ui, "Insert", |ui| {
        joined_strip(
            app,
            ui,
            &[
                (Pic::L("insertAbove"), "Rows", "Insert Sheet Rows", "home.insertRows", json!({})),
                (Pic::L("insertLeft"), "Columns", "Insert Sheet Columns", "home.insertColumns", json!({})),
                (Pic::L("sel_cell"), "Cells…", "Insert Cells…", "dialog:insertCells", json!({})),
                (Pic::I(Icon::Sheet), "Sheet", "Insert Sheet", "home.insertSheet", json!({})),
            ],
        );
    });
    crate::widgets::pane_section(ui, "Delete", |ui| {
        joined_strip(
            app,
            ui,
            &[
                (Pic::L("del_row"), "Rows", "Delete Sheet Rows", "home.deleteRows", json!({})),
                (Pic::L("del_column"), "Columns", "Delete Sheet Columns", "home.deleteColumns", json!({})),
                (Pic::L("del_cell"), "Cells…", "Delete Cells…", "dialog:deleteCells", json!({})),
                (Pic::L("del_table"), "Sheet", "Delete Sheet", "home.deleteSheet", json!({})),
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
            pair_row(app, ui, label, [("Hide", hide.0, hide.1), (unhide_name, unhide.0, unhide.1)]);
        }
    });
    crate::widgets::pane_section(ui, "Sheet", |ui| {
        buttons(
            app,
            ui,
            &[
                (Pic::I(Icon::Pen), "Rename…", "Rename Sheet", "dialog:renameSheet", json!({})),
                (Pic::I(Icon::Copy), "Move or Copy…", "Move or Copy Sheet…", "dialog:moveSheet", json!({})),
                (Pic::I(Icon::Lock), protect, protect, "dialog:protectSheet", json!({})),
            ],
        );
    });
}

/// A size without trailing zeros: 15, 8.43, 12.5.
fn trim_number(n: f64) -> String {
    let s = format!("{n:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

enum SizeEdit {
    Set(f64),
    Fit,
}

/// A size as a number (Numbers' Row & Column Size): the name at the left, then the box with its
/// ▲▼ steps of `step`, then Fit. Returns what changed.
fn size_row(ui: &mut Ui, label: &str, value: f64, suffix: &str, step: f64, fit_tip: &str, app: &SheetApp) -> Option<SizeEdit> {
    let lang = app.ui.language;
    let gap = crate::widgets::PANE_GAP;
    let mut out = None;
    // One row a button tall, everything on its middle (the name too).
    let row_w = ui.available_width();
    ui.allocate_ui_with_layout(vec2(row_w, crate::widgets::SMALL_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let name = ui.label(label);
        let fit_w = 44.0;
        let box_w = 70.0;
        let arrows_w = 16.0;
        ui.add_space((ui.available_width() - box_w - arrows_w - fit_w - gap - 4.0).max(0.0));
        let mut v = value;
        let r = ui
            .add_sized(
                vec2(box_w, crate::widgets::SMALL_H - 2.0),
                egui::DragValue::new(&mut v).speed(0.0).range(0.0..=409.0).max_decimals(2).suffix(suffix).custom_formatter(|n, _| trim_number(n)),
            )
            .labelled_by(name.id);
        if r.changed() && (v - value).abs() > 1e-6 {
            out = Some(SizeEdit::Set(v));
        }
        // ▲ over ▼.
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let t = crate::theme::Tokens::get(ui.ctx());
            for (up, tip) in [(true, "Increase"), (false, "Decrease")] {
                let (rr, resp) = ui.allocate_exact_size(vec2(arrows_w, (crate::widgets::SMALL_H - 2.0) / 2.0), egui::Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(rr, 2.0, t.hover);
                }
                let c = rr.center();
                let d = if up { 1.0 } else { -1.0 };
                ui.painter().add(egui::Shape::convex_polygon(
                    vec![egui::pos2(c.x - 3.5, c.y + 2.0 * d), egui::pos2(c.x + 3.5, c.y + 2.0 * d), egui::pos2(c.x, c.y - 2.0 * d)],
                    t.text_dim,
                    egui::Stroke::NONE,
                ));
                let full = format!("{} {label}", lang.tr(tip));
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &full));
                if resp.clicked() {
                    out = Some(SizeEdit::Set((value + if up { step } else { -step }).max(0.0)));
                }
            }
        });
        ui.add_space(gap - 2.0);
        let fit = crate::widgets::pane_face_button(ui, fit_w, "", false, |_, _, _| {});
        let t = crate::theme::Tokens::get(ui.ctx());
        ui.painter().text(fit.rect.center(), egui::Align2::CENTER_CENTER, lang.tr("Fit"), crate::theme::ui_font(11.5), t.text);
        let tip = lang.tr(fit_tip).to_string();
        fit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &tip));
        if fit.on_hover_text(lang.tr(fit_tip)).clicked() {
            out = Some(SizeEdit::Fit);
        }
    });
    out
}

/// Commands as one joined strip of icons, each named under it (insert and delete).
fn joined_strip(app: &mut SheetApp, ui: &mut Ui, items: &[(Pic, &str, &str, &str, serde_json::Value)]) {
    let lang = app.ui.language;
    let t = crate::theme::Tokens::get(ui.ctx());
    let w = ui.available_width().floor();
    let n = items.len().max(1) as f32;
    let cell = (w / n).floor();
    let (strip, _) = ui.allocate_exact_size(vec2(cell * n, crate::widgets::SMALL_H), egui::Sense::hover());
    ui.painter().rect(strip, 4.0, t.ribbon, egui::Stroke::new(0.75, t.separator.gamma_multiply(0.72)), egui::StrokeKind::Inside);
    let (names, _) = ui.allocate_exact_size(vec2(cell * n, 16.0), egui::Sense::hover());
    for (i, (pic, label, tip, id, p)) in items.iter().enumerate() {
        let r = egui::Rect::from_min_size(egui::pos2(strip.left() + cell * i as f32, strip.top()), vec2(cell, strip.height()));
        if i > 0 {
            ui.painter().vline(r.left(), r.y_range().shrink(5.0), egui::Stroke::new(0.75, t.separator.gamma_multiply(0.72)));
        }
        let resp = ui.interact(r, ui.scope_id().with(("joined", *tip)), egui::Sense::click());
        if resp.is_pointer_button_down_on() {
            ui.painter().rect_filled(r.shrink(1.0), 3.0, t.pressed);
        } else if resp.hovered() {
            ui.painter().rect_filled(r.shrink(1.0), 3.0, t.hover);
        }
        draw_pic(ui, egui::Rect::from_center_size(r.center(), vec2(18.0, 18.0)), *pic, if ui.is_enabled() { t.text } else { t.text_disabled });
        ui.painter().text(
            egui::pos2(r.center().x, names.center().y),
            egui::Align2::CENTER_CENTER,
            lang.tr(label),
            crate::theme::ui_font(11.0),
            t.text_dim,
        );
        let full = lang.tr(tip).to_string();
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &full));
        let resp = resp.on_hover_text(lang.tr(tip));
        run_menu_item(app, ui, &resp, id, p);
    }
}

/// A name at the left and two joined text buttons at the right (hide and unhide).
fn pair_row(app: &mut SheetApp, ui: &mut Ui, label: &str, items: [(&str, &str, &str); 2]) {
    let lang = app.ui.language;
    let t = crate::theme::Tokens::get(ui.ctx());
    let row_w = ui.available_width();
    ui.allocate_ui_with_layout(vec2(row_w, crate::widgets::SMALL_H - 2.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.label(lang.tr(label));
        let w = 150.0f32.min(ui.available_width());
        ui.add_space((ui.available_width() - w).max(0.0));
        let (strip, _) = ui.allocate_exact_size(vec2(w, crate::widgets::SMALL_H - 2.0), egui::Sense::hover());
        ui.painter().rect(strip, 4.0, t.ribbon, egui::Stroke::new(0.75, t.separator.gamma_multiply(0.72)), egui::StrokeKind::Inside);
        let half = w / 2.0;
        for (i, (name, tip, id)) in items.iter().enumerate() {
            let r = egui::Rect::from_min_size(egui::pos2(strip.left() + half * i as f32, strip.top()), vec2(half, strip.height()));
            if i > 0 {
                ui.painter().vline(r.left(), r.y_range().shrink(5.0), egui::Stroke::new(0.75, t.separator.gamma_multiply(0.72)));
            }
            let resp = ui.interact(r, ui.scope_id().with(("pair", *tip)), egui::Sense::click());
            if resp.is_pointer_button_down_on() {
                ui.painter().rect_filled(r.shrink(1.0), 3.0, t.pressed);
            } else if resp.hovered() {
                ui.painter().rect_filled(r.shrink(1.0), 3.0, t.hover);
            }
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, lang.tr(name), crate::theme::ui_font(11.5), t.text);
            let full = lang.tr(tip).to_string();
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &full));
            let resp = resp.on_hover_text(lang.tr(tip));
            run_menu_item(app, ui, &resp, id, &json!({}));
        }
    });
    ui.add_space(2.0);
}

/// A section heading on its own line, with the gold bar.
fn heading(ui: &mut Ui, title: &str) {
    crate::widgets::pane_section_title(ui, title);
}

/// The Format Cells dialog at `tab`, for what the pane doesn't offer.
fn more(app: &mut SheetApp, ui: &mut Ui, label: &str, tab: &str) {
    ui.add_space(8.0);
    let text = app.ui.language.tr(label);
    if ui.link(text).clicked() {
        app.open_dialog("formatCells", json!({"tab": tab}));
    }
}

/// A side pane button's picture: an icon from the set, or a picture from the shared line set.
#[derive(Clone, Copy)]
enum Pic {
    I(Icon),
    L(&'static str),
}

fn draw_pic(ui: &Ui, r: egui::Rect, pic: Pic, ink: egui::Color32) {
    match pic {
        Pic::I(icon) => crate::widgets::paint_icon(ui, r, icon, ink),
        Pic::L(name) => {
            if !krub_icons::line::paint(ui.painter(), r, name, ink, !ui.is_enabled()) {
                crate::widgets::paint_icon(ui, r, Icon::Insert, ink);
            }
        }
    }
}

/// Commands as side pane buttons in two even columns (owner, 2026-12-06: "equal in length";
/// KhianKrub's even grids): `(picture, name, full name for the tooltip and screen readers, command,
/// params)`. A long name shrinks, then is cut short.
fn buttons(app: &mut SheetApp, ui: &mut Ui, items: &[(Pic, &str, &str, &str, serde_json::Value)]) {
    let lang = app.ui.language;
    let gap = crate::widgets::PANE_GAP;
    let w = ((ui.available_width() - gap) / 2.0).floor();
    // One name size for the whole grid: the size the longest name needs.
    let room = crate::widgets::pane_button_room(w);
    let size = items.iter().map(|(_, label, ..)| crate::widgets::pane_name_size(ui, lang.tr(label), room)).fold(11.5f32, f32::min);
    for row in items.chunks(2) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (pic, label, tip, id, p) in row {
                let resp = crate::widgets::pane_face_button_sized(ui, w, lang.tr(label), false, Some(size), |ui, r, ink| draw_pic(ui, r, *pic, ink));
                let full = lang.tr(tip).to_string();
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &full));
                let resp = resp.on_hover_text(lang.tr(tip));
                run_menu_item(app, ui, &resp, id, p);
            }
        });
        ui.add_space(gap - ui.spacing().item_spacing.y);
    }
}

/// The pen the Border page's lines are drawn with (KhianKrub's border pen): a line style by its
/// command name and a colour, `None` for automatic.
#[derive(Clone)]
struct Pen {
    style: String,
    color: Option<String>,
}

impl Default for Pen {
    fn default() -> Self {
        Self { style: "thin".into(), color: None }
    }
}

const PEN_STYLES: [(&str, &str, BorderStyle); 8] = [
    ("thin", "Thin", BorderStyle::Thin),
    ("hair", "Hair", BorderStyle::Hair),
    ("dotted", "Dotted", BorderStyle::Dotted),
    ("dashed", "Dashed", BorderStyle::Dashed),
    ("dashDot", "Dash Dot", BorderStyle::DashDot),
    ("medium", "Medium", BorderStyle::Medium),
    ("thick", "Thick", BorderStyle::Thick),
    ("double", "Double", BorderStyle::Double),
];

fn pen_id() -> egui::Id {
    egui::Id::unique("format_cells_pane_pen")
}

fn pen_style(pen: &Pen) -> BorderStyle {
    PEN_STYLES.iter().find(|(id, _, _)| *id == pen.style).map_or(BorderStyle::Thin, |(_, _, s)| *s)
}

/// The Border page (KhianKrub's table borders): the pen's line style and colour, a small table
/// whose lines are buttons, then the lines in four even columns and No Border across two.
fn border_page(app: &mut SheetApp, ui: &mut Ui) {
    let lang = app.ui.language;
    let t = crate::theme::Tokens::get(ui.ctx());
    let mut pen: Pen = ui.data(|d| d.get_temp(pen_id())).unwrap_or_default();
    let gap = crate::widgets::PANE_GAP;
    let name_w = (ui.available_width() * 0.36).floor();
    let ctl_w = (ui.available_width() - name_w - gap).floor().max(40.0);
    let style = pen_style(&pen);
    let ink = pen_ink(&pen, t.text);
    egui::Grid::new("fc_pen").num_columns(2).min_col_width(name_w).spacing(vec2(gap, gap)).show(ui, |ui| {
        ui.label(lang.tr("Line style:"));
        let style_name = PEN_STYLES.iter().find(|(id, _, _)| *id == pen.style).map_or("Thin", |(_, n, _)| *n);
        let resp = crate::widgets::pane_face_button(ui, ctl_w, "", false, |ui, r, _| {
            let y = r.center().y;
            crate::grid::paint_border(ui.painter(), [egui::pos2(r.left(), y), egui::pos2(r.left() + ctl_w - SMALL_PAD, y)], style, ink);
        });
        let resp = resp.on_hover_text(lang.tr(style_name));
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, format!("{} {}", lang.tr("Line style:"), lang.tr(style_name))));
        egui::Popup::menu(&resp).show(|ui| {
            for (id, name, st) in PEN_STYLES {
                let (r, item) = ui.allocate_exact_size(vec2(ctl_w.max(140.0), 24.0), egui::Sense::click());
                if item.hovered() || pen.style == id {
                    ui.painter().rect_filled(r, 3.0, if pen.style == id { t.selected } else { t.hover });
                }
                crate::grid::paint_border(
                    ui.painter(),
                    [egui::pos2(r.left() + 8.0, r.center().y), egui::pos2(r.right() - 8.0, r.center().y)],
                    st,
                    ink,
                );
                let item = item.on_hover_text(lang.tr(name));
                item.widget_info(|| egui::WidgetInfo::selected(egui::Role::MenuItem, true, pen.style == id, lang.tr(name)));
                if item.clicked() {
                    pen.style = id.to_string();
                    ui.close();
                }
            }
        });
        ui.end_row();
        ui.label(lang.tr("Line color:"));
        let label = pen.color.clone().unwrap_or_else(|| lang.tr("Automatic").to_string());
        let resp = crate::widgets::pane_face_button(ui, ctl_w, &label, false, |ui, r, _| {
            ui.painter().rect_filled(r.shrink(3.0), 2.0, ink);
        });
        egui::Popup::menu(&resp).show(|ui| {
            let colors = super::theme_colors_for(app);
            if let Some(c) = color_palette(ui, &colors, "Automatic") {
                pen.color = (c != "none").then_some(c);
                ui.close();
            }
        });
        ui.end_row();
    });
    ui.add_space(gap);
    let mut apply: Option<&'static str> = border_table(ui, style, ink, &t);
    ui.add_space(gap);
    let w = ((ui.available_width() - 3.0 * gap) / 4.0).floor();
    let line = |ui: &mut Ui, kind: &'static str, tip: &str, w: f32, named: bool| {
        let label = if named { lang.tr(tip) } else { "" };
        let resp = crate::widgets::pane_face_button(ui, w, label, false, |ui, r, _| {
            let r = if named {
                r
            } else {
                egui::Rect::from_center_size(egui::pos2(r.center().x - crate::widgets::SMALL_W / 2.0 + w / 2.0, r.center().y), r.size())
            };
            crate::border_preview::paint_kind(ui.painter(), r.shrink(1.0), kind, t.text);
        });
        let resp = resp.on_hover_text(lang.tr(tip));
        if !named {
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, lang.tr(tip)));
        }
        resp.clicked()
    };
    for row in [
        [("top", "Top Border"), ("bottom", "Bottom Border"), ("left", "Left Border"), ("right", "Right Border")],
        [
            ("insideHorizontal", "Inside Horizontal Border"),
            ("insideVertical", "Inside Vertical Border"),
            ("outside", "Outside Borders"),
            ("all", "All Borders"),
        ],
    ] {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (kind, tip) in row {
                if line(ui, kind, tip, w, false) {
                    apply = Some(kind);
                }
            }
        });
        ui.add_space(gap - ui.spacing().item_spacing.y);
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (kind, tip) in [("diagonalDown", "Diagonal Down Border"), ("diagonalUp", "Diagonal Up Border")] {
            if line(ui, kind, tip, w, false) {
                apply = Some(kind);
            }
        }
        if line(ui, "none", "No Border", 2.0 * w + gap, true) {
            apply = Some("none");
        }
    });
    if let Some(kind) = apply {
        let mut p = json!({"preset": kind, "style": pen.style});
        if let Some(c) = &pen.color {
            p["color"] = json!(c);
        }
        app.grid.last_border = kind.to_string();
        act(app, "home.borders", p);
    }
    ui.data_mut(|d| d.insert_temp(pen_id(), pen));
}

/// Room left after a line style's sample, so it doesn't touch the button's edge.
const SMALL_PAD: f32 = 12.0;

/// The pen's colour as drawn: automatic is the text colour.
fn pen_ink(pen: &Pen, auto: egui::Color32) -> egui::Color32 {
    pen.color
        .as_deref()
        .and_then(gridcraft_engine::model::Color::from_hex)
        .and_then(|c| c.resolve(&Default::default()))
        .map_or(auto, crate::theme::color32)
}

/// A small three-by-three table; a click on one of its lines is that line's button, and the line
/// under the pointer shows in the pen (KhianKrub's).
fn border_table(ui: &mut Ui, style: BorderStyle, ink: egui::Color32, t: &crate::theme::Tokens) -> Option<&'static str> {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(vec2(w, 84.0), egui::Sense::click());
    let painter = ui.painter_at(r.expand(4.0));
    let inner = r.shrink(8.0);
    let xs: Vec<f32> = (0..4).map(|i| inner.left() + inner.width() * i as f32 / 3.0).collect();
    let ys: Vec<f32> = (0..4).map(|i| inner.top() + inner.height() * i as f32 / 3.0).collect();
    painter.rect_filled(egui::Rect::from_min_max(egui::pos2(xs[0], ys[0]), egui::pos2(xs[3], ys[3])), 0.0, egui::Color32::WHITE);
    // The selected cells: the middle column, tinted (KhianKrub's).
    painter.rect_filled(egui::Rect::from_min_max(egui::pos2(xs[1], ys[0]), egui::pos2(xs[2], ys[3])), 0.0, t.sel_fill);
    let mut lines: Vec<(&'static str, egui::Pos2, egui::Pos2)> = Vec::new();
    for (i, y) in ys.iter().enumerate() {
        let kind = match i {
            0 => "top",
            3 => "bottom",
            _ => "insideHorizontal",
        };
        lines.push((kind, egui::pos2(xs[0], *y), egui::pos2(xs[3], *y)));
    }
    for (i, x) in xs.iter().enumerate() {
        let kind = match i {
            0 => "left",
            3 => "right",
            _ => "insideVertical",
        };
        lines.push((kind, egui::pos2(*x, ys[0]), egui::pos2(*x, ys[3])));
    }
    let hover = resp.hover_pos().and_then(|p| {
        lines
            .iter()
            .map(|(k, a, b)| (*k, egui::Rect::from_two_pos(*a, *b).expand(5.0).contains(p), (a.x - p.x).abs().min((a.y - p.y).abs())))
            .filter(|(_, near, _)| *near)
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(k, _, _)| k)
    });
    let faint = egui::Stroke::new(1.0, t.separator);
    for (kind, a, b) in &lines {
        if Some(*kind) == hover {
            crate::grid::paint_border(&painter, [*a, *b], style, ink);
        } else {
            painter.line_segment([*a, *b], faint);
        }
    }
    if hover.is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let resp = resp.on_hover_text(crate::i18n::current(ui.ctx()).tr("Click a line to draw it with the pen"));
    if resp.clicked() { hover } else { None }
}

/// Conditional Formatting as KhianKrub-style tiles: the five rule kinds and Clear Rules open their
/// menus, three to a row; New Rule and Manage Rules under them.
fn conditional_formatting(app: &mut SheetApp, ui: &mut Ui) {
    use super::home::{
        cf_clear_items, cf_color_scale_items, cf_data_bar_items, cf_highlight_items, cf_icon_set_items, cf_manage, cf_new_rule, cf_top_bottom_items,
    };
    let lang = app.ui.language;
    let gap = crate::widgets::PANE_GAP;
    let w = ((ui.available_width() - 2.0 * gap) / 3.0).floor();
    type Items = fn(&mut SheetApp, &mut Ui);
    // Short names on the tiles; the full one is the tooltip.
    let tiles: [(&str, &str, &str, Items); 6] = [
        ("highlight", "Highlight", "Highlight Cells Rules", cf_highlight_items),
        ("topBottom", "Top/Bottom", "Top/Bottom Rules", cf_top_bottom_items),
        ("dataBars", "Data Bars", "Data Bars", cf_data_bar_items),
        ("colorScales", "Color Scales", "Color Scales", cf_color_scale_items),
        ("iconSets", "Icon Sets", "Icon Sets", cf_icon_set_items),
        ("clear", "Clear Rules", "Clear Rules", cf_clear_items),
    ];
    let room = crate::widgets::pane_tile_room(w);
    let size = tiles.iter().map(|(_, label, ..)| crate::widgets::pane_name_size(ui, lang.tr(label), room)).fold(11.5f32, f32::min);
    for row in tiles.chunks(3) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (pic, label, tip, items) in row {
                let resp = crate::widgets::pane_tile(ui, w, lang.tr(label), true, Some(size), |ui, r, ink| cf_picture(ui, r, pic, ink));
                let full = lang.tr(tip).to_string();
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &full));
                let resp = resp.on_hover_text(lang.tr(tip));
                egui::Popup::menu(&resp).show(|ui| {
                    ui.set_min_width(200.0);
                    items(app, ui);
                });
            }
        });
        ui.add_space(gap - ui.spacing().item_spacing.y);
    }
    let w2 = ((ui.available_width() - gap) / 2.0).floor();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        if crate::widgets::pane_icon_button(ui, Icon::Plus, lang.tr("New Rule…"), w2, false).clicked() {
            cf_new_rule(app);
        }
        if crate::widgets::pane_icon_button(ui, Icon::Settings, lang.tr("Manage Rules…"), w2, false).clicked() {
            cf_manage(app);
        }
    });
}

/// The pictures of the Conditional Formatting tiles, drawn here (original).
fn cf_picture(ui: &Ui, r: egui::Rect, kind: &str, ink: egui::Color32) {
    use egui::{Color32, Stroke, pos2, vec2};
    let p = ui.painter();
    let on = ui.is_enabled();
    let c = |rgb: (u8, u8, u8)| if on { Color32::from_rgb(rgb.0, rgb.1, rgb.2) } else { ink };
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
