//! Page Setup (PAGESETUP.1, owner 2026-12-01): one window for everything a sheet's printed pages
//! use, with its sections in a list down the left as in LibreOffice Calc's page style window
//! (owner's reference): Page (paper, orientation, scaling, first page number), Margins (six
//! margins in centimetres around a picture of the page, presets, centring), Header/Footer (left,
//! centre and right parts with a live sample, field buttons, first/even variants and options)
//! and Sheet (print area, titles, gridlines and headings, page order).
//!
//! OK runs one `pageLayout.pageSetup` with only what changed, so it is one undo step and a setting
//! the dialog can't show (a paper size from a file the list lacks) is left as it was.

use egui::{Color32, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use gridcraft_engine::cmd::print::{
    HfContext, codes_to_fields, expand_header_footer, fields_to_codes, join_header_footer, paper_size, split_header_footer,
};
use gridcraft_engine::model::{PageOrder, custom_paper_name};
use serde_json::{Map, Value as Json, json};

use super::ref_edit::{RefLabel, ref_edit};
use super::show::ok_cancel;
use super::{Dialog, SheetApp};
use crate::theme::Tokens;

/// The value the dialog opened on, keyed like its fields: OK sends only fields that differ.
pub(crate) const OPENED: &str = "_opened";
/// The header/footer part last focused (`header:0` … `footer:2`), where the field buttons insert.
const HF_FOCUS: &str = "_hfFocus";
/// Which pages' header and footer are being edited: `odd` (all pages), `first` or `even`.
const HF_PAGE: &str = "_hfPage";
/// Print Preview was pressed: after OK runs, the Print page opens.
pub(super) const PREVIEW: &str = "_preview";
/// How many pages the sheet prints on, for the header/footer sample.
const PAGES: &str = "_pages";

/// The sections, by the English name `open_dialog` and tests pass as `tab`, and their icons.
const TABS: [(&str, &str); 4] = [("Page", "file"), ("Margins", "margins"), ("Header/Footer", "header"), ("Sheet", "table")];

/// The paper sizes offered, as the Page Layout › Size menu lists them (B4/B5/B6 are the JIS sizes).
pub(crate) const PAPERS: [&str; 21] = [
    "Letter",
    "Legal",
    "Tabloid",
    "Executive",
    "A3",
    "A4",
    "A5",
    "A6",
    "B4",
    "B5",
    "B6",
    "Japanese Postcard",
    "Japanese Double Postcard",
    "Japanese Envelope #3",
    "Japanese Envelope #4",
    "Japanese Envelope Kaku #2",
    "Japanese Envelope Kaku #3",
    "B4 (ISO)",
    "B5 (ISO)",
    "B6 (ISO)",
    "Ledger",
];

/// The margin presets of Page Layout › Margins, in inches (left, right, top, bottom, header, footer).
const PRESETS: [(&str, &str, [f64; 6]); 3] = [
    ("mg_normal", "Normal", [0.7, 0.7, 0.75, 0.75, 0.3, 0.3]),
    ("mg_wide", "Wide", [1.0, 1.0, 1.0, 1.0, 0.5, 0.5]),
    ("mg_narrow", "Narrow", [0.25, 0.25, 0.75, 0.75, 0.3, 0.3]),
];

/// The gold of the margin lines, as in the Margins pictures.
const GOLD: Color32 = Color32::from_rgb(0xC9, 0x97, 0x1C);

const MARGIN_KEYS: [&str; 6] = ["left", "right", "top", "bottom", "header", "footer"];

/// Inches to centimetres as the fields show them: four decimals, no f32 noise.
fn cm(inches: f64) -> f64 {
    (inches * 2.54 * 1e4).round() / 1e4
}

/// The dialog on the active sheet's print settings, on section `tab` (Page when absent).
pub(super) fn open(app: &mut SheetApp, params: &Json) -> Dialog {
    let has_sheet = app.session.active().and_then(|d| d.wb.active()).is_some();
    let pages = if has_sheet { app.session.run("file.printPreview", json!({})).ok().and_then(|r| r["pages"].as_u64()).unwrap_or(1) } else { 1 };
    let sheet = app.session.active().and_then(|d| d.wb.active());
    let pr = sheet.map(|s| s.print.clone()).unwrap_or_default();
    let margins = if sheet.is_some() { pr.margins } else { [0.7, 0.7, 0.75, 0.75, 0.3, 0.3] };
    // The sheet keeps margins in inches; the form shows centimetres (UNITS.1). Round off f32
    // noise so the form shows 0.254, not 0.25400000379. The inches it opened on ride along under
    // `_inches`, so a margin left alone is sent back exactly (`params`).
    let inches = margins.map(|v| (f64::from(v) * 1e4).round() / 1e4);
    let (fit_w, fit_h) = pr.fit_to.unwrap_or((1, 1));
    let rows = |r: Option<(u32, u32)>| r.map_or(String::new(), |(a, b)| format!("${}:${}", a + 1, b + 1));
    let cols = |c: Option<(u32, u32)>| {
        c.map_or(String::new(), |(a, b)| format!("${}:${}", gridcraft_engine::core::col_to_letters(a), gridcraft_engine::core::col_to_letters(b)))
    };
    let mut values = json!({
        "paper": if pr.paper.trim().is_empty() { "Letter".to_string() } else { pr.paper.clone() },
        "orientation": if pr.orientation == gridcraft_engine::model::Orientation::Landscape { "landscape" } else { "portrait" },
        "scaleMode": if pr.fit_to.is_some() { "fit" } else { "scale" },
        "scale": if pr.scale == 0 { 100 } else { pr.scale },
        "fitWidth": fit_w,
        "fitHeight": fit_h,
        "firstPageNumber": pr.first_page_number.map_or(String::new(), |n| n.to_string()),
        "centerH": pr.center_h,
        "centerV": pr.center_v,
        "headerText": pr.header,
        "footerText": pr.footer,
        "firstHeader": pr.first_header,
        "firstFooter": pr.first_footer,
        "evenHeader": pr.even_header,
        "evenFooter": pr.even_footer,
        "differentFirst": pr.different_first,
        "differentOddEven": pr.different_odd_even,
        "scaleWithDoc": pr.hf_scale_with_doc,
        "alignWithMargins": pr.hf_align_with_margins,
        "printArea": pr.print_area.map(|r| r.a1()).unwrap_or_default(),
        "titleRows": rows(pr.title_rows),
        "titleCols": cols(pr.title_cols),
        "gridlines": pr.gridlines,
        "headings": pr.headings,
        "pageOrder": pr.page_order.id(),
    });
    for (key, v) in MARGIN_KEYS.iter().zip(inches) {
        values[*key] = json!(cm(v));
    }
    let opened = values.clone();
    values[super::PAGE_SETUP_INCHES] = MARGIN_KEYS.iter().zip(inches).map(|(k, v)| ((*k).to_string(), json!(v))).collect::<Map<_, _>>().into();
    values[OPENED] = opened;
    values[HF_PAGE] = json!("odd");
    values[HF_FOCUS] = json!("header:1");
    values[PAGES] = json!(pages.max(1));
    let mut d = Dialog::custom("pageSetup", "Page Setup", values);
    d.command = Some("pageLayout.pageSetup");
    d.tab = match params.get("tab").and_then(Json::as_str) {
        Some(t @ ("Margins" | "Header/Footer" | "Sheet")) => t.to_string(),
        Some("Header" | "Footer" | "headerFooter") => "Header/Footer".into(),
        _ => "Page".into(),
    };
    d
}

/// The parameters OK sends: the fields that differ from what the dialog opened on, margins in
/// inches. A margin still showing what it opened on is not sent, so OK without edits keeps it
/// exactly; one dragged below zero is zero, as the Margins command makes it.
pub(super) fn params(d: &Dialog, v: &mut Json) {
    let opened = d.values.get(OPENED).cloned().unwrap_or(Json::Null);
    let inches = d.values.get(super::PAGE_SETUP_INCHES);
    let changed = |key: &str| d.values.get(key) != opened.get(key);
    let mut out = Map::new();
    for key in MARGIN_KEYS {
        if let Some(c) = d.values.get(key).and_then(Json::as_f64) {
            let was = inches.and_then(|o| o.get(key)).and_then(Json::as_f64);
            match was {
                Some(w) if (cm(w) - c).abs() < 1e-9 => {}
                _ => {
                    out.insert(key.into(), json!((c / 2.54).max(0.0)));
                }
            }
        }
    }
    for key in [
        "paper",
        "orientation",
        "firstPageNumber",
        "centerH",
        "centerV",
        "firstHeader",
        "firstFooter",
        "evenHeader",
        "evenFooter",
        "differentFirst",
        "differentOddEven",
        "scaleWithDoc",
        "alignWithMargins",
        "printArea",
        "titleRows",
        "titleCols",
        "gridlines",
        "headings",
        "pageOrder",
    ] {
        if changed(key)
            && let Some(val) = d.values.get(key)
        {
            out.insert(key.into(), val.clone());
        }
    }
    // The header and footer texts: "header"/"footer" are also margin fields, so the texts are
    // kept under their own keys and renamed for the command.
    for (key, param) in [("headerText", "header"), ("footerText", "footer")] {
        if changed(key)
            && let Some(val) = d.values.get(key)
        {
            out.insert(param.into(), val.clone());
        }
    }
    if ["scaleMode", "scale", "fitWidth", "fitHeight"].iter().any(|k| changed(k)) {
        if d.values.get("scaleMode").and_then(Json::as_str) == Some("fit") {
            for key in ["fitWidth", "fitHeight"] {
                out.insert(key.into(), json!(d.values.get(key).and_then(Json::as_f64).unwrap_or(1.0).clamp(0.0, 32767.0).round() as u64));
            }
        } else {
            out.insert("scale".into(), json!(d.values.get("scale").and_then(Json::as_f64).unwrap_or(100.0)));
        }
    }
    *v = Json::Object(out);
}

/// Draws the dialog: the section list on the left, the chosen section on the right, the
/// Print Preview / Reset / Cancel / OK row under them.
pub(super) fn page_setup(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, confirm: &mut bool, open: &mut bool) {
    let lang = app.ui.language;
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(150.0);
            for (tab, icon) in TABS {
                if section_button(ui, icon, lang.tr(&format!("Page Setup|{tab}")), d.tab == tab).clicked() {
                    d.tab = tab.to_string();
                }
            }
        });
        ui.add_space(10.0);
        ui.vertical(|ui| {
            // Every section gets the same area, so the window keeps its size when it changes.
            ui.set_min_size(vec2(470.0, 370.0));
            match d.tab.as_str() {
                "Margins" => margins(ui, d),
                "Header/Footer" => header_footer(app, ui, d),
                "Sheet" => sheet(app, ui, d),
                _ => page(ui, d),
            }
        });
    });
    // The window's own button row, with Print Preview and Reset on the left.
    let mut preview = false;
    let mut reset = false;
    ui.horizontal(|ui| {
        preview = icon_button(ui, "eye", lang.tr("Print Preview")).clicked();
        reset = icon_button(ui, "recover", lang.tr("Page Setup|Reset")).clicked();
    });
    ok_cancel(ui, confirm, open);
    if reset {
        reset_values(d);
    }
    if preview {
        // Shows what OK would print: the settings are applied first, as Excel's Print Preview
        // button does, and the dialog closes.
        *confirm = true;
        d.values.insert(PREVIEW.into(), json!(true));
    }
}

/// Back to a new sheet's settings, in the fields only: Cancel still keeps the sheet as it was.
fn reset_values(d: &mut Dialog) {
    for (key, v) in MARGIN_KEYS.iter().zip([0.7, 0.7, 0.75, 0.75, 0.3, 0.3]) {
        d.values.insert((*key).into(), json!(cm(v)));
    }
    for (key, v) in [
        ("orientation", json!("portrait")),
        ("scaleMode", json!("scale")),
        ("scale", json!(100)),
        ("fitWidth", json!(1)),
        ("fitHeight", json!(1)),
        ("firstPageNumber", json!("")),
        ("centerH", json!(false)),
        ("centerV", json!(false)),
        ("headerText", json!("")),
        ("footerText", json!("")),
        ("firstHeader", json!("")),
        ("firstFooter", json!("")),
        ("evenHeader", json!("")),
        ("evenFooter", json!("")),
        ("differentFirst", json!(false)),
        ("differentOddEven", json!(false)),
        ("scaleWithDoc", json!(true)),
        ("alignWithMargins", json!(true)),
        ("printArea", json!("")),
        ("titleRows", json!("")),
        ("titleCols", json!("")),
        ("gridlines", json!(false)),
        ("headings", json!(false)),
        ("pageOrder", json!("downThenOver")),
    ] {
        d.values.insert(key.into(), v);
    }
}

/// One entry of the section list: its icon and name, the current one tinted with a gold mark.
fn section_button(ui: &mut egui::Ui, icon: &str, label: &str, selected: bool) -> egui::Response {
    let t = Tokens::of(ui);
    let (rect, resp) = ui.allocate_exact_size(vec2(150.0, 32.0), Sense::click());
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, 6.0, t.accent_soft);
        p.rect_filled(Rect::from_min_size(rect.min + vec2(0.0, 7.0), vec2(3.0, rect.height() - 14.0)), 1.5, GOLD);
    } else if resp.hovered() {
        p.rect_filled(rect, 6.0, t.hover);
    }
    let ink = if selected { t.accent } else { t.text_dim };
    let icon_rect = Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), vec2(18.0, 18.0));
    krub_icons::paint_named(p, icon_rect, icon, ink, false, false);
    if icon == "header" {
        // Header/Footer: Tabler's layout-navbar and layout-bottombar drawn as one page.
        krub_icons::paint_named(p, icon_rect, "footer", ink, false, false);
    }
    p.text(
        pos2(rect.left() + 36.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        crate::theme::ui_font(14.0),
        if selected { t.accent } else { t.text },
    );
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, selected, label));
    resp
}

/// A small framed button with a Tabler icon before its text.
fn icon_button(ui: &mut egui::Ui, icon: &str, label: &str) -> egui::Response {
    let atom = egui::IdSalt::new(("page setup icon", icon, label));
    let result = egui::Button::new((egui::Atom::custom(atom, vec2(16.0, 16.0)), label)).atom_ui(ui);
    if let Some(rect) = result.rect(atom) {
        let t = Tokens::of(ui);
        krub_icons::paint_named(ui.painter(), rect, icon, t.accent, false, false);
    }
    result.response
}

/// A heading inside a section, in the accent colour with a rule after it.
fn heading(ui: &mut egui::Ui, text: &str) {
    let t = Tokens::of(ui);
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(text).strong().color(t.accent));
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().max(0.0), 12.0), Sense::hover());
        ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, t.separator));
    });
}

fn get_str<'a>(d: &'a Dialog, key: &str) -> &'a str {
    d.values.get(key).and_then(Json::as_str).unwrap_or("")
}

fn get_bool(d: &Dialog, key: &str) -> bool {
    d.values.get(key).and_then(Json::as_bool).unwrap_or(false)
}

fn get_f64(d: &Dialog, key: &str, default: f64) -> f64 {
    d.values.get(key).and_then(Json::as_f64).unwrap_or(default)
}

fn check(ui: &mut egui::Ui, d: &mut Dialog, key: &str, label: &str) {
    let mut b = get_bool(d, key);
    if ui.checkbox(&mut b, label).changed() {
        d.values.insert(key.into(), json!(b));
    }
}

/// A number field: typed values count at once, so OK in the same frame sends them.
fn number(ui: &mut egui::Ui, d: &mut Dialog, key: &str, label: &str, range: std::ops::RangeInclusive<f64>, decimals: usize, suffix: &str) {
    let mut n = get_f64(d, key, 0.0);
    let mut drag = egui::DragValue::new(&mut n).range(range).speed(if decimals == 0 { 1.0 } else { 0.05 }).update_while_editing(true);
    drag = if decimals == 0 { drag.fixed_decimals(0) } else { drag.min_decimals(2).max_decimals(decimals) };
    if !suffix.is_empty() {
        drag = drag.suffix(format!(" {suffix}"));
    }
    let r = ui.add(drag);
    let r = if label.is_empty() { r } else { r.on_hover_text(label) };
    if r.changed() {
        d.values.insert(key.into(), json!(n));
    }
}

/// The paper's size in points, turned for landscape.
fn paper_points(d: &Dialog) -> (f32, f32) {
    let (w, h) = paper_size(get_str(d, "paper"));
    if get_str(d, "orientation") == "landscape" { (h, w) } else { (w, h) }
}

/// A picture of the page: the paper, a grid where the cells print, and the margins dashed in gold.
/// `fit` is the largest the picture may be.
fn page_picture(ui: &mut egui::Ui, d: &Dialog, fit: egui::Vec2) -> Rect {
    let t = Tokens::of(ui);
    let (w, h) = paper_points(d);
    let s = (fit.x / w).min(fit.y / h);
    let (area, _) = ui.allocate_exact_size(fit, Sense::hover());
    let page = Rect::from_center_size(area.center(), vec2(w * s, h * s));
    let p = ui.painter();
    p.rect_filled(page.translate(vec2(2.0, 3.0)), 1.0, t.separator);
    p.rect_filled(page, 1.0, Color32::WHITE);
    p.rect_stroke(page, 1.0, Stroke::new(1.0, t.text_dim), StrokeKind::Inside);
    let px = |key: &str| (get_f64(d, key, 0.0) / 2.54 * 72.0) as f32 * s;
    let content = Rect::from_min_max(page.min + vec2(px("left"), px("top")), page.max - vec2(px("right"), px("bottom")));
    if content.width() > 2.0 && content.height() > 2.0 {
        // The printed cells, centred when asked.
        let cells = Rect::from_min_size(content.min, vec2(content.width() * 0.8, content.height() * 0.7));
        let cells = Rect::from_min_size(
            pos2(
                if get_bool(d, "centerH") { content.center().x - cells.width() / 2.0 } else { content.left() },
                if get_bool(d, "centerV") { content.center().y - cells.height() / 2.0 } else { content.top() },
            ),
            cells.size(),
        );
        let grid = Stroke::new(0.6, Color32::from_gray(205));
        let mut y = cells.top();
        while y <= cells.bottom() + 0.1 {
            p.hline(cells.x_range(), y, grid);
            y += 7.0;
        }
        let mut x = cells.left();
        while x <= cells.right() + 0.1 {
            p.vline(x, cells.y_range(), grid);
            x += 18.0;
        }
        let gold = Stroke::new(1.0, GOLD);
        let c = content;
        for seg in
            [[c.left_top(), c.right_top()], [c.right_top(), c.right_bottom()], [c.right_bottom(), c.left_bottom()], [c.left_bottom(), c.left_top()]]
        {
            p.extend(egui::Shape::dashed_line(&seg, gold, 3.0, 2.0));
        }
        // Where the header and footer print.
        let dots = Stroke::new(1.0, t.accent);
        let hy = page.top() + px("header");
        let fy = page.bottom() - px("footer");
        for y in [hy, fy] {
            if y > page.top() && y < page.bottom() {
                p.extend(egui::Shape::dotted_line(&[pos2(c.left(), y), pos2(c.right(), y)], dots.color, 4.0, 0.6));
            }
        }
    }
    page
}

/// Page: paper, orientation, scaling and the first page number, with a picture of the page.
fn page(ui: &mut egui::Ui, d: &mut Dialog) {
    let lang = crate::i18n::current(ui.ctx());
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(300.0);
            heading(ui, lang.tr("Page Setup|Paper"));
            ui.horizontal(|ui| {
                let l = ui.label(lang.tr("Paper Size"));
                let cur = get_str(d, "paper").to_string();
                let custom = gridcraft_engine::model::custom_paper_mm(&cur);
                let shown = if custom.is_some() { lang.tr("Custom Size") } else { lang.tr(&cur) };
                let r = craft_ui::ComboBox::from_id_salt("pageSetup.paper").selected_text(shown).width(170.0).show_ui(ui, |ui| {
                    for name in PAPERS {
                        if ui.selectable_label(cur.eq_ignore_ascii_case(name), lang.tr(name)).clicked() {
                            d.values.insert("paper".into(), json!(name));
                        }
                    }
                    ui.separator();
                    // A size of one's own (owner, 2026-12-08): starts from the paper chosen now.
                    if ui.selectable_label(custom.is_some(), lang.tr("Custom Size")).clicked() && custom.is_none() {
                        let (w, h) = paper_size(&cur);
                        d.values.insert("paper".into(), json!(custom_paper_name(w / 72.0 * 25.4, h / 72.0 * 25.4)));
                    }
                });
                r.response.labelled_by(l.id);
            });
            if let Some((w_mm, h_mm)) = gridcraft_engine::model::custom_paper_mm(get_str(d, "paper")) {
                custom_paper_fields(ui, d, w_mm, h_mm);
            }
            let (w, h) = paper_size(get_str(d, "paper"));
            let size = lang
                .tr("Width {w} cm × height {h} cm")
                .replace("{w}", &format!("{:.2}", f64::from(w) / 72.0 * 2.54))
                .replace("{h}", &format!("{:.2}", f64::from(h) / 72.0 * 2.54));
            ui.label(egui::RichText::new(size).small().weak());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(lang.tr("Page Layout|Orientation"));
                for (val, label) in [("portrait", "Portrait"), ("landscape", "Landscape")] {
                    if orientation_card(ui, val == "landscape", lang.tr(label), get_str(d, "orientation") == val).clicked() {
                        d.values.insert("orientation".into(), json!(val));
                    }
                }
            });
        });
        ui.add_space(8.0);
        page_picture(ui, d, vec2(130.0, 150.0));
    });
    heading(ui, lang.tr("Page Setup|Scaling"));
    let fit = get_str(d, "scaleMode") == "fit";
    ui.horizontal(|ui| {
        if ui.radio(!fit, lang.tr("Adjust to")).clicked() {
            d.values.insert("scaleMode".into(), json!("scale"));
        }
        number(ui, d, "scale", "Scale", 10.0..=400.0, 0, "%");
        ui.label(lang.tr("Page Setup|of normal size"));
    });
    ui.horizontal(|ui| {
        if ui.radio(fit, lang.tr("Fit to")).clicked() {
            d.values.insert("scaleMode".into(), json!("fit"));
        }
        number(ui, d, "fitWidth", lang.tr("Pages wide"), 0.0..=32767.0, 0, "");
        ui.label(lang.tr("Page Setup|page(s) wide ×"));
        number(ui, d, "fitHeight", lang.tr("Pages tall"), 0.0..=32767.0, 0, "");
        ui.label(lang.tr("Page Setup|tall"));
    });
    ui.label(egui::RichText::new(lang.tr("Page Setup|0 = no limit (for example 1 page wide, any number tall)")).small().weak());
    heading(ui, lang.tr("Page Setup|Page numbers"));
    ui.horizontal(|ui| {
        let l = ui.label(lang.tr("First page number:"));
        let mut s = get_str(d, "firstPageNumber").to_string();
        let r = ui.add(egui::TextEdit::singleline(&mut s).desired_width(90.0).hint_text(lang.tr("Auto"))).labelled_by(l.id);
        if r.changed() {
            let digits: String = s.chars().filter(char::is_ascii_digit).take(5).collect();
            d.values.insert("firstPageNumber".into(), json!(digits));
        }
        ui.label(egui::RichText::new(lang.tr("Page Setup|empty = automatic")).small().weak());
    });
}

/// Width and height boxes for a custom paper size, in centimetres; a change renames the paper.
fn custom_paper_fields(ui: &mut egui::Ui, d: &mut Dialog, w_mm: f32, h_mm: f32) {
    let lang = crate::i18n::current(ui.ctx());
    let (lo, hi) = gridcraft_engine::model::CUSTOM_PAPER_MM;
    let range = f64::from(lo) / 10.0..=f64::from(hi) / 10.0;
    let mut sides = [f64::from(w_mm) / 10.0, f64::from(h_mm) / 10.0];
    let mut changed = false;
    ui.horizontal(|ui| {
        for (side, label) in sides.iter_mut().zip(["Paper width", "Paper height"]) {
            let l = ui.label(lang.tr(label));
            let drag =
                egui::DragValue::new(side).range(range.clone()).speed(0.05).min_decimals(1).max_decimals(2).suffix(format!(" {}", lang.tr("cm")));
            changed |= ui.add(drag).labelled_by(l.id).changed();
        }
    });
    if changed {
        d.values.insert("paper".into(), json!(custom_paper_name((sides[0] * 10.0) as f32, (sides[1] * 10.0) as f32)));
    }
}

/// A choice of orientation drawn as a small page, upright or on its side.
fn orientation_card(ui: &mut egui::Ui, landscape: bool, label: &str, selected: bool) -> egui::Response {
    let t = Tokens::of(ui);
    let (rect, resp) = ui.allocate_exact_size(vec2(78.0, 66.0), Sense::click());
    let p = ui.painter();
    let (fill, edge) = if selected {
        (t.accent_soft, t.accent)
    } else if resp.hovered() {
        (t.hover, t.separator)
    } else {
        (Color32::TRANSPARENT, t.separator)
    };
    p.rect(rect, 7.0, fill, Stroke::new(1.5, edge), StrokeKind::Inside);
    let size = if landscape { vec2(34.0, 24.0) } else { vec2(24.0, 32.0) };
    let page = Rect::from_center_size(pos2(rect.center().x, rect.top() + 22.0), size);
    let ink = if selected { t.accent } else { t.text_dim };
    p.rect(page, 1.5, Color32::WHITE, Stroke::new(1.3, ink), StrokeKind::Inside);
    let mut y = page.top() + 6.0;
    while y < page.bottom() - 4.0 {
        p.hline(page.left() + 5.0..=page.right() - 5.0, y, Stroke::new(1.0, Color32::from_gray(190)));
        y += 5.0;
    }
    p.text(
        pos2(rect.center().x, rect.bottom() - 11.0),
        egui::Align2::CENTER_CENTER,
        label,
        crate::theme::ui_font(13.0),
        if selected { t.accent } else { t.text },
    );
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, label));
    resp
}

/// Margins: presets, then the six margins placed around a picture of the page, then centring.
fn margins(ui: &mut egui::Ui, d: &mut Dialog) {
    let lang = crate::i18n::current(ui.ctx());
    let unit = lang.tr("cm");
    ui.horizontal(|ui| {
        ui.label(lang.tr("Page Setup|Presets:"));
        let now: Vec<f64> = MARGIN_KEYS.iter().map(|k| get_f64(d, k, 0.0)).collect();
        for (icon, label, inches) in PRESETS {
            let on = now.iter().zip(inches).all(|(c, i)| (c - cm(i)).abs() < 0.005);
            let atom = egui::IdSalt::new(("margin preset", icon));
            let result = egui::Button::new((egui::Atom::custom(atom, vec2(18.0, 18.0)), lang.tr(label))).selected(on).atom_ui(ui);
            if let Some(rect) = result.rect(atom) {
                let t = Tokens::of(ui);
                krub_icons::paint_named(ui.painter(), rect, icon, if on { t.accent } else { t.text }, false, false);
            }
            if result.response.clicked() {
                for (key, v) in MARGIN_KEYS.iter().zip(inches) {
                    d.values.insert((*key).into(), json!(cm(v)));
                }
            }
        }
    });
    ui.add_space(6.0);
    let field = |ui: &mut egui::Ui, d: &mut Dialog, key: &str, label: &str| {
        ui.vertical(|ui| {
            ui.label(lang.tr(label));
            number(ui, d, key, lang.tr(label), 0.0..=50.0, 3, unit);
        });
    };
    egui::Grid::new("pageSetup.margins").num_columns(3).spacing(vec2(14.0, 6.0)).show(ui, |ui| {
        field(ui, d, "header", "Header");
        field(ui, d, "top", "Top");
        ui.label("");
        ui.end_row();
        field(ui, d, "left", "Left");
        page_picture(ui, d, vec2(150.0, 190.0));
        field(ui, d, "right", "Right");
        ui.end_row();
        field(ui, d, "footer", "Footer");
        field(ui, d, "bottom", "Bottom");
        ui.label("");
        ui.end_row();
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(lang.tr("Center on page:"));
        check(ui, d, "centerH", lang.tr("Horizontally"));
        check(ui, d, "centerV", lang.tr("Vertically"));
    });
}

/// The keys of the header and footer edited now: those of all (odd) pages, the first or even pages.
fn hf_keys(d: &Dialog) -> (&'static str, &'static str) {
    match get_str(d, HF_PAGE) {
        "first" if get_bool(d, "differentFirst") => ("firstHeader", "firstFooter"),
        "even" if get_bool(d, "differentOddEven") => ("evenHeader", "evenFooter"),
        _ => ("headerText", "footerText"),
    }
}

/// Ready-made headers and footers, in the interface language.
fn presets(lang: crate::i18n::Language) -> Vec<String> {
    let page = lang.tr("Page {p}").replace("{p}", "&P");
    let of = lang.tr("Page {p} of {n}").replace("{p}", "&P").replace("{n}", "&N");
    vec![
        String::new(),
        format!("&C{page}"),
        format!("&C{of}"),
        "&C&A".into(),
        "&C&F".into(),
        format!("&L&A&R{page}"),
        format!("&L&F&C&A&R{of}"),
        "&R&D".into(),
    ]
}

/// Header/Footer: for the header and the footer, a sample, a choice of ready-made ones and the
/// left, centre and right parts; field buttons insert at the part last clicked; options below.
fn header_footer(app: &SheetApp, ui: &mut egui::Ui, d: &mut Dialog) {
    let lang = app.ui.language;
    let doc = app.session.active();
    let (date, time) = doc.map(|doc| gridcraft_engine::cmd::print::hf_date_time(&doc.wb)).unwrap_or_default();
    let first = d.values.get("firstPageNumber").and_then(Json::as_str).and_then(|s| s.parse::<usize>().ok()).unwrap_or(1);
    let pages = d.values.get(PAGES).and_then(Json::as_u64).unwrap_or(1) as usize;
    let page_kind = get_str(d, HF_PAGE).to_string();
    let cx = HfContext {
        page: if page_kind == "even" { first + 1 } else { first },
        pages: pages + first.saturating_sub(1),
        sheet: doc.and_then(|doc| doc.wb.active().map(|s| s.name.clone())).unwrap_or_default(),
        file: doc.map(|doc| doc.display_title()).unwrap_or_default(),
        path: doc.and_then(|doc| doc.path.clone()).unwrap_or_default(),
        date,
        time,
    };
    if get_bool(d, "differentFirst") || get_bool(d, "differentOddEven") {
        ui.horizontal(|ui| {
            ui.label(lang.tr("Page Setup|Edit for:"));
            let all = if get_bool(d, "differentOddEven") { "Page Setup|Odd pages" } else { "Page Setup|Other pages" };
            for (val, label, shown) in [
                ("odd", all, true),
                ("first", "Page Setup|First page", get_bool(d, "differentFirst")),
                ("even", "Page Setup|Even pages", get_bool(d, "differentOddEven")),
            ] {
                if shown && ui.selectable_label(hf_keys(d).0 == key_for(val), lang.tr(label)).clicked() {
                    d.values.insert(HF_PAGE.into(), json!(val));
                }
            }
        });
    }
    let (hk, fk) = hf_keys(d);
    for (part, key) in [("header", hk), ("footer", fk)] {
        ui.horizontal(|ui| {
            let l = heading_inline(ui, lang.tr(if part == "header" { "Header" } else { "Footer" }));
            let raw = get_str(d, key).to_string();
            let options = presets(lang);
            let shown = |spec: &str| {
                if spec.is_empty() {
                    return lang.tr("(none)").to_string();
                }
                expand_header_footer(spec, &cx).iter().map(|s| s.text.clone()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
            };
            let current = if options.contains(&raw) { shown(&raw) } else { lang.tr("Page Setup|Custom").to_string() };
            let r = craft_ui::ComboBox::from_id_salt(("pageSetup.preset", part))
                .selected_text(format!("{}: {current}", lang.tr("Page Setup|Ready-made")))
                .width(250.0)
                .show_ui(ui, |ui| {
                    for spec in &options {
                        if ui.selectable_label(*spec == raw, shown(spec)).clicked() {
                            d.values.insert(key.into(), json!(spec));
                        }
                    }
                });
            r.response.labelled_by(l.id);
        });
        let raw = get_str(d, key).to_string();
        hf_sample(ui, &raw, &cx);
        let mut sections = split_header_footer(&raw);
        let mut edited = false;
        ui.horizontal(|ui| {
            for (i, (section, name)) in sections.iter_mut().zip(["Left", "Center", "Right"]).enumerate() {
                ui.vertical(|ui| {
                    let l = ui.label(egui::RichText::new(lang.tr(&format!("Page Setup|{name}"))).small().weak());
                    let mut text = codes_to_fields(section);
                    let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(150.0)).labelled_by(l.id);
                    if r.gained_focus() || r.has_focus() {
                        d.values.insert(HF_FOCUS.into(), json!(format!("{part}:{i}")));
                    }
                    if r.changed() {
                        *section = fields_to_codes(&text);
                        edited = true;
                    }
                });
            }
        });
        if edited {
            d.values.insert(key.into(), json!(join_header_footer(&sections)));
        }
        ui.add_space(4.0);
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(lang.tr("Insert:")).small());
        for (icon, label, field) in [
            ("page-number", "Page Number", "&[Page]"),
            ("multiplePages", "Number of Pages", "&[Pages]"),
            ("calendar", "Current Date", "&[Date]"),
            ("clock", "Current Time", "&[Time]"),
            ("file-name", "File Name", "&[File]"),
            ("markEntry", "Sheet Name", "&[Tab]"),
        ] {
            if icon_button(ui, icon, lang.tr(label)).clicked() {
                insert_field(d, field);
            }
        }
    });
    heading(ui, lang.tr("Page Setup|Options"));
    ui.horizontal(|ui| {
        check(ui, d, "differentFirst", lang.tr("Different First Page"));
        check(ui, d, "differentOddEven", lang.tr("Different Odd & Even Pages"));
    });
    ui.horizontal(|ui| {
        check(ui, d, "scaleWithDoc", lang.tr("Scale with Document"));
        check(ui, d, "alignWithMargins", lang.tr("Align with Page Margins"));
    });
}

fn key_for(page: &str) -> &'static str {
    match page {
        "first" => "firstHeader",
        "even" => "evenHeader",
        _ => "headerText",
    }
}

fn heading_inline(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let t = Tokens::of(ui);
    ui.label(egui::RichText::new(text).strong().color(t.accent))
}

/// The header or footer as it prints on the first page edited: its three parts in a strip.
fn hf_sample(ui: &mut egui::Ui, spec: &str, cx: &HfContext) {
    let t = Tokens::of(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().min(470.0), 26.0), Sense::hover());
    let p = ui.painter();
    p.rect(rect, 4.0, Color32::from_rgb(0xFC, 0xFC, 0xFB), Stroke::new(1.0, t.separator), StrokeKind::Inside);
    let parts = expand_header_footer(spec, cx);
    let font = crate::theme::ui_font(12.0);
    let ink = Color32::from_gray(50);
    let y = rect.center().y;
    let [l, c, r] = &parts;
    p.text(pos2(rect.left() + 8.0, y), egui::Align2::LEFT_CENTER, &l.text, font.clone(), ink);
    p.text(pos2(rect.center().x, y), egui::Align2::CENTER_CENTER, &c.text, font.clone(), ink);
    p.text(pos2(rect.right() - 8.0, y), egui::Align2::RIGHT_CENTER, &r.text, font, ink);
}

/// Appends a field (`&[Page]`…) to the header/footer part last clicked.
fn insert_field(d: &mut Dialog, field: &str) {
    let focus = get_str(d, HF_FOCUS).to_string();
    let (part, i) = focus.split_once(':').unwrap_or(("header", "1"));
    let i: usize = i.parse().unwrap_or(1).min(2);
    let (hk, fk) = hf_keys(d);
    let key = if part == "footer" { fk } else { hk };
    let mut sections = split_header_footer(get_str(d, key));
    if let Some(s) = sections.get_mut(i) {
        let text = format!("{}{field}", codes_to_fields(s));
        *s = fields_to_codes(&text);
    }
    d.values.insert(key.into(), json!(join_header_footer(&sections)));
}

/// Sheet: print area and titles (reference boxes that also take a selection on the grid), what
/// prints besides the cells, and the page order.
fn sheet(app: &SheetApp, ui: &mut egui::Ui, d: &mut Dialog) {
    let lang = app.ui.language;
    heading(ui, lang.tr("Page Setup|Print area"));
    ref_row(app, ui, d, "printArea", "Print area:", lang.tr("Page Setup|empty = the whole sheet"));
    heading(ui, lang.tr("Page Setup|Print titles"));
    ref_row(app, ui, d, "titleRows", "Rows to repeat at top:", "");
    ref_row(app, ui, d, "titleCols", "Columns to repeat at left:", "");
    heading(ui, lang.tr("Page Setup|Print"));
    ui.horizontal(|ui| {
        check(ui, d, "gridlines", lang.tr("Gridlines"));
        check(ui, d, "headings", lang.tr("Row and column headings"));
    });
    heading(ui, lang.tr("Page order"));
    let cur = get_str(d, "pageOrder").to_string();
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            for (val, text) in [("downThenOver", "Down, then over"), ("overThenDown", "Over, then down")] {
                if ui.radio(cur == val, lang.tr(text)).clicked() {
                    d.set_value("pageOrder", json!(val));
                }
            }
        });
        ui.add_space(24.0);
        super::show::page_order_preview(ui, PageOrder::parse(&cur).unwrap_or_default());
    });
}

fn ref_row(app: &SheetApp, ui: &mut egui::Ui, d: &mut Dialog, key: &str, label: &str, note: &str) {
    let lang = app.ui.language;
    ui.horizontal(|ui| {
        let l = ui.add_sized(vec2(170.0, 20.0), egui::Label::new(lang.tr(label)));
        ref_edit(app, ui, d, key, RefLabel::By(l.id), 200.0);
        if !note.is_empty() {
            ui.label(egui::RichText::new(note).small().weak());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_paper_offered_is_known() {
        for name in PAPERS {
            assert!(gridcraft_engine::cmd::print::paper_size(name) != (612.0, 792.0) || name.starts_with("Letter"), "{name}");
        }
    }
}
