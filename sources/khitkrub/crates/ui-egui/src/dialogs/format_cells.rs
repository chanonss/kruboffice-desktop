use super::show::ok_cancel;
use super::{Dialog, SheetApp, json, theme};
use serde_json::Value as Json;

/// Height of the tab area under the tab names: the Font tab's, the tallest (owner, 2026-11-13).
const TAB_BODY_H: f32 = 430.0;

/// Draws the six-tab Format Cells editor (number, alignment, font, border, fill, protection); the Number tab shows a sample preview, and the style draft updates.
pub(super) fn format_cells(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, confirm: &mut bool) {
    // `d.tab` stays the English name (it is what `open_dialog` and tests pass); only the drawn
    // labels are translated. The Fill tab is keyed by context: the Alignment tab's "Fill" is a
    // different word in some languages.
    let lang = app.ui.language;
    ui.horizontal(|ui| {
        for (tab, key) in [
            ("Number", "Number"),
            ("Alignment", "Alignment"),
            ("Font", "Font"),
            ("Border", "Border"),
            ("Fill", "Format Cells|Fill"),
            ("Protection", "Protection"),
        ] {
            if ui.selectable_label(d.tab == tab, lang.tr(key)).clicked() {
                d.tab = tab.to_string();
            }
        }
    });
    ui.separator();
    let mut st: gridcraft_engine::model::Style = d.values.get("style").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
    let sample = app.session.active().and_then(|doc| doc.wb.active().map(|s| s.value(doc.selection.active))).unwrap_or_default();
    // Every tab gets the same area, as tall as the tallest one (Font), so the window keeps its
    // size and place when the tab changes; a taller tab in a longer language still grows it.
    ui.vertical(|ui| {
        ui.set_min_height(TAB_BODY_H);
        match d.tab.as_str() {
            "Number" => {
                let mut code = st.num_fmt.as_str().to_string();
                use gridcraft_engine::cmd::format::{THAI_DATE_BODIES, thai_date_code, thai_date_style};
                // Owner, 2026-11-28: the "Thai Date" category lists the Thai date styles (16 พ.ค. 68…)
                // with the selected cell's own date, and a Thai digits box (๑๖ พ.ค. ๖๘).
                let mut thai_cat = d.values.get("numCategory").and_then(Json::as_str) == Some("Thai Date") || thai_date_style(&code).is_some();
                ui.columns(2, |cols| {
                    cols[0].label(egui::RichText::new(lang.tr("Category:")).strong());
                    for name in [
                        "General",
                        "Number",
                        "Currency",
                        "Accounting",
                        "Short Date",
                        "Long Date",
                        "Thai Date",
                        "Time",
                        "Percentage",
                        "Fraction",
                        "Scientific",
                        "Text",
                    ] {
                        if name == "Thai Date" {
                            if cols[0].selectable_label(thai_cat, lang.tr(name)).clicked() && !thai_cat {
                                thai_cat = true;
                                code = thai_date_code(THAI_DATE_BODIES[0], false);
                            }
                            continue;
                        }
                        let c = gridcraft_engine::cmd::format::format_code_for(name).to_string();
                        if cols[0].selectable_label(code == c && !thai_cat, lang.tr(name)).clicked() {
                            code = c;
                            thai_cat = false;
                        }
                    }
                    cols[1].label(egui::RichText::new(lang.tr("Sample")).strong());
                    let preview = app.session.active().map(|doc| gridcraft_engine::display::format(&sample, &code, &doc.wb).text).unwrap_or_default();
                    cols[1].label(egui::RichText::new(preview).font(theme::ui_font(15.0)));
                    cols[1].add_space(8.0);
                    if thai_cat {
                        // The styles show the cell's date, or today's when the cell holds none.
                        let date = match (&sample, app.session.active()) {
                            (gridcraft_engine::core::Value::Number(_), _) | (_, None) => sample.clone(),
                            (_, Some(doc)) => gridcraft_engine::core::Value::Number(
                                gridcraft_engine::core::date::serial_in_system(doc.wb.date_system, gridcraft_engine::calc::now_serial()).floor(),
                            ),
                        };
                        let (picked, mut digits) = thai_date_style(&code).map_or((None, false), |(i, d)| (Some(i), d));
                        cols[1].label(format!("{}:", lang.tr("Type")));
                        for (i, body) in THAI_DATE_BODIES.iter().enumerate() {
                            let c = thai_date_code(body, digits);
                            let text = app.session.active().map(|doc| gridcraft_engine::display::format(&date, &c, &doc.wb).text).unwrap_or_default();
                            if cols[1].selectable_label(picked == Some(i), egui::RichText::new(text).font(theme::ui_font(14.0))).clicked() {
                                code = c;
                            }
                        }
                        cols[1].add_space(4.0);
                        if cols[1].checkbox(&mut digits, lang.tr("Thai digits")).changed() {
                            code = thai_date_code(THAI_DATE_BODIES[picked.unwrap_or(0)], digits);
                        }
                        cols[1].add_space(4.0);
                    }
                    let label = cols[1].label(lang.tr("Type (custom format code):"));
                    cols[1].text_edit_singleline(&mut code).labelled_by(label.id);
                    if !thai_cat {
                        for c in [
                            "0",
                            "0.00",
                            "#,##0",
                            "#,##0.00",
                            "#,##0;[Red]-#,##0",
                            "0%",
                            "0.00%",
                            "0.00E+00",
                            "# ?/?",
                            "m/d/yyyy",
                            "d-mmm-yy",
                            "mmmm d, yyyy",
                            "h:mm AM/PM",
                            "h:mm:ss",
                            "[h]:mm:ss",
                            "@",
                        ] {
                            if cols[1].small_button(c).clicked() {
                                code = c.to_string();
                            }
                        }
                    }
                });
                d.values.insert("numCategory".into(), Json::from(if thai_cat { "Thai Date" } else { "" }));
                st.num_fmt = gridcraft_engine::model::NumFmt::new(&code);
            }
            "Alignment" => {
                use gridcraft_engine::model::{HAlign, ReadingOrder, VAlign};
                ui.label(egui::RichText::new(lang.tr("Horizontal")).strong());
                ui.horizontal_wrapped(|ui| {
                    for (h, n) in [
                        (HAlign::General, "General"),
                        (HAlign::Left, "Left"),
                        (HAlign::Center, "Center"),
                        (HAlign::Right, "Right"),
                        (HAlign::Fill, "Fill"),
                        (HAlign::Justify, "Justify"),
                        (HAlign::CenterAcross, "Center Across Selection"),
                        (HAlign::Distributed, "Distributed"),
                    ] {
                        ui.radio_value(&mut st.align.h, h, lang.tr(n));
                    }
                });
                ui.label(egui::RichText::new(lang.tr("Vertical")).strong());
                ui.horizontal_wrapped(|ui| {
                    for (v, n) in [
                        (VAlign::Top, "Top"),
                        (VAlign::Center, "Center"),
                        (VAlign::Bottom, "Bottom"),
                        (VAlign::Justify, "Justify"),
                        (VAlign::Distributed, "Distributed"),
                    ] {
                        ui.radio_value(&mut st.align.v, v, lang.tr(n));
                    }
                });
                ui.label(egui::RichText::new(lang.tr("Reading direction")).strong());
                ui.horizontal_wrapped(|ui| {
                    for (order, name) in [
                        (ReadingOrder::Context, "Context"),
                        (ReadingOrder::LeftToRight, "Left to right"),
                        (ReadingOrder::RightToLeft, "Right to left"),
                    ] {
                        let selected = st.align.reading_order.unwrap_or_default() == order;
                        if ui.radio(selected, lang.tr(name)).clicked() {
                            st.align.reading_order = Some(order);
                        }
                    }
                });
                let mut indent = st.align.indent as f32;
                ui.add(egui::Slider::new(&mut indent, 0.0..=15.0).text(lang.tr("Indent")));
                st.align.indent = indent as u8;
                let mut rot = if st.align.rotation == 255 { 0.0 } else { st.align.rotation as f32 };
                ui.add(egui::Slider::new(&mut rot, -90.0..=90.0).text(lang.tr("Orientation (degrees)")));
                st.align.rotation = rot as i16;
                ui.checkbox(&mut st.align.wrap, lang.tr("Wrap text"));
                ui.checkbox(&mut st.align.shrink, lang.tr("Shrink to fit"));
            }
            "Font" => {
                craft_ui::ComboBox::from_label(lang.tr("Font")).selected_text(st.font.name.clone()).show_ui(ui, |ui| {
                    // The pinned fonts first, as in the Home font box ([`krub_icons::fonts`]).
                    let families = crate::fonts::families();
                    let pins = krub_icons::fonts::pinned(ui.ctx());
                    for row in krub_icons::fonts::rows(&families, &pins) {
                        match row {
                            krub_icons::fonts::Row::Heading(h) => {
                                if h == krub_icons::fonts::ALL_FONTS {
                                    ui.separator();
                                }
                                ui.label(egui::RichText::new(lang.tr(h)).small().weak());
                            }
                            krub_icons::fonts::Row::Font { index, .. } => {
                                if let Some(f) = families.get(index) {
                                    ui.selectable_value(&mut st.font.name, f.clone(), f.clone());
                                }
                            }
                        }
                    }
                });
                ui.add(egui::Slider::new(&mut st.font.size, 6.0..=72.0).text(lang.tr("Size")));
                ui.horizontal(|ui| {
                    ui.checkbox(&mut st.font.bold, lang.tr("Bold"));
                    ui.checkbox(&mut st.font.italic, lang.tr("Italic"));
                    ui.checkbox(&mut st.font.strike, lang.tr("Strikethrough"));
                });
                use gridcraft_engine::model::{Underline, VertAlign};
                ui.horizontal(|ui| {
                    for (u, n) in [
                        (Underline::None, "None"),
                        (Underline::Single, "Single"),
                        (Underline::Double, "Double"),
                        (Underline::SingleAccounting, "Single Accounting"),
                        (Underline::DoubleAccounting, "Double Accounting"),
                    ] {
                        ui.radio_value(&mut st.font.underline, u, lang.tr(n));
                    }
                });
                ui.horizontal(|ui| {
                    ui.radio_value(&mut st.font.vert, VertAlign::Baseline, lang.tr("Normal"));
                    ui.radio_value(&mut st.font.vert, VertAlign::Superscript, lang.tr("Superscript"));
                    ui.radio_value(&mut st.font.vert, VertAlign::Subscript, lang.tr("Subscript"));
                });
                ui.label(lang.tr("Color:"));
                let colors = app.session.active().map(|doc| doc.wb.theme.colors).unwrap_or_default();
                if let Some(c) = crate::widgets::color_palette(ui, &colors, lang.tr("Automatic"), crate::ribbon::shown_color(app, &st.font.color)) {
                    st.font.color = if c == "none" {
                        gridcraft_engine::model::Color::Auto
                    } else {
                        gridcraft_engine::model::Color::from_hex(&c).unwrap_or_default()
                    };
                }
            }
            "Border" => {
                use gridcraft_engine::model::{BorderLine, BorderStyle};
                let line = BorderLine { style: BorderStyle::Thin, color: gridcraft_engine::model::Color::Auto };
                ui.horizontal(|ui| {
                    if ui.button(lang.tr("None")).clicked() {
                        st.borders = Default::default();
                    }
                    if ui.button(lang.tr("Outline")).clicked() {
                        st.borders.top = line;
                        st.borders.bottom = line;
                        st.borders.left = line;
                        st.borders.right = line;
                    }
                });
                for (n, slot) in [
                    ("Top", &mut st.borders.top),
                    ("Bottom", &mut st.borders.bottom),
                    ("Left", &mut st.borders.left),
                    ("Right", &mut st.borders.right),
                    ("Diagonal ↘", &mut st.borders.diag_down),
                    ("Diagonal ↗", &mut st.borders.diag_up),
                ] {
                    let n = lang.tr(n);
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(egui::vec2(96.0, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.set_min_width(96.0);
                            ui.label(format!("{n}:"));
                        });
                        // Each style drawn as a line (owner, 2026-11-19); none by name.
                        use krub_icons::line_style::{Look, swatch};
                        for (s, label, look) in [
                            (BorderStyle::None, "none", None),
                            (BorderStyle::Thin, "thin", Some(Look::Solid)),
                            (BorderStyle::Medium, "medium", Some(Look::Medium)),
                            (BorderStyle::Thick, "thick", Some(Look::Thick)),
                            (BorderStyle::Dashed, "dashed", Some(Look::Dashed)),
                            (BorderStyle::Dotted, "dotted", Some(Look::Dotted)),
                            (BorderStyle::Double, "double", Some(Look::Double)),
                        ] {
                            let label = lang.tr(label);
                            let selected = slot.style == s;
                            let name = format!("{n} {label}");
                            let response = match look {
                                Some(_) => swatch(ui, egui::vec2(40.0, 20.0), look, &name, selected),
                                // None by its word alone, the same width on every row.
                                None => {
                                    let r = ui.add_sized(egui::vec2(48.0, 20.0), egui::Button::selectable(selected, label));
                                    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, &name));
                                    r
                                }
                            };
                            if response.clicked() {
                                slot.style = s;
                            }
                        }
                    });
                }
                let theme = app.session.active().map(|doc| &doc.wb.theme).cloned().unwrap_or_default();
                crate::border_preview::sample(ui, &st.borders, &theme);
            }
            "Fill" => {
                let colors = app.session.active().map(|doc| doc.wb.theme.colors).unwrap_or_default();
                ui.label(lang.tr("Background Color:"));
                if let Some(c) = crate::widgets::color_palette(ui, &colors, lang.tr("No Color"), crate::ribbon::shown_color(app, &st.fill.fg)) {
                    st.fill = if c == "none" {
                        Default::default()
                    } else {
                        gridcraft_engine::model::Fill::solid(gridcraft_engine::model::Color::from_hex(&c).unwrap_or_default())
                    };
                }
            }
            "Protection" => {
                ui.checkbox(&mut st.protection.locked, lang.tr("Locked"));
                ui.checkbox(&mut st.protection.hidden, lang.tr("Hidden"));
                ui.label(
                    egui::RichText::new(
                        lang.tr("Locking cells or hiding formulas has no effect until you protect the worksheet (Review › Protect Sheet)."),
                    )
                    .small(),
                );
            }
            _ => {}
        }
    });
    if let Ok(v) = serde_json::to_value(&st) {
        d.values.insert("style".into(), v);
    }
    let mut open = true;
    ok_cancel(ui, confirm, &mut open);
    if *confirm && let Some(style) = d.values.get("style").cloned() {
        app.run_or_alert("home.formatCells", json!({"style": style}));
    }
    if !open {
        app.dialog = None;
        *confirm = true; // closes
    }
}
