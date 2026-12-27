use super::controls::{
    ComboResult, act, active_style, control_keytip, editable_combo, icon_menu_items, invoke, keytip, list_combo, menu_items, popup_command, sep,
    theme_colors,
};
use egui::pos2;
use krub_icons::kit;

use super::{
    HAlign, Icon, Key, Modifiers, Rect, SheetApp, Style, Tokens, Ui, VAlign, big_button, big_split_button, color_palette, json, keytip_table,
    small_button, small_split_button, split_button, theme, toggle_button, vec2,
};
use crate::widgets::{ROW_GAP, ribbon_icon_button};

/// The Accounting Number Format dropdown: label and the code Excel applies for that symbol.
const ACCOUNTING_SYMBOLS: &[(&str, &str)] = &[
    ("$ English (United States)", "_(\"$\"* #,##0.00_);_(\"$\"* \\(#,##0.00\\);_(\"$\"* \"-\"??_);_(@_)"),
    ("£ English (United Kingdom)", "_-[$£-809]* #,##0.00_-;-[$£-809]* #,##0.00_-;_-[$£-809]* \"-\"??_-;_-@_-"),
    ("€ Euro", "_-[$€-x-euro2] * #,##0.00_-;-[$€-x-euro2] * #,##0.00_-;_-[$€-x-euro2] * \"-\"??_-;_-@_-"),
    ("¥ Japanese", "_-[$¥-411]* #,##0_-;-[$¥-411]* #,##0_-;_-[$¥-411]* \"-\"_-;_-@_-"),
    ("¥ Chinese (PRC)", "_-[$¥-804]* #,##0.00_-;-[$¥-804]* #,##0.00_-;_-[$¥-804]* \"-\"??_-;_-@_-"),
    ("₹ English (India)", "_-[$₹-4009]* #,##0.00_-;-[$₹-4009]* #,##0.00_-;_-[$₹-4009]* \"-\"??_-;_-@_-"),
    ("CHF German (Switzerland)", "_-[$CHF-807]* #,##0.00_-;-[$CHF-807]* #,##0.00_-;_-[$CHF-807]* \"-\"??_-;_-@_-"),
    ("Rp Indonesian", "_-[$Rp-421]* #,##0.00_-;-[$Rp-421]* #,##0.00_-;_-[$Rp-421]* \"-\"??_-;_-@_-"),
    ("₩ Korean", "_-[$₩-412]* #,##0_-;-[$₩-412]* #,##0_-;_-[$₩-412]* \"-\"_-;_-@_-"),
    ("R$ Portuguese (Brazil)", "_-[$R$-416]* #,##0.00_-;-[$R$-416]* #,##0.00_-;_-[$R$-416]* \"-\"??_-;_-@_-"),
    ("₽ Russian", "_-[$₽-419]* #,##0.00_-;-[$₽-419]* #,##0.00_-;_-[$₽-419]* \"-\"??_-;_-@_-"),
];

/// Draws the Home tab: clipboard/paste menu, font, alignment, number, style, cell and editing commands with keytips.
pub(super) fn home(app: &mut SheetApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let st = font_style(app);
    // Clipboard
    // A split button, as in the other KrubOffice apps: the icon pastes, the label row opens the
    // Paste menu. A right-click on either half and the H, V keytips open the same menu.
    let (paste, paste_arrow) = big_split_button(ui, Icon::Paste, "Paste", "Paste");
    let paste_rect = paste.rect.union(paste_arrow.rect);
    for sequence in
        keytip_table::group_extension(app.keytips.prefix().unwrap_or_default(), &["edit.paste", "edit.pasteSpecial", "dialog:pasteSpecial"])
    {
        keytip(app, ui, sequence, paste_rect.center_bottom());
    }
    if paste.clicked() {
        app.paste_from_clipboard();
    }
    let paste_keys = matches!(app.keytips.prefix(), Some("HV" | "E"));
    let open = paste_keys || paste.secondary_clicked() || paste_arrow.secondary_clicked();
    let paste_popup = egui::Popup::menu(&paste_arrow).open_memory(popup_command(open, paste_arrow.clicked()));
    paste_popup.show(|ui| {
        icon_menu_items(
            app,
            ui,
            &[
                (Icon::Paste, "Paste", "edit.paste", json!({})),
                (Icon::Table, "Paste Values", "edit.pasteSpecial", json!({"what": "values"})),
                (Icon::Fx, "Paste Formulas", "edit.pasteSpecial", json!({"what": "formulas"})),
                (Icon::Brush, "Paste Formatting", "edit.pasteSpecial", json!({"what": "formats"})),
                (Icon::Orientation, "Transpose", "edit.pasteSpecial", json!({"what": "all", "transpose": true})),
                (Icon::Link, "Paste Link", "edit.pasteSpecial", json!({"what": "all", "link": true})),
                (Icon::Paste, "-", "", json!(null)),
                (Icon::Paste, "Paste Special…", "dialog:pasteSpecial", json!({})),
            ],
        );
    });
    crate::ribbon_layout::column(ui, |ui| {
        ui.horizontal(|ui| {
            let __k = ribbon_icon_button(ui, Icon::Cut, t.text, "Cut");
            control_keytip(app, ui, &__k, "edit.cut");
            if __k.clicked() {
                app.copy_to_clipboard(ui.ctx(), "edit.cut");
            }
            let __k = ribbon_icon_button(ui, Icon::Copy, t.text, "Copy");
            control_keytip(app, ui, &__k, "edit.copy");
            if __k.clicked() {
                app.copy_to_clipboard(ui.ctx(), "edit.copy");
            }
        });
        ui.add_space((crate::ribbon_layout::ROW_GAP - ui.spacing().item_spacing.y).max(0.0));
        ui.horizontal(|ui| {
            let fp_on = app.session.format_painter.is_some();
            let fp = toggle_button(ui, Icon::Brush, fp_on, "Format Painter (double-click to keep it on)");
            fp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), fp_on, "Format Painter"));
            control_keytip(app, ui, &fp, "edit.formatPainter");
            if fp.double_clicked() {
                act(app, "edit.formatPainter", json!({"sticky": true}));
            } else if fp.clicked() {
                if fp_on {
                    app.session.format_painter = None;
                } else {
                    act(app, "edit.formatPainter", json!({}));
                }
            }
        });
    });
    sep(ui);
    // Font
    crate::ribbon_layout::column(ui, |ui| {
        ui.horizontal(|ui| {
            font_combo(app, ui, &st);
            size_combo(app, ui, &st);
            let __k = ribbon_icon_button(ui, Icon::Plus, t.text, "Increase Font Size");
            control_keytip(app, ui, &__k, "home.increaseFontSize");
            if __k.clicked() {
                act(app, "home.increaseFontSize", json!({}));
            }
            let __k = ribbon_icon_button(ui, Icon::Minus, t.text, "Decrease Font Size");
            control_keytip(app, ui, &__k, "home.decreaseFontSize");
            if __k.clicked() {
                act(app, "home.decreaseFontSize", json!({}));
            }
        });
        ui.add_space(ROW_GAP);
        ui.horizontal(|ui| {
            let __k = toggle_button(ui, Icon::Bold, st.font.bold, "Bold");
            control_keytip(app, ui, &__k, "home.bold");
            if __k.clicked() {
                act(app, "home.bold", json!({}));
            }
            let __k = toggle_button(ui, Icon::Italic, st.font.italic, "Italic");
            control_keytip(app, ui, &__k, "home.italic");
            if __k.clicked() {
                act(app, "home.italic", json!({}));
            }
            let (u, ua) = split_button(ui, Icon::Underline, None, "Underline");
            control_keytip(app, ui, &ua, "home.underline");
            if u {
                act(app, "home.underline", json!({}));
            }
            egui::Popup::menu(&ua).show(|ui| {
                menu_items(
                    app,
                    ui,
                    &[
                        ("Underline", "home.underline", json!({"style": "single"})),
                        ("Double Underline", "home.underline", json!({"style": "double"})),
                    ],
                );
            });
            let __k = toggle_button(ui, Icon::Strike, st.font.strike, "Strikethrough");
            control_keytip(app, ui, &__k, "home.strikethrough");
            if __k.clicked() {
                act(app, "home.strikethrough", json!({}));
            }
            let (b, ba) = crate::widgets::split_painted(ui, "Borders", |ui, main, ink| {
                // The border it applies: the last one picked.
                let r = Rect::from_center_size(main.center(), vec2(15.0, 15.0));
                crate::border_preview::paint_button(ui.painter(), r, &app.grid.last_border, ink);
            });
            control_keytip(app, ui, &ba, "home.borders");
            if b {
                act(app, "home.borders", json!({"preset": app.grid.last_border.clone()}));
            }
            ba.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), "Border presets"));
            // Alt, H, B opens the menu with each item's letter, as Excel's does (#2964); a letter
            // or Esc changes the prefix, which closes it again (`ribbon_keys`).
            let prefix = app.keytips.prefix().unwrap_or_default().to_owned();
            let keyed = keytip_table::opens_menu(&prefix, "home.borders");
            egui::Popup::menu(&ba).open_memory(popup_command(keyed, ba.clicked())).show(|ui| {
                for (label, preset) in [
                    ("Bottom Border", "bottom"),
                    ("Top Border", "top"),
                    ("Left Border", "left"),
                    ("Right Border", "right"),
                    ("No Border", "none"),
                    ("All Borders", "all"),
                    ("Outside Borders", "outside"),
                    ("Thick Outside Borders", "thickOutside"),
                    ("Bottom Double Border", "doubleBottom"),
                    ("Thick Bottom Border", "thickBottom"),
                    ("Top and Bottom Border", "topBottom"),
                    ("Top and Thick Bottom Border", "topThickBottom"),
                    ("Top and Double Bottom Border", "topDoubleBottom"),
                    ("Inside Borders", "inside"),
                ] {
                    let item = crate::border_preview::preset_button(ui, label, preset);
                    if let Some(sequence) = keytip_table::item_letter_with(&prefix, "home.borders", &json!({"preset": preset})) {
                        keytip(app, ui, sequence, egui::pos2(item.rect.right() - 10.0, item.rect.center().y));
                    }
                    if item.clicked() {
                        app.grid.last_border = preset.to_string();
                        act(app, "home.borders", json!({"preset": preset}));
                    }
                }
                ui.separator();
                let more = ui.button("More Borders…");
                if let Some(sequence) = keytip_table::item_letter(&prefix, "dialog:formatCells") {
                    keytip(app, ui, sequence, egui::pos2(more.rect.right() - 10.0, more.rect.center().y));
                }
                if more.clicked() {
                    app.open_dialog("formatCells", json!({"tab": "Border"}));
                }
            });
            let fill = app.grid.last_fill.clone();
            let fill_c = gridcraft_engine::model::Color::from_hex(&fill).and_then(|c| c.resolve(&Default::default())).map(theme::color32);
            let (f, fa) = split_button(ui, Icon::Fill, fill_c, "Fill Color");
            control_keytip(app, ui, &fa, "home.fillColor");
            if f {
                act(app, "home.fillColor", json!({"color": fill}));
            }
            let forced = invoke(app, "home.fillColor");
            egui::Popup::menu(&fa)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .open_memory(popup_command(forced, fa.clicked()))
                .show(|ui| {
                    if let Some(c) = color_palette(ui, &theme_colors(app), "No Fill", super::fill_now(app)) {
                        if c != "none" {
                            app.grid.last_fill = c.clone();
                        }
                        act(app, "home.fillColor", json!({"color": c}));
                        ui.close();
                    }
                });
            let fc = app.grid.last_font_color.clone();
            let fc_c = gridcraft_engine::model::Color::from_hex(&fc).and_then(|c| c.resolve(&Default::default())).map(theme::color32);
            let (c, ca) = split_button(ui, Icon::FontColor, fc_c, "Font Color");
            control_keytip(app, ui, &ca, "home.fontColor");
            if c {
                act(app, "home.fontColor", json!({"color": fc}));
            }
            let forced = invoke(app, "home.fontColor");
            egui::Popup::menu(&ca)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .open_memory(popup_command(forced, ca.clicked()))
                .show(|ui| {
                    if let Some(c) = color_palette(ui, &theme_colors(app), "Automatic", super::font_color_now(app)) {
                        if c != "none" {
                            app.grid.last_font_color = c.clone();
                        }
                        act(app, "home.fontColor", json!({"color": if c == "none" { "auto".to_string() } else { c }}));
                        ui.close();
                    }
                });
        });
    });
    sep(ui);
    // Alignment (vertical alignment, orientation and indent: Format Cells pane)
    crate::ribbon_layout::column(ui, |ui| {
        ui.horizontal(|ui| {
            for (icon, h, id, tip) in [
                (Icon::AlignLeft, HAlign::Left, "home.alignLeft", "Align Left"),
                (Icon::AlignCenter, HAlign::Center, "home.alignCenter", "Center"),
                (Icon::AlignRight, HAlign::Right, "home.alignRight", "Align Right"),
            ] {
                let response = toggle_button(ui, icon, st.align.h == h, tip);
                for sequence in keytip_table::control_badges(app.keytips.prefix().unwrap_or_default(), id) {
                    keytip(app, ui, sequence, response.rect.center_bottom());
                }
                if response.clicked() {
                    act(app, id, json!({}));
                }
            }
            let wrap = toggle_button(ui, Icon::Wrap, st.align.wrap, "Wrap Text");
            control_keytip(app, ui, &wrap, "home.wrapText");
            if wrap.clicked() {
                act(app, "home.wrapText", json!({}));
            }
            let (m, ma) = small_split_button(ui, Icon::Merge, "Merge & Center", "Merge & Center");
            control_keytip(app, ui, &ma, "home.mergeCenter");
            if m.clicked() {
                act(app, "home.mergeCenter", json!({}));
            }
            egui::Popup::menu(&ma).show(|ui| {
                icon_menu_items(
                    app,
                    ui,
                    &[
                        (Icon::Merge, "Merge & Center", "home.mergeCenter", json!({})),
                        (Icon::Merge, "Merge Across", "home.mergeAcross", json!({})),
                        (Icon::Merge, "Merge Cells", "home.mergeCells", json!({})),
                        (Icon::Merge, "Unmerge Cells", "home.unmergeCells", json!({})),
                    ],
                );
            });
        });
    });
    sep(ui);
    // Number
    crate::ribbon_layout::column(ui, |ui| {
        number_combo(app, ui, &st);
        ui.add_space(ROW_GAP);
        ui.horizontal(|ui| {
            let (c, ca) = split_button(ui, Icon::Currency, None, "Accounting Number Format");
            control_keytip(app, ui, &ca, "home.accounting");
            if c {
                act(app, "home.accounting", json!({}));
            }
            egui::Popup::menu(&ca).show(|ui| {
                let mut items: Vec<_> = ACCOUNTING_SYMBOLS.iter().map(|(label, code)| (*label, "home.numberFormat", json!({"code": code}))).collect();
                items.push(("-", "", json!(null)));
                items.push(("More Accounting Formats…", "dialog:formatCells", json!({"tab": "Number"})));
                menu_items(app, ui, &items);
            });
            let __k = ribbon_icon_button(ui, Icon::Percent, t.text, "Percent Style");
            control_keytip(app, ui, &__k, "home.percent");
            if __k.clicked() {
                act(app, "home.percent", json!({}));
            }
            let __k = ribbon_icon_button(ui, Icon::Comma, t.text, "Comma Style");
            control_keytip(app, ui, &__k, "home.comma");
            if __k.clicked() {
                act(app, "home.comma", json!({}));
            }
            let __k = ribbon_icon_button(ui, Icon::DecInc, t.text, "Increase Decimal");
            control_keytip(app, ui, &__k, "home.increaseDecimal");
            if __k.clicked() {
                act(app, "home.increaseDecimal", json!({}));
            }
            let __k = ribbon_icon_button(ui, Icon::DecDec, t.text, "Decrease Decimal");
            control_keytip(app, ui, &__k, "home.decreaseDecimal");
            if __k.clicked() {
                act(app, "home.decreaseDecimal", json!({}));
            }
        });
    });
    sep(ui);
    // Editing
    crate::ribbon_layout::column(ui, |ui| {
        ui.horizontal(|ui| {
            ui.horizontal(|ui| {
                let (s, sa) = split_button(ui, Icon::Sum, None, "AutoSum");
                control_keytip(app, ui, &sa, "formulas.autoSum");
                if s {
                    act(app, "formulas.autoSum", json!({}));
                }
                egui::Popup::menu(&sa).show(|ui| crate::function_library::auto_sum_menu(app, ui));
            });
            let fill = small_button(ui, Icon::FillDown, "", "Fill", true);
            for sequence in keytip_table::group_extension(
                app.keytips.prefix().unwrap_or_default(),
                &["edit.fillDown", "edit.fillRight", "edit.fillUp", "edit.fillLeft", "dialog:series", "edit.flashFill"],
            ) {
                keytip(app, ui, sequence, fill.rect.center_bottom());
            }
            egui::Popup::menu(&fill).show(|ui| {
                menu_items(
                    app,
                    ui,
                    &[
                        ("Down", "edit.fillDown", json!({})),
                        ("Right", "edit.fillRight", json!({})),
                        ("Up", "edit.fillUp", json!({})),
                        ("Left", "edit.fillLeft", json!({})),
                        ("Series…", "dialog:series", json!({})),
                        ("Flash Fill", "edit.flashFill", json!({})),
                    ],
                );
            });
        });
        ui.add_space((crate::ribbon_layout::ROW_GAP - ui.spacing().item_spacing.y).max(0.0));
        ui.horizontal(|ui| {
            let clear = small_button(ui, Icon::Eraser, "", "Clear", true);
            for sequence in keytip_table::group_extension(
                app.keytips.prefix().unwrap_or_default(),
                &["edit.clearAll", "edit.clearFormats", "edit.clearContents", "edit.clearComments", "edit.clearHyperlinks"],
            ) {
                keytip(app, ui, sequence, clear.rect.center_bottom());
            }
            egui::Popup::menu(&clear).show(|ui| {
                menu_items(
                    app,
                    ui,
                    &[
                        ("Clear All", "edit.clearAll", json!({})),
                        ("Clear Formats", "edit.clearFormats", json!({})),
                        ("Clear Contents", "edit.clearContents", json!({})),
                        ("Clear Comments and Notes", "edit.clearComments", json!({})),
                        ("Clear Hyperlinks", "edit.clearHyperlinks", json!({})),
                    ],
                );
            });
        });
    });
    let sf = big_button(ui, Icon::SortFilter, "Sort &\nFilter", "Sort & Filter", true);
    for sequence in keytip_table::group_extension(
        app.keytips.prefix().unwrap_or_default(),
        &["data.sortAscending", "data.sortDescending", "dialog:sort", "data.filter", "data.clearFilter", "data.reapply"],
    ) {
        keytip(app, ui, sequence, sf.rect.center_bottom());
    }
    egui::Popup::menu(&sf).show(|ui| {
        menu_items(
            app,
            ui,
            &[
                ("Sort A to Z", "data.sortAscending", json!({})),
                ("Sort Z to A", "data.sortDescending", json!({})),
                ("Custom Sort…", "dialog:sort", json!({})),
                ("-", "", json!(null)),
                ("Filter", "data.filter", json!({})),
                ("Clear", "data.clearFilter", json!({})),
                ("Reapply", "data.reapply", json!({})),
            ],
        );
    });
    let fs = big_button(ui, Icon::Find, "Find &\nSelect", "Find & Select", true);
    for sequence in keytip_table::group_extension(
        app.keytips.prefix().unwrap_or_default(),
        &["dialog:find", "dialog:goTo", "dialog:goToSpecial", "edit.goToSpecial"],
    ) {
        keytip(app, ui, sequence, fs.rect.center_bottom());
    }
    egui::Popup::menu(&fs).show(|ui| {
        menu_items(
            app,
            ui,
            &[
                ("Find…", "dialog:find", json!({})),
                ("Replace…", "dialog:find", json!({"replace": true})),
                ("Go To…", "dialog:goTo", json!({})),
                ("Go To Special…", "dialog:goToSpecial", json!({})),
                ("-", "", json!(null)),
                ("Formulas", "edit.goToSpecial", json!({"kind": "formulas"})),
                ("Notes", "edit.goToSpecial", json!({"kind": "notes"})),
                ("Conditional Formatting", "edit.goToSpecial", json!({"kind": "conditionalFormats"})),
                ("Constants", "edit.goToSpecial", json!({"kind": "constants"})),
                ("Data Validation", "edit.goToSpecial", json!({"kind": "dataValidation"})),
            ],
        );
    });
}

/// The active cell's style, or, with a text box or shape selected, that style with the font of
/// the object's text (what the Font group then changes).
pub(crate) fn font_style(app: &SheetApp) -> Style {
    let mut st = active_style(app);
    if let Some(sp) = app.selected_text_shape() {
        let f = &sp.format;
        st.font.name = f.font.clone().unwrap_or_else(|| app.session.active().map(|d| d.wb.theme.minor_font.clone()).unwrap_or_default());
        st.font.size = f.font_size.unwrap_or(gridcraft_engine::model::ShapeKind::DEFAULT_TEXT_SIZE);
        st.font.bold = f.bold;
        st.font.italic = f.italic;
        st.font.underline = gridcraft_engine::model::Underline::None;
        st.font.strike = false;
        // The alignment buttons show the text's place in the box.
        use gridcraft_engine::model::{ShapeKind, ShapeTextAlign, ShapeTextAnchor};
        let text_box = sp.kind == ShapeKind::TextBox;
        st.align.h = match f.align.unwrap_or(if text_box { ShapeTextAlign::Left } else { ShapeTextAlign::Center }) {
            ShapeTextAlign::Left => HAlign::Left,
            ShapeTextAlign::Center => HAlign::Center,
            ShapeTextAlign::Right => HAlign::Right,
        };
        st.align.v = match f.anchor.unwrap_or(if text_box { ShapeTextAnchor::Top } else { ShapeTextAnchor::Middle }) {
            ShapeTextAnchor::Top => VAlign::Top,
            ShapeTextAnchor::Middle => VAlign::Center,
            ShapeTextAnchor::Bottom => VAlign::Bottom,
        };
    }
    st
}

pub(super) fn font_combo(app: &mut SheetApp, ui: &mut Ui, st: &Style) {
    let t = Tokens::get(ui.ctx());
    let name = st.font.name.clone();
    let (rect, resp) = ui.allocate_exact_size(vec2(126.0, crate::widgets::SMALL_H), egui::Sense::click());
    let in_ribbon = crate::ribbon_layout::in_ribbon(ui);
    let fill = if in_ribbon && resp.hovered() {
        t.selected
    } else if in_ribbon {
        if t.dark { egui::Color32::from_rgba_unmultiplied(255, 255, 255, 16) } else { egui::Color32::from_rgba_unmultiplied(15, 23, 42, 12) }
    } else if resp.hovered() {
        t.hover
    } else {
        t.ribbon
    };
    let stroke = if in_ribbon && resp.hovered() {
        egui::Stroke::new(1.0, t.selected_border)
    } else if in_ribbon {
        egui::Stroke::NONE
    } else {
        egui::Stroke::new(1.0, if resp.hovered() { t.separator } else { t.ribbon_border })
    };
    let cr = if in_ribbon { egui::CornerRadius::same(12) } else { egui::CornerRadius::same(6) };
    ui.painter().rect(rect, cr, fill, stroke, egui::StrokeKind::Inside);
    let clip = Rect::from_min_max(egui::pos2(rect.left() + 8.0, rect.top()), egui::pos2(rect.right() - 22.0, rect.bottom()));
    ui.painter_at(clip).text(egui::pos2(clip.left(), rect.center().y), egui::Align2::LEFT_CENTER, &name, theme::ui_font(13.0), t.text);
    let arrow_r = Rect::from_center_size(egui::pos2(rect.right() - 11.0, rect.center().y), vec2(10.0, 10.0));
    crate::widgets::paint_icon(ui, arrow_r, Icon::Chevron, t.text_dim);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, ui.is_enabled(), &name));
    control_keytip(app, ui, &resp, "home.fontName");
    let forced = invoke(app, "home.fontName");
    // The standard names, then the fonts installed on this computer (the web has none to add).
    let families = crate::fonts::families();
    let items: Vec<(&str, String)> = families.iter().map(|f| (f.as_str(), f.clone())).collect();
    let pins = super::controls::FontPins::new(ui, app.ui.language);
    if let ComboResult::Picked(value) = super::controls::font_editable_combo(ui, &resp, "font", &name, &items, forced, pins) {
        act(app, "home.fontName", json!({"name": value}));
    }
}

pub const FONTS: &[&str] = &[
    "Aptos",
    "Aptos Narrow",
    "Arial",
    "Calibri",
    "Cambria",
    "Candara",
    "Consolas",
    "Courier New",
    "Garamond",
    "Georgia",
    "Helvetica",
    "Helvetica Neue",
    "Sarabun",
    "Segoe UI",
    "Tahoma",
    "TH Sarabun New",
    "Times New Roman",
    "Trebuchet MS",
    "Verdana",
];

/// Excel's size box: type a size and press Enter to apply exactly that number (the command refuses
/// sizes outside 1 to 409), Escape or clicking away reverts; the arrow opens the standard sizes.
pub(super) fn size_combo(app: &mut SheetApp, ui: &mut Ui, st: &Style) {
    let t = Tokens::get(ui.ctx());
    let size = st.font.size;
    let current = if size.fract() == 0.0 { format!("{}", size as i32) } else { format!("{size}") };
    let field = egui::Id::unique("gridcraft.font_size_box");
    let draft = field.with("draft");
    let mut text = ui.data_mut(|d| d.get_temp::<String>(draft)).unwrap_or_else(|| current.clone());
    // One frame like the Font name box beside it (same fill, border, height and corners, a button's height), with the
    // text field and the dropdown arrow inside it, as in Excel.
    let (frame, _) = ui.allocate_exact_size(vec2(58.0, crate::widgets::SMALL_H), egui::Sense::hover());
    // Painted once the field's focus and hover are known, but beneath the field and the arrow.
    let bg = ui.painter().add(egui::Shape::Noop);
    let text_rect = Rect::from_min_max(frame.min, egui::pos2(frame.right() - 20.0, frame.bottom()));
    let arrow_rect = Rect::from_min_max(egui::pos2(frame.right() - 20.0, frame.top()), frame.max);
    let mut field_ui =
        ui.new_child(egui::UiBuilder::new().max_rect(text_rect.shrink2(vec2(8.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    // The text edit is `interact_size.y` tall and puts its text at the top of that unless told
    // otherwise: center it, on the Font name's baseline (#3155).
    let out = egui::TextEdit::singleline(&mut text)
        .id(field)
        .font(theme::ui_font(13.0))
        .frame(egui::Frame::NONE)
        .align(egui::Align2::LEFT_CENTER)
        .desired_width((text_rect.width() - 12.0).max(12.0))
        .show(&mut field_ui);
    let resp = out.response;
    ui.ctx().accesskit_node_builder(resp.id, |node| node.set_label(app.ui.language.tr("Font Size")));
    control_keytip(app, ui, &resp, "home.fontSize");
    if invoke(app, "home.fontSize") {
        ui.memory_mut(|m| m.request_focus(field));
    }
    if resp.gained_focus() {
        // Typing replaces the size, as in Excel, whether the box was clicked or reached by keytip.
        let mut state = out.state;
        state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(text.chars().count()))));
        state.store(ui.ctx(), field);
    }
    if resp.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(draft));
        // Consume the Enter so the grid behind does not also move the active cell down.
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter))
            && let Some(v) = text.trim().parse::<f64>().ok().filter(|v| v.is_finite())
        {
            act(app, "home.fontSize", json!({"size": v}));
        }
    } else if resp.has_focus() {
        ui.data_mut(|d| d.insert_temp(draft, text));
    } else {
        ui.data_mut(|d| d.remove::<String>(draft));
    }
    let arrow = ui.interact(arrow_rect, field.with("arrow"), egui::Sense::click());
    let hovered = resp.hovered() || arrow.hovered() || ui.rect_contains_pointer(frame);
    let in_ribbon = crate::ribbon_layout::in_ribbon(ui);
    let fill = if !resp.has_focus() && hovered && in_ribbon {
        t.selected
    } else if !resp.has_focus() && arrow.hovered() {
        t.hover
    } else if in_ribbon && !resp.has_focus() {
        if t.dark { egui::Color32::from_rgba_unmultiplied(255, 255, 255, 16) } else { egui::Color32::from_rgba_unmultiplied(15, 23, 42, 12) }
    } else {
        t.ribbon
    };
    let stroke = if resp.has_focus() {
        egui::Stroke::new(1.5, t.accent)
    } else if in_ribbon && hovered {
        egui::Stroke::new(1.0, t.selected_border)
    } else if in_ribbon {
        egui::Stroke::NONE
    } else if hovered {
        egui::Stroke::new(1.0, t.separator)
    } else {
        egui::Stroke::new(1.0, t.ribbon_border)
    };
    let cr = if in_ribbon { egui::CornerRadius::same(12) } else { egui::CornerRadius::same(6) };
    ui.painter().set(bg, egui::epaint::RectShape::new(frame, cr, fill, stroke, egui::StrokeKind::Inside));
    crate::widgets::paint_icon(
        ui,
        Rect::from_center_size(arrow_rect.center(), vec2(10.0, 10.0)),
        Icon::Chevron,
        if resp.has_focus() { t.accent } else { t.text_dim },
    );
    arrow.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), "Font Size"));
    let sizes = [8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 22.0, 24.0, 26.0, 28.0, 36.0, 48.0, 72.0];
    let labels: Vec<String> = sizes.iter().map(|s| format!("{}", *s as i32)).collect();
    let items: Vec<(&str, String)> = labels.iter().map(|s| (s.as_str(), s.clone())).collect();
    if let ComboResult::Picked(value) = list_combo(ui, &arrow, frame, "size", &current, &items)
        && let Ok(v) = value.parse::<f32>()
    {
        act(app, "home.fontSize", json!({"size": v}));
    }
}

pub(super) fn number_combo(app: &mut SheetApp, ui: &mut Ui, st: &Style) {
    let t = Tokens::get(ui.ctx());
    let code = st.num_fmt.as_str().to_string();
    let kind = gridcraft_engine::display::number_format(&code).kind();
    let current = format!("{kind:?}");
    let lang = app.ui.language;
    let sample = app.session.active().and_then(|d| d.wb.active().map(|sh| sh.value(d.selection.active))).unwrap_or_default();
    let (rect, resp) = ui.allocate_exact_size(vec2(118.0, crate::widgets::SMALL_H), egui::Sense::click());
    let in_ribbon = crate::ribbon_layout::in_ribbon(ui);
    let fill = if in_ribbon && resp.hovered() {
        t.selected
    } else if in_ribbon {
        if t.dark { egui::Color32::from_rgba_unmultiplied(255, 255, 255, 16) } else { egui::Color32::from_rgba_unmultiplied(15, 23, 42, 12) }
    } else if resp.hovered() {
        t.hover
    } else {
        t.ribbon
    };
    let stroke = if in_ribbon && resp.hovered() {
        egui::Stroke::new(1.0, t.selected_border)
    } else if in_ribbon {
        egui::Stroke::NONE
    } else {
        egui::Stroke::new(1.0, if resp.hovered() { t.separator } else { t.ribbon_border })
    };
    let cr = if in_ribbon { egui::CornerRadius::same(12) } else { egui::CornerRadius::same(6) };
    ui.painter().rect(rect, cr, fill, stroke, egui::StrokeKind::Inside);
    let label = lang.tr(&current);
    let clip = Rect::from_min_max(egui::pos2(rect.left() + 8.0, rect.top()), egui::pos2(rect.right() - 22.0, rect.bottom()));
    ui.painter_at(clip).text(egui::pos2(clip.left(), rect.center().y), egui::Align2::LEFT_CENTER, label, theme::ui_font(12.5), t.text);
    let arrow_r = Rect::from_center_size(egui::pos2(rect.right() - 11.0, rect.center().y), vec2(10.0, 10.0));
    crate::widgets::paint_icon(ui, arrow_r, Icon::Chevron, t.text_dim);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, ui.is_enabled(), label));
    control_keytip(app, ui, &resp, "home.numberFormat");
    let forced = invoke(app, "home.numberFormat");
    let names = [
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
    ];
    let items: Vec<(&str, String)> = names
        .iter()
        .map(|n| {
            let code = gridcraft_engine::cmd::format::format_code_for(n);
            let preview = app.session.active().map(|d| gridcraft_engine::display::format(&sample, code, &d.wb).text).unwrap_or_default();
            (*n, format!("{:<12}   {preview}", lang.tr(n)))
        })
        .chain(std::iter::once(("__more", format!("{:>12}", lang.tr("More Number Formats…")))))
        .collect();
    if let ComboResult::Picked(value) = editable_combo(ui, &resp, "number", &current, &items, forced) {
        match value.as_str() {
            "__more" => app.open_dialog("formatCells", json!({"tab": "Number"})),
            n => act(app, "home.numberFormat", json!({"format": n})),
        }
    }
}

/// Conditional Formatting › New Rule….
pub(super) fn cf_new_rule(app: &mut SheetApp) {
    app.open_dialog("cfQuick", json!({"type": "expression", "title": "New Formatting Rule"}));
}

/// Conditional Formatting › Manage Rules….
pub(super) fn cf_manage(app: &mut SheetApp) {
    app.open_dialog("manageRules", json!({}));
}

/// The width of a Conditional Formatting menu.
const CF_MENU_W: f32 = 230.0;

/// Conditional Formatting › Highlight Cells Rules' items (the ribbon's menu and the Styles pane's).
pub(super) fn cf_highlight_items(app: &mut SheetApp, ui: &mut Ui) {
    let lang = app.ui.language;
    ui.set_width(CF_MENU_W);
    for (label, op) in [("Greater Than…", "greater"), ("Less Than…", "less"), ("Between…", "between"), ("Equal To…", "equal")] {
        if kit::list_row(ui, lang.tr(label), None, false).clicked() {
            app.open_dialog("cfQuick", json!({"type": "cellIs", "operator": op, "title": label}));
        }
    }
    if kit::list_row(ui, lang.tr("Text that Contains…"), None, false).clicked() {
        app.open_dialog("cfQuick", json!({"type": "containsText", "title": "Text that Contains"}));
    }
    if kit::list_row(ui, lang.tr("A Date Occurring…"), None, false).clicked() {
        app.open_dialog("cfQuick", json!({"type": "timePeriod", "title": "A Date Occurring"}));
    }
    if kit::list_row(ui, lang.tr("Duplicate Values…"), None, false).clicked() {
        act(app, "home.conditionalFormat", json!({"rule": {"type": "duplicate"}}));
    }
}

/// Commands as a Conditional Formatting menu's rows.
fn cf_rows(app: &mut SheetApp, ui: &mut Ui, items: &[(&str, &str, serde_json::Value)]) {
    ui.set_width(CF_MENU_W);
    for (label, id, p) in items {
        let r = kit::list_row(ui, app.ui.language.tr(label), None, false);
        super::controls::run_menu_item(app, ui, &r, id, p);
    }
}

/// A Conditional Formatting menu's row with how the rule looks, drawn at its right by `draw`;
/// whether it was clicked.
fn cf_look(ui: &mut Ui, name: &str, draw: impl FnOnce(&Ui, egui::Rect)) -> bool {
    ui.set_width(CF_MENU_W);
    let r = kit::list_row(ui, name, None, false);
    let at = egui::Rect::from_center_size(pos2(r.rect.right() - 10.0 - CF_LOOK.x / 2.0, r.rect.center().y), CF_LOOK);
    draw(ui, at);
    r.clicked()
}

/// The room for a rule's look.
const CF_LOOK: egui::Vec2 = vec2(74.0, 13.0);

/// A `#RRGGBB` of the menus as a colour to paint with.
fn cf_color(hex: &str) -> egui::Color32 {
    egui::Color32::from_hex(hex).unwrap_or(egui::Color32::TRANSPARENT)
}

/// Conditional Formatting › Top/Bottom Rules' items.
pub(super) fn cf_top_bottom_items(app: &mut SheetApp, ui: &mut Ui) {
    cf_rows(
        app,
        ui,
        &[
            ("Top 10 Items", "home.conditionalFormat", json!({"rule": {"type": "top10", "rank": 10}})),
            ("Top 10%", "home.conditionalFormat", json!({"rule": {"type": "top10", "rank": 10, "percent": true}})),
            ("Bottom 10 Items", "home.conditionalFormat", json!({"rule": {"type": "top10", "rank": 10, "bottom": true}})),
            ("Bottom 10%", "home.conditionalFormat", json!({"rule": {"type": "top10", "rank": 10, "bottom": true, "percent": true}})),
            ("Above Average", "home.conditionalFormat", json!({"rule": {"type": "aboveAverage"}})),
            ("Below Average", "home.conditionalFormat", json!({"rule": {"type": "aboveAverage", "below": true}})),
        ],
    );
}

/// Conditional Formatting › Data Bars' items, each with its bar.
pub(super) fn cf_data_bar_items(app: &mut SheetApp, ui: &mut Ui) {
    let lang = app.ui.language;
    for (label, c) in
        [("Blue", "#638EC6"), ("Green", "#63BE7B"), ("Red", "#F8696B"), ("Orange", "#FFB628"), ("Light Blue", "#008AEF"), ("Purple", "#D6007B")]
    {
        let bar = |ui: &Ui, r: egui::Rect| {
            ui.painter().rect_filled(r.with_max_x(r.left() + r.width() * 0.8), 2.0, cf_color(c));
        };
        if cf_look(ui, lang.tr(label), bar) {
            act(app, "home.conditionalFormat", json!({"rule": {"type": "dataBar", "color": c}}));
        }
    }
}

/// Conditional Formatting › Color Scales' items, each with its colours.
pub(super) fn cf_color_scale_items(app: &mut SheetApp, ui: &mut Ui) {
    let lang = app.ui.language;
    for (label, cols) in [
        ("Green - Yellow - Red", vec!["#63BE7B", "#FFEB84", "#F8696B"]),
        ("Red - Yellow - Green", vec!["#F8696B", "#FFEB84", "#63BE7B"]),
        ("Green - White - Red", vec!["#63BE7B", "#FCFCFF", "#F8696B"]),
        ("Blue - White - Red", vec!["#5A8AC6", "#FCFCFF", "#F8696B"]),
        ("White - Green", vec!["#FCFCFF", "#63BE7B"]),
        ("White - Red", vec!["#FCFCFF", "#F8696B"]),
    ] {
        let scale = |ui: &Ui, r: egui::Rect| {
            let mut mesh = egui::Mesh::default();
            let last = cols.len().saturating_sub(1).max(1) as f32;
            for (i, c) in cols.iter().enumerate() {
                let x = r.left() + r.width() * i as f32 / last;
                mesh.colored_vertex(pos2(x, r.top()), cf_color(c));
                mesh.colored_vertex(pos2(x, r.bottom()), cf_color(c));
                if i > 0 {
                    let k = i as u32 * 2;
                    mesh.add_triangle(k - 2, k - 1, k);
                    mesh.add_triangle(k - 1, k, k + 1);
                }
            }
            ui.painter().add(mesh);
            ui.painter().rect_stroke(r, 0.0, egui::Stroke::new(1.0, kit::Colors::of(ui).border), egui::StrokeKind::Outside);
        };
        if cf_look(ui, lang.tr(label), scale) {
            act(app, "home.conditionalFormat", json!({"rule": {"type": "colorScale", "colors": cols}}));
        }
    }
}

/// Conditional Formatting › Icon Sets' items, each with its icons as cells show them.
pub(super) fn cf_icon_set_items(app: &mut SheetApp, ui: &mut Ui) {
    let lang = app.ui.language;
    for (label, set) in [
        ("3 Arrows", "3Arrows"),
        ("3 Traffic Lights", "3TrafficLights1"),
        ("3 Symbols", "3Symbols"),
        ("4 Ratings", "4Rating"),
        ("5 Arrows", "5Arrows"),
        ("5 Quarters", "5Quarters"),
    ] {
        let icons = |ui: &Ui, r: egui::Rect| {
            let n = gridcraft_engine::cf::icon_count(set);
            for i in 0..n {
                let at = egui::Rect::from_center_size(pos2(r.right() - 6.0 - 15.0 * (n - 1 - i) as f32, r.center().y), vec2(12.0, 12.0));
                crate::grid::paint_cf_icon(ui.painter(), at, set, i);
            }
        };
        if cf_look(ui, lang.tr(label), icons) {
            act(app, "home.conditionalFormat", json!({"rule": {"type": "iconSet", "set": set}}));
        }
    }
}

/// Conditional Formatting › Clear Rules' items.
pub(super) fn cf_clear_items(app: &mut SheetApp, ui: &mut Ui) {
    cf_rows(
        app,
        ui,
        &[
            ("Clear Rules from Selected Cells", "home.clearRules", json!({})),
            ("Clear Rules from Entire Sheet", "home.clearRules", json!({"sheet": true})),
        ],
    );
}

#[cfg(test)]
mod accounting_symbol_tests {
    use super::*;
    use gridcraft_engine::core::{DateSystem, Value};
    use gridcraft_engine::numfmt::{NumberFormat, format_value};

    #[test]
    fn accounting_dropdown_offers_the_issue_currencies_with_excel_codes() {
        // #1063: label, Excel's [$symbol-LCID] tag, and 1234.5 as Excel shows it (fill and the
        // `_-` padding aside). The yen and won have no minor unit, so their codes show no decimals.
        for (label, tag, shown) in [
            ("Rp Indonesian", "[$Rp-421]", "Rp1,234.50"),
            ("₹ English (India)", "[$₹-4009]", "₹1,234.50"),
            ("₩ Korean", "[$₩-412]", "₩1,235"),
            ("¥ Chinese (PRC)", "[$¥-804]", "¥1,234.50"),
            ("¥ Japanese", "[$¥-411]", "¥1,235"),
        ] {
            let code = ACCOUNTING_SYMBOLS.iter().find(|(l, _)| *l == label).map(|(_, c)| *c);
            let Some(code) = code else { panic!("{label} is not in the Accounting dropdown") };
            assert!(code.split(';').take(3).all(|section| section.contains(tag)), "{label}: {code}");
            let out = format_value(&Value::Number(1234.5), &NumberFormat::parse(code), DateSystem::D1900);
            assert_eq!(out.text.trim(), shown, "{label}");
            let symbol = tag.trim_start_matches("[$").split('-').next().unwrap_or_default();
            assert_eq!(out.fill.map(|(c, at)| (c, out.text[..at].trim_start())), Some((' ', symbol)), "{label}");
        }
    }
}
