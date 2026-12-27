//! The Format Cells side pane (owner, 2026-12-06; on the controls the three apps share since
//! 2026-12-22): Number, Alignment, Font, Border, Fill and Protection, each in sections that fold,
//! with the page's own tab of the Format Cells dialog at the end.

use egui::{Rect, Response, pos2};
use krub_icons::kit::{self, Choice, Colors, Pic, Pill, Slot};
use krub_icons::line_style::Look;

use super::controls::{ComboResult, FontPins, act, control_keytip, font_editable_combo, icon_menu_items, invoke, picture_menu_items, popup_command};
use super::home::font_style;
use super::{HAlign, Icon, SheetApp, Ui, VAlign, color_palette, json, vec2};
use gridcraft_engine::core::RangeRef;
use gridcraft_engine::model::{BorderStyle, Sheet, Style, StyleId, Underline};

/// The page the pane shows, kept between frames.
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

/// Segmented pill selector for Format Cells' 6 pages (2 × 3 inside a unified capsule matching
/// `krub_icons::pane_ui::segmented_at`).
fn tabs(ui: &mut Ui, lang: crate::i18n::Language, active: &mut String) {
    let width = ui.available_width().max(1.0);
    let pad = 3.0;
    let gap = 3.0;
    let row_h = 40.0;
    let total_h = row_h * 2.0 + gap + pad * 2.0;
    let (capsule, _) = ui.allocate_exact_size(vec2(width, total_h), egui::Sense::hover());
    let c = Colors::of(ui);
    ui.painter().rect_filled(capsule, egui::CornerRadius::same(14), c.track);

    let slot_w = ((capsule.width() - pad * 2.0 - gap * 2.0) / 3.0).max(40.0);
    let slot_r = egui::CornerRadius::same(11);
    for (idx, (name, icon)) in PAGES.iter().enumerate() {
        let row = idx / 3;
        let col = idx % 3;
        let r = Rect::from_min_size(
            pos2(capsule.left() + pad + (slot_w + gap) * col as f32, capsule.top() + pad + (row_h + gap) * row as f32),
            vec2(slot_w, row_h),
        );
        let resp = ui.interact(r, ui.scope_id().with(("fmt_cells_tab", *name)), egui::Sense::click());
        let on = *active == *name;
        let line = if on || resp.hovered() { c.gold_border } else { egui::Color32::TRANSPARENT };
        let fill = if on { c.gold } else { egui::Color32::TRANSPARENT };
        ui.painter().rect(r, slot_r, fill, egui::Stroke::new(1.0, line), egui::StrokeKind::Inside);
        let ink = if on { c.text } else { c.muted };
        crate::widgets::paint_icon(ui, Rect::from_center_size(pos2(r.center().x, r.top() + 12.0), vec2(17.0, 17.0)), *icon, ink);
        let label = lang.tr(name);
        let room = (slot_w - 6.0).max(1.0);
        let size = crate::widgets::pane_name_size(ui, label, room);
        let job = egui::text::LayoutJob {
            wrap: egui::text::TextWrapping::truncate_at_width(room),
            ..egui::text::LayoutJob::simple_singleline(label.to_string(), crate::theme::ui_font(size), ink)
        };
        let galley = ui.painter().layout_job(job);
        let gs = galley.size();
        ui.painter().galley(pos2(r.center().x - gs.x / 2.0, r.bottom() - 4.0 - gs.y), galley, ink);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, label));
        if resp.clicked() {
            *active = (*name).to_string();
        }
    }
}

/// Draws the pane.
pub(super) fn show(app: &mut SheetApp, ui: &mut Ui) {
    let lang = app.ui.language;
    let mut page: String = ui.data(|d| d.get_temp(page_id())).unwrap_or_else(|| "Number".to_string());
    tabs(ui, lang, &mut page);
    ui.data_mut(|d| d.insert_temp(page_id(), page.clone()));
    let st = font_style(app);
    match page.as_str() {
        "Alignment" => alignment(app, ui, &st),
        "Font" => font(app, ui, &st),
        "Border" => {
            section(app, ui, "Border", border);
            more(app, ui, "More Borders…", "Border");
        }
        "Fill" => {
            section(app, ui, "Fill Color", |app, ui| {
                let colors = super::theme_colors_for(app);
                if let Some(c) = color_palette(ui, &colors, app.ui.language.tr("No Fill"), super::fill_now(app)) {
                    if c != "none" {
                        app.grid.last_fill = c.clone();
                    }
                    act(app, "home.fillColor", json!({"color": c}));
                }
            });
            more(app, ui, "Format Cells…", "Fill");
        }
        "Protection" => {
            section(app, ui, "Protection", protection);
            more(app, ui, "Format Cells…", "Protection");
        }
        _ => number(app, ui, &st),
    }
}

/// A section that folds, called `title` (in English).
fn section(app: &mut SheetApp, ui: &mut Ui, title: &str, add: impl FnOnce(&mut SheetApp, &mut Ui)) {
    let name = app.ui.language.tr(title);
    krub_icons::pane_ui::section(ui, krub_icons::pane_ui::id(("format_cells", title)), name, true, |ui| add(app, ui));
}

/// The Format Cells dialog at `tab`, for what the pane doesn't offer.
fn more(app: &mut SheetApp, ui: &mut Ui, label: &str, tab: &str) {
    ui.add_space(8.0);
    if pill(ui, app.ui.language.tr(label), Icon::Format, None).clicked() {
        app.open_dialog("formatCells", json!({"tab": tab}));
    }
}

/// A pill with one of the app's icons; the pane's width when `width` is `None`.
fn pill(ui: &mut Ui, label: &str, icon: Icon, width: Option<f32>) -> Response {
    let draw = |ui: &Ui, r: Rect, ink: egui::Color32| crate::widgets::paint_icon(ui, r, icon, ink);
    let w = width.unwrap_or_else(|| ui.available_width());
    Pill::new(label).pic(Pic::Draw(&draw)).width(w).show(ui)
}

/// A command in a [`commands`] strip: its icon, name, command and whether it is on.
type Command<'a> = (Icon, &'a str, &'a str, bool);

/// Commands as one joined strip of icons across the pane.
fn commands(app: &mut SheetApp, ui: &mut Ui, key: &str, items: &[Command]) {
    let lang = app.ui.language;
    let draws: Vec<_> =
        items.iter().map(|(icon, ..)| move |ui: &Ui, r: Rect, ink: egui::Color32| crate::widgets::paint_icon(ui, r, *icon, ink)).collect();
    let slots: Vec<Slot> = items.iter().zip(&draws).map(|((_, name, _, on), d)| Slot::icon(Pic::Draw(d), lang.tr(name), *on)).collect();
    let id = krub_icons::pane_ui::id(("format_cells_strip", key));
    let place = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), kit::PILL_H));
    let picked = kit::strip(ui, id, place.width(), &slots);
    // The keytip badges, each under its slot.
    if app.keytips.prefix().is_some() {
        let w = place.width() / items.len().max(1) as f32;
        for (i, (_, _, command, _)) in items.iter().enumerate() {
            let r = Rect::from_min_size(pos2(place.left() + w * i as f32, place.top()), vec2(w, place.height()));
            let slot = ui.interact(r, id.with(("badge", i)), egui::Sense::hover());
            control_keytip(app, ui, &slot, command);
        }
    }
    if let Some((_, _, command, _)) = picked.and_then(|i| items.get(i)) {
        act(app, command, json!({}));
    }
}

/// Every format with the active cell's value in it, then the decimals.
fn number(app: &mut SheetApp, ui: &mut Ui, st: &Style) {
    section(app, ui, "Number Format", |app, ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        let lang = app.ui.language;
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
            if kit::sample_row(ui, lang.tr(name), preview.trim(), fmt == code).clicked() {
                act(app, "home.numberFormat", json!({"format": name}));
            }
        }
    });
    section(app, ui, "Decimals", |app, ui| {
        commands(
            app,
            ui,
            "decimals",
            &[
                (Icon::Currency, "Accounting Number Format", "home.accounting", false),
                (Icon::Percent, "Percent Style", "home.percent", false),
                (Icon::Comma, "Comma Style", "home.comma", false),
                (Icon::DecInc, "Increase Decimal", "home.increaseDecimal", false),
                (Icon::DecDec, "Decrease Decimal", "home.decreaseDecimal", false),
            ],
        );
    });
    more(app, ui, "More Number Formats…", "Number");
}

fn alignment(app: &mut SheetApp, ui: &mut Ui, st: &Style) {
    section(app, ui, "Alignment", |app, ui| {
        let (h, v) = (st.align.h, st.align.v);
        commands(
            app,
            ui,
            "across",
            &[
                (Icon::AlignLeft, "Align Left", "home.alignLeft", h == HAlign::Left),
                (Icon::AlignCenter, "Center", "home.alignCenter", h == HAlign::Center),
                (Icon::AlignRight, "Align Right", "home.alignRight", h == HAlign::Right),
            ],
        );
        commands(
            app,
            ui,
            "down",
            &[
                (Icon::AlignTop, "Top Align", "home.alignTop", v == VAlign::Top),
                (Icon::AlignMiddle, "Middle Align", "home.alignMiddle", v == VAlign::Center),
                (Icon::AlignBottom, "Bottom Align", "home.alignBottom", v == VAlign::Bottom),
            ],
        );
        commands(
            app,
            ui,
            "indent",
            &[(Icon::IndentDec, "Decrease Indent", "home.decreaseIndent", false), (Icon::IndentInc, "Increase Indent", "home.increaseIndent", false)],
        );
        orientation(app, ui);
        let mut wrap = st.align.wrap;
        if kit::check(ui, &mut wrap, app.ui.language.tr("Wrap Text")).changed() {
            act(app, "home.wrapText", json!({"on": wrap}));
        }
    });
    section(app, ui, "Merge", |app, ui| {
        let w = kit::col_w(ui, 2);
        kit::grid(ui, |ui| {
            for (icon, name, command) in [
                (Icon::Merge, "Merge & Center", "home.mergeCenter"),
                (Icon::Merge, "Merge Across", "home.mergeAcross"),
                (Icon::Merge, "Merge Cells", "home.mergeCells"),
                (Icon::Ungroup, "Unmerge Cells", "home.unmergeCells"),
            ] {
                if pill(ui, app.ui.language.tr(name), icon, Some(w)).clicked() {
                    act(app, command, json!({}));
                }
            }
        });
    });
    more(app, ui, "Format Cell Alignment…", "Alignment");
}

/// The text's direction, one picture per choice (owner, 2026-12-06: they all showed the same one).
fn orientation(app: &mut SheetApp, ui: &mut Ui) {
    let draw = |ui: &Ui, r: Rect, ink: egui::Color32| crate::widgets::paint_icon(ui, r, Icon::Orientation, ink);
    let o = Pill::new(app.ui.language.tr("Orientation")).pic(Pic::Draw(&draw)).menu().show(ui);
    control_keytip(app, ui, &o, "home.orientation");
    let forced = invoke(app, "home.orientation");
    egui::Popup::menu(&o).open_memory(popup_command(forced, o.clicked())).show(|ui| {
        picture_menu_items(
            app,
            ui,
            &[
                ("textAngleUp", "Angle Counterclockwise", "home.orientation", json!({"angle": "counterclockwise"})),
                ("textAngleDown", "Angle Clockwise", "home.orientation", json!({"angle": "clockwise"})),
                ("textStacked", "Vertical Text", "home.orientation", json!({"angle": "vertical"})),
                ("textRotateUp", "Rotate Text Up", "home.orientation", json!({"angle": "up"})),
                ("textRotateDown", "Rotate Text Down", "home.orientation", json!({"angle": "down"})),
                ("textLevel", "Horizontal", "home.orientation", json!({"angle": 0})),
            ],
        );
        ui.separator();
        icon_menu_items(app, ui, &[(Icon::Format, "Format Cell Alignment…", "dialog:formatCells", json!({"tab": "Alignment"}))]);
    });
}

/// The sizes the font size's menu lists.
const SIZES: [f32; 16] = [8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 22.0, 24.0, 26.0, 28.0, 36.0, 48.0, 72.0];

fn font(app: &mut SheetApp, ui: &mut Ui, st: &Style) {
    let lang = app.ui.language;
    section(app, ui, "Font", |app, ui| {
        let name = &st.font.name;
        let picked = kit::row(ui, lang.tr("Font"), |ui, _, w| {
            let resp = kit::Field::new(name, name).width(w).show(ui);
            // The standard names, then the fonts installed on this computer (the web has none to add).
            let families = crate::fonts::families();
            let items: Vec<(&str, String)> = families.iter().map(|f| (f.as_str(), f.clone())).collect();
            font_editable_combo(ui, &resp, "pane_font", name, &items, false, FontPins::new(ui, lang))
        });
        if let ComboResult::Picked(value) = picked {
            act(app, "home.fontName", json!({"name": value}));
        }
        if let Some(size) = kit::row(ui, lang.tr("Size"), |ui, label, w| font_size(ui, lang, label, w, st.font.size)) {
            act(app, "home.fontSize", json!({"size": size}));
        }
        commands(
            app,
            ui,
            "style",
            &[
                (Icon::Bold, "Bold", "home.bold", st.font.bold),
                (Icon::Italic, "Italic", "home.italic", st.font.italic),
                (Icon::Strike, "Strikethrough", "home.strikethrough", st.font.strike),
                (Icon::Plus, "Increase Font Size", "home.increaseFontSize", false),
                (Icon::Minus, "Decrease Font Size", "home.decreaseFontSize", false),
            ],
        );
    });
    section(app, ui, "Underline", |app, ui| {
        let kinds = [("None", "none", Underline::None), ("Single", "single", Underline::Single), ("Double", "double", Underline::Double)];
        let slots = kinds.map(|(name, _, u)| Slot::text(lang.tr(name), st.font.underline == u));
        let w = ui.available_width();
        if let Some((_, style, _)) = kit::strip(ui, krub_icons::pane_ui::id("format_cells_underline"), w, &slots).and_then(|i| kinds.get(i)) {
            act(app, "home.underline", json!({"style": style, "on": true}));
        }
    });
    section(app, ui, "Font Color", |app, ui| {
        let colors = super::theme_colors_for(app);
        if let Some(c) = color_palette(ui, &colors, lang.tr("Automatic"), super::font_color_now(app)) {
            if c != "none" {
                app.grid.last_font_color = c.clone();
            }
            act(app, "home.fontColor", json!({"color": if c == "none" { "auto".to_string() } else { c }}));
        }
    });
    more(app, ui, "Format Cells…", "Font");
}

/// The font size as a number to type or step, and a menu of the usual ones; the size chosen.
fn font_size(ui: &mut Ui, lang: crate::i18n::Language, label: egui::Id, w: f32, now: f32) -> Option<f32> {
    let menu_w = 34.0;
    let mut size = now;
    let steps = [lang.tr("Increase"), lang.tr("Decrease")];
    let field = krub_icons::num_field::NumField::new(&mut size).range(1.0..=409.0).speed(1.0).pane(w - menu_w - kit::GAP, steps).on_commit();
    let r = ui.add(field).labelled_by(label);
    // Enter commits the box and must not also move the active cell.
    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        crate::grid::hold_typing(ui.ctx());
    }
    ui.add_space(kit::GAP);
    let list = kit::Field::new(lang.tr("Font Size"), "").width(menu_w).show(ui);
    egui::Popup::menu(&list).show(|ui| {
        ui.set_min_width(72.0);
        for s in SIZES {
            if kit::list_row(ui, &format!("{s}"), None, s == now).clicked() {
                size = s;
                ui.close();
            }
        }
    });
    ((size - now).abs() > f32::EPSILON).then_some(size)
}

/// The pen the Border page's lines are drawn with (KhianKrub's border pen): a line style by its
/// command name and a colour, `None` for automatic.
#[derive(Clone)]
struct Pen {
    style: &'static str,
    color: Option<String>,
}

impl Default for Pen {
    fn default() -> Self {
        Self { style: "thin", color: None }
    }
}

const PEN_STYLES: [(&str, &str, BorderStyle, Look); 8] = [
    ("thin", "Thin", BorderStyle::Thin, Look::Solid),
    ("hair", "Hair", BorderStyle::Hair, Look::Hair),
    ("dotted", "Dotted", BorderStyle::Dotted, Look::Dotted),
    ("dashed", "Dashed", BorderStyle::Dashed, Look::Dashed),
    ("dashDot", "Dash Dot", BorderStyle::DashDot, Look::DashDot),
    ("medium", "Medium", BorderStyle::Medium, Look::Medium),
    ("thick", "Thick", BorderStyle::Thick, Look::Thick),
    ("double", "Double", BorderStyle::Double, Look::Double),
];

fn pen_id() -> egui::Id {
    egui::Id::unique("format_cells_pane_pen")
}

/// The Border page (KhianKrub's table borders): the pen's line style and colour, a small table
/// whose lines are buttons, then the lines as joined strips and No Border.
fn border(app: &mut SheetApp, ui: &mut Ui) {
    let lang = app.ui.language;
    let mut pen: Pen = ui.data(|d| d.get_temp(pen_id())).unwrap_or_default();
    let (_, style_name, style, _) = PEN_STYLES.iter().find(|p| p.0 == pen.style).copied().unwrap_or(PEN_STYLES[0]);
    let own = pen
        .color
        .as_deref()
        .and_then(gridcraft_engine::model::Color::from_hex)
        .and_then(|c| c.resolve(&Default::default()))
        .map(crate::theme::color32);
    // Automatic is the text colour.
    let ink = own.unwrap_or(Colors::of(ui).text);
    kit::row(ui, lang.tr("Line style:"), |ui, _, w| {
        let items = PEN_STYLES.map(|(id, name, _, look)| Choice { value: id, name: lang.tr(name), line: Some(look) });
        let name = format!("{} {}", lang.tr("Line style:"), lang.tr(style_name));
        if let Some(id) = kit::choose(ui, &name, w, Some(pen.style), "", &items).1 {
            pen.style = id;
        }
    });
    kit::row(ui, lang.tr("Line color:"), |ui, label, w| {
        let text = own.map_or(lang.tr("Automatic"), |c| kit::color_name(c, lang == crate::i18n::Language::Th));
        let resp = kit::Field::new(lang.tr("Line color:"), text).swatch(Some(ink)).width(w).show(ui).labelled_by(label);
        egui::Popup::menu(&resp).show(|ui| {
            let colors = super::theme_colors_for(app);
            if let Some(c) = color_palette(ui, &colors, lang.tr("Automatic"), own) {
                pen.color = (c != "none").then_some(c);
                ui.close();
            }
        });
    });
    let mut apply = border_table(ui, style, ink);
    let rows: [&[(&str, &str)]; 3] = [
        &[("top", "Top Border"), ("bottom", "Bottom Border"), ("left", "Left Border"), ("right", "Right Border")],
        &[
            ("insideHorizontal", "Inside Horizontal Border"),
            ("insideVertical", "Inside Vertical Border"),
            ("outside", "Outside Borders"),
            ("all", "All Borders"),
        ],
        &[("diagonalDown", "Diagonal Down Border"), ("diagonalUp", "Diagonal Up Border")],
    ];
    let half = kit::col_w(ui, 2);
    for (k, row) in rows.into_iter().enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = kit::GAP;
            let draws: Vec<_> = row
                .iter()
                .map(|(kind, _)| move |ui: &Ui, r: Rect, ink: egui::Color32| crate::border_preview::paint_kind(ui.painter(), r, kind, ink))
                .collect();
            let slots: Vec<Slot> = row.iter().zip(&draws).map(|((_, name), d)| Slot::icon(Pic::Draw(d), lang.tr(name), false)).collect();
            let w = if row.len() == 2 { half } else { ui.available_width() };
            if let Some((kind, _)) = kit::strip(ui, krub_icons::pane_ui::id(("format_cells_border", k)), w, &slots).and_then(|i| row.get(i)) {
                apply = Some(kind);
            }
            if row.len() == 2 {
                let none = |ui: &Ui, r: Rect, ink: egui::Color32| crate::border_preview::paint_kind(ui.painter(), r, "none", ink);
                if Pill::new(lang.tr("No Border")).pic(Pic::Draw(&none)).width(half).show(ui).clicked() {
                    apply = Some("none");
                }
            }
        });
    }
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

/// A small three-by-three table; a click on one of its lines is that line's button, and the line
/// under the pointer shows in the pen (KhianKrub's).
fn border_table(ui: &mut Ui, style: BorderStyle, ink: egui::Color32) -> Option<&'static str> {
    let c = Colors::of(ui);
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(vec2(w, 84.0), egui::Sense::click());
    let painter = ui.painter_at(r.expand(4.0));
    let inner = r.shrink(8.0);
    let x = |i: usize| inner.left() + inner.width() * i as f32 / 3.0;
    let y = |i: usize| inner.top() + inner.height() * i as f32 / 3.0;
    painter.rect_filled(inner, 0.0, c.surface);
    // The selected cells: the middle column, tinted (KhianKrub's).
    painter.rect_filled(Rect::from_min_max(pos2(x(1), y(0)), pos2(x(2), y(3))), 0.0, c.track);
    let mut lines = Vec::new();
    for i in 0..4 {
        let (across, down) = match i {
            0 => ("top", "left"),
            3 => ("bottom", "right"),
            _ => ("insideHorizontal", "insideVertical"),
        };
        lines.push((across, pos2(x(0), y(i)), pos2(x(3), y(i))));
        lines.push((down, pos2(x(i), y(0)), pos2(x(i), y(3))));
    }
    let hover = resp.hover_pos().and_then(|p| {
        lines
            .iter()
            .map(|(k, a, b)| (*k, Rect::from_two_pos(*a, *b).expand(5.0).contains(p), (a.x - p.x).abs().min((a.y - p.y).abs())))
            .filter(|(_, near, _)| *near)
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(k, _, _)| k)
    });
    for (kind, a, b) in &lines {
        if Some(*kind) == hover {
            crate::grid::paint_border(&painter, [*a, *b], style, ink);
        } else {
            painter.line_segment([*a, *b], egui::Stroke::new(1.0, c.border));
        }
    }
    if hover.is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let resp = resp.on_hover_text(crate::i18n::current(ui.ctx()).tr("Click a line to draw it with the pen"));
    if resp.clicked() { hover } else { None }
}

/// The cells' Locked box as it is (a dash when some are and some aren't), then sheet and workbook
/// protection. On a protected sheet the box only shows the state: the sheet has to be unprotected.
fn protection(app: &mut SheetApp, ui: &mut Ui) {
    let lang = app.ui.language;
    let protected = app.active_sheet_protected();
    let state = locked_state(app, ui);
    if ui.add_enabled_ui(!protected, |ui| kit::check_mixed(ui, state, lang.tr("Locked")).clicked()).inner {
        act(app, "home.lockCell", json!({"on": state != Some(true)}));
    }
    let note =
        if protected { "Unprotect the sheet to change which cells are locked." } else { "Locked cells can't be edited once the sheet is protected." };
    let ink = Colors::of(ui).muted;
    ui.add(egui::Label::new(egui::RichText::new(lang.tr(note)).size(11.0).color(ink)).selectable(false).wrap());
    let sheet = if protected { "Unprotect Sheet…" } else { "Protect Sheet…" };
    if pill(ui, lang.tr(sheet), Icon::Sheet, None).clicked() {
        app.open_dialog("protectSheet", json!({}));
    }
    if pill(ui, lang.tr("Protect Workbook…"), Icon::Book, None).clicked() {
        app.open_dialog("protectWorkbook", json!({}));
    }
}

/// [`locked`] of the selection, worked out again only when the workbook or the selection changes.
fn locked_state(app: &SheetApp, ui: &Ui) -> Option<bool> {
    let d = app.session.active()?;
    let key = (d.uid, d.revision, d.wb.active()?.uid, d.selection.ranges.clone());
    let id = egui::Id::unique("format_cells_pane_locked");
    if let Some((k, state)) = ui.data(|m| m.get_temp::<((_, _, _, Vec<RangeRef>), Option<bool>)>(id))
        && k == key
    {
        return state;
    }
    let state = locked(d.wb.active()?, &key.3, &|s| d.wb.styles.get(s).protection.locked);
    ui.data_mut(|m| m.insert_temp(id, (key, state)));
    state
}

/// Whether the cells of `ranges` are locked, by `is` of their styles; `None` when they differ.
fn locked(sh: &Sheet, ranges: &[RangeRef], is: &dyn Fn(StyleId) -> bool) -> Option<bool> {
    let mut seen: Option<bool> = None;
    // Whether `style` agrees with what was seen before it.
    let mut agrees = |style: StyleId| *seen.get_or_insert(is(style)) == is(style);
    for r in ranges {
        let (rows, cols) = (r.start.row..=r.end.row, r.start.col..=r.end.col);
        let mut stored = 0u64;
        for (_, cell) in sh.cells.iter_range(*r) {
            stored += 1;
            if !agrees(cell.style) {
                return None;
            }
        }
        let height = u64::from(r.end.row.saturating_sub(r.start.row)) + 1;
        let width = u64::from(r.end.col.saturating_sub(r.start.col)) + 1;
        if stored >= height.saturating_mul(width) {
            continue;
        }
        // Cells without content take their row's format, or else their column's.
        let row_styles: Vec<StyleId> = sh.rows.range(rows).filter_map(|(_, i)| i.style).collect();
        let every_row = row_styles.len() as u64 >= height;
        if !row_styles.into_iter().all(&mut agrees) {
            return None;
        }
        if !every_row && !cols.into_iter().all(|c| agrees(sh.cols.get(&c).and_then(|i| i.style).unwrap_or_default())) {
            return None;
        }
    }
    seen.or(Some(true))
}
