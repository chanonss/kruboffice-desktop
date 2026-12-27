//! File › Settings…: a tile for each category, one category's settings as rows in cards
//! ([`crate::settings_rows`]), or what matches a search, in the floating panel the KrubOffice apps
//! share (`krub_icons::file_windows`). The rows are laid out as KhianKrub's (OPTS.1, owner
//! 2026-12-07): each setting one row, its name and a one-line description on the left and its
//! control on the right, under gold-barred group headings. Every change applies at once.
//!
//! Each category is one function below, so a new setting goes into its category's function.

use egui::{Color32, Painter, Rect, RichText, Ui};
use krub_icons::file_panel::{self as parts, Tile};
use krub_icons::file_windows::View;
use serde_json::json;

use super::{Dialog, SlideApp, theme};
use crate::settings_rows as rows;

/// The categories PhutKrub has settings for.
pub(crate) const PANES: [&str; 6] = ["general", "display", "proofing", "save", "language", "advanced"];

/// Draws an icon of the panel by its name.
type Paint = dyn Fn(&Painter, Rect, &str, Color32);

fn run(app: &mut SlideApp, id: &str, p: serde_json::Value) {
    if let Err(e) = app.run(id, p) {
        app.set_status(e);
    }
}

/// The settings panel's content. Returns the category of a tile that was clicked.
pub(crate) fn view(app: &mut SlideApp, ui: &mut Ui, view: View, paint: &Paint) -> Option<String> {
    match view {
        View::All => tiles(ui, &categories(), paint),
        View::Category(id) => {
            pane_body(app, ui, id);
            None
        }
        View::Search(query) => results(app, ui, query, paint),
    }
}

/// The panel's title on the category `id`; empty: every category.
pub(crate) fn title(id: &str) -> &str {
    if id.is_empty() { tl!("Settings") } else { pane_label(krub_icons::options::name(id)) }
}

fn categories() -> Vec<Tile> {
    PANES
        .into_iter()
        .map(|id| Tile {
            id: id.into(),
            icon: parts::tile_icon(&format!("options/{id}")).unwrap_or("options").into(),
            label: title(id).into(),
            live: true,
        })
        .collect()
}

fn tiles(ui: &mut Ui, shown: &[Tile], paint: &Paint) -> Option<String> {
    parts::tiles(ui, shown, parts::COLUMNS, paint, &theme::font(13.0))
}

/// A category's name. Units sit with the language, as in KhianKrub, so that one reads "Language
/// and Region".
fn pane_label(english: &str) -> &str {
    match english {
        "Language" => tl!("Language and Region"),
        other => tl!(other),
    }
}

fn pane_body(app: &mut SlideApp, ui: &mut Ui, id: &str) {
    match id {
        "display" => display(app, ui),
        "proofing" => proofing(app, ui),
        "save" => save(app, ui),
        "language" => language(app, ui),
        "advanced" => advanced(app, ui),
        _ => general(app, ui),
    }
}

/// The categories whose names match `query`, and the settings that do, under "Category › Group"
/// headings. Returns the category of a tile that was clicked.
fn results(app: &mut SlideApp, ui: &mut Ui, query: &str, paint: &Paint) -> Option<String> {
    let q = query.trim().to_lowercase();
    let found: Vec<Tile> = categories().into_iter().filter(|t| t.label.to_lowercase().contains(&q)).collect();
    let picked = if found.is_empty() { None } else { tiles(ui, &found, paint) };
    rows::reset_search();
    for id in PANES {
        rows::set_search(Some((query, title(id))));
        pane_body(app, ui, id);
    }
    let hits = rows::search_hits();
    rows::reset_search();
    if hits == 0 && found.is_empty() {
        let t = theme::Tokens::get(ui.ctx());
        ui.add_space(4.0);
        ui.label(RichText::new(tl!("No settings match. Try another word.")).color(t.text));
    }
    picked
}

/// General: your name, and the font new presentations start in.
fn general(app: &mut SlideApp, ui: &mut Ui) {
    rows::group(ui, app, tl!("User"), None, |r, app| {
        r.row(app, tl!("User name"), tl!("New comments are recorded under this name."), |ui, app| {
            ui.add(egui::TextEdit::singleline(&mut app.session.prefs.author).desired_width(240.0)).labelled_by(rows::row_name());
        });
    });
    rows::group(ui, app, tl!("New presentations"), None, |r, app| {
        r.row(
            app,
            tl!("Default font"),
            tl!("Applies to new blank presentations. Open presentations and templates keep their own fonts. A computer without this font shows a similar one."),
            |ui, app| default_font_combo(app, ui),
        );
    });
}

/// The menu sizes offered, in percent of the system's size.
const INTERFACE_SIZES: [u16; 9] = [75, 80, 85, 90, 95, 100, 125, 150, 175];

/// Display: how PhutKrub looks, and its ribbon.
fn display(app: &mut SlideApp, ui: &mut Ui) {
    rows::group(ui, app, tl!("Appearance"), None, |r, app| {
        r.row(app, tl!("Interface theme"), "", |ui, app| {
            let dark = app.ui.brightness == theme::Brightness::Dark;
            craft_ui::ComboBox::from_id_salt("interface_theme")
                .width(220.0)
                .selected_text(tl!(if dark { "Dark" } else { "Light" }))
                .show_ui(ui, |ui| {
                    for (on, name) in [(false, "Light"), (true, "Dark")] {
                        if ui.selectable_label(dark == on, tl!(name)).clicked() && dark != on {
                            let _ = app.run("view.dark", json!({"on": on}));
                        }
                    }
                })
                .response
                .labelled_by(rows::row_name());
        });
        r.row(
            app,
            tl!("Interface size"),
            tl!("Makes the ribbon, menus and dialogs larger or smaller. 100% follows your system's display scaling. Slide zoom is separate."),
            |ui, app| {
                let current = (app.ui.ui_scale * 100.0).round() as u16;
                // SIZEGUARD.1: a size too large for this screen is greyed out, and a new size is
                // on trial until the user keeps it (`SlideApp::size_trial_box`).
                let native = ui.ctx().native_pixels_per_point().unwrap_or(1.0);
                let monitor = app.screen.pixels();
                let now = ui.input(|i| i.time);
                craft_ui::ComboBox::from_id_salt("interface_size")
                    .width(220.0)
                    .selected_text(format!("{current}%"))
                    .show_ui(ui, |ui| {
                        for pct in INTERFACE_SIZES {
                            let scale = f32::from(pct) / 100.0;
                            let fits = krub_icons::ui_size::fits(scale, native, monitor);
                            let item = ui.add_enabled_ui(fits, |ui| ui.selectable_label(current == pct, format!("{pct}%"))).inner;
                            let item = item.on_disabled_hover_text(tl!("Too large for this screen"));
                            if item.clicked() && current != pct {
                                app.size_trial = Some(krub_icons::ui_size::Pending::start(app.size_trial, app.ui.ui_scale, now));
                                app.ui.ui_scale = scale;
                            }
                        }
                    })
                    .response
                    .labelled_by(rows::row_name());
            },
        );
        r.row(
            app,
            tl!("Mouse pointer"),
            tl!("Changes only the arrow. The pointers for typing text, links and resizing stay the system's."),
            |ui, app| pointer_combo(app, ui),
        );
        animations_row(r, app);
        if app.services.load_system_ui_fonts.is_some() {
            r.row(
                app,
                tl!("Use system interface fonts"),
                tl!("Your browser may ask for access to local fonts. Font files stay on this computer."),
                |ui, app| {
                    if ui.button(tl!("Load fonts")).clicked()
                        && let Some(load) = &app.services.load_system_ui_fonts
                    {
                        load();
                    }
                },
            );
        } else if cfg!(target_arch = "wasm32") {
            r.info(app, tl!("Interface fonts"), tl!("This browser cannot load system interface fonts. Bundled interface fonts are used."));
        }
    });
    rows::group(ui, app, tl!("Ribbon"), None, |r, app| {
        r.tall_row(app, tl!("Ribbon style"), tl!("Choose how the top ribbon bar is arranged."), |ui, app| {
            ribbon_style_thumbnails(app, ui);
        });
        r.tall_row(
            app,
            tl!("Toolbar and side panel transparency"),
            tl!("How much of the slide shows through the ribbon and the side panels."),
            |ui, app| {
                glass_translucency_control(app, ui);
            },
        );
        r.switch(app, tl!("Show numbers on ribbon tabs"), "", app.ui.show_ribbon_tab_numbers, |app, v| app.ui.show_ribbon_tab_numbers = v);
        r.switch(app, tl!("Center the ribbon tabs"), tl!("Off: they start at the left, as in PowerPoint."), app.ui.ribbon_tabs_centered, |app, v| {
            app.ui.ribbon_tabs_centered = v
        });
        r.switch(app, tl!("Show the Draw tab"), "", app.ui.show_draw_tab, |app, v| app.ui.show_draw_tab = v);
    });
}

/// Animation effects: on, off, or follow the system's setting (the default). Under "Use system
/// setting" the row says what the system reports, so it is plain what the choice comes to here.
fn animations_row(r: &mut rows::Rows, app: &mut SlideApp) {
    use krub_glass::Animations;
    let mut desc = tl!("Side panels that slide in and out, and menus and buttons that fade in. Off shows every change at once.").to_string();
    if app.ui.animations == Animations::System {
        let reported = match app.system_animations {
            Some(true) => tl!("Your system has animation effects turned on."),
            Some(false) => tl!("Your system has animation effects turned off."),
            None => tl!("Your system doesn't report an animation setting, so animation effects stay on."),
        };
        desc = format!("{desc} {reported}");
    }
    r.row(app, tl!("Animation effects"), &desc, |ui, app| {
        craft_ui::ComboBox::from_id_salt("animation_effects")
            .width(220.0)
            .selected_text(tl!(app.ui.animations.label()))
            .show_ui(ui, |ui| {
                for a in Animations::ALL {
                    if ui.selectable_label(app.ui.animations == a, tl!(a.label())).clicked() {
                        let _ = app.run("ui.animations", json!({"value": a.code()}));
                    }
                }
            })
            .response
            .labelled_by(rows::row_name());
    });
}

fn glass_translucency_control(app: &mut SlideApp, ui: &mut Ui) {
    use egui::{Color32, CornerRadius, Rect, Sense, Stroke, pos2, vec2};
    let t = theme::Tokens::get(ui.ctx());
    let opacity = app.ui.glass_opacity.clamp(0.0, 1.0);

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 8.0;

        let card_size = vec2(260.0, 96.0);
        let (card_rect, _) = ui.allocate_exact_size(card_size, Sense::hover());
        let p = ui.painter_at(card_rect);
        let radius = CornerRadius::same(10);

        p.rect_filled(card_rect, radius, if t.dark { Color32::from_rgb(36, 40, 50) } else { Color32::from_rgb(232, 236, 241) });
        let slide = Rect::from_min_max(pos2(card_rect.min.x + 18.0, card_rect.min.y + 10.0), pos2(card_rect.max.x - 18.0, card_rect.max.y - 6.0));
        p.rect_filled(slide, CornerRadius::same(3), Color32::WHITE);
        p.rect_filled(
            Rect::from_min_size(pos2(slide.min.x + 14.0, slide.min.y + 14.0), vec2(slide.width() * 0.55, 7.0)),
            CornerRadius::same(2),
            Color32::from_rgb(194, 65, 12),
        );
        p.rect_filled(
            Rect::from_min_size(pos2(slide.min.x + 14.0, slide.min.y + 28.0), vec2(slide.width() * 0.72, 4.0)),
            CornerRadius::same(2),
            Color32::from_rgb(100, 116, 139),
        );
        p.rect_filled(
            Rect::from_min_size(pos2(slide.min.x + 14.0, slide.min.y + 38.0), vec2(slide.width() * 0.42, 26.0)),
            CornerRadius::same(4),
            Color32::from_rgb(254, 215, 170),
        );

        let bar_rect = Rect::from_min_max(card_rect.min, pos2(card_rect.max.x, card_rect.min.y + 46.0));
        let bar_alpha = ((0.44 + opacity * 0.54) * 255.0).round().clamp(0.0, 255.0) as u8;
        let bar_fill =
            if t.dark { Color32::from_rgba_unmultiplied(34, 38, 48, bar_alpha) } else { Color32::from_rgba_unmultiplied(255, 255, 255, bar_alpha) };
        p.rect_filled(bar_rect, CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 }, bar_fill);
        p.line_segment([bar_rect.left_bottom(), bar_rect.right_bottom()], Stroke::new(1.0, Color32::from_rgba_unmultiplied(15, 23, 42, 24)));

        let tab_y = bar_rect.min.y + 7.0;
        p.rect_filled(Rect::from_min_size(pos2(bar_rect.min.x + 12.0, tab_y), vec2(38.0, 11.0)), CornerRadius::same(6), t.accent);
        for i in 0..3 {
            p.rect_filled(
                Rect::from_min_size(pos2(bar_rect.min.x + 56.0 + i as f32 * 30.0, tab_y + 3.0), vec2(22.0, 5.0)),
                CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(100, 116, 139, 140),
            );
        }

        let cap_y = bar_rect.min.y + 23.0;
        let cap_alpha = ((0.70 + opacity * 0.30) * 255.0).round().clamp(0.0, 255.0) as u8;
        let cap_fill =
            if t.dark { Color32::from_rgba_unmultiplied(48, 54, 68, cap_alpha) } else { Color32::from_rgba_unmultiplied(255, 255, 255, cap_alpha) };
        let cap_stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(148, 163, 184, 90));
        for &(cx, cw) in &[(12.0, 74.0), (92.0, 62.0), (160.0, 86.0)] {
            let cr = Rect::from_min_size(pos2(bar_rect.min.x + cx, cap_y), vec2(cw, 16.0));
            p.rect_filled(cr, CornerRadius::same(8), cap_fill);
            p.rect_stroke(cr, CornerRadius::same(8), cap_stroke, egui::StrokeKind::Inside);
        }
        p.rect_stroke(card_rect, radius, Stroke::new(1.0, t.card_border), egui::StrokeKind::Inside);

        let setting = krub_glass::Setting {
            name: tl!("Toolbar and side panel transparency"),
            clear: tl!("Clear (see-through)"),
            solid: tl!("Solid (not see-through)"),
            dim: t.text.gamma_multiply(0.65),
            accent: t.accent,
        };
        setting.show(ui, &mut app.ui.glass_opacity);
    });
}

/// Ribbon bar style picker (File › Settings › Display › Ribbon style): 3 visual UI thumbnails.
fn ribbon_style_thumbnails(app: &mut SlideApp, ui: &mut Ui) {
    use crate::theme::RibbonStyle;
    use egui::{Rect, Stroke, pos2, vec2};
    let t = theme::Tokens::get(ui.ctx());
    let current = app.ui.ribbon_style;
    let card_w = 112.0;
    let card_h = 74.0;
    let thumb_h = 48.0;

    // On to a second line in a narrow window: a wider row would push the rows below past the edge.
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
        for style in RibbonStyle::ALL {
            let selected = current == style;
            let (card, resp) = ui.allocate_exact_size(vec2(card_w, card_h), egui::Sense::click());
            let label = tl!(style.label());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, label));

            let p = ui.painter();
            let card_bg = if selected {
                t.selected.gamma_multiply(0.55)
            } else if resp.hovered() {
                t.selected.gamma_multiply(0.35)
            } else {
                t.card
            };
            let card_stroke = if selected {
                Stroke::new(1.5, t.selected_border)
            } else if resp.hovered() {
                Stroke::new(1.0, t.selected_border)
            } else {
                Stroke::new(1.0, t.border)
            };
            p.rect(card, egui::CornerRadius::same(8), card_bg, card_stroke, egui::StrokeKind::Inside);

            let preview = Rect::from_min_size(pos2(card.min.x + 5.0, card.min.y + 5.0), vec2(card_w - 10.0, thumb_h));
            paint_ribbon_style_preview(p, preview, style, &t);

            let text_y = preview.max.y + (card.max.y - preview.max.y) * 0.5;
            p.text(
                pos2(card.center().x, text_y),
                egui::Align2::CENTER_CENTER,
                label,
                if selected { theme::bold(11.0) } else { theme::font(11.0) },
                if selected { t.text } else { t.text_dim },
            );

            if resp.clicked() {
                run(app, "ui.ribbonStyle", json!({"value": style.code()}));
            }
        }
    });
}

fn paint_ribbon_style_preview(p: &egui::Painter, preview: egui::Rect, style: theme::RibbonStyle, t: &theme::Tokens) {
    use egui::{Color32, CornerRadius, Rect, Stroke, pos2, vec2};
    let canvas_bg = if t.dark { Color32::from_rgb(0x18, 0x1C, 0x26) } else { Color32::from_rgb(0xE5, 0xEA, 0xF2) };
    let slide_bg = if t.dark { Color32::from_rgb(0x23, 0x28, 0x36) } else { Color32::WHITE };
    let slide_line = if t.dark { Color32::from_rgb(0x3B, 0x42, 0x56) } else { Color32::from_rgb(0xCB, 0xD5, 0xE1) };
    p.rect(preview, CornerRadius::same(5), canvas_bg, Stroke::new(0.75, t.border), egui::StrokeKind::Inside);

    // Mini slide peeking under the bar.
    let slide = Rect::from_min_max(pos2(preview.min.x + 12.0, preview.min.y + 20.0), pos2(preview.max.x - 12.0, preview.max.y - 1.0));
    p.rect_filled(slide, CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 }, slide_bg);
    p.rect_filled(
        Rect::from_min_size(pos2(slide.min.x + 5.0, slide.min.y + 8.0), vec2(slide.width() * 0.55, 3.0)),
        1.5,
        t.accent.gamma_multiply(0.55),
    );
    p.rect_filled(Rect::from_min_size(pos2(slide.min.x + 5.0, slide.min.y + 14.0), vec2(slide.width() * 0.72, 2.0)), 1.0, slide_line);
    p.rect_filled(Rect::from_min_size(pos2(slide.min.x + 5.0, slide.min.y + 19.0), vec2(slide.width() * 0.48, 2.0)), 1.0, slide_line);

    // Mini Row 1: Coloured band vs translucent top bar.
    let top_bar = Rect::from_min_size(pos2(preview.min.x + 1.0, preview.min.y + 1.0), vec2(preview.width() - 2.0, 11.0));
    let top_bg = if style.full_glass() {
        if t.dark { Color32::from_rgba_unmultiplied(36, 42, 56, 224) } else { Color32::from_rgba_unmultiplied(245, 248, 254, 228) }
    } else {
        t.band
    };
    p.rect_filled(top_bar, CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 }, top_bg);
    for (idx, c) in [Color32::from_rgb(255, 95, 87), Color32::from_rgb(254, 188, 46), Color32::from_rgb(40, 200, 64)].into_iter().enumerate() {
        p.circle_filled(pos2(top_bar.min.x + 5.0 + idx as f32 * 4.2, top_bar.center().y), 1.4, c);
    }
    let active_tab =
        if style.full_glass() { if t.dark { Color32::from_rgba_unmultiplied(255, 255, 255, 64) } else { Color32::WHITE } } else { t.card };
    let idle_tab = if style.full_glass() {
        if t.dark { Color32::from_rgba_unmultiplied(255, 255, 255, 80) } else { Color32::from_rgba_unmultiplied(30, 41, 59, 80) }
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 115)
    };
    p.rect_filled(Rect::from_min_size(pos2(top_bar.min.x + 21.0, top_bar.min.y + 3.0), vec2(15.0, 5.0)), 2.5, active_tab);
    p.rect_filled(Rect::from_min_size(pos2(top_bar.min.x + 39.0, top_bar.min.y + 3.5), vec2(12.0, 4.0)), 2.0, idle_tab);
    p.rect_filled(Rect::from_min_size(pos2(top_bar.min.x + 54.0, top_bar.min.y + 3.5), vec2(12.0, 4.0)), 2.0, idle_tab);

    // Mini Row 2: Grouped capsules vs single translucent bar.
    let pill_bg = if t.dark { Color32::from_rgba_unmultiplied(44, 52, 70, 236) } else { Color32::from_rgba_unmultiplied(255, 255, 255, 236) };
    let pill_rim = if t.dark { Color32::from_rgba_unmultiplied(255, 255, 255, 42) } else { Color32::from_rgba_unmultiplied(15, 23, 42, 26) };
    let dot = if t.dark { Color32::from_rgb(203, 213, 225) } else { Color32::from_rgb(71, 85, 105) };
    if style.has_bubbles() {
        let y = top_bar.max.y + 3.5;
        for (dx, w) in [(6.0, 18.0), (27.0, 38.0), (68.0, 26.0)] {
            let pill = Rect::from_min_size(pos2(preview.min.x + dx, y), vec2(w, 10.0));
            p.rect(pill, CornerRadius::same(5), pill_bg, Stroke::new(0.6, pill_rim), egui::StrokeKind::Inside);
            p.circle_filled(pos2(pill.min.x + 5.0, pill.center().y), 1.6, t.accent);
            if w > 22.0 {
                p.rect_filled(
                    Rect::from_min_size(pos2(pill.min.x + 10.0, pill.center().y - 1.5), vec2(w - 18.0, 3.0)),
                    1.5,
                    dot.gamma_multiply(0.55),
                );
                p.circle_filled(pos2(pill.max.x - 4.5, pill.center().y), 1.6, Color32::from_rgb(245, 158, 11));
            } else {
                p.circle_filled(pos2(pill.max.x - 4.5, pill.center().y), 1.6, dot);
            }
        }
    } else {
        let strip = Rect::from_min_size(pos2(preview.min.x + 1.0, top_bar.max.y), vec2(preview.width() - 2.0, 12.0));
        p.rect_filled(strip, 0.0, pill_bg);
        p.line_segment([strip.left_bottom(), strip.right_bottom()], Stroke::new(0.6, pill_rim));
        let cy = strip.center().y;
        p.circle_filled(pos2(strip.min.x + 10.0, cy), 1.6, t.accent);
        p.circle_filled(pos2(strip.min.x + 17.0, cy), 1.6, dot);
        p.line_segment([pos2(strip.min.x + 23.0, strip.min.y + 2.5), pos2(strip.min.x + 23.0, strip.max.y - 2.5)], Stroke::new(0.6, pill_rim));
        p.rect_filled(Rect::from_min_size(pos2(strip.min.x + 28.0, cy - 1.5), vec2(22.0, 3.0)), 1.5, dot.gamma_multiply(0.55));
        p.circle_filled(pos2(strip.min.x + 56.0, cy), 1.6, Color32::from_rgb(245, 158, 11));
        p.line_segment([pos2(strip.min.x + 63.0, strip.min.y + 2.5), pos2(strip.min.x + 63.0, strip.max.y - 2.5)], Stroke::new(0.6, pill_rim));
        p.circle_filled(pos2(strip.min.x + 70.0, cy), 1.6, dot);
        p.circle_filled(pos2(strip.min.x + 77.0, cy), 1.6, dot);
    }
}

/// The mouse pointer's arrow, each choice shown beside its name. Right to left: the list, then
/// the chosen arrow.
fn pointer_combo(app: &mut SlideApp, ui: &mut Ui) {
    use crate::pointer::Pointer;
    let current = app.ui.pointer;
    let width = crate::pointer::picker_width(ui, 20.0, Pointer::ALL.map(|p| tl!(p.label())));
    craft_ui::ComboBox::from_id_salt("mouse_pointer")
        .width(width)
        .selected_text(tl!(current.label()))
        .show_ui(ui, |ui| {
            ui.set_min_width(ui.available_width());
            for p in Pointer::ALL {
                let row = ui.horizontal(|ui| {
                    p.preview(ui, 20.0);
                    ui.selectable_label(current == p, tl!(p.label()))
                });
                if row.inner.clicked() {
                    app.ui.pointer = p;
                }
            }
        })
        .response
        .labelled_by(rows::row_name());
    current.preview(ui, 20.0);
}

/// The font new blank presentations are written in (`options.defaultFont`): their theme's heading
/// and body fonts. The first entry keeps each theme's own (TH Sarabun New on the web).
fn default_font_combo(app: &mut SlideApp, ui: &mut Ui) {
    let auto = if cfg!(target_arch = "wasm32") { "TH Sarabun New" } else { tl!("The theme's fonts") };
    let chosen = app.session.prefs.default_font.clone();
    let families = crate::ribbon::font_families(app);
    craft_ui::ComboBox::from_id_salt("default_font")
        .width(220.0)
        .selected_text(chosen.as_deref().unwrap_or(auto))
        .show_ui(ui, |ui| {
            if ui.selectable_label(chosen.is_none(), auto).clicked() {
                run(app, "options.defaultFont", json!({"name": "auto"}));
            }
            for f in &families {
                if ui.selectable_label(chosen.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(f)), f.as_str()).clicked() {
                    run(app, "options.defaultFont", json!({"name": f}));
                }
            }
        })
        .response
        .labelled_by(rows::row_name());
}

/// Proofing: what changes as you type.
fn proofing(app: &mut SlideApp, ui: &mut Ui) {
    rows::group(ui, app, tl!("As you type"), None, |r, app| {
        r.switch(app, tl!("Replace straight quotes with smart quotes"), "", app.session.prefs.smart_quotes, |app, v| {
            app.session.prefs.smart_quotes = v
        });
        let title = tl!("AutoCorrect as you type");
        // The switch carries the row's name.
        r.row_named(app, title, tl!("Fixes common typing mistakes, and replaces the words in your AutoCorrect list."), false, |ui, app| {
            let mut v = app.session.prefs.autocorrect;
            if rows::switch(ui, &mut v, title).changed() {
                app.session.prefs.autocorrect = v;
            }
            if ui.button(tl!("AutoCorrect Options…")).clicked() {
                app.dialog = Some(Dialog::new("autocorrect"));
            }
        });
    });
}

/// Save: where new presentations are saved, and this presentation's fonts.
fn save(app: &mut SlideApp, ui: &mut Ui) {
    // Desktop only: the browser saves by downloading.
    if app.services.pick_save.is_some() {
        rows::group(ui, app, tl!("Saving"), None, save_folder);
    }
    // The open presentation's own settings, saved with it (`file.embedFonts`), as PowerPoint's
    // "Preserve fidelity when sharing this presentation": changing them is an edit of it.
    let name = app.session.active().map(|d| d.title());
    rows::group(ui, app, tl!("This presentation"), name.as_deref(), |r, app| {
        let Some((embed, all)) = app.session.active().map(|d| (d.doc.embed_fonts, d.doc.embed_all_characters)) else {
            r.info(app, tl!("Embed fonts in the file"), tl!("Open a presentation to choose how its fonts are saved."));
            return;
        };
        let title = tl!("Embed fonts in the file");
        r.expander(
            app,
            "embed",
            title,
            tl!("People who open the presentation see its text in the fonts you used, even without them installed."),
            |ui, app| {
                let mut v = embed;
                if rows::switch(ui, &mut v, title).changed() {
                    run(app, "file.embedFonts", json!({"embed": v}));
                }
            },
            |r, app| {
                r.switch_enabled(
                    app,
                    tl!("Embed only the characters used in the presentation"),
                    tl!("Best for reducing file size. Off embeds all characters, best for editing by other people."),
                    !all,
                    embed,
                    |app, v| run(app, "file.embedFonts", json!({"allCharacters": !v})),
                );
                r.info(
                    app,
                    tl!("Fonts that can't be embedded"),
                    tl!("Fonts are embedded when the presentation is saved as a PowerPoint file. A font whose licence doesn't allow embedding is left out."),
                );
                if app.services.store_font.is_some() {
                    r.row(
                        app,
                        tl!("In the browser"),
                        tl!("In the browser, the fonts that come with DeckCraft, fonts you add with Add Font… (Home › Font list) and fonts embedded in an opened presentation can be embedded."),
                        |ui, app| {
                            if ui.button(tl!("Remove the Fonts You Added")).clicked()
                                && let Some(forget) = &app.services.forget_fonts
                            {
                                forget();
                                app.set_status(tl!("The fonts you added are removed from this browser. They stay in the font list until the page is reloaded."));
                            }
                        },
                    );
                } else if cfg!(target_arch = "wasm32") {
                    r.info(
                        app,
                        tl!("In the browser"),
                        tl!("In the browser, only the fonts that come with DeckCraft and fonts embedded in an opened presentation can be embedded."),
                    );
                }
            },
        );
    });
}

/// Where a new presentation's save dialog opens (SAVEDIR.2): the folder last used, or one chosen
/// here. A presentation saved before always opens in its own folder.
fn save_folder(r: &mut rows::Rows, app: &mut SlideApp) {
    if !cfg!(target_arch = "wasm32") {
        r.switch(
            app,
            tl!("AutoSave"),
            tl!("Save presentations automatically after changes (once saved to a file)."),
            app.ui.autosave,
            |app, v| app.ui.autosave = v,
        );
    }
    let saved = app.session.prefs.save_folder.clone();
    let id = egui::Id::unique("options_save_folder");
    // Whether "always this folder" is picked though no folder is set yet.
    let picked_always = r.ctx().is_some_and(|c| c.data(|d| d.get_temp::<bool>(id)).unwrap_or(false));
    let always = saved.is_some() || picked_always;
    r.row(
        app,
        tl!("Where to save new files"),
        tl!("A file you have saved before opens the save window in its own folder, with its name."),
        |ui, app| {
            const CHOICES: [(bool, &str); 2] = [(false, "The folder last used"), (true, "Always this folder")];
            craft_ui::ComboBox::from_id_salt("options_save_folder_choice")
                .selected_text(tl!(CHOICES[usize::from(always)].1))
                .width(200.0)
                .show_ui(ui, |ui| {
                    for (value, label) in CHOICES {
                        if ui.selectable_label(always == value, tl!(label)).clicked() {
                            ui.data_mut(|d| d.insert_temp(id, value));
                            if !value && saved.is_some() {
                                run(app, "options.saveFolder", json!({"folder": "auto"}));
                            }
                        }
                    }
                })
                .response
                .labelled_by(rows::row_name());
        },
    );
    if always {
        r.indented(|r| {
            let shown = saved.clone().unwrap_or_else(|| tl!("No folder chosen yet").to_string());
            r.row(app, &shown, "", |ui, app| {
                if ui.button(tl!("Choose Folder…")).clicked() {
                    app.pick_save_folder();
                }
            });
        });
    }
}

/// Language and Region: the interface language, and the units sizes are shown in.
fn language(app: &mut SlideApp, ui: &mut Ui) {
    rows::group(ui, app, tl!("Language"), None, |r, app| {
        r.row(app, tl!("Interface language"), tl!("Menus and commands change; your presentations don't."), |ui, app| {
            let current = crate::i18n::Lang::from_pref(&app.ui.language);
            craft_ui::ComboBox::from_id_salt("interface_language")
                .width(220.0)
                .selected_text(current.name())
                .show_ui(ui, |ui| {
                    for info in crate::i18n::LANGUAGES.iter() {
                        if ui.selectable_label(current.code() == info.code, info.name).clicked() {
                            let _ = app.run("ui.language", json!({"value": info.code}));
                        }
                    }
                })
                .response
                .labelled_by(rows::row_name());
        });
    });
    rows::group(ui, app, tl!("Region and units"), None, |r, app| {
        // PowerPoint takes the unit from the system's measurement setting; DeckCraft asks here,
        // centimetres until the user picks inches (UNITS.1).
        r.row(app, tl!("Measurement units"), tl!("For sizes and positions in dialogs and on the ruler."), |ui, app| {
            use deckcraft_geom::Unit;
            const UNITS: [(Unit, &str); 2] = [(Unit::Inches, "Inches"), (Unit::Centimeters, "Centimeters")];
            let units = app.session.prefs.units;
            let shown = UNITS.iter().find(|(u, _)| *u == units).map_or("", |(_, n)| tl!(n));
            craft_ui::ComboBox::from_id_salt("measurement_units")
                .width(220.0)
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for (u, name) in UNITS {
                        if ui.selectable_label(units == u, tl!(name)).clicked() {
                            app.session.prefs.units = u;
                        }
                    }
                })
                .response
                .labelled_by(rows::row_name());
        });
    });
}

/// Advanced: moving objects.
fn advanced(app: &mut SlideApp, ui: &mut Ui) {
    rows::group(ui, app, tl!("Editing"), None, |r, app| {
        r.switch(
            app,
            tl!("Show smart guides"),
            tl!("Lines that show when a moved object lines up with the slide or with other objects."),
            app.session.prefs.smart_guides,
            |app, v| app.session.prefs.smart_guides = v,
        );
        r.switch(app, tl!("Snap objects to grid"), "", app.session.prefs.snap_to_grid, |app, v| app.session.prefs.snap_to_grid = v);
    });
}
